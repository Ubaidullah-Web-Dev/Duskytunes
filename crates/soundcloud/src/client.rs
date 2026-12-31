use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use serde::Deserialize;
use tokio::sync::RwLock;

use crate::auth::{SoundcloudAuth, REFRESH_URL};
use crate::models::*;
use crate::{asset_script_srcs, downsample_waveform, scrape_client_id_from_js};

const API: &str = "https://api-v2.soundcloud.com";
const HOME: &str = "https://soundcloud.com/";
const UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) \
                  Chrome/124.0.0.0 Safari/537.36";
const LIMIT: &str = "20";
const HYDRATE_BATCH: usize = 50;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("http: {0}")]
    Http(#[from] reqwest::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("could not discover a SoundCloud client_id")]
    ClientId,
    #[error("SoundCloud returned HTTP {status} for {url}")]
    Api { status: u16, url: String },
    #[error("track {0} has no playable HLS transcoding")]
    NoStream(u64),
    #[error("track {0} has no waveform")]
    NoWaveform(u64),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

pub struct SoundCloud {
    http: reqwest::Client,
    cache_dir: PathBuf,
    client_id: RwLock<Option<String>>,
    auth: parking_lot::RwLock<Option<SoundcloudAuth>>,
    refresh_lock: tokio::sync::Mutex<()>,
    on_rotate: parking_lot::RwLock<Option<std::sync::Arc<dyn Fn(SoundcloudAuth) + Send + Sync>>>,
}

impl SoundCloud {
    pub fn new(cache_dir: PathBuf) -> Self {
        let http = reqwest::Client::builder()
            .no_brotli()
            .user_agent(UA)
            .connect_timeout(Duration::from_secs(30))
            .timeout(Duration::from_secs(60))
            .pool_idle_timeout(Duration::from_secs(90))
            .build()
            .expect("reqwest client builds with rustls");
        SoundCloud {
            http,
            cache_dir,
            client_id: RwLock::new(None),
            auth: parking_lot::RwLock::new(None),
            refresh_lock: tokio::sync::Mutex::new(()),
            on_rotate: parking_lot::RwLock::new(None),
        }
    }

    fn cache_file(&self) -> PathBuf {
        self.cache_dir.join("client_id")
    }

    async fn client_id(&self) -> Result<String> {
        if let Some(id) = self.client_id.read().await.clone() {
            return Ok(id);
        }
        if let Ok(disk) = tokio::fs::read_to_string(self.cache_file()).await {
            let disk = disk.trim().to_string();
            if disk.len() == 32 {
                *self.client_id.write().await = Some(disk.clone());
                return Ok(disk);
            }
        }
        self.refresh_client_id().await
    }

    async fn refresh_client_id(&self) -> Result<String> {
        let id = self.scrape_client_id().await?;
        *self.client_id.write().await = Some(id.clone());
        let _ = tokio::fs::create_dir_all(&self.cache_dir).await;
        let _ = tokio::fs::write(self.cache_file(), &id).await;
        tracing::debug!(client_id = %id, "discovered SoundCloud client_id");
        Ok(id)
    }

    pub fn set_auth(&self, auth: Option<SoundcloudAuth>) {
        *self.auth.write() = auth;
    }

    pub fn auth(&self) -> Option<SoundcloudAuth> {
        self.auth.read().clone()
    }

    pub fn signed_in(&self) -> bool {
        self.auth.read().is_some()
    }

    pub fn set_on_rotate(&self, hook: std::sync::Arc<dyn Fn(SoundcloudAuth) + Send + Sync>) {
        *self.on_rotate.write() = Some(hook);
    }

    pub async fn me(&self) -> Result<User> {
        self.ensure_fresh().await?;
        let url = format!("{API}/me");
        let w: WireUser = self.get_json(&url, &[]).await?;
        Ok(map_user(w))
    }

    /// Refresh the bearer if it is (nearly) expired, exactly once per rotation. A refresh
    /// failure with a still-valid token is ignored (the request may well succeed); with a dead
    /// token it surfaces so the caller can report the sign-in as broken.
    async fn ensure_fresh(&self) -> Result<()> {
        let Some(current) = self.auth.read().clone() else { return Ok(()) };
        let now =
            SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        if !current.is_expired(now) {
            return Ok(());
        }
        if current.refresh_token.is_none() || current.connect_session.is_none() {
            return Ok(());
        }
        let _guard = self.refresh_lock.lock().await;
        let Some(auth) = self.auth.read().clone() else { return Ok(()) };
        if !auth.is_expired(now) {
            return Ok(());
        }
        let rotated = self.refresh_token(&auth).await?;
        *self.auth.write() = Some(rotated.clone());
        if let Some(hook) = self.on_rotate.read().clone() {
            hook(rotated);
        }
        Ok(())
    }

    /// The site's own refresh exchange. The response rotates BOTH tokens; the old refresh
    /// token is dead server-side the moment this call succeeds.
    async fn refresh_token(&self, auth: &SoundcloudAuth) -> Result<SoundcloudAuth> {
        let cookie = auth
            .refresh_cookie()
            .ok_or_else(|| Error::Api { status: 401, url: REFRESH_URL.to_string() })?;
        let body = serde_json::json!({
            "client_id": auth.client_id,
            "grant_type": "refresh_token",
            "refresh_token": auth.refresh_token,
        });
        let resp = self
            .http
            .post(REFRESH_URL)
            .header(reqwest::header::COOKIE, cookie)
            .header(reqwest::header::REFERER, HOME)
            .header(reqwest::header::ORIGIN, "https://soundcloud.com")
            .json(&body)
            .send()
            .await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(Error::Api { status: status.as_u16(), url: REFRESH_URL.to_string() });
        }
        let wire: crate::auth::RefreshResponse = resp.json().await?;
        let now =
            SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let mut rotated = SoundcloudAuth::from_access_token(
            wire.access_token,
            wire.refresh_token.or_else(|| auth.refresh_token.clone()),
            auth.connect_session.clone(),
        )
        .ok_or(Error::ClientId)?;
        if let Some(secs) = wire.expires_in {
            rotated.expires_at = rotated.expires_at.min(now + secs);
        }
        tracing::info!("soundcloud: refreshed the access token");
        Ok(rotated)
    }

    pub async fn my_playlists(&self) -> Result<Vec<Playlist>> {
        let me = self.me().await?;
        let url = format!("{API}/users/{}/playlists", me.id);
        let w: WireCollection<WirePlaylist> =
            self.get_json(&url, &[("limit", "50".into())]).await?;
        Ok(w.collection.iter().map(map_playlist).collect())
    }

    pub async fn my_likes(&self) -> Result<Vec<Track>> {
        let me = self.me().await?;
        self.user_likes(me.id).await
    }

    pub async fn my_followings(&self) -> Result<Vec<User>> {
        let me = self.me().await?;
        let url = format!("{API}/users/{}/followings", me.id);
        let w: WireCollection<WireUser> = self.get_json(&url, &[("limit", "50".into())]).await?;
        Ok(w.collection.into_iter().map(map_user).collect())
    }

    async fn scrape_client_id(&self) -> Result<String> {
        let html = self.http.get(HOME).send().await?.text().await?;
        let mut srcs = asset_script_srcs(&html);
        srcs.reverse();
        for src in srcs {
            let js = match self.http.get(&src).send().await {
                Ok(r) => r.text().await.unwrap_or_default(),
                Err(_) => continue,
            };
            if let Some(id) = scrape_client_id_from_js(&js) {
                return Ok(id);
            }
        }
        Err(Error::ClientId)
    }

    async fn get_bytes(&self, url: &str, extra: &[(&str, String)]) -> Result<Vec<u8>> {
        let personal = url.starts_with(API) && is_personal_path(url);
        if personal {
            // A near-expiry bearer is repaired before the call, not after the 401: the
            // rotating refresh must be spent exactly once.
            self.ensure_fresh().await?;
        }
        let id = self.client_id().await?;
        let resp = self.send(url, extra, &id).await?;
        let status = resp.status();
        if status.is_success() {
            return Ok(resp.bytes().await?.to_vec());
        }
        if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
            // A signed-in 401 on a personal endpoint is a dead token, not a rotated public
            // id; re-scraping cannot fix it, so surface the 401 (the host treats that as
            // "token needs re-capture").
            if personal && self.signed_in() {
                return Err(Error::Api { status: status.as_u16(), url: url.to_string() });
            }
            let id = self.refresh_client_id().await?;
            let resp = self.send(url, extra, &id).await?;
            let status = resp.status();
            if status.is_success() {
                return Ok(resp.bytes().await?.to_vec());
            }
            return Err(Error::Api { status: status.as_u16(), url: url.to_string() });
        }
        Err(Error::Api { status: status.as_u16(), url: url.to_string() })
    }

    async fn send(
        &self,
        url: &str,
        extra: &[(&str, String)],
        client_id: &str,
    ) -> Result<reqwest::Response> {
        let mut req = self.http.get(url).query(extra).query(&[("client_id", client_id)]);
        if let Some(token) = self.auth.read().as_ref().map(|a| a.access_token.clone()) {
            // SoundCloud's web API takes its bearer scheme as `OAuth <token>`, not `Bearer`.
            req = req.header("Authorization", format!("OAuth {token}"));
        }
        Ok(req.send().await?)
    }

    async fn get_json<T: DeserializeOwned>(
        &self,
        url: &str,
        extra: &[(&str, String)],
    ) -> Result<T> {
        let bytes = self.get_bytes(url, extra).await?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    pub async fn search(&self, q: &str) -> Result<SearchResults> {
        let url = format!("{API}/search");
        let w: WireCollection<serde_json::Value> =
            self.get_json(&url, &[("q", q.into()), ("limit", LIMIT.into())]).await?;
        let mut out = SearchResults::default();
        for item in w.collection {
            let kind = item.get("kind").and_then(|k| k.as_str()).map(str::to_owned);
            match kind.as_deref() {
                Some("track") => {
                    if let Ok(t) = serde_json::from_value::<WireTrack>(item) {
                        out.tracks.push(map_track(t));
                    }
                }
                Some("user") => {
                    if let Ok(u) = serde_json::from_value::<WireUser>(item) {
                        out.users.push(map_user(u));
                    }
                }
                Some("playlist") => {
                    if let Ok(p) = serde_json::from_value::<WirePlaylist>(item) {
                        out.playlists.push(map_playlist(&p));
                    }
                }
                _ => {}
            }
        }
        Ok(out)
    }

    pub async fn search_tracks(&self, q: &str, offset: u32) -> Result<Page<Track>> {
        let url = format!("{API}/search/tracks");
        let w: WireCollection<WireTrack> = self
            .get_json(
                &url,
                &[("q", q.into()), ("limit", LIMIT.into()), ("offset", offset.to_string())],
            )
            .await?;
        Ok(page(w, offset, map_track))
    }

    pub async fn search_users(&self, q: &str) -> Result<Vec<User>> {
        let url = format!("{API}/search/users");
        let w: WireCollection<WireUser> =
            self.get_json(&url, &[("q", q.into()), ("limit", LIMIT.into())]).await?;
        Ok(w.collection.into_iter().map(map_user).collect())
    }

    pub async fn search_playlists(&self, q: &str) -> Result<Vec<Playlist>> {
        let url = format!("{API}/search/playlists");
        let w: WireCollection<WirePlaylist> =
            self.get_json(&url, &[("q", q.into()), ("limit", LIMIT.into())]).await?;
        Ok(w.collection.iter().map(map_playlist).collect())
    }

    pub async fn track(&self, id: u64) -> Result<Track> {
        let url = format!("{API}/tracks/{id}");
        let w: WireTrack = self.get_json(&url, &[]).await?;
        Ok(map_track(w))
    }

    pub async fn tracks(&self, ids: &[u64]) -> Result<Vec<Track>> {
        let mut by_id: HashMap<u64, Track> = HashMap::with_capacity(ids.len());
        for chunk in ids.chunks(HYDRATE_BATCH) {
            let joined = chunk.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
            let url = format!("{API}/tracks");
            let batch: Vec<WireTrack> = self.get_json(&url, &[("ids", joined)]).await?;
            for w in batch {
                by_id.insert(w.id, map_track(w));
            }
        }
        Ok(ids.iter().filter_map(|id| by_id.remove(id)).collect())
    }

    /// Resolve a playable HLS m3u8 URL for `track`, preferring aac (`audio/mp4`) then mp3
    /// (`audio/mpeg`). These URLs expire, so resolve at play time.
    pub async fn stream_url(&self, track: &Track) -> Result<String> {
        let hls = |mime_frag: &'static str| {
            track
                .transcodings
                .iter()
                .find(move |t| t.protocol == "hls" && t.mime_type.contains(mime_frag))
        };
        let chosen = hls("mp4")
            .or_else(|| hls("mpeg"))
            .or_else(|| track.transcodings.iter().find(|t| t.protocol == "hls"))
            .ok_or(Error::NoStream(track.id))?;

        let mut extra: Vec<(&str, String)> = Vec::new();
        if let Some(auth) = &track.authorization {
            extra.push(("track_authorization", auth.clone()));
        }
        let resolved: StreamUrl = self.get_json(&chosen.url, &extra).await?;
        Ok(resolved.url)
    }

    pub async fn waveform(&self, track: &Track) -> Result<Vec<u8>> {
        let url = track.waveform_url.as_deref().ok_or(Error::NoWaveform(track.id))?;
        let bytes = self.http.get(url).send().await?.bytes().await?;
        let wave: WireWaveform = serde_json::from_slice(&bytes)?;
        Ok(downsample_waveform(&wave.samples, wave.height, 240))
    }

    pub async fn user(&self, id: u64) -> Result<User> {
        let url = format!("{API}/users/{id}");
        let w: WireUser = self.get_json(&url, &[]).await?;
        Ok(map_user(w))
    }

    pub async fn user_tracks(&self, id: u64, offset: u32) -> Result<Page<Track>> {
        let url = format!("{API}/users/{id}/tracks");
        let w: WireCollection<WireTrack> =
            self.get_json(&url, &[("limit", LIMIT.into()), ("offset", offset.to_string())]).await?;
        Ok(page(w, offset, map_track))
    }

    pub async fn user_albums(&self, id: u64) -> Result<Vec<Playlist>> {
        let url = format!("{API}/users/{id}/albums");
        let w: WireCollection<WirePlaylist> =
            self.get_json(&url, &[("limit", "50".into())]).await?;
        Ok(w.collection.iter().map(map_playlist).collect())
    }

    pub async fn user_playlists(&self, id: u64) -> Result<Vec<Playlist>> {
        let url = format!("{API}/users/{id}/playlists_without_albums");
        let w: WireCollection<WirePlaylist> =
            self.get_json(&url, &[("limit", "50".into())]).await?;
        Ok(w.collection.iter().map(map_playlist).collect())
    }

    pub async fn user_likes(&self, id: u64) -> Result<Vec<Track>> {
        let url = format!("{API}/users/{id}/likes");
        let w: WireCollection<serde_json::Value> =
            self.get_json(&url, &[("limit", "50".into())]).await?;
        let mut out = Vec::new();
        for item in w.collection {
            let track = match item.get("track") {
                Some(t) => Some(t.clone()),
                None if item.get("kind").and_then(|k| k.as_str()) == Some("track") => Some(item),
                None => None,
            };
            if let Some(t) = track {
                if let Ok(w) = serde_json::from_value::<WireTrack>(t) {
                    out.push(map_track(w));
                }
            }
        }
        Ok(out)
    }

    pub async fn playlist(&self, id: u64) -> Result<PlaylistDetail> {
        let url = format!("{API}/playlists/{id}");
        let w: WirePlaylist = self.get_json(&url, &[]).await?;

        let order: Vec<u64> = w.tracks.iter().map(|t| t.id).collect();
        let mut by_id: HashMap<u64, Track> = HashMap::with_capacity(order.len());
        let mut missing: Vec<u64> = Vec::new();
        for wt in &w.tracks {
            if wt.is_hydrated() {
                by_id.insert(wt.id, map_track(wt.clone()));
            } else {
                missing.push(wt.id);
            }
        }
        if !missing.is_empty() {
            for t in self.tracks(&missing).await? {
                by_id.insert(t.id, t);
            }
        }
        let tracks = order.iter().filter_map(|id| by_id.remove(id)).collect();
        let description = crate::nonempty(w.description.clone());
        Ok(PlaylistDetail { playlist: map_playlist(&w), tracks, description })
    }

    pub async fn related(&self, id: u64) -> Result<Vec<Track>> {
        let url = format!("{API}/tracks/{id}/related");
        let w: WireCollection<WireTrack> = self.get_json(&url, &[("limit", LIMIT.into())]).await?;
        Ok(w.collection.into_iter().map(map_track).collect())
    }

    pub async fn discover(&self) -> Result<Vec<Selection>> {
        let url = format!("{API}/mixed-selections");
        let w: WireCollection<WireSelection> =
            self.get_json(&url, &[("limit", LIMIT.into())]).await?;
        let mut out = Vec::with_capacity(w.collection.len());
        for sel in w.collection {
            let slug =
                sel.urn.strip_prefix("soundcloud:selections:").unwrap_or(&sel.urn).to_string();
            let mut items = Vec::new();
            for item in sel.items.collection {
                match item.get("kind").and_then(|k| k.as_str()) {
                    Some("playlist") => {
                        if let Ok(p) = serde_json::from_value::<WirePlaylist>(item) {
                            items.push(DiscoverItem::Playlist(map_playlist(&p)));
                        }
                    }
                    Some("system-playlist") => {
                        if let Ok(s) = serde_json::from_value::<WireSystemPlaylist>(item) {
                            items.push(DiscoverItem::System(map_system_playlist(&s)));
                        }
                    }
                    _ => {}
                }
            }
            if !items.is_empty() {
                out.push(Selection { slug, title: sel.title, items });
            }
        }
        Ok(out)
    }

    pub async fn system_playlist(&self, permalink: &str) -> Result<PlaylistDetail> {
        let urn = format!("soundcloud:system-playlists:{permalink}");
        let url = format!("{API}/system-playlists/{urn}");
        let w: WireSystemPlaylist = self.get_json(&url, &[]).await?;

        let ids: Vec<u64> = w.tracks.iter().map(|t| t.id).collect();
        let tracks = self.tracks(&ids).await?;
        let duration_ms = tracks.iter().map(|t| t.duration_ms).sum();
        let system = map_system_playlist(&w);
        let playlist = Playlist {
            id: 0,
            title: system.title.clone(),
            user: UserRef::default(),
            artwork: system.artwork.clone(),
            is_album: false,
            set_type: Some("system".to_string()),
            track_count: system.track_count,
            release_date: None,
            duration_ms,
        };
        Ok(PlaylistDetail { playlist, tracks, description: system.description })
    }
}

fn is_personal_path(url: &str) -> bool {
    let Some(rest) = url.strip_prefix(API) else { return false };
    let rest = rest.trim_start_matches('/');
    if rest == "me" || rest.starts_with("me/") {
        return true;
    }
    rest.starts_with("users/")
        && ["/likes", "/followings", "/playlists", "/track_likes", "/playlist_likes"]
            .iter()
            .any(|suffix| rest.ends_with(suffix))
}

fn page<W, T>(w: WireCollection<W>, offset: u32, map: impl Fn(W) -> T) -> Page<T> {
    let items: Vec<T> = w.collection.into_iter().map(map).collect();
    let next = w.next_href.map(|_| offset + items.len() as u32);
    Page { items, next }
}

#[derive(Deserialize)]
struct StreamUrl {
    url: String,
}

#[derive(Deserialize, Default)]
struct WireWaveform {
    #[serde(default)]
    height: u32,
    #[serde(default)]
    samples: Vec<u32>,
}

#[derive(Deserialize, Default)]
struct WireSelection {
    #[serde(default)]
    urn: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    items: WireCollection<serde_json::Value>,
}
