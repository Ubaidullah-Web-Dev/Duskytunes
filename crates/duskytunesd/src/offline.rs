//! What the pages show without internet: what is on this computer.

use std::collections::HashMap;
use std::sync::Arc;

use duskytunes_core::local;
use duskytunes_core::state::{is_local_playlist_id, is_smart_playlist_id, AppState};
use duskytunes_protocol::ErrorBody;
use innertube::{BrowseItem, HomePage, SearchResult, SearchResults, Section, SongItem};
use serde_json::{json, Value};

use crate::methods;

const SHELF: usize = 24;

/// The answer to `method` while offline. `None` for everything that works as always.
pub fn answer(
    st: &Arc<AppState>,
    method: &str,
    params: &Value,
) -> Option<Result<Value, ErrorBody>> {
    let text = |k: &str| params.get(k).and_then(Value::as_str).unwrap_or_default();
    let id = text("id");
    let ok = |v: Value| Some(Ok(v));
    let json = |v: Result<Value, serde_json::Error>| Some(Ok(v.unwrap_or_default()));
    match method {
        "get_home" => json(serde_json::to_value(home(st))),
        "get_home_more" => ok(json!({ "sections": [], "continuation": null })),
        "get_library" => json(serde_json::to_value(playlists(st))),
        "search" => json(serde_json::to_value(find(st, text("query")))),
        "search_page" => {
            let items = find(st, text("query"));
            json(serde_json::to_value(SearchResult { items, continuation: None }))
        }
        "search_page_more" => ok(json!({ "items": [], "continuation": null })),
        "search_all" => {
            let songs: Vec<_> = find(st, text("query")).iter().map(card).collect();
            json(serde_json::to_value(SearchResults { songs, ..Default::default() }))
        }
        "search_cards" | "search_suggestions" | "get_library_albums" | "get_library_artists" => {
            ok(json!([]))
        }
        "search_cards_page" | "search_all_more" | "search_cards_more" => {
            ok(json!({ "items": [], "continuation": null }))
        }
        "get_playlist" if is_local_playlist_id(id) || is_smart_playlist_id(id) => None,
        "get_album" if id.starts_with(local::ALBUM_PREFIX) => None,
        "get_artist" if id.starts_with(local::ARTIST_PREFIX) => None,
        "get_playlist" | "get_playlist_more" | "get_album" | "get_artist" | "get_browse_grid"
        | "radio_stations" | "start_radio" | "get_sc_user" => Some(Err(ErrorBody {
            code: "offline".into(),
            message: "You are offline. This comes back with the internet.".into(),
        })),
        _ => None,
    }
}

/// The downloaded songs and those from the music folders.
fn here(st: &Arc<AppState>) -> Vec<SongItem> {
    let mut all = st.saved.songs();
    all.extend(st.db.local_tracks(None).iter().map(local::to_song));
    all
}

fn find(st: &Arc<AppState>, query: &str) -> Vec<SongItem> {
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(Into::into).collect();
    let mut found = here(st);
    found.retain(|s| {
        let album = s.album.as_deref().unwrap_or_default();
        let hay = format!("{} {} {album}", s.title, s.artists).to_lowercase();
        words.iter().all(|w| hay.contains(w.as_str()))
    });
    found.truncate(200);
    found
}

fn playlists(st: &Arc<AppState>) -> Vec<BrowseItem> {
    methods::own_playlists(st)
}

fn home(st: &Arc<AppState>) -> HomePage {
    let saved = st.saved.songs();
    let mut often = methods::on_repeat_songs(st);
    often.retain(|s| st.plays_offline(&s.video_id));
    let mut sections = vec![
        shelf("Saved on this computer", &saved),
        shelf("On repeat", &often),
        Section { items: playlists(st), ..shelf("Playlists", &[]) },
    ];
    sections.extend(artists(&saved).iter().map(|(name, songs)| shelf(name, songs)));
    let folders: Vec<_> = st.db.local_tracks(None).iter().map(local::to_song).collect();
    sections.push(shelf("From your music folders", &folders));
    sections.retain(|s| !s.items.is_empty());
    HomePage { chips: Vec::new(), sections, continuation: None }
}

/// The artists with the most saved songs.
fn artists(saved: &[SongItem]) -> Vec<(String, Vec<SongItem>)> {
    let mut by: HashMap<&str, Vec<SongItem>> = HashMap::new();
    for song in saved {
        let first = song.artists.split([',', '&', '\u{2022}']).next().unwrap_or_default().trim();
        if !first.is_empty() && first != local::UNKNOWN_ARTIST {
            by.entry(first).or_default().push(song.clone());
        }
    }
    let mut all: Vec<_> = by.into_iter().filter(|(_, songs)| songs.len() >= 4).collect();
    all.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(b.0)));
    all.truncate(4);
    all.into_iter().map(|(name, songs)| (name.to_owned(), songs)).collect()
}

fn shelf(title: &str, songs: &[SongItem]) -> Section {
    Section {
        title: title.into(),
        title_is_artist: false,
        items: songs.iter().take(SHELF).map(card).collect(),
        more_browse_id: None,
        more_params: None,
    }
}

fn card(s: &SongItem) -> BrowseItem {
    BrowseItem {
        kind: "song",
        id: s.video_id.clone(),
        title: s.title.clone(),
        subtitle: Some(s.artists.clone()),
        thumbnail: s.thumbnail.clone(),
        duration: s.duration.clone(),
        artist_runs: s.artist_runs.clone(),
        play_count: None,
        is_video: s.is_video,
        is_upload: s.is_upload,
        explicit: s.explicit,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_artist_gets_a_shelf_only_with_a_few_songs() {
        let song = |n: usize, by: &str| SongItem {
            video_id: format!("{by}{n}"),
            title: format!("{n}"),
            artists: by.into(),
            ..Default::default()
        };
        let mut all: Vec<_> = (0..5).map(|n| song(n, "Daft Punk, Pharrell")).collect();
        all.extend((0..3).map(|n| song(n, "Joji")));
        all.extend((0..9).map(|n| song(n, local::UNKNOWN_ARTIST)));
        let got = artists(&all);
        assert_eq!((got.len(), got[0].0.as_str(), got[0].1.len()), (1, "Daft Punk", 5));
        let s = shelf("Joji", &got[0].1);
        assert_eq!((s.items[0].kind, s.items[0].id.as_str()), ("song", "Daft Punk, Pharrell0"));
    }
}
