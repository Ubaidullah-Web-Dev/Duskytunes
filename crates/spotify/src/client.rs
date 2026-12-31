//! Adapted from nolight132/sonora `spotify/client.rs` (GPL-3.0-or-later).

use std::collections::HashSet;

use anyhow::{Context as _, Result};
use librespot_core::Session;
use librespot_protocol::playlist4_external::SelectedListContent as RootList;
use protobuf::Message as _;

use crate::stream::{self, StreamHandle};
use crate::{
    Album, AlbumDetail, Artist, ArtistRef, Genre, GenreDetail, HomeFeed, Lyrics, Playlist,
    PlaylistDetail, SavedArtist, Track, UserDetail, UserProfile, albums, artists, collection,
    collection2, lyrics, pathfinder, playlists, profiles, radio, search, wire,
};

const MADE_FOR_YOU: &str = "0JQ5DAt0tbjZptfcdMSKl3";
const LIKED_PAGE: u32 = 100;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchResults {
    pub tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub artists: Vec<ArtistRef>,
    pub playlists: Vec<Playlist>,
}

pub struct Client {
    session: Session,
    engine: Option<stream::Engine>,
}

impl Client {
    pub(crate) fn new(session: Session, premium: bool) -> Result<Self> {
        let engine = premium
            .then(|| stream::Engine::new(session.clone()))
            .transpose()
            .context("cannot start the Spotify playback engine")?;
        Ok(Self { session, engine })
    }

    pub fn premium(&self) -> bool {
        self.engine.is_some()
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    pub fn alive(&self) -> bool {
        !self.session.is_invalid()
    }

    pub fn stream(&self, track_id: &str) -> Result<StreamHandle> {
        self.engine.as_ref().context("streaming from Spotify needs Premium")?.stream(track_id)
    }

    pub async fn profile(&self) -> Result<UserProfile> {
        let username = self.session.username();
        let body = self.session.spclient().get_user_profile(&username, None, None).await?;

        let profile: wire::Named = serde_json::from_slice(&body).unwrap_or_default();
        Ok(UserProfile {
            display_name: profile.label().unwrap_or(&username).to_owned(),
            id: username,
        })
    }

    pub async fn user(&self, user_id: &str) -> Result<UserDetail> {
        profiles::profile(&self.session, user_id).await
    }

    pub async fn liked(&self, page: u32) -> Result<Vec<Track>> {
        let limit = page.saturating_add(1).saturating_mul(LIKED_PAGE);
        let mut tracks = collection::saved_tracks(&self.session, limit).await?;
        let skip = (page.saturating_mul(LIKED_PAGE)) as usize;
        if skip >= tracks.len() {
            return Ok(Vec::new());
        }
        Ok(tracks.split_off(skip))
    }

    pub async fn saved_tracks(&self, limit: u32) -> Result<Vec<Track>> {
        collection::saved_tracks(&self.session, limit).await
    }

    pub async fn set_track_saved(&self, track_id: &str, saved: bool) -> Result<()> {
        collection2::set_track_saved(&self.session, track_id, saved).await
    }

    pub async fn saved_albums(&self, limit: u32) -> Result<Vec<Album>> {
        albums::saved_albums(&self.session, limit).await
    }

    pub async fn set_album_saved(&self, album_id: &str, saved: bool) -> Result<()> {
        collection2::set_album_saved(&self.session, album_id, saved).await
    }

    pub async fn saved_artists(&self, limit: u32) -> Result<Vec<SavedArtist>> {
        artists::saved_artists(&self.session, limit).await
    }

    pub async fn set_artist_saved(&self, artist_id: &str, saved: bool) -> Result<()> {
        collection2::set_artist_saved(&self.session, artist_id, saved).await
    }

    pub async fn track(&self, track_id: &str) -> Result<Track> {
        collection::track(&self.session, track_id).await
    }

    pub async fn track_radio(&self, track_id: &str) -> Result<Vec<Track>> {
        radio::track_radio(&self.session, track_id).await
    }

    pub async fn lyrics(&self, track_id: &str) -> Result<Option<Lyrics>> {
        lyrics::lyrics(&self.session, track_id).await
    }

    pub async fn album(&self, album_id: &str) -> Result<AlbumDetail> {
        albums::album(&self.session, album_id).await
    }

    pub async fn album_tracks(&self, album_id: &str) -> Result<Vec<Track>> {
        albums::album_tracks(&self.session, album_id).await
    }

    pub async fn artist(&self, artist_id: &str) -> Result<Artist> {
        artists::artist(&self.session, artist_id).await
    }

    pub async fn playlist(&self, playlist_id: &str) -> Result<PlaylistDetail> {
        let mut detail = playlists::playlist(&self.session, playlist_id).await?;
        let owner = detail.playlist.owner_id.clone();
        if !owner.is_empty() {
            let names =
                profiles::display_names(&self.session, HashSet::from([owner.clone()])).await;
            if let Some(name) = names.get(&owner) {
                detail.playlist.owner = name.clone();
            }
        }
        Ok(detail)
    }

    pub async fn playlist_tracks(&self, playlist_id: &str) -> Result<Vec<Track>> {
        playlists::playlist_tracks(&self.session, playlist_id).await
    }

    pub async fn playlists(&self, limit: u32) -> Result<Vec<Playlist>> {
        let body = self.session.spclient().get_rootlist(0, Some(limit as usize)).await?;

        let rootlist =
            RootList::parse_from_bytes(&body).context("cannot decode the rootlist protobuf")?;
        let mut playlists = wire::playlists_from(&rootlist);

        let owners = playlists
            .iter()
            .map(|playlist| playlist.owner_id.clone())
            .filter(|owner| !owner.is_empty())
            .collect();
        let ids = playlists.iter().map(|playlist| playlist.id.clone()).collect();
        let (names, stamps) = tokio::join!(
            profiles::display_names(&self.session, owners),
            playlists::modified(&self.session, ids)
        );

        for playlist in &mut playlists {
            playlist.owned = playlist.owner_id == self.session.username();
            if let Some(name) = names.get(&playlist.owner_id) {
                playlist.owner = name.clone();
            }
            playlist.modified_at = stamps.get(&playlist.id).copied();
        }

        Ok(playlists)
    }

    pub async fn create_playlist(&self, name: &str) -> Result<String> {
        playlists::create(&self.session, name).await
    }

    pub async fn rename_playlist(&self, playlist_id: &str, name: &str) -> Result<()> {
        playlists::rename(&self.session, playlist_id, name).await
    }

    pub async fn delete_playlist(&self, playlist_id: &str) -> Result<()> {
        playlists::delete(&self.session, playlist_id).await
    }

    pub async fn set_playlist_public(&self, playlist_id: &str, public: bool) -> Result<()> {
        playlists::set_public(&self.session, playlist_id, public).await
    }

    pub async fn add_track_to_playlist(&self, playlist_id: &str, track_id: &str) -> Result<()> {
        playlists::add_track(&self.session, playlist_id, track_id).await
    }

    pub async fn remove_track_from_playlist(
        &self,
        playlist_id: &str,
        track_id: &str,
    ) -> Result<()> {
        playlists::remove_track(&self.session, playlist_id, track_id).await
    }

    pub async fn search(&self, query: &str) -> Result<SearchResults> {
        let (tracks, albums, playlists) = tokio::join!(
            search::search(&self.session, query),
            pathfinder::search_albums(&self.session, query),
            pathfinder::search_playlists(&self.session, query),
        );

        let tracks = tracks?;
        let albums = albums.unwrap_or_else(|error| {
            log::warn!("search: cannot search albums: {error:#}");
            Vec::new()
        });
        let playlists = playlists.unwrap_or_else(|error| {
            log::warn!("search: cannot search playlists: {error:#}");
            Vec::new()
        });
        let artists = artists_of(&tracks);

        Ok(SearchResults { tracks, albums, artists, playlists })
    }

    pub async fn search_albums(&self, query: &str) -> Result<Vec<Album>> {
        pathfinder::search_albums(&self.session, query).await
    }

    pub async fn search_playlists(&self, query: &str) -> Result<Vec<Playlist>> {
        pathfinder::search_playlists(&self.session, query).await
    }

    pub async fn home(&self) -> Result<HomeFeed> {
        let mut sections = pathfinder::genre(&self.session, MADE_FOR_YOU).await?.sections;
        playlists::name_blanks(&self.session, &mut sections).await;

        Ok(HomeFeed { sections, ..HomeFeed::default() })
    }

    pub async fn genres(&self) -> Result<Vec<Genre>> {
        pathfinder::genres(&self.session).await
    }

    pub async fn genre(&self, genre_id: &str) -> Result<GenreDetail> {
        pathfinder::genre(&self.session, genre_id).await
    }
}

fn artists_of(tracks: &[Track]) -> Vec<ArtistRef> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut artists = Vec::new();
    for artist in tracks.iter().flat_map(|track| track.artist_refs.iter()) {
        let key = artist.id.clone().unwrap_or_else(|| artist.name.clone());
        if seen.insert(key) {
            artists.push(artist.clone());
        }
    }
    artists
}
