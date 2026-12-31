use std::collections::hash_map::DefaultHasher;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use duskytunes_spotify::{StreamEvent, StreamHandle};

use innertube::{
    AccountIdentity, AccountInfo, AudioQuality, Clients, InnerTube, SongItem, MAIN_CLIENT,
};
use listen_protocol::{Playback, PlaybackKind, Track};
use player::{AudioFx, Player};
use tokio::sync::Mutex;

use crate::db::{
    now_secs,
    recap::{Ear, Heard},
    Db,
};
use crate::discord::DiscordHandle;
use crate::host::{EventSink, LoginFlow, Paths};
use crate::listentogether::{LtSession, SyncCommand};
use crate::media::MediaHandle;
use crate::orchestrator::{Orchestrator, PlaybackData, PlaybackPing, ResolveError};

const RESOLVE_FAILURE_CAP: u32 = 5;
fn resolve_backoff(failures: u32) -> std::time::Duration {
    std::time::Duration::from_secs(1u64 << failures.saturating_sub(1).min(3))
}

/// Synthetic browseId for the On Repeat playlist. Not a YouTube id: `get_playlist` intercepts it
/// and builds the page from local play counts, so it must never collide with a real browseId
/// (`VL…` / `MPRE…` / `RD…`).
pub const ON_REPEAT_ID: &str = "DUSKYTUNES_ON_REPEAT";
pub const ON_REPEAT_WINDOW_SECS: i64 = 30 * 24 * 60 * 60;
pub const ON_REPEAT_LIMIT: usize = 20;
pub const RECENTLY_PLAYED_ID: &str = "DUSKYTUNES_RECENTLY_PLAYED";
pub const REDISCOVER_ID: &str = "DUSKYTUNES_REDISCOVER";
pub const RECENTLY_PLAYED_WINDOW_SECS: i64 = 7 * 24 * 60 * 60;
pub const REDISCOVER_OLDER_THAN_SECS: i64 = 14 * 24 * 60 * 60;
pub const SMART_PLAYLIST_LIMIT: usize = 40;
pub const LOCAL_PLAYLIST_PREFIX: &str = "DUSKYTUNES_LOCAL_PLAYLIST:";
pub const LIKED_SONGS_ID: &str = "DUSKYTUNES_LOCAL_PLAYLIST:liked";
pub const LIKED_SONGS_TITLE: &str = "Liked Songs";

/// The persisted SoundCloud OAuth blob (access + rotating refresh token + session cookie).
/// Deliberately NOT in [`UI_SETTINGS`]: like `session_cookie`, it is auth material the
/// renderer must never see; only the daemon's sign-in/rotate paths write it.
pub const SOUNDCLOUD_AUTH_KEY: &str = "soundcloud_auth";
pub const TIDAL_AUTH_KEY: &str = "tidal_auth";
pub const TIDAL_CREDENTIALS_KEY: &str = "tidal_credentials";

pub const UI_SETTINGS: [&str; 19] = [
    "crossfade",
    "official_audio",
    "sponsorblock",
    "download_liked",
    "volume",
    "proxy",
    "quality",
    "enable_history",
    "disabled_stream_clients",
    "discord_rpc",
    "discord_presence_name",
    "close_to_tray",
    "autostart",
    "autoplay",
    "prevent_duplicates",
    "lyrics_boidu",
    "lyrics_romanize",
    "ui_scale",
    "low_resource_mode",
];

pub const PERSONAL_JSON_KEY: &str = "personal_json";
const MAX_PERSONAL_BYTES: usize = 1024 * 1024;

pub const SAVED_ID: &str = "DUSKYTUNES_SAVED";

fn too_early(heard: f64, length: f64) -> bool {
    length > 30.0 && heard < length - 15.0
}

const SAVED: &str = "saved";

pub fn is_local_playlist_id(id: &str) -> bool {
    id.starts_with(LOCAL_PLAYLIST_PREFIX)
}

pub fn is_smart_playlist_id(id: &str) -> bool {
    [ON_REPEAT_ID, RECENTLY_PLAYED_ID, REDISCOVER_ID, SAVED_ID].contains(&id)
}

pub struct AppState {
    pub it: InnerTube,
    pub clients: Clients,
    pub player: Player,
    pub db: Arc<Db>,
    pub sink: Arc<dyn EventSink>,
    pub login: Arc<dyn LoginFlow>,
    pub paths: Paths,
    pub orchestrator: Arc<Orchestrator>,
    pub lt: Arc<LtSession>,
    media: Option<MediaHandle>,
    discord: Option<DiscordHandle>,
    pub lastfm: crate::lastfm::LastfmHandle,
    pub spotify: Arc<crate::spotify::SpotifyState>,
    pub saved: Arc<crate::saved::Saved>,
    net_check: Mutex<()>,
    cut_off: parking_lot::Mutex<Option<(String, std::time::Instant)>>,
    queue: Mutex<QueueState>,
    generation: AtomicU64,
    pub rate_epoch: AtomicU64,
    pending_seek: parking_lot::Mutex<Option<(String, f64)>>,
    ear: parking_lot::Mutex<Ear>,
    is_playing: AtomicBool,
    latest_position: AtomicU64,
    last_pos_persist: AtomicU64,
    last_media_push: AtomicU64,
    last_queue_fingerprint: AtomicU64,
    last_persisted_fingerprint: AtomicU64,
    resolve_failures: AtomicU32,
    stop_after_current: AtomicBool,
    low_resource_mode: AtomicBool,
    audio_fx: parking_lot::RwLock<AudioFx>,
    spotify_stream: parking_lot::Mutex<Option<SpotifyStream>>,
    stand_ins: parking_lot::Mutex<std::collections::HashMap<String, String>>,
    asks: crate::asks::Asks,
    refused: parking_lot::Mutex<SpotifyRefusals>,
    skips: parking_lot::Mutex<(String, Vec<(f64, f64)>)>,
    crossfade: AtomicU32,
    sleep_until: AtomicU64,
    sleep_turn: AtomicU64,
    pub soundcloud: Arc<duskytunes_soundcloud::SoundCloud>,
    pub tidal: Arc<duskytunes_tidal::Tidal>,
    sc_meta: parking_lot::Mutex<std::collections::HashMap<String, ScTrackMeta>>,
    last_visitor_try: AtomicU64,
}

struct SpotifyStream {
    watcher: tokio::task::JoinHandle<()>,
}

#[derive(Clone, Default)]
struct ScTrackMeta {
    plays: Option<String>,
    likes: Option<String>,
    genre: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

enum Fill {
    Playing,
    Queued { from: Option<String>, block_id: u64, next: bool },
}

static NEXT_QUEUE_BLOCK_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Default)]
struct NetworkRetryBudget {
    used: u8,
}

impl NetworkRetryBudget {
    fn take(&mut self) -> bool {
        if self.used >= 3 {
            return false;
        }
        self.used += 1;
        true
    }

    fn reset(&mut self) {
        self.used = 0;
    }
}

const SPOTIFY_REFUSALS: u32 = 2;

#[derive(Default)]
struct SpotifyRefusals {
    songs: std::collections::HashSet<String>,
    in_a_row: u32,
}

impl SpotifyRefusals {
    fn covers(&self, id: &str) -> bool {
        self.in_a_row >= SPOTIFY_REFUSALS || self.songs.contains(id)
    }

    fn add(&mut self, id: &str) -> bool {
        self.in_a_row += 1;
        self.songs.insert(id.to_owned()) && self.songs.len() == 1
    }

    fn streamed(&mut self) {
        self.in_a_row = 0;
    }
}

fn spotify_retry_is_current(
    current_generation: u64,
    scheduled_generation: u64,
    current_video_id: Option<&str>,
    video_id: &str,
) -> bool {
    current_generation == scheduled_generation && current_video_id == Some(video_id)
}

fn should_clear_retry_guard(
    position: f64,
    spotify_retry_pending_generation: Option<u64>,
    current_generation: u64,
) -> bool {
    position >= 3.0 && spotify_retry_pending_generation != Some(current_generation)
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
struct SelectedIdentity {
    #[serde(default)]
    data_sync_id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    handle: Option<String>,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    thumbnail: Option<String>,
    #[serde(default)]
    channel_id: Option<String>,
    #[serde(default)]
    has_multiple_identities: bool,
}

pub enum SignInOutcome {
    Complete,
    SelectionRequired,
}

impl SelectedIdentity {
    fn from_account_info(info: AccountInfo, has_multiple_identities: bool) -> Option<Self> {
        Some(Self {
            data_sync_id: info.data_sync_id,
            name: Some(info.name?),
            handle: info.handle,
            email: info.email,
            thumbnail: info.thumbnail,
            channel_id: info.channel_id,
            has_multiple_identities,
        })
    }

    fn from_identity(
        identity: &AccountIdentity,
        refreshed: AccountInfo,
        has_multiple_identities: bool,
    ) -> Self {
        Self {
            data_sync_id: Some(identity.data_sync_id.clone()),
            name: refreshed.name.or_else(|| Some(identity.name.clone())),
            handle: refreshed.handle.or_else(|| identity.handle.clone()),
            email: refreshed.email.or_else(|| identity.email.clone()),
            thumbnail: refreshed.thumbnail.or_else(|| identity.thumbnail.clone()),
            channel_id: refreshed.channel_id.or_else(|| identity.channel_id.clone()),
            has_multiple_identities,
        }
    }

    fn account_json(&self, signed_in: bool) -> serde_json::Value {
        serde_json::json!({
            "signedIn": signed_in,
            "name": self.name,
            "handle": self.handle,
            "email": self.email,
            "thumbnail": self.thumbnail,
            "channelId": self.channel_id,
            "canSwitch": self.has_multiple_identities,
        })
    }

    fn as_account_identity(&self) -> Option<AccountIdentity> {
        Some(AccountIdentity {
            name: self.name.clone().unwrap_or_default(),
            handle: self.handle.clone(),
            email: self.email.clone(),
            thumbnail: self.thumbnail.clone(),
            channel_id: self.channel_id.clone(),
            data_sync_id: self.data_sync_id.clone()?,
            is_selected: false,
        })
    }
}

fn selected_identity_from_db(db: &Db) -> Option<SelectedIdentity> {
    db.get_setting("selected_identity_json")
        .and_then(|json| serde_json::from_str::<SelectedIdentity>(&json).ok())
        .filter(|identity| identity.name.is_some() || identity.data_sync_id.is_some())
        .or_else(|| {
            let account = db
                .get_setting("account_json")
                .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok())?;
            let string = |key: &str| {
                account
                    .get(key)
                    .and_then(serde_json::Value::as_str)
                    .filter(|value| !value.is_empty())
                    .map(str::to_owned)
            };
            Some(SelectedIdentity {
                data_sync_id: db.get_setting("data_sync_id").filter(|id| !id.is_empty()),
                name: string("name"),
                handle: string("handle"),
                email: string("email"),
                thumbnail: string("thumbnail"),
                channel_id: string("channelId"),
                has_multiple_identities: account
                    .get("canSwitch")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(true),
            })
        })
}

fn auth_selection_pending(db: &Db) -> bool {
    db.get_setting("account_selection_pending").as_deref() == Some("true")
}

pub fn persisted_data_sync_id(db: &Db) -> Option<String> {
    selected_identity_from_db(db)
        .and_then(|identity| identity.data_sync_id)
        .or_else(|| db.get_setting("data_sync_id").filter(|id| !id.is_empty()))
}

fn identity_selection_key(data_sync_id: &str) -> String {
    let mut hasher = DefaultHasher::new();
    "duskytunes-account-identity-v1".hash(&mut hasher);
    data_sync_id.hash(&mut hasher);
    format!("identity-{:016x}", hasher.finish())
}

fn identity_snapshot(identity: &AccountIdentity, selected: bool) -> serde_json::Value {
    serde_json::json!({
        "selectionKey": identity_selection_key(&identity.data_sync_id),
        "name": identity.name,
        "handle": identity.handle,
        "email": identity.email,
        "thumbnail": identity.thumbnail,
        "channelId": identity.channel_id,
        "selected": selected,
    })
}

#[derive(Default)]
struct QueueState {
    items: Vec<SongItem>,
    current: usize,
    played_from: usize,
    shuffle_orig: Option<Vec<SongItem>>,
    repeat: RepeatMode,
    radio_seed: Option<String>,
    source_name: Option<String>,
    radio: bool,
    lookahead_loaded: Option<usize>,
    current_client: Option<String>,
    lookahead_client: Option<String>,
    lookahead_gain: Option<Option<f64>>,
    lookahead_data: Option<PlaybackData>,
    playback_ping: Option<PlaybackPing>,
    lookahead_playback_ping: Option<PlaybackPing>,
    cpn: String,
    history_pinged: bool,
    duration: f64,
    retried: Option<String>,
    spotify_retry_pending_generation: Option<u64>,
    edits: Vec<Edit>,
}

const MAX_EDITS: usize = 30;

enum Edit {
    Out(Vec<(SongItem, Option<String>, bool)>),
    Moved { id: String, after: Option<String> },
}

impl QueueState {
    fn before(&self, index: usize) -> Option<String> {
        index.checked_sub(1).and_then(|i| self.items.get(i)).map(|s| s.video_id.clone())
    }
    fn edited(&mut self, edit: Edit) {
        if self.edits.len() == MAX_EDITS {
            self.edits.remove(0);
        }
        self.edits.push(edit);
    }
    fn place_after(&self, after: Option<&str>) -> usize {
        let first = (self.current + 1).min(self.items.len());
        let mut rest = self.items.iter().skip(self.current);
        let at = after.and_then(|id| rest.position(|s| s.video_id == id));
        at.map_or(first, |i| self.current + i + 1)
    }
    fn undo(&mut self) -> bool {
        match self.edits.pop() {
            None => false,
            Some(Edit::Out(songs)) => {
                for (song, after, played) in songs {
                    if !played {
                        let at = self.place_after(after.as_deref());
                        self.items.insert(at, song);
                        continue;
                    }
                    let heard = &self.items[..self.current.min(self.items.len())];
                    let at = heard.iter().rposition(|s| Some(&s.video_id) == after.as_ref());
                    let at = at.map_or(0, |i| i + 1);
                    self.items.insert(at, song);
                    self.current += 1;
                    if at < self.played_from {
                        self.played_from += 1;
                    }
                }
                true
            }
            Some(Edit::Moved { id, after }) => {
                let mut coming = self.items.iter().skip(self.current + 1);
                let Some(i) = coming.position(|s| s.video_id == id) else { return false };
                let song = self.items.remove(self.current + 1 + i);
                let at = self.place_after(after.as_deref());
                self.items.insert(at, song);
                true
            }
        }
    }

    fn seek_to(&mut self, index: usize) {
        self.current = index;
        self.played_from = self.played_from.min(index);
    }
}

const AUDIO_FX_SETTING_KEY: &str = "audio_fx";

fn validate_audio_fx(fx: &AudioFx) -> Result<(), String> {
    if !fx.speed.is_finite() || !(0.25..=2.0).contains(&fx.speed) {
        return Err("Tempo must be between 0.25× and 2.00×.".into());
    }
    if !(-12..=12).contains(&fx.semitones) {
        return Err("Pitch must be between -12 and +12 semitones.".into());
    }
    if !fx.reverb.is_finite() || !(0.0..=1.0).contains(&fx.reverb) {
        return Err("Reverb must be between 0 and 1.".into());
    }
    if !fx.bass_db.is_finite() || !(-6.0..=12.0).contains(&fx.bass_db) {
        return Err("Bass must be between -6 and +12 dB.".into());
    }
    if !fx.preamp.is_finite() || !(-12.0..=12.0).contains(&fx.preamp) {
        return Err("Output level must be between -12 and +12 dB.".into());
    }
    if !fx.crossfeed.is_finite() || !(0.0..=1.0).contains(&fx.crossfeed) {
        return Err("Headphone blend must be between 0 and 1.".into());
    }
    if !fx.width.is_finite() || !(0.0..=1.0).contains(&fx.width) {
        return Err("Width must be between 0 and 1.".into());
    }
    for (index, band) in fx.eq.bands.iter().enumerate() {
        if !band.frequency.is_finite()
            || !(20.0..=20000.0).contains(&band.frequency)
            || !band.q.is_finite()
            || !(0.3..=10.0).contains(&band.q)
            || !band.gain.is_finite()
            || !(-12.0..=12.0).contains(&band.gain)
        {
            return Err(format!("Invalid equalizer values in band {}.", index + 1));
        }
    }
    Ok(())
}

fn read_saved_audio_fx(db: &Db) -> AudioFx {
    let Some(raw) = db.get_setting(AUDIO_FX_SETTING_KEY) else {
        return AudioFx::default();
    };
    let fx = match serde_json::from_str::<AudioFx>(&raw) {
        Ok(fx) => fx,
        Err(error) => {
            tracing::warn!(%error, "Ignoring malformed saved audio effects");
            return AudioFx::default();
        }
    };
    if let Err(reason) = validate_audio_fx(&fx) {
        tracing::warn!(%reason, "Ignoring out-of-range saved audio effects");
        return AudioFx::default();
    }
    fx
}

impl AppState {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        it: InnerTube,
        clients: Clients,
        player: Player,
        db: Arc<Db>,
        sink: Arc<dyn EventSink>,
        login: Arc<dyn LoginFlow>,
        paths: Paths,
        orchestrator: Arc<Orchestrator>,
        lt: Arc<LtSession>,
        media: Option<MediaHandle>,
        discord: Option<DiscordHandle>,
        lastfm: crate::lastfm::LastfmHandle,
    ) -> Self {
        let low_resource_mode = db.get_setting("low_resource_mode").as_deref() == Some("true");
        if db.get_setting("quality_has_max").is_none() {
            if db.get_setting("quality").as_deref() == Some("HIGH") {
                db.set_setting("quality", "MAX");
            }
            db.set_setting("quality_has_max", "true");
        }
        let selected = db
            .get_setting("provider")
            .as_deref()
            .and_then(crate::spotify::Provider::parse)
            .unwrap_or(crate::spotify::Provider::Youtube);
        let spotify =
            Arc::new(crate::spotify::SpotifyState::new(paths.data_dir.join("spotify"), selected));
        let soundcloud =
            Arc::new(duskytunes_soundcloud::SoundCloud::new(paths.data_dir.join("soundcloud")));
        if let Some(raw) = db.get_setting(SOUNDCLOUD_AUTH_KEY) {
            if let Ok(auth) = serde_json::from_str::<duskytunes_soundcloud::SoundcloudAuth>(&raw) {
                soundcloud.set_auth(Some(auth));
            }
        }
        let rotate_db = Arc::clone(&db);
        soundcloud.set_on_rotate(std::sync::Arc::new(move |auth| {
            match serde_json::to_string(&auth) {
                Ok(json) => rotate_db.set_setting(SOUNDCLOUD_AUTH_KEY, &json),
                Err(e) => {
                    tracing::error!(error = %e, "soundcloud: cannot serialize rotated auth");
                }
            }
        }));
        let tidal = Arc::new(duskytunes_tidal::Tidal::new(paths.data_dir.join("tidal")));
        if let Some(raw) = db.get_setting(TIDAL_CREDENTIALS_KEY) {
            if let Ok(creds) = serde_json::from_str::<TidalCredentials>(&raw) {
                tidal.set_credentials(creds.into());
            }
        }
        if let Some(raw) = db.get_setting(TIDAL_AUTH_KEY) {
            match serde_json::from_str::<duskytunes_tidal::TidalAuth>(&raw) {
                Ok(auth) => tidal.set_auth(Some(auth)),
                Err(e) => tracing::warn!(error = %e, "tidal: stored session did not parse"),
            }
        }
        let tidal_db = Arc::clone(&db);
        tidal.set_on_rotate(move |auth| match serde_json::to_string(&auth) {
            Ok(json) => tidal_db.set_setting(TIDAL_AUTH_KEY, &json),
            Err(e) => tracing::error!(error = %e, "tidal: cannot serialize rotated auth"),
        });
        let saved_audio_fx = read_saved_audio_fx(&db);
        let live_audio_fx = if saved_audio_fx == AudioFx::default() {
            saved_audio_fx
        } else {
            match player.set_fx(&saved_audio_fx) {
                Ok(()) => saved_audio_fx,
                Err(error) => {
                    tracing::warn!(%error, "Could not restore saved audio effects");
                    AudioFx::default()
                }
            }
        };
        let crossfade = crossfade_secs(db.get_setting("crossfade").as_deref());
        let covers = crate::local::covers_dir(&paths);
        AppState {
            saved: Arc::new(crate::saved::Saved::open(db.clone(), covers)),
            net_check: Mutex::new(()),
            cut_off: Default::default(),
            it,
            clients,
            player,
            db,
            sink,
            login,
            paths,
            orchestrator,
            lt,
            media,
            discord,
            lastfm,
            spotify,
            soundcloud,
            tidal,
            sc_meta: parking_lot::Mutex::new(std::collections::HashMap::new()),
            last_visitor_try: AtomicU64::new(0),
            queue: Mutex::new(QueueState::default()),
            is_playing: AtomicBool::new(false),
            generation: AtomicU64::new(0),
            rate_epoch: AtomicU64::new(0),
            pending_seek: parking_lot::Mutex::new(None),
            ear: Default::default(),
            latest_position: AtomicU64::new(0),
            last_pos_persist: AtomicU64::new(0),
            last_media_push: AtomicU64::new(0),
            last_queue_fingerprint: AtomicU64::new(0),
            last_persisted_fingerprint: AtomicU64::new(0),
            resolve_failures: AtomicU32::new(0),
            stop_after_current: AtomicBool::new(false),
            low_resource_mode: AtomicBool::new(low_resource_mode),
            audio_fx: parking_lot::RwLock::new(live_audio_fx),
            spotify_stream: parking_lot::Mutex::new(None),
            stand_ins: Default::default(),
            asks: Default::default(),
            refused: Default::default(),
            skips: Default::default(),
            crossfade: AtomicU32::new(crossfade),
            sleep_until: AtomicU64::new(0),
            sleep_turn: AtomicU64::new(0),
        }
    }

    pub fn emit<T: serde::Serialize>(&self, event: &'static str, payload: T) {
        match serde_json::to_value(payload) {
            Ok(v) => self.sink.emit(event, v),
            Err(e) => tracing::warn!(event, error = %e, "event payload not serializable"),
        }
    }

    pub fn online(&self) -> bool {
        !self.it.net().offline()
    }
    pub fn plays_offline(&self, id: &str) -> bool {
        crate::local::is_local_song(id) || self.saved.has(id)
    }

    pub async fn check_net(&self) -> bool {
        let _one = self.net_check.lock().await;
        let mut online = self.net_answers().await;
        if !online && self.online() {
            tokio::time::sleep(std::time::Duration::from_millis(800)).await;
            online = self.net_answers().await;
        }
        let was_offline = self.it.net().set_offline(!online);
        if was_offline == online {
            tracing::info!(online, "the internet connection changed");
            self.emit("online", online);
            self.it.net().trouble.notify_one();
        }
        online
    }
    async fn net_answers(&self) -> bool {
        let other = crate::http::client()
            .head("https://soundcloud.com/")
            .timeout(std::time::Duration::from_secs(6))
            .send();
        tokio::select! {
            true = self.it.reachable() => true,
            Ok(_) = other => true,
            else => false,
        }
    }
    async fn go_on_after_cut(self: &std::sync::Arc<Self>) {
        let Some((id, since)) = self.cut_off.lock().take() else { return };
        let here = self.current_item().await.is_some_and(|i| i.video_id == id);
        if !here || since.elapsed() > std::time::Duration::from_secs(180) {
            return;
        }
        let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let me = self.clone();
        tokio::spawn(async move {
            if me.start_current(gen).await {
                me.prime_lookahead(gen).await;
            }
        });
    }
    pub async fn watch_net(self: std::sync::Arc<Self>) {
        loop {
            if self.online() {
                self.it.net().trouble.notified().await;
            } else {
                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
            }
            if self.check_net().await {
                self.go_on_after_cut().await;
                tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            }
        }
    }

    fn quality(&self) -> AudioQuality {
        match self.db.get_setting("quality").as_deref() {
            Some("LOW") => AudioQuality::Low,
            Some("AUTO") => AudioQuality::Auto,
            Some("HIGH") => AudioQuality::High,
            _ => AudioQuality::Max,
        }
    }

    fn tidal_quality(&self) -> duskytunes_tidal::Quality {
        self.db
            .get_setting("tidal_quality")
            .as_deref()
            .and_then(duskytunes_tidal::Quality::parse)
            .unwrap_or(duskytunes_tidal::Quality::Lossless)
    }

    fn disabled_clients(&self) -> HashSet<String> {
        let raw = std::env::var("DUSKYTUNES_DISABLED_CLIENTS")
            .ok()
            .or_else(|| self.db.get_setting("disabled_stream_clients"))
            .unwrap_or_default();
        raw.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
    }

    pub(crate) async fn apply_cookie(&self, cookie: String) -> Result<SignInOutcome, String> {
        let cookie = cookie.trim().to_owned();
        if innertube::cookie_sapisid(&cookie).is_none() {
            return Err("Sign-in didn't complete — try signing in again.".into());
        }
        let previous_cookie = self.it.cookie();
        let previous_data_sync_id = self.it.data_sync_id();
        let persisted_identity = selected_identity_from_db(&self.db);
        let persisted_id = persisted_identity
            .as_ref()
            .and_then(|identity| identity.data_sync_id.clone())
            .or_else(|| self.db.get_setting("data_sync_id").filter(|id| !id.is_empty()));

        self.it.set_cookie(Some(cookie.clone()));
        // Discovery must not inherit a stale/default identity. The persisted id is restored only
        // after the fresh accounts list proves that this cookie can act as it.
        self.it.set_data_sync_id(None);
        let client =
            self.clients.get(innertube::METADATA_CLIENT).ok_or("metadata client missing")?;
        let active = match self.it.account_menu(client).await {
            Ok(i) if i.name.is_some() => i,
            Ok(_) => {
                self.restore_auth_transport(previous_cookie, previous_data_sync_id);
                return Err("That session didn't authenticate — sign in again.".into());
            }
            Err(e) => {
                self.restore_auth_transport(previous_cookie, previous_data_sync_id);
                return Err(format!("Sign-in failed: {e}"));
            }
        };

        let active_visitor_data = active.visitor_data.clone();

        // Discovery must go out with the login-bound visitorData account_menu just handed us, not the
        // anonymous bootstrap id still sitting in the session: pairing that id with login cookies is
        // what gets accounts_list rejected, and a rejected list reads below as "this Google account
        // has one channel".
        let previous_visitor_data = self.it.visitor_data();
        if active_visitor_data.is_some() {
            self.it.set_visitor_data(active_visitor_data.clone());
        }
        let identities = match self.it.account_identities(client).await {
            Ok(identities) => identities,
            Err(error) => {
                tracing::warn!(%error, "could not discover alternate YouTube identities");
                Vec::new()
            }
        };
        self.it.set_visitor_data(previous_visitor_data);

        let chosen = persisted_id
            .as_deref()
            .and_then(|id| identities.iter().find(|identity| identity.data_sync_id == id));
        if let Some(identity) = chosen {
            if identities.len() == 1 {
                let selected = SelectedIdentity::from_identity(identity, active, false);
                self.persist_selected_identity(selected, active_visitor_data.as_deref())
                    .inspect_err(|_| {
                        self.restore_auth_transport(
                            previous_cookie.clone(),
                            previous_data_sync_id.clone(),
                        );
                        self.restore_session_cookie_setting(previous_cookie.as_deref());
                    })?;
                return Ok(SignInOutcome::Complete);
            }
            self.activate_identity(identity, identities.len() > 1, client).await.inspect_err(
                |_| {
                    self.restore_auth_transport(
                        previous_cookie.clone(),
                        previous_data_sync_id.clone(),
                    );
                    self.restore_session_cookie_setting(previous_cookie.as_deref());
                },
            )?;
            return Ok(SignInOutcome::Complete);
        }

        // A missing/unreadable list must not replace a previously selected channel with Google's
        // current default.
        if identities.is_empty() {
            if let Some(data_sync_id) = persisted_id.as_deref() {
                let identity = persisted_identity
                    .as_ref()
                    .and_then(SelectedIdentity::as_account_identity)
                    .unwrap_or_else(|| AccountIdentity {
                        name: String::new(),
                        handle: None,
                        email: None,
                        thumbnail: None,
                        channel_id: None,
                        data_sync_id: data_sync_id.to_owned(),
                        is_selected: false,
                    });
                self.activate_identity(
                    &identity,
                    persisted_identity.as_ref().is_some_and(|saved| saved.has_multiple_identities),
                    client,
                )
                .await
                .inspect_err(|_| {
                    self.restore_auth_transport(
                        previous_cookie.clone(),
                        previous_data_sync_id.clone(),
                    );
                    self.restore_session_cookie_setting(previous_cookie.as_deref());
                })?;
                return Ok(SignInOutcome::Complete);
            }
        }

        if identities.len() == 1 {
            let selected = SelectedIdentity::from_account_info(active, false)
                .ok_or("That session didn't return an account identity")?;
            self.persist_selected_identity(selected, active_visitor_data.as_deref()).inspect_err(
                |_| {
                    self.restore_auth_transport(
                        previous_cookie.clone(),
                        previous_data_sync_id.clone(),
                    );
                    self.restore_session_cookie_setting(previous_cookie.as_deref());
                },
            )?;
            return Ok(SignInOutcome::Complete);
        }

        if identities.len() > 1 {
            // No persisted choice for these cookies: atomically keep the authenticated cookie,
            // mark the login unfinished, and remove stale projections. A restart will reopen the
            // required picker instead of silently acting as YouTube's default channel.
            self.it.set_data_sync_id(None);
            self.db.set_pending_auth_selection(&cookie).map_err(|error| {
                self.restore_auth_transport(previous_cookie.clone(), previous_data_sync_id.clone());
                self.restore_session_cookie_setting(previous_cookie.as_deref());
                error.to_string()
            })?;
            self.persist_visitor_data(active_visitor_data.as_deref());
            self.emit("account-selection-required", ());
            return Ok(SignInOutcome::SelectionRequired);
        }

        let selected = SelectedIdentity::from_account_info(active, false)
            .ok_or("That session didn't return an account identity")?;
        self.persist_selected_identity(selected, active_visitor_data.as_deref()).inspect_err(
            |_| {
                self.restore_auth_transport(previous_cookie.clone(), previous_data_sync_id.clone());
                self.restore_session_cookie_setting(previous_cookie.as_deref());
            },
        )?;
        Ok(SignInOutcome::Complete)
    }

    pub async fn account_identities(&self) -> Result<Vec<serde_json::Value>, String> {
        if !self.it.is_logged_in() {
            return Err("Sign in before switching channels.".into());
        }
        let client =
            self.clients.get(innertube::METADATA_CLIENT).ok_or("metadata client missing")?;
        let identities = self.it.account_identities(client).await.map_err(|e| e.to_string())?;
        let selected_id = self.it.data_sync_id();
        let pending = auth_selection_pending(&self.db);
        Ok(identities
            .iter()
            .map(|identity| {
                let selected = !pending
                    && selected_id
                        .as_deref()
                        .map(|id| id == identity.data_sync_id)
                        .unwrap_or(identity.is_selected);
                identity_snapshot(identity, selected)
            })
            .collect())
    }

    pub async fn switch_account(&self, selection_key: &str) -> Result<serde_json::Value, String> {
        if !self.it.is_logged_in() {
            return Err("Sign in before switching channels.".into());
        }
        let client =
            self.clients.get(innertube::METADATA_CLIENT).ok_or("metadata client missing")?;
        let identities = self.it.account_identities(client).await.map_err(|e| e.to_string())?;
        let identity = identities
            .iter()
            .find(|identity| identity_selection_key(&identity.data_sync_id) == selection_key)
            .ok_or(
                "That YouTube channel is no longer available. Refresh the list and try again.",
            )?;
        self.activate_identity(identity, identities.len() > 1, client).await
    }

    async fn activate_identity(
        &self,
        identity: &AccountIdentity,
        has_multiple_identities: bool,
        client: &innertube::YouTubeClient,
    ) -> Result<serde_json::Value, String> {
        let refreshed =
            match self.it.account_menu_for_identity(client, &identity.data_sync_id).await {
                Ok(info) if info.name.is_some() => info,
                Ok(_) => {
                    return Err(
                        "YouTube did not confirm that channel. Try signing in again.".into()
                    );
                }
                Err(error) => {
                    return Err(format!("Couldn't switch YouTube channel: {error}"));
                }
            };
        let visitor_data = refreshed.visitor_data.clone();
        let selected =
            SelectedIdentity::from_identity(identity, refreshed, has_multiple_identities);
        self.persist_selected_identity(selected, visitor_data.as_deref())
    }

    fn persist_selected_identity(
        &self,
        selected: SelectedIdentity,
        visitor_data: Option<&str>,
    ) -> Result<serde_json::Value, String> {
        let account = selected.account_json(true);
        let selected_json = serde_json::to_string(&selected).map_err(|e| e.to_string())?;
        let account_json = account.to_string();
        let session_cookie = self
            .it
            .cookie()
            .ok_or("The YouTube session expired before the channel could be saved.")?;
        self.db
            .set_auth_identity(
                &session_cookie,
                &selected_json,
                selected.data_sync_id.as_deref(),
                &account_json,
            )
            .map_err(|e| format!("Couldn't save the selected YouTube channel: {e}"))?;
        self.persist_visitor_data(visitor_data);
        self.forget_playlist_index();
        self.it.set_data_sync_id(selected.data_sync_id);
        self.emit("auth-changed", &account);
        Ok(account)
    }

    fn forget_playlist_index(&self) {
        self.db.clear_playlist_index();
        self.db.delete_setting("playlist_index_synced_at");
    }

    fn restore_auth_transport(&self, cookie: Option<String>, data_sync_id: Option<String>) {
        self.it.set_cookie(cookie);
        self.it.set_data_sync_id(data_sync_id);
    }

    fn restore_session_cookie_setting(&self, cookie: Option<&str>) {
        if let Some(cookie) = cookie {
            self.db.set_setting("session_cookie", cookie);
        } else {
            self.db.delete_setting("session_cookie");
        }
    }

    fn persist_visitor_data(&self, visitor_data: Option<&str>) {
        if let Some(visitor_data) = visitor_data {
            self.it.set_visitor_data(Some(visitor_data.to_owned()));
            self.db.set_setting("visitor_data", visitor_data);
        }
    }

    pub async fn sign_out(&self) {
        self.it.set_cookie(None);
        self.it.set_data_sync_id(None);
        self.db.delete_setting("session_cookie");
        self.forget_playlist_index();
        let _ = self.db.clear_auth_identity();
        self.emit("auth-changed", serde_json::json!({ "signedIn": false }));
    }

    pub fn account_snapshot(&self) -> serde_json::Value {
        if auth_selection_pending(&self.db) && self.it.is_logged_in() {
            return serde_json::json!({
                "signedIn": true,
                "selectionRequired": true,
                "canSwitch": true,
            });
        }
        if let Some(selected) = selected_identity_from_db(&self.db) {
            return selected.account_json(self.it.is_logged_in());
        }
        let mut v = self
            .db
            .get_setting("account_json")
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .filter(serde_json::Value::is_object)
            .unwrap_or_else(|| serde_json::json!({}));
        v["signedIn"] = serde_json::json!(self.it.is_logged_in());
        v
    }

    pub fn settings_snapshot(&self) -> serde_json::Value {
        let map: serde_json::Map<String, serde_json::Value> = self
            .db
            .all_settings()
            .into_iter()
            .filter(|(k, _)| UI_SETTINGS.contains(&k.as_str()))
            .map(|(k, v)| (k, serde_json::Value::String(v)))
            .collect();
        serde_json::Value::Object(map)
    }

    pub fn personal(&self) -> serde_json::Value {
        read_personal(&self.db)
    }

    pub fn set_personal(&self, blob: serde_json::Value) -> Result<(), String> {
        let json = validate_personal_blob(&blob)?;
        self.db.set_setting(PERSONAL_JSON_KEY, &json);
        self.emit("personal-changed", &blob);
        Ok(())
    }

    pub(crate) async fn resolve(
        self: &std::sync::Arc<Self>,
        video_id: &str,
        is_upload: bool,
    ) -> Result<PlaybackData, ResolveError> {
        if let Some(path) = crate::local::song_path(video_id) {
            if !self.db.has_local_track(path) {
                return Err(ResolveError::LocalMissing(path.to_owned()));
            }
            return crate::local::playback_data(video_id, path).ok_or_else(|| {
                let removed = crate::local::forget_missing(&self.db, path);
                self.emit("local-changed", serde_json::json!({ "removed": removed }));
                ResolveError::LocalMissing(path.to_owned())
            });
        }
        if crate::radio::is_radio_id(video_id) {
            let station = self
                .db
                .get_radio_station(video_id)
                .and_then(|json| serde_json::from_str::<crate::radio::RadioStation>(&json).ok())
                .and_then(crate::radio::normalize_station)
                .ok_or_else(|| ResolveError::AllClientsFailed(video_id.to_owned()))?;
            return Ok(crate::radio::playback_data(&station));
        }
        if let Some(path) = self.saved.path(video_id) {
            if let Some(data) = crate::local::playback_data(video_id, &path.to_string_lossy()) {
                return Ok(PlaybackData { stream_client: SAVED.to_owned(), ..data });
            }
        } else if self.saved.has(video_id) {
            self.saved.give_up_on(video_id);
        }
        // A Spotify track streams as raw PCM through a per-session FIFO, not a cacheable URL, so it
        // resolves ahead of the latency cache / HEAD / orchestrator path and never touches any of
        // them.
        if let Some(tid) = crate::spotify::spotify_track_id(video_id) {
            let Some(client) = self.spotify.client().await else {
                return Err(ResolveError::SignInRequired(
                    "Sign in to Spotify to play this".to_owned(),
                ));
            };
            if !client.premium() || self.refused.lock().covers(video_id) {
                let stand_in = self.stand_in(video_id).await?;
                let data = Box::pin(self.resolve(&stand_in, false)).await?;
                return Ok(PlaybackData { video_id: video_id.to_owned(), ..data });
            }
            let handle = client
                .stream(tid)
                .map_err(|e| ResolveError::AllClientsFailed(format!("{video_id}: {e}")))?;
            let fifo = handle.fifo_path().to_string_lossy().into_owned();
            // Watch librespot's events off the mpv pump. An Unavailable track never fills the FIFO,
            // so mpv would just block forever — the watcher surfaces it as an error + skip.
            let watcher = {
                let me = std::sync::Arc::clone(self);
                let vid = video_id.to_owned();
                tokio::spawn(async move { me.watch_spotify_stream(vid, handle).await })
            };
            let previous = self.spotify_stream.lock().replace(SpotifyStream { watcher });
            if let Some(prev) = previous {
                prev.watcher.abort();
            }
            return Ok(PlaybackData {
                video_id: video_id.to_owned(),
                stream_url: fifo,
                itag: 0,
                mpv_options: spotify_mpv_options(),
                headers: Default::default(),
                expires_in_seconds: 0,
                loudness_db: None,
                playback_ping: None,
                title: None,
                artists: None,
                duration: None,
                thumbnail: None,
                is_video: Some(false),
                stream_client: "spotify".to_owned(),
            });
        }
        if !is_upload && self.wants_song_for(video_id).await {
            if let Ok(song) = self.stand_in(video_id).await {
                if song != video_id {
                    match Box::pin(self.resolve(&song, false)).await {
                        Ok(data) => {
                            let video_id = video_id.to_owned();
                            return Ok(PlaybackData { video_id, is_video: None, ..data });
                        }
                        Err(e) => tracing::debug!(error = %e, "the song of this video won't play"),
                    }
                }
            }
        }
        // Latency cache first — honor expiry, never a source of truth. 60s safety margin: a URL that
        // expires mid-load/mid-buffer fails as Raw(-13).
        let now = now_secs();
        if let Some(c) = self.db.get_stream(video_id, now + 60) {
            tracing::debug!(video_id, "stream url cache hit");
            return Ok(PlaybackData {
                video_id: video_id.to_owned(),
                stream_url: c.url,
                itag: c.itag,
                mpv_options: Vec::new(),
                headers: Default::default(),
                expires_in_seconds: c.expires_at - now,
                loudness_db: c.loudness_db,
                playback_ping: c
                    .ping_url
                    .zip(c.ping_client)
                    .map(|(url, client)| PlaybackPing { url, client }),
                title: None,
                artists: None,
                duration: None,
                thumbnail: None,
                // Cached alongside the URL: a hit skips `/player`, so without it a replay inside
                // the cache window (hours, and every track you just listened to) would fall back
                // to the queue row's flag, which is exactly the thing that can't be trusted.
                is_video: c.is_video,
                stream_client: "cache".to_owned(),
            });
        }
        if let Some(id) = crate::spotify::sc_track_id(video_id) {
            let track = self.soundcloud.track(id).await.map_err(|e| match &e {
                duskytunes_soundcloud::Error::Http(http)
                    if crate::orchestrator::transient_reqwest_error(http) =>
                {
                    ResolveError::TransientNetwork(video_id.to_owned())
                }
                _ => ResolveError::AllClientsFailed(format!("{video_id}: {e}")),
            })?;
            let url = self.soundcloud.stream_url(&track).await.map_err(|e| match &e {
                duskytunes_soundcloud::Error::Http(http)
                    if crate::orchestrator::transient_reqwest_error(http) =>
                {
                    ResolveError::TransientNetwork(video_id.to_owned())
                }
                _ => ResolveError::AllClientsFailed(format!("{video_id}: {e}")),
            })?;
            self.remember_sc_meta(video_id, &track);
            const SC_CACHE_SECS: i64 = 30 * 60;
            self.db.put_stream(
                video_id,
                &crate::db::CachedStream {
                    url: url.clone(),
                    itag: 0,
                    expires_at: now + SC_CACHE_SECS,
                    loudness_db: None,
                    is_video: Some(false),
                    ping_url: None,
                    ping_client: None,
                },
                now,
            );
            return Ok(PlaybackData {
                video_id: video_id.to_owned(),
                stream_url: url,
                itag: 0,
                mpv_options: Vec::new(),
                headers: Default::default(),
                expires_in_seconds: SC_CACHE_SECS,
                loudness_db: None,
                playback_ping: None,
                title: None,
                artists: None,
                duration: None,
                thumbnail: None,
                is_video: Some(false),
                stream_client: "soundcloud".to_owned(),
            });
        }
        if let Some(id) = crate::spotify::tidal_track_id(video_id) {
            let want = self.tidal_quality();
            // A signed-out TIDAL is a sign-in prompt, not a dead row: flattening it into
            // AllClientsFailed sends the queue handler down the skip path, and a whole TIDAL
            // queue then walks itself to the tail one "Skipped" toast at a time.
            let stream = self.tidal.stream(id, want).await.map_err(|e| match e {
                duskytunes_tidal::Error::SignedOut => {
                    ResolveError::SignInRequired("Sign in to TIDAL to play this".to_owned())
                }
                duskytunes_tidal::Error::Http(ref http)
                    if crate::orchestrator::transient_reqwest_error(http) =>
                {
                    ResolveError::TransientNetwork(video_id.to_owned())
                }
                e => ResolveError::AllClientsFailed(format!("{video_id}: {e}")),
            })?;
            let url = match stream.source {
                duskytunes_tidal::Source::Direct(url) => url,
                duskytunes_tidal::Source::Presentation { xml } => {
                    let path = self.paths.data_dir.join("tidal").join(format!("{id}.mpd"));
                    if let Some(dir) = path.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    std::fs::write(&path, xml)
                        .map_err(|e| ResolveError::AllClientsFailed(format!("{video_id}: {e}")))?;
                    format!("file://{}", path.display())
                }
            };
            return Ok(PlaybackData {
                video_id: video_id.to_owned(),
                stream_url: url,
                itag: 0,
                mpv_options: Vec::new(),
                headers: Default::default(),
                expires_in_seconds: 0,
                loudness_db: None,
                playback_ping: None,
                title: None,
                artists: None,
                duration: None,
                thumbnail: None,
                is_video: Some(false),
                stream_client: "tidal".to_owned(),
            });
        }
        let data = self.resolve_youtube(video_id, is_upload, self.quality()).await?;
        // Never cache rustypipe URLs: googlevideo serves them only for bounded-Range requests,
        // which mpv doesn't send → LOADING_FAILED(-13). Caching one poisons the videoId for ~6h.
        if data.stream_client != "rustypipe" && !is_upload {
            self.db.put_stream(
                video_id,
                &crate::db::CachedStream {
                    url: data.stream_url.clone(),
                    itag: data.itag,
                    expires_at: now + data.expires_in_seconds.max(0),
                    loudness_db: data.loudness_db,
                    is_video: data.is_video,
                    ping_url: data.playback_ping.as_ref().map(|p| p.url.clone()),
                    ping_client: data.playback_ping.as_ref().map(|p| p.client.clone()),
                },
                now,
            );
        }
        Ok(data)
    }

    pub(crate) async fn resolve_youtube(
        self: &std::sync::Arc<Self>,
        video_id: &str,
        is_upload: bool,
        quality: AudioQuality,
    ) -> Result<PlaybackData, ResolveError> {
        let ask = || async {
            self.orchestrator.resolve(video_id, is_upload, quality, &self.disabled_clients()).await
        };
        let search = async {
            match ask().await {
                // Every InnerTube client answered "confirm you're not a bot": the session's visitorData is
                // missing or stale (YouTube only honours the anonymous fallback clients with one).
                Err(ResolveError::BotGated(vid)) => {
                    if self.refresh_visitor_data().await.is_none() {
                        return Err(ResolveError::AllClientsFailed(vid));
                    }
                    ask().await.map_err(|e| match e {
                        ResolveError::BotGated(v) => ResolveError::AllClientsFailed(v),
                        other => other,
                    })
                }
                done => done,
            }
        };
        self.asks.share(format!("{video_id} {quality:?}"), search).await
    }

    pub async fn stream_to_save(
        self: &std::sync::Arc<Self>,
        video_id: &str,
        title: &str,
        artists: &str,
    ) -> Result<(PlaybackData, Option<String>), ResolveError> {
        let length = self.queued_item(video_id).await.and_then(|i| i.duration);
        let length = parse_duration_ms(length.as_deref());
        let (id, album) = if crate::spotify::spotify_track_id(video_id).is_some() {
            let song = self.match_song(video_id, title, artists, length).await?;
            (song.video_id, song.album)
        } else {
            (video_id.to_owned(), None)
        };
        Ok((self.resolve_youtube(&id, false, AudioQuality::Max).await?, album))
    }

    async fn match_song(
        &self,
        id: &str,
        title: &str,
        artists: &str,
        length_ms: i64,
    ) -> Result<SongItem, ResolveError> {
        let none = || ResolveError::AllClientsFailed(id.to_owned());
        let (title, artists) = (known_meta(title), known_meta(artists));
        let client = self.clients.get(innertube::METADATA_CLIENT).ok_or_else(none)?;
        let query = format!("{title} {}", primary_artist(&artists));
        let found = self.it.search_songs(client, &query).await.map_err(|e| {
            tracing::warn!(error = %e, "looking a song up on YouTube Music failed");
            ResolveError::TransientNetwork(id.to_owned())
        })?;
        pick_stand_in(&title, &artists, length_ms, found.items).ok_or_else(none)
    }

    async fn stand_in(&self, id: &str) -> Result<String, ResolveError> {
        if let Some(known) = self.stand_ins.lock().get(id) {
            return Ok(known.clone());
        }
        let none = || ResolveError::AllClientsFailed(id.to_owned());
        let (title, artists) = self.foreign_track_meta(id).await.ok_or_else(none)?;
        let length = {
            let q = self.queue.lock().await;
            let item = q.items.iter().find(|i| i.video_id == id);
            parse_duration_ms(item.and_then(|i| i.duration.as_deref()))
        };
        let song = self.match_song(id, &title, &artists, length).await?.video_id;
        tracing::debug!(spotify = id, youtube = %song, "playing a Spotify song from YouTube Music");
        let mut known = self.stand_ins.lock();
        if known.len() >= 2000 {
            known.clear();
        }
        known.insert(id.to_owned(), song.clone());
        Ok(song)
    }

    pub fn forget_spotify_refusals(&self) {
        *self.refused.lock() = Default::default();
    }

    fn pipes(&self, id: &str) -> bool {
        self.spotify.pipes(id) && !self.refused.lock().covers(id) && !self.saved.has(id)
    }

    async fn wants_song_for(&self, id: &str) -> bool {
        self.db.get_setting("official_audio").as_deref() == Some("true")
            && self.queued_item(id).await.is_some_and(|i| i.is_video)
    }

    pub async fn queued_item(&self, id: &str) -> Option<SongItem> {
        self.queue.lock().await.items.iter().find(|i| i.video_id == id).cloned()
    }

    pub async fn stream_info(&self) -> serde_json::Value {
        let (id, client) = {
            let q = self.queue.lock().await;
            (q.items.get(q.current).map(|i| i.video_id.clone()), q.current_client.clone())
        };
        let Some(id) = id else { return serde_json::Value::Null };
        let itag = self.db.get_stream(&self.streamed_as(&id), now_secs()).map(|c| c.itag);
        let (codec, bitrate, rate) = self.player.decoding();
        serde_json::json!({
            "codec": codec, "bitrate": bitrate, "sampleRate": rate, "itag": itag, "client": client,
            "swapped": self.streamed_as(&id) != id,
        })
    }

    async fn skip_over(self: &std::sync::Arc<Self>, pos: f64) -> bool {
        let Some(item) = self.current_item().await else { return false };
        let id = item.video_id;
        let end = {
            let mut skips = self.skips.lock();
            if skips.0 != id {
                *skips = (id.clone(), Vec::new());
                let wanted = item.is_video
                    && self.streamed_as(&id) == id
                    && self.db.get_setting("sponsorblock").as_deref() == Some("true");
                if wanted {
                    let me = std::sync::Arc::clone(self);
                    tokio::spawn(async move {
                        match crate::sponsorblock::parts(&id).await {
                            Ok(parts) => {
                                let mut skips = me.skips.lock();
                                if skips.0 == id {
                                    skips.1 = parts;
                                }
                            }
                            Err(e) => tracing::debug!(error = %e, "SponsorBlock did not answer"),
                        }
                    });
                }
                return false;
            }
            let Some(i) = skips.1.iter().position(|(a, z)| pos >= *a && pos < z - 0.3) else {
                return false;
            };
            skips.1.remove(i).1
        };
        if self.lt.is_guest().await || self.lt.is_host().await {
            return false;
        }
        self.emit("part-skipped", serde_json::json!({ "to": end }));
        self.user_seek(end).await.is_ok()
    }

    fn streamed_as(&self, id: &str) -> String {
        self.stand_ins.lock().get(id).cloned().unwrap_or_else(|| id.to_owned())
    }

    pub async fn refresh_visitor_data(self: &std::sync::Arc<Self>) -> Option<String> {
        const RETRY_COOLDOWN_SECS: u64 = 5 * 60;
        let now = now_secs().max(0) as u64;
        let last = self.last_visitor_try.swap(now, Ordering::Relaxed);
        if last != 0 && now.saturating_sub(last) < RETRY_COOLDOWN_SECS {
            tracing::debug!("visitorData refresh on cooldown; skipping");
            return None;
        }
        match self.it.fetch_visitor_data().await {
            Ok(vd) => {
                tracing::info!("visitorData re-bootstrapped after bot gate");
                self.it.set_visitor_data(Some(vd.clone()));
                self.db.set_setting("visitor_data", &vd);
                Some(vd)
            }
            Err(e) => {
                tracing::warn!(error = %e, "visitorData refresh failed");
                None
            }
        }
    }

    pub async fn prefetch_stream(self: &std::sync::Arc<Self>, video_id: String, is_upload: bool) {
        // A Spotify id would open a real librespot stream into the shared FIFO — never on spec.
        if crate::spotify::is_spotify_id(&video_id) {
            return;
        }
        let _ = self.resolve(&video_id, is_upload).await;
    }

    pub async fn play_radio_station(
        self: &std::sync::Arc<Self>,
        station: crate::radio::RadioStation,
    ) -> Result<(), String> {
        if self.lt.is_guest().await || self.lt.is_host().await {
            return Err("Live Radio is unavailable while Listen Together is active.".into());
        }
        let station = crate::radio::normalize_station(station)
            .ok_or_else(|| "This station did not provide a playable HTTP(S) stream.".to_string())?;
        let item = crate::radio::song_item(&station);
        let json = serde_json::to_string(&station).map_err(|e| e.to_string())?;
        self.db.put_radio_station(&item.video_id, &json);

        let uuid = station.station_uuid.clone();
        tokio::spawn(async move {
            crate::radio::count_click(&uuid).await;
        });

        self.play_tracks(vec![item], Some(0), None, Some("Live Radio".into()), Some(false), None)
            .await;
        Ok(())
    }

    pub async fn play_song(self: &std::sync::Arc<Self>, seed: SongItem) {
        if self.lt.is_guest().await {
            self.lt.suggest(song_to_track(&seed)).await;
            return;
        }
        let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let video_id = seed.video_id.clone();

        {
            let mut q = self.queue.lock().await;
            let mut carried = upcoming_queued(&q.items, q.current);
            q.source_name = (!crate::local::is_local_song(&seed.video_id))
                .then(|| format!("{} Radio", seed.title));
            q.items = vec![seed];
            q.edits.clear();
            q.items.append(&mut carried);
            q.current = 0;
            q.played_from = 0;
            q.lookahead_loaded = None;
            q.radio_seed = None;
            q.radio = false;
            q.shuffle_orig = q.shuffle_orig.is_some().then(|| q.items.clone());
        }

        if !self.start_current(gen).await {
            return;
        }

        if crate::local::is_local_song(&video_id) || crate::radio::is_radio_id(&video_id) {
            self.prime_lookahead(gen).await;
            return;
        }

        // Hydrate up-next radio — non-fatal if it fails. Seed the radio playlist directly
        // (`RDAMVM<videoId>`): a bare next(videoId) returns only the seed song + an
        // automixPreviewVideoRenderer, so the queue would never grow past one track.
        let Some(client) = self.clients.get(innertube::METADATA_CLIENT) else { return };
        let radio_id = format!("RDAMVM{video_id}");
        match self.it.next(client, Some(&video_id), Some(&radio_id)).await {
            Ok(next) => {
                let mut q = self.queue.lock().await;
                if self.generation.load(Ordering::SeqCst) != gen {
                    return;
                }
                for item in next.items {
                    if item.video_id != video_id {
                        q.items.push(item);
                    }
                }
                if q.shuffle_orig.is_some() {
                    q.shuffle_orig = Some(q.items.clone());
                    let cur = q.current;
                    shuffle_upcoming(&mut q.items, cur);
                }
                drop(q);
                self.emit_queue().await;
            }
            Err(e) => tracing::warn!(error = %e, "next() radio hydration failed"),
        }

        self.prime_lookahead(gen).await;
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn play_tracks(
        self: &std::sync::Arc<Self>,
        items: Vec<SongItem>,
        start: Option<usize>,
        source_id: Option<String>,
        source_name: Option<String>,
        shuffle: Option<bool>,
        continuation: Option<String>,
    ) {
        if items.is_empty() {
            return;
        }
        if self.lt.is_guest().await {
            self.emit_guest_hint();
            return;
        }
        let continuation = continuation.filter(|_| !is_mix(source_id.as_deref()));
        let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        {
            let mut q = self.queue.lock().await;
            let keep_shuffled = match shuffle {
                Some(true) => true,
                Some(false) => false,
                None => {
                    if start.is_some() {
                        q.shuffle_orig.is_some()
                    } else {
                        false
                    }
                }
            };
            let start = match start {
                Some(i) => i.min(items.len() - 1),
                None if keep_shuffled => {
                    rand::Rng::gen_range(&mut rand::thread_rng(), 0..items.len())
                }
                None => 0,
            };
            let carried = upcoming_queued(&q.items, q.current);
            q.items = items;
            q.edits.clear();
            q.current = start;
            q.lookahead_loaded = None;
            q.radio_seed = source_id.as_deref().map(radio_seed_for);
            q.source_name = source_name;
            q.radio = false;
            if keep_shuffled {
                q.shuffle_orig = Some(q.items.clone());
                let start = q.current;
                q.current = shuffle_new_queue(&mut q.items, start);
            } else {
                q.shuffle_orig = None;
            }
            q.played_from = q.current;
            let at = q.current + 1;
            for (k, item) in carried.into_iter().enumerate() {
                q.items.insert(at + k, item);
            }
        }
        if self.start_current(gen).await {
            self.prime_lookahead(gen).await;
        }
        if let Some(token) = continuation {
            let me = self.clone();
            tokio::spawn(async move { me.fill_playlist(gen, token, Fill::Playing).await });
        }
    }

    pub async fn start_radio(
        self: &std::sync::Arc<Self>,
        kind: &str,
        id: &str,
        name: Option<String>,
    ) -> Result<(), String> {
        if self.lt.is_guest().await {
            self.emit_guest_hint();
            return Ok(());
        }
        // Guarded here rather than in each menu: everything without a YouTube item behind it
        // (files on disk, the locally-built On Repeat) would otherwise reach `/next` as an id
        // YouTube has never heard of.
        if crate::local::is_local_song(id)
            || id.starts_with(crate::local::ALBUM_PREFIX)
            || id.starts_with(crate::local::ARTIST_PREFIX)
            || is_smart_playlist_id(id)
        {
            return Err("This has no radio behind it.".into());
        }
        // A Spotify / SoundCloud / Tidal track streams from its own service, so its id means
        // nothing to YouTube (`RDAMVMspotify:track:…` always comes back empty). Match it to a
        // YouTube Music song first and run the radio off that.
        if kind == "song" && is_foreign_track_id(id) {
            let title = name.map(|n| format!("{n} Radio"));
            let (items, seed, matched) = self.foreign_song_radio(id).await?;
            self.install_radio(items, seed, title, matched, id).await;
            return Ok(());
        }
        let client = self.clients.get(innertube::METADATA_CLIENT).ok_or("no metadata client")?;
        let (video_id, playlist_id) = match kind {
            "song" => (Some(id.to_owned()), format!("RDAMVM{id}")),
            "playlist" => (None, radio_seed_for(id)),
            "album" => {
                let page = self.it.album(client, id).await.map_err(|e| e.to_string())?;
                let pl = page.playlist_id.ok_or("This album has no radio.")?;
                (None, radio_seed_for(&pl))
            }
            "artist" => {
                let page = self.it.artist(client, id).await.map_err(|e| e.to_string())?;
                match page.radio_playlist_id {
                    Some(pl) => (None, pl),
                    None => {
                        let top = page.top_songs.first().ok_or("This artist has no radio.")?;
                        (Some(top.video_id.clone()), format!("RDAMVM{}", top.video_id))
                    }
                }
            }
            other => return Err(format!("unknown radio kind: {other}")),
        };

        let (items, seed) = self.fetch_radio(video_id.as_deref(), &playlist_id).await?;
        let title = name.map(|n| format!("{n} Radio"));
        let playing_id = video_id.clone().unwrap_or_default();
        self.install_radio(items, seed, title, video_id, &playing_id).await;
        Ok(())
    }

    async fn install_radio(
        self: &std::sync::Arc<Self>,
        mut items: Vec<SongItem>,
        seed: String,
        title: Option<String>,
        seed_video: Option<String>,
        playing_id: &str,
    ) {
        let playing_seed = {
            let q = self.queue.lock().await;
            !playing_id.is_empty()
                && q.items.get(q.current).is_some_and(|i| i.video_id == playing_id)
        };
        if playing_seed && !self.player.is_idle() {
            if seed_video.as_deref() != Some(playing_id) {
                items.retain(|i| Some(&i.video_id) != seed_video.as_ref());
            }
            self.splice_radio(items, seed, title).await;
            return;
        }
        let start = seed_video
            .as_ref()
            .and_then(|v| items.iter().position(|i| &i.video_id == v))
            .unwrap_or(0);
        self.play_tracks(items, Some(start), Some(seed), title, Some(false), None).await;
        self.queue.lock().await.radio = true;
    }

    async fn foreign_song_radio(
        &self,
        id: &str,
    ) -> Result<(Vec<SongItem>, String, Option<String>), String> {
        const NO_RADIO: &str = "YouTube has no radio for this.";
        const MAX_CANDIDATES: usize = 3;
        let (title, artists) = self
            .foreign_track_meta(id)
            .await
            .ok_or("Couldn't look this track up to find it on YouTube.")?;
        let (title, artists) = (known_meta(&title), known_meta(&artists));
        if title.is_empty() {
            return Err(NO_RADIO.into());
        }
        tracing::debug!(%title, %artists, "matching foreign track on YouTube Music");
        let client = self.clients.get(innertube::METADATA_CLIENT).ok_or("no metadata client")?;
        let query = format!("{title} {}", primary_artist(&artists));
        let found = self.it.search_songs(client, &query).await.map_err(|e| e.to_string())?;
        let candidates = rank_song_matches(&title, &artists, found.items);
        if candidates.is_empty() {
            return Err(NO_RADIO.into());
        }
        for c in candidates.iter().take(MAX_CANDIDATES) {
            let rd = format!("RDAMVM{}", c.video_id);
            match self.fetch_radio(Some(&c.video_id), &rd).await {
                Ok((items, seed)) => return Ok((items, seed, Some(c.video_id.clone()))),
                Err(e) => {
                    tracing::debug!(video_id = %c.video_id, error = %e, "matched song has no radio");
                }
            }
        }
        for aid in candidates.iter().filter_map(|c| c.artist_id.as_deref()).take(MAX_CANDIDATES) {
            let Ok(page) = self.it.artist(client, aid).await else { continue };
            if let Some(pl) = page.radio_playlist_id {
                if let Ok((items, seed)) = self.fetch_radio(None, &pl).await {
                    return Ok((items, seed, None));
                }
            }
        }
        Err(NO_RADIO.into())
    }

    async fn foreign_track_meta(&self, id: &str) -> Option<(String, String)> {
        const SPOTIFY_LOOKUP_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
        {
            let q = self.queue.lock().await;
            if let Some(i) = q.items.iter().find(|i| i.video_id == id) {
                return Some((i.title.clone(), i.artists.clone()));
            }
        }
        let tid = crate::spotify::spotify_track_id(id)?;
        let lookup = async {
            let client = self.spotify.client().await.ok_or("no Spotify session".to_owned())?;
            client.track(tid).await.map_err(|e| e.to_string())
        };
        match tokio::time::timeout(SPOTIFY_LOOKUP_TIMEOUT, lookup).await {
            Ok(Ok(t)) => Some((t.name, t.artists)),
            Ok(Err(e)) => {
                tracing::warn!(error = %e, "spotify track lookup for radio failed");
                None
            }
            Err(_) => {
                tracing::warn!("spotify track lookup for radio timed out");
                None
            }
        }
    }

    async fn fetch_radio(
        &self,
        video_id: Option<&str>,
        playlist_id: &str,
    ) -> Result<(Vec<SongItem>, String), String> {
        const NO_RADIO: &str = "YouTube has no radio for this.";
        let client = self.clients.get(innertube::METADATA_CLIENT).ok_or("no metadata client")?;
        let first =
            self.it.next(client, video_id, Some(playlist_id)).await.map_err(|e| e.to_string())?;
        if first.items.len() > 1 {
            return Ok((first.items, playlist_id.to_owned()));
        }
        let Some(video_id) = video_id else { return Err(NO_RADIO.into()) };
        let bare = self.it.next(client, Some(video_id), None).await.map_err(|e| e.to_string())?;
        if let Some(mix) = bare.automix_playlist_id {
            let page = self
                .it
                .next(client, Some(video_id), Some(&mix))
                .await
                .map_err(|e| e.to_string())?;
            if page.items.len() > 1 {
                return Ok((page.items, mix));
            }
        }
        if bare.items.len() > 1 {
            return Ok((bare.items, format!("RDAMVM{video_id}")));
        }
        Err(NO_RADIO.into())
    }

    async fn splice_radio(
        self: &std::sync::Arc<Self>,
        items: Vec<SongItem>,
        seed: String,
        title: Option<String>,
    ) {
        {
            let mut q = self.queue.lock().await;
            splice_radio_into(&mut q, items, seed, title);
            if q.lookahead_loaded.take().is_some() {
                let _ = self.player.clear_playlist();
            }
        }
        self.emit_queue().await;
        self.persist_queue().await;
        self.prime_lookahead(self.generation.load(Ordering::SeqCst)).await;
        self.lt_broadcast_queue().await;
    }

    async fn fill_playlist(self: &std::sync::Arc<Self>, gen: u64, mut token: String, fill: Fill) {
        const MAX_PAGES: usize = 50;
        let Some(client) = self.clients.get(innertube::METADATA_CLIENT) else { return };
        let mut pages = 0;
        let mut last_emit: Option<std::time::Instant> = None;
        for _ in 0..MAX_PAGES {
            let page = match self.it.playlist_continuation(client, &token).await {
                Ok(page) => page,
                Err(e) => {
                    tracing::warn!(error = %e, "playlist fill stopped early");
                    break;
                }
            };
            if self.generation.load(Ordering::SeqCst) != gen {
                return;
            }
            if page.items.is_empty() {
                break;
            }
            let mut items = page.items;
            if let Fill::Queued { from, block_id, next } = &fill {
                for item in &mut items {
                    item.queued = *next;
                    item.queued_end = !next;
                    item.queued_from = from.clone();
                    item.queue_block_id = Some(*block_id);
                }
            }
            {
                let mut q = self.queue.lock().await;
                append_page(&mut q, items, matches!(fill, Fill::Playing));
                // An append can retarget a primed repeat-all wrap (index 0 → the new tail); drop the lookahead
                // when it stops pointing at what plays next, same check as `insert_queued_song`.
                let expected = next_index(q.items.len(), q.current, q.repeat);
                if q.lookahead_loaded.is_some() && q.lookahead_loaded != expected {
                    q.lookahead_loaded = None;
                    let _ = self.player.clear_playlist();
                }
            }
            pages += 1;
            if last_emit.is_none_or(|t| t.elapsed() >= std::time::Duration::from_secs(1)) {
                last_emit = Some(std::time::Instant::now());
                self.emit_queue().await;
            }
            self.prime_lookahead(gen).await;
            match page.continuation {
                Some(next) => token = next,
                None => break,
            }
        }
        if pages > 0 {
            tracing::info!(pages, "playlist fill appended pages");
            self.emit_queue().await;
            self.persist_queue().await;
            self.lt_broadcast_queue().await;
        }
    }

    pub async fn resume_or_toggle(self: &std::sync::Arc<Self>) {
        if self.lt.is_guest().await {
            return;
        }
        if !self.player.has_loaded_media() {
            let (idx, has_items) = {
                let q = self.queue.lock().await;
                (q.current, !q.items.is_empty())
            };
            if has_items {
                self.play_index(idx).await;
                return;
            }
        }
        let _ = self.player.toggle();
    }

    pub async fn resume(self: &std::sync::Arc<Self>) {
        if self.lt.is_guest().await {
            return;
        }
        if !self.player.has_loaded_media() {
            let (idx, has_items) = {
                let q = self.queue.lock().await;
                (q.current, !q.items.is_empty())
            };
            if has_items {
                self.play_index(idx).await;
            }
            return;
        }
        let _ = self.player.play();
    }

    pub async fn play_index(self: &std::sync::Arc<Self>, index: usize) {
        if self.lt.is_guest().await {
            self.emit_guest_hint();
            return;
        }
        let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        {
            let mut q = self.queue.lock().await;
            if index >= q.items.len() {
                return;
            }
            q.seek_to(index);
            q.retried = None;
            q.spotify_retry_pending_generation = None;
            q.lookahead_loaded = None;
        }
        if self.start_current(gen).await {
            self.prime_lookahead(gen).await;
        }
    }

    pub async fn on_track_ended(self: &std::sync::Arc<Self>) {
        if self.lt.is_guest().await {
            return;
        }
        // "Stop after current" is deliberately checked before queue mutation/autoplay. Enabling it
        // also clears mpv's primed lookahead, so EOF cannot race into the next URL before this event
        // reaches us. It is one-shot: play/next afterwards behaves normally.
        if self.stop_after_current.swap(false, Ordering::SeqCst) {
            tracing::info!("stop-after-current reached");
            self.emit("stop-after-current", false);
            self.emit("playback-state", "paused");
            self.media_set_playing(false);
            self.persist_queue().await;
            return;
        }
        let (has_next, primed) = {
            let mut q = self.queue.lock().await;
            let waiting = q.lookahead_data.take().is_some();
            match next_index(q.items.len(), q.current, q.repeat) {
                Some(next) => {
                    let primed = q.lookahead_loaded == Some(next) && !waiting;
                    q.seek_to(next);
                    (true, primed)
                }
                None => (false, false),
            }
        };
        if !has_next {
            let me = self.clone();
            tokio::spawn(async move {
                let gen = me.generation.fetch_add(1, Ordering::SeqCst) + 1;
                if me.extend_queue_radio(gen).await > 0 {
                    {
                        let mut q = me.queue.lock().await;
                        q.current += 1;
                        q.lookahead_loaded = None;
                    }
                    if me.start_current(gen).await {
                        me.prime_lookahead(gen).await;
                    }
                } else {
                    tracing::info!("queue exhausted");
                    me.emit("playback-state", "paused");
                    // mpv goes idle without flipping its pause flag, so no Paused event will fire
                    // — tell the OS widget + Discord ourselves or they show "playing" forever
                    // past the last song.
                    me.media_set_playing(false);
                }
            });
            return;
        }
        if !primed || self.player.is_idle() {
            // No gapless handoff happened.
            let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
            tracing::info!("no primed lookahead at track end — loading next explicitly");
            self.queue.lock().await.lookahead_loaded = None;
            // Off the pump, like the gapless branch below: a failing resolve now backs off for
            // seconds, and position, pause and the next track-end would queue up behind it.
            let me = self.clone();
            tokio::spawn(async move {
                if me.start_current(gen).await {
                    me.prime_lookahead(gen).await;
                }
            });
            return;
        }
        self.advanced("gapless").await;
    }

    async fn advanced(self: &std::sync::Arc<Self>, how: &str) {
        let gen = self.generation.load(Ordering::SeqCst);
        {
            let mut q = self.queue.lock().await;
            // `af` is global in mpv and the appended entry couldn't carry its own, so the new track
            // is playing at the *previous* one's gain until this lands.
            if let Some(gain) = q.lookahead_gain.take() {
                if let Err(e) = self.player.set_gain(gain) {
                    tracing::warn!(error = %e, "applying lookahead loudness gain failed");
                }
            }
            q.lookahead_loaded = None;
            q.current_client = q.lookahead_client.take();
            q.playback_ping = q.lookahead_playback_ping.take();
            q.cpn = innertube::generate_cpn();
            q.history_pinged = false;
            q.duration = 0.0;
        }
        if let Some(item) = self.current_item().await {
            self.emit_now_playing(&item, how);
            self.refresh_rating(&item.video_id, gen);
        }
        self.emit_queue().await;
        self.persist_queue().await;
        self.lt_broadcast_current_track(0, true).await;
        tracing::info!(how, "advanced to next track");
        // Prime off the pump, not on it.
        let me = self.clone();
        tokio::spawn(async move {
            me.prime_lookahead(gen).await;
            me.extend_queue_radio(gen).await;
        });
    }

    pub async fn ended_early(&self) -> bool {
        let q = self.queue.lock().await;
        let streamed =
            q.current_client.as_deref().is_some_and(|c| ![SAVED, "spotify", "local"].contains(&c));
        streamed && too_early(self.current_position(), q.duration)
    }

    pub async fn on_track_failed(self: &std::sync::Arc<Self>) -> bool {
        let (video_id, client, already_retried, started) = {
            let q = self.queue.lock().await;
            let vid = q.items.get(q.current).map(|i| i.video_id.clone());
            let retried = vid.is_some() && vid == q.retried;
            (vid, q.current_client.clone(), retried, q.duration > 0.0)
        };
        if let (Some(vid), Some(c)) = (video_id, client) {
            // librespot has its own Unavailable event and delayed retry path. Let that watcher
            // handle Spotify so mpv's FIFO error cannot race it and advance the queue early.
            if c == "spotify" {
                return true;
            }
            if c == SAVED {
                tracing::warn!(video_id = vid, "the saved file does not play; streaming instead");
                self.saved.give_up_on(&vid);
            }
            // Whatever served it, the URL is dead — evict so the retry can't replay it from cache.
            let streamed = self.streamed_as(&vid);
            self.db.evict_stream(&streamed);
            let mut elsewhere = false;
            if c == MAIN_CLIENT && already_retried {
                tracing::warn!(video_id = %vid, "WEB_REMIX stream failed after one retry — marking failed");
                elsewhere = self.orchestrator.mark_web_remix_failed(&streamed).await;
            }
            if !already_retried || elsewhere {
                let heard = self.current_position();
                if started && heard > 3.0 {
                    *self.pending_seek.lock() = Some((vid.clone(), heard));
                }
                {
                    let mut q = self.queue.lock().await;
                    q.retried = Some(vid.clone());
                    q.lookahead_loaded = None;
                }
                tracing::info!(video_id = %vid, "retrying failed track via fallback clients");
                let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
                let me = self.clone();
                tokio::spawn(async move {
                    if me.start_current(gen).await {
                        me.prime_lookahead(gen).await;
                    }
                });
                return true;
            }
        }
        self.on_track_ended().await;
        false
    }

    async fn start_current(self: &std::sync::Arc<Self>, gen: u64) -> bool {
        let mut network_retries = NetworkRetryBudget::default();
        let (mut item, data) = loop {
            if self.generation.load(Ordering::SeqCst) != gen {
                return false;
            }
            let Some(item) = self.current_item().await else { return false };
            *self.cut_off.lock() = None;
            if !self.online() && !self.plays_offline(&item.video_id) {
                if self.skip_to_offline_song().await {
                    continue;
                }
                let why = format!("You are offline, and “{}” is not saved", item.title);
                self.emit_error(&item.video_id, &why);
                *self.cut_off.lock() = Some((item.video_id, std::time::Instant::now()));
                return false;
            }
            let resolved = self.resolve(&item.video_id, item.is_upload).await;
            // A resolve takes seconds; a skip during it bumps the generation.
            if self.generation.load(Ordering::SeqCst) != gen {
                return false;
            }
            match resolved {
                Ok(d) => {
                    self.resolve_failures.store(0, Ordering::Relaxed);
                    break (item, d);
                }
                Err(ResolveError::LocalMissing(_)) => {
                    network_retries.reset();
                    let exhausted = {
                        let mut q = self.queue.lock().await;
                        let cur = q.current;
                        if cur < q.items.len() {
                            q.items.remove(cur);
                        }
                        q.lookahead_loaded = None;
                        let exhausted = q.current >= q.items.len();
                        if exhausted {
                            let last = q.items.len().saturating_sub(1);
                            q.seek_to(last);
                        }
                        exhausted
                    };
                    self.emit_queue().await;
                    self.persist_queue().await;
                    self.lt_broadcast_queue().await;
                    self.emit_notice(&format!("{} is no longer on your disk", item.title));
                    if exhausted {
                        return false;
                    }
                }
                Err(e) => {
                    // A provider stream that needs the user signed in is not "unavailable": skipping past it row-
                    // by-row turns a whole Spotify queue into a storm of "Skipped (unavailable)" toasts and hides
                    // the one action that fixes it.
                    if let ResolveError::SignInRequired(message) = &e {
                        tracing::warn!(video_id = item.video_id, message, "playback needs sign-in");
                        self.emit_error(&item.video_id, message);
                        return false;
                    }
                    if e.is_transient_network() {
                        if network_retries.take() {
                            let retry = network_retries.used - 1;
                            let delay = std::time::Duration::from_millis(400 << retry);
                            tracing::warn!(
                                video_id = item.video_id,
                                retry = network_retries.used,
                                ?delay,
                                "network interrupted playback resolution; retrying current track"
                            );
                            tokio::time::sleep(delay).await;
                            continue;
                        }
                        if !self.check_net().await {
                            continue;
                        }
                        tracing::warn!(video_id = item.video_id, "network interrupted playback resolution; keeping this queue item selected");
                        self.emit_error(&item.video_id, "Network interrupted playback. The selected track can be retried when the connection is back.");
                        return false;
                    }
                    let q = self.queue.lock().await;
                    // Deliberately ignores repeat-all: wrapping the unplayable-skip would spin
                    // forever on a queue where nothing resolves. Skips stop at the tail.
                    if q.current + 1 >= q.items.len() {
                        drop(q);
                        tracing::warn!(error = %e, "the last track of the queue has no stream");
                        let message = match &e {
                            ResolveError::AllClientsFailed(_) => {
                                format!("No playable stream was found for “{}”", item.title)
                            }
                            e => e.to_string(),
                        };
                        self.emit_error(&item.video_id, &message);
                        return false;
                    }
                    // A YouTube IP ban makes every row fail. Back off and cap
                    // the streak instead of advancing through the whole queue
                    // at ~1.4s per request, which fed the ban and wiped the
                    // user's queue.
                    let failures = self.resolve_failures.fetch_add(1, Ordering::Relaxed) + 1;
                    if failures >= RESOLVE_FAILURE_CAP {
                        drop(q);
                        tracing::warn!(failures, "resolve failures capped — stopping the queue");
                        self.emit_error(&item.video_id, "stream resolution keeps failing; playback stopped to avoid burning the queue (possible YouTube rate limit)");
                        return false;
                    }
                    drop(q);
                    tokio::time::sleep(resolve_backoff(failures)).await;
                    if self.generation.load(Ordering::SeqCst) != gen {
                        return false;
                    }
                    let mut q = self.queue.lock().await;
                    if q.items.get(q.current).map(|i| i.video_id != item.video_id).unwrap_or(true) {
                        continue;
                    }
                    if q.current + 1 >= q.items.len() {
                        drop(q);
                        self.emit_error(&item.video_id, &e.to_string());
                        return false;
                    }
                    q.current += 1;
                    q.lookahead_loaded = None;
                    drop(q);
                    network_retries.reset();
                    self.emit_skip(&item.title);
                    self.emit_queue().await;
                }
            }
        };
        if self.generation.load(Ordering::SeqCst) != gen {
            return false;
        }
        let seek = {
            let mut p = self.pending_seek.lock();
            *p = p.take().filter(|(vid, _)| *vid == item.video_id);
            p.as_ref().map(|(_, pos)| *pos)
        };
        let mut options = data.mpv_options.clone();
        options.extend(seek.map(player::starting_at));
        if let Err(e) = self.player.load(
            &data.stream_url,
            &data.headers,
            loudness_gain(data.loudness_db),
            &media_title(&item.title, &item.artists),
            &options,
        ) {
            self.emit_error(&item.video_id, &e.to_string());
            return false;
        }
        let _ = self.player.play();
        backfill_metadata(
            &mut item,
            data.duration.as_deref(),
            data.artists.as_deref(),
            data.thumbnail.as_deref(),
            data.is_video,
        );
        {
            let mut q = self.queue.lock().await;
            q.current_client = Some(data.stream_client.clone());
            q.playback_ping = data.playback_ping.clone();
            q.cpn = innertube::generate_cpn();
            q.history_pinged = false;
            q.duration = 0.0;
            let cur = q.current;
            if let Some(qi) = q.items.get_mut(cur) {
                if qi.video_id == item.video_id {
                    backfill_metadata(
                        qi,
                        data.duration.as_deref(),
                        data.artists.as_deref(),
                        data.thumbnail.as_deref(),
                        data.is_video,
                    );
                }
            }
        }
        if self.pipes(&item.video_id) {
            self.seed_spotify_duration(&item).await;
        } else {
            self.drop_spotify_stream();
        }
        self.emit_now_playing(&item, &data.stream_client);
        self.refresh_rating(&item.video_id, gen);
        // We just told mpv to play, but its `pause` flag was already `false`, so no property event
        // will announce it (see `Player::is_playing`). Say so ourselves — otherwise MPRIS and Discord
        // never learn the track started.
        self.media_set_playing(true);
        self.emit_queue().await;
        self.persist_queue().await;
        self.lt_broadcast_current_track(0, true).await;
        let me = self.clone();
        tokio::spawn(async move { me.extend_queue_radio(gen).await });
        true
    }

    async fn skip_to_offline_song(&self) -> bool {
        {
            let mut q = self.queue.lock().await;
            let from = q.current + 1;
            let next = q.items.iter().skip(from).position(|i| self.plays_offline(&i.video_id));
            let Some(next) = next else { return false };
            q.seek_to(from + next);
            q.lookahead_loaded = None;
        }
        self.emit_queue().await;
        true
    }

    async fn prime_lookahead(self: &std::sync::Arc<Self>, gen: u64) {
        for _ in 0..3 {
            let next_idx = {
                let q = self.queue.lock().await;
                let Some(next) = next_index(q.items.len(), q.current, q.repeat) else { return };
                if q.lookahead_loaded == Some(next) {
                    return;
                }
                // A Spotify track streams through one per-client FIFO: resolving a Spotify *next* would start
                // a second librespot decode into it (corrupting the current track), and a FIFO can't be
                // gaplessly appended to a URL either.
                let boundary_spotify = [q.current, next]
                    .iter()
                    .any(|&i| q.items.get(i).is_some_and(|it| self.pipes(&it.video_id)));
                if boundary_spotify {
                    return;
                }
                next
            };
            let (next_video, next_title, next_upload) = {
                let q = self.queue.lock().await;
                match q.items.get(next_idx) {
                    Some(item) => (item.video_id.clone(), item.title.clone(), item.is_upload),
                    None => return,
                }
            };
            if !self.online() && !self.plays_offline(&next_video) {
                return;
            }
            match self.resolve(&next_video, next_upload).await {
                Ok(d) => {
                    self.resolve_failures.store(0, Ordering::Relaxed);
                    self.enqueue_lookahead(gen, next_idx, &next_video, d).await;
                    return;
                }
                Err(e) => {
                    tracing::warn!(video_id = %next_video, error = %e, "lookahead resolve failed — dropping from queue");
                    if self.generation.load(Ordering::SeqCst) != gen {
                        return;
                    }
                    if e.is_transient_network() {
                        tracing::info!(video_id = %next_video, "keeping lookahead item after a transient network failure");
                        return;
                    }
                    // The same IP-ban streak that caps the skip loop must cap
                    // lookahead: every failed resolve removed one row and
                    // re-primed the next, wiping the queue at ~1.4s per track.
                    let failures = self.resolve_failures.fetch_add(1, Ordering::Relaxed) + 1;
                    if failures >= RESOLVE_FAILURE_CAP {
                        tracing::warn!(
                            failures,
                            "lookahead resolve failures capped — keeping the queue intact"
                        );
                        return;
                    }
                    tokio::time::sleep(resolve_backoff(failures)).await;
                    if self.generation.load(Ordering::SeqCst) != gen {
                        return;
                    }
                    // The queue can shift under a resolve — only remove the slot if it still
                    // holds the track that failed. (Also refuses next_idx == current, i.e. the
                    // single-item repeat-all case, via remove_from_queue's own guard.)
                    let same = {
                        let q = self.queue.lock().await;
                        q.items.get(next_idx).map(|i| i.video_id == next_video).unwrap_or(false)
                    };
                    if !same {
                        return;
                    }
                    Box::pin(self.take_from_queue(next_idx, false)).await;
                    self.emit_skip(&next_title);
                }
            }
        }
    }

    async fn enqueue_lookahead(
        self: &std::sync::Arc<Self>,
        gen: u64,
        next_idx: usize,
        next_video: &str,
        data: PlaybackData,
    ) {
        if self.generation.load(Ordering::SeqCst) != gen {
            return;
        }
        let in_room = self.lt.is_host().await || self.lt.is_guest().await;
        let mut q = self.queue.lock().await;
        // The queue can change under a resolve (a guest add inserts at current+1) — enqueueing
        // then would gaplessly play the wrong song. Verify the slot still holds the same track.
        if q.items.get(next_idx).map(|i| i.video_id != next_video).unwrap_or(true) {
            tracing::debug!(index = next_idx, "queue changed during lookahead resolve — dropped");
            return;
        }
        // Another prime already claimed this slot while we resolved.
        if q.lookahead_loaded == Some(next_idx) {
            tracing::debug!(
                index = next_idx,
                "lookahead already primed by a concurrent resolve — dropped"
            );
            return;
        }
        // Headers are global in mpv; the direct-URL clients need none beyond UA, which the
        // current track already set. Just append the URL.
        let title =
            q.items.get(next_idx).map(|i| media_title(&i.title, &i.artists)).unwrap_or_default();
        let album = |i: usize| q.items.get(i).and_then(|i| i.album_id.clone());
        let in_order = next_idx == q.current + 1 && q.shuffle_orig.is_none();
        let one_album =
            in_order && album(q.current).is_some() && album(q.current) == album(next_idx);
        if self.crossfade.load(Ordering::Relaxed) > 0 && !one_album && !in_room {
            q.lookahead_data = Some(data.clone());
        } else if let Err(e) = self.player.enqueue(&data.stream_url, &title) {
            tracing::warn!(error = %e, "enqueue lookahead failed");
            return;
        } else {
            q.lookahead_data = None;
        }
        q.lookahead_loaded = Some(next_idx);
        q.lookahead_client = Some(data.stream_client.clone());
        q.lookahead_gain = Some(loudness_gain(data.loudness_db));
        q.lookahead_playback_ping = data.playback_ping.clone();
        if let Some(qi) = q.items.get_mut(next_idx) {
            backfill_metadata(
                qi,
                data.duration.as_deref(),
                data.artists.as_deref(),
                data.thumbnail.as_deref(),
                data.is_video,
            );
        }
        tracing::debug!(index = next_idx, "gapless lookahead primed");
    }

    async fn current_item(&self) -> Option<SongItem> {
        let q = self.queue.lock().await;
        q.items.get(q.current).cloned()
    }

    fn now_playing_json(&self, item: &SongItem, stream_client: &str) -> serde_json::Value {
        let mut now = serde_json::json!({
            "videoId": item.video_id,
            "title": item.title,
            "artists": item.artists,
            "artistId": item.artist_id,
            "artistRuns": item.artist_runs,
            "thumbnail": item.thumbnail,
            "duration": item.duration,
            "streamClient": stream_client,
            "rating": if item.rating.is_none() || !self.it.is_logged_in() || crate::spotify::is_sc_id(&item.video_id) {
                if self.liked_locally(&item.video_id) { Some(innertube::Rating::Like) } else { item.rating }
            } else {
                item.rating
            },
        });
        if crate::spotify::is_sc_id(&item.video_id) {
            if let Some(meta) = self.sc_meta.lock().get(&item.video_id).cloned() {
                let obj = now.as_object_mut().expect("json object");
                if let Some(plays) = meta.plays {
                    obj.insert("plays".to_owned(), serde_json::Value::String(plays));
                }
                if let Some(likes) = meta.likes {
                    obj.insert("likes".to_owned(), serde_json::Value::String(likes));
                }
                if let Some(genre) = meta.genre {
                    obj.insert("genre".to_owned(), serde_json::Value::String(genre));
                }
            }
        }
        now
    }

    fn remember_sc_meta(&self, video_id: &str, track: &duskytunes_soundcloud::Track) {
        let mut map = self.sc_meta.lock();
        if map.len() > 512 {
            map.clear();
        }
        map.insert(
            video_id.to_owned(),
            ScTrackMeta {
                plays: track.plays.map(crate::soundcloud_bridge::abbreviate),
                likes: track.likes.map(crate::soundcloud_bridge::abbreviate),
                genre: track.genre.clone(),
            },
        );
    }

    pub async fn playback_snapshot(&self) -> serde_json::Value {
        let (duration, item) = {
            let q = self.queue.lock().await;
            (q.duration, q.items.get(q.current).cloned())
        };
        let position = self.player.position().unwrap_or_else(|| self.current_position());
        self.note_position_sample(position);
        serde_json::json!({
            "now": item.as_ref().map(|i| self.now_playing_json(i, "current")),
            "paused": !self.is_playing.load(Ordering::Relaxed),
            "position": position,
            "duration": duration,
            "volume": saved_volume(&self.db),
            "stopAfterCurrent": self.stop_after_current.load(Ordering::Relaxed),
            "sleepTimer": self.sleep_json(),
        })
    }

    /// Ask YouTube for the currently playing track's authoritative like state. The request is
    /// detached and guarded by both playback generation and rating epoch, so a skip or a newer user
    /// rating cannot be overwritten by a stale response.
    fn refresh_rating(self: &std::sync::Arc<Self>, video_id: &str, gen: u64) {
        if !self.it.is_logged_in()
            || crate::local::is_local_song(video_id)
            || crate::radio::is_radio_id(video_id)
        {
            return;
        }
        let me = self.clone();
        let video_id = video_id.to_owned();
        tokio::spawn(async move {
            let Some(client) = me.clients.get(innertube::METADATA_CLIENT) else { return };
            let epoch = me.rate_epoch.load(Ordering::SeqCst);
            let rating = match me.it.next(client, Some(&video_id), None).await {
                Ok(next) => next.rating,
                Err(e) => {
                    tracing::debug!(error = %e, "rating refresh failed; keeping row snapshot");
                    return;
                }
            };
            let Some(rating) = rating else { return };
            if me.generation.load(Ordering::SeqCst) != gen
                || me.rate_epoch.load(Ordering::SeqCst) != epoch
            {
                return;
            }
            let changed = {
                let mut q = me.queue.lock().await;
                let mut changed = false;
                for item in q.items.iter_mut().filter(|i| i.video_id == video_id) {
                    changed |= item.rating != Some(rating);
                    item.rating = Some(rating);
                }
                changed
            };
            if !changed {
                return;
            }
            me.emit("rating", serde_json::json!({ "videoId": video_id, "rating": rating }));
        });
    }

    pub async fn queue_item(&self, video_id: &str) -> Option<SongItem> {
        let q = self.queue.lock().await;
        q.items.iter().find(|i| i.video_id == video_id).cloned()
    }

    pub fn liked_locally(&self, video_id: &str) -> bool {
        self.db
            .local_playlist_track_json(LIKED_SONGS_ID)
            .iter()
            .filter_map(|j| serde_json::from_str::<SongItem>(j).ok())
            .any(|s| s.video_id == video_id)
    }

    pub async fn rate_locally(&self, video_id: &str, like: bool) -> Result<(), String> {
        if like {
            let item = self
                .queue_item(video_id)
                .await
                .ok_or_else(|| "This track is not in the queue.".to_string())?;
            if self.db.local_playlist(LIKED_SONGS_ID).is_none() {
                self.db
                    .create_local_playlist(LIKED_SONGS_ID, LIKED_SONGS_TITLE)
                    .map_err(|e| format!("device playlist: {e}"))?;
            }
            let json = serde_json::to_string(&item).map_err(|e| e.to_string())?;
            self.db
                .add_local_playlist_track(LIKED_SONGS_ID, video_id, &json, None)
                .map_err(|e| format!("device playlist: {e}"))?;
        } else if self.db.local_playlist(LIKED_SONGS_ID).is_some() {
            self.db
                .remove_local_playlist_track(LIKED_SONGS_ID, video_id)
                .map_err(|e| format!("device playlist: {e}"))?;
        }
        let rating = if like { innertube::Rating::Like } else { innertube::Rating::Indifferent };
        {
            let mut q = self.queue.lock().await;
            for item in q.items.iter_mut().filter(|i| i.video_id == video_id) {
                item.rating = Some(rating);
            }
        }
        self.emit("rating", serde_json::json!({ "videoId": video_id, "rating": rating }));
        self.emit("library-changed", serde_json::json!({ "id": LIKED_SONGS_ID }));
        Ok(())
    }

    fn emit_now_playing(&self, item: &SongItem, stream_client: &str) {
        self.emit("now-playing", self.now_playing_json(item, stream_client));
        self.emit("playback-state", "playing");
        if let Some(m) = &self.media {
            let cover = item.thumbnail.as_ref().map(|t| {
                if t.contains("://") {
                    t.clone()
                } else {
                    format!("file://{t}")
                }
            });
            m.set_metadata(&item.title, &item.artists, item.album.as_deref(), cover.as_deref());
            let secs = parse_duration_ms(item.duration.as_deref()) as f64 / 1000.0;
            if secs > 0.0 {
                m.set_duration(secs);
            }
        }
        if let Some(d) = &self.discord {
            d.set_track(item);
        }
        if !crate::radio::is_radio_id(&item.video_id) {
            self.lastfm.set_track(item);
        }
        self.last_media_push.store(0, Ordering::Relaxed);
    }

    pub fn media_set_playing(&self, playing: bool) {
        self.is_playing.store(playing, Ordering::Relaxed);
        if let Some(m) = &self.media {
            m.set_playback(playing, self.current_position());
        }
        if let Some(d) = &self.discord {
            d.set_playing(playing);
        }
    }

    pub fn set_discord_enabled(&self, on: bool) {
        if let Some(d) = &self.discord {
            d.set_enabled(on);
        }
    }

    pub fn set_discord_name(&self, name: String) {
        if let Some(d) = &self.discord {
            d.set_name(name);
        }
    }

    pub fn discord_status(&self) -> serde_json::Value {
        let enabled = self.db.get_setting("discord_rpc").as_deref() == Some("true");
        let status = if !enabled {
            "disabled"
        } else {
            self.discord.as_ref().map(DiscordHandle::status).unwrap_or("unavailable")
        };
        serde_json::json!({ "enabled": enabled, "status": status })
    }

    pub fn set_low_resource_mode(&self, on: bool) {
        self.low_resource_mode.store(on, Ordering::Release);
    }

    pub fn low_resource_mode(&self) -> bool {
        self.low_resource_mode.load(Ordering::Acquire)
    }

    pub async fn shutdown_for_quit(&self) {
        self.flush_position();
        let _ = self.player.stop();
        self.drop_spotify_stream();
        self.is_playing.store(false, Ordering::Release);

        if let Some(m) = &self.media {
            m.shutdown();
        }
        if let Some(d) = &self.discord {
            d.shutdown();
        }
        let _ = tokio::time::timeout(std::time::Duration::from_millis(500), self.lt.leave()).await;
    }

    pub fn current_position(&self) -> f64 {
        f64::from_bits(self.latest_position.load(Ordering::Relaxed))
    }

    pub fn is_playing(&self) -> bool {
        self.is_playing.load(Ordering::Relaxed)
    }

    pub async fn next_in_queue(self: &std::sync::Arc<Self>) {
        let i = {
            let q = self.queue.lock().await;
            // Manual next escapes a repeat-one loop (the next track then loops too), so treat One
            // as All here: with any repeat engaged the queue wraps instead of dead-ending.
            let repeat = if q.repeat == RepeatMode::One { RepeatMode::All } else { q.repeat };
            next_index(q.items.len(), q.current, repeat)
        };
        match i {
            Some(i) => self.play_index(i).await,
            None => {
                let gen = self.generation.load(Ordering::SeqCst);
                if self.extend_queue_radio(gen).await > 0 {
                    let next = self.queue.lock().await.current + 1;
                    self.play_index(next).await;
                }
            }
        }
    }

    pub async fn prev_in_queue(self: &std::sync::Arc<Self>) {
        let i = self.queue.lock().await.current.saturating_sub(1);
        self.play_index(i).await;
    }

    async fn emit_queue(&self) {
        let q = self.queue.lock().await;
        let fingerprint = queue_fingerprint(&q.items);
        let unchanged =
            self.last_queue_fingerprint.swap(fingerprint, Ordering::Relaxed) == fingerprint;
        let payload = if unchanged {
            serde_json::json!({
                "currentIndex": q.current,
                "playedFrom": q.played_from,
                "shuffle": q.shuffle_orig.is_some(),
                "repeat": q.repeat,
                "sourceName": &q.source_name,
                "current": q.items.get(q.current),
            })
        } else {
            serde_json::json!({
                "items": &q.items,
                "currentIndex": q.current,
                "playedFrom": q.played_from,
                "shuffle": q.shuffle_orig.is_some(),
                "repeat": q.repeat,
                "sourceName": &q.source_name,
            })
        };
        self.emit(if unchanged { "queue-index" } else { "queue-changed" }, payload);
    }

    fn emit_error(&self, video_id: &str, message: &str) {
        tracing::error!(video_id, message, "playback error");
        self.emit("playback-error", serde_json::json!({ "videoId": video_id, "message": message }));
    }

    fn emit_guest_hint(&self) {
        self.emit(
            "playback-notice",
            serde_json::json!({ "message": "The host controls playback — click a song to add it to the session queue" }),
        );
    }

    fn emit_notice(&self, message: &str) {
        tracing::info!(message, "playback notice");
        self.emit("playback-notice", serde_json::json!({ "message": message }));
    }

    fn emit_skip(&self, title: &str) {
        tracing::warn!(title, "skipping unplayable track");
        self.emit(
            "playback-notice",
            serde_json::json!({ "message": format!("Skipped (unavailable): {title}") }),
        );
    }

    pub async fn queue_snapshot(&self) -> serde_json::Value {
        let q = self.queue.lock().await;
        serde_json::json!({
            "items": &q.items,
            "currentIndex": q.current,
            "playedFrom": q.played_from,
            "shuffle": q.shuffle_orig.is_some(),
            "repeat": q.repeat,
            "sourceName": &q.source_name,
        })
    }

    /// Record the newest mpv position with no allocation, lock or I/O.
    pub fn note_position_sample(&self, pos: f64) {
        if pos.is_finite() {
            self.latest_position.store(pos.to_bits(), Ordering::Relaxed);
        }
    }

    pub async fn on_position(self: &std::sync::Arc<Self>, pos: f64) {
        {
            let mut p = self.pending_seek.lock();
            if p.as_ref().is_some_and(|(_, to)| (pos - to).abs() < 3.0) {
                *p = None;
            }
        }
        self.record_position(pos);
        self.hear(pos).await;
        if self.skip_over(pos).await || self.fade_over(pos).await {
            return;
        }
        let crossed = {
            let mut q = self.queue.lock().await;
            if should_clear_retry_guard(
                pos,
                q.spotify_retry_pending_generation,
                self.generation.load(Ordering::SeqCst),
            ) {
                q.retried = None;
            }
            if q.history_pinged {
                None
            } else {
                let threshold = if q.duration > 1.0 { (q.duration / 2.0).min(30.0) } else { 30.0 };
                if pos >= threshold {
                    q.history_pinged = true;
                    Some((q.playback_ping.clone(), q.cpn.clone(), q.items.get(q.current).cloned()))
                } else {
                    None
                }
            }
        };
        let Some((ping, cpn, played)) = crossed else { return };
        let played_id = played.as_ref().map(|i| i.video_id.clone());

        if let Some(item) = played.filter(|i| {
            !crate::local::is_local_song(&i.video_id)
                && !crate::radio::is_radio_id(&i.video_id)
                && !crate::spotify::is_spotify_id(&i.video_id)
                && !crate::spotify::is_sc_id(&i.video_id)
        }) {
            if let Ok(json) = serde_json::to_string(&item) {
                self.db.record_play(&item.video_id, &json, now_secs(), ON_REPEAT_WINDOW_SECS);
            }
        }

        if !self.history_enabled() || !self.it.is_logged_in() {
            return;
        }
        let saved = played_id.as_deref().filter(|id| self.saved.has(id) && self.online());
        let ping = match (ping, saved) {
            (None, Some(id)) => self.orchestrator.history_ping(id).await,
            (ping, _) => ping,
        };
        let Some(ping) = ping else {
            tracing::info!(
                "no watch-history ping for this play (no client returned a tracking URL)"
            );
            return;
        };
        let Some(client) = self.clients.get(&ping.client).cloned() else {
            tracing::warn!(client = %ping.client, "watch-history ping: unknown client");
            return;
        };
        let it = self.it.clone();
        tokio::spawn(async move {
            match it.register_playback(&client, &ping.url, &cpn, None).await {
                Ok(()) => tracing::debug!(client = %ping.client, "watch-history ping sent"),
                Err(e) => tracing::warn!(error = %e, "watch-history ping failed"),
            }
        });
    }

    async fn fade_over(self: &std::sync::Arc<Self>, pos: f64) -> bool {
        let secs = self.crossfade.load(Ordering::Relaxed) as f64;
        if secs <= 0.0 || self.stop_after_current.load(Ordering::SeqCst) {
            return false;
        }
        {
            let mut q = self.queue.lock().await;
            let speed = self.audio_fx().speed.max(0.25);
            let left = (q.duration - pos) / speed;
            let next = next_index(q.items.len(), q.current, q.repeat);
            if q.lookahead_data.is_none()
                || next.is_none()
                || q.lookahead_loaded != next
                || q.duration < secs * 3.0
                || !(0.4..=secs).contains(&left)
            {
                return false;
            }
            let (Some(data), Some(next)) = (q.lookahead_data.take(), next) else { return false };
            let title =
                q.items.get(next).map(|i| media_title(&i.title, &i.artists)).unwrap_or_default();
            q.lookahead_loaded = None;
            if let Err(e) = self.player.crossfade(
                &data.stream_url,
                &data.headers,
                loudness_gain(data.loudness_db),
                &title,
                &data.mpv_options,
                left,
            ) {
                tracing::warn!(error = %e, "crossfade failed");
                return false;
            }
            q.lookahead_gain = None;
            q.seek_to(next);
        }
        self.advanced("crossfade").await;
        true
    }

    pub async fn set_crossfade(self: &std::sync::Arc<Self>, value: &str) {
        let secs = crossfade_secs(Some(value));
        let was = self.crossfade.swap(secs, Ordering::Relaxed);
        if (was > 0) == (secs > 0) {
            return;
        }
        if secs == 0 {
            self.player.drop_spare();
        }
        {
            let mut q = self.queue.lock().await;
            q.lookahead_loaded = None;
            q.lookahead_data = None;
            let _ = self.player.clear_playlist();
        }
        let (me, gen) = (self.clone(), self.generation.load(Ordering::SeqCst));
        tokio::spawn(async move { me.prime_lookahead(gen).await });
    }

    pub fn set_sleep_timer(self: &std::sync::Arc<Self>, minutes: Option<u64>) {
        const FADE_MS: u64 = 20_000;
        let turn = self.sleep_turn.fetch_add(1, Ordering::SeqCst) + 1;
        let _ = self.player.duck(1.0);
        let now = || now_ms().max(0) as u64;
        let until = minutes.map_or(0, |m| now() + m.clamp(1, 24 * 60) * 60_000);
        self.sleep_until.store(until, Ordering::SeqCst);
        self.emit("sleep-timer", self.sleep_json());
        if until == 0 {
            return;
        }
        let me = self.clone();
        tokio::spawn(async move {
            let mine = || me.sleep_turn.load(Ordering::SeqCst) == turn;
            let nap = |ms| tokio::time::sleep(std::time::Duration::from_millis(ms));
            while mine() && now() + FADE_MS < until {
                nap((until - FADE_MS - now().min(until - FADE_MS)).clamp(100, 30_000)).await;
            }
            while mine() && now() < until {
                let _ = me.player.duck((until - now().min(until)) as f64 / FADE_MS as f64);
                nap(100).await;
            }
            if !mine() {
                return;
            }
            let _ = me.player.pause();
            me.sleep_until.store(0, Ordering::SeqCst);
            me.emit("sleep-timer", me.sleep_json());
            nap(400).await;
            if mine() {
                let _ = me.player.duck(1.0);
            }
        });
    }

    fn sleep_json(&self) -> serde_json::Value {
        match self.sleep_until.load(Ordering::SeqCst) {
            0 => serde_json::json!({ "until": null }),
            t => serde_json::json!({ "until": t }),
        }
    }

    pub async fn on_duration(&self, secs: f64) {
        if !(secs.is_finite() && secs > 0.0) {
            return;
        }
        {
            let mut q = self.queue.lock().await;
            // A Spotify track's length is seeded from its queue item (`seed_spotify_duration`);
            // mpv reports 0/inf for a FIFO and would clobber it. Ignore mpv here for Spotify.
            let spotify = q.items.get(q.current).is_some_and(|i| self.pipes(&i.video_id));
            if spotify {
                return;
            }
            q.duration = secs;
        }
        if let Some(m) = &self.media {
            m.set_duration(secs);
        }
        if let Some(d) = &self.discord {
            d.set_duration(secs);
        }
        self.lastfm.set_duration(secs);
    }

    async fn seed_spotify_duration(&self, item: &SongItem) {
        let secs = parse_duration_ms(item.duration.as_deref()) as f64 / 1000.0;
        if secs <= 0.0 {
            return;
        }
        self.queue.lock().await.duration = secs;
        if let Some(m) = &self.media {
            m.set_duration(secs);
        }
        if let Some(d) = &self.discord {
            d.set_duration(secs);
        }
        self.lastfm.set_duration(secs);
    }

    fn drop_spotify_stream(&self) {
        if let Some(prev) = self.spotify_stream.lock().take() {
            prev.watcher.abort();
        }
    }

    /// Watch one Spotify stream's librespot events on its own task. mpv drives ordinary playback
    /// (position/pause/seek within its cache, and end-of-track via the FIFO closing → mpv EOF →
    /// `on_track_ended`).
    async fn watch_spotify_stream(
        self: std::sync::Arc<Self>,
        video_id: String,
        mut handle: StreamHandle,
    ) {
        while let Some(event) = handle.next_event().await {
            match event {
                StreamEvent::Unavailable { denied } => {
                    self.replace_unavailable_spotify(&video_id, denied).await;
                    return;
                }
                StreamEvent::Playing(_) => self.refused.lock().streamed(),
                _ => {}
            }
        }
    }

    fn replace_unavailable_spotify<'a>(
        self: &'a Arc<Self>,
        video_id: &'a str,
        denied: bool,
    ) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(async move {
            let scheduled_generation = self.generation.load(Ordering::SeqCst);
            let again = {
                let mut q = self.queue.lock().await;
                if q.items.get(q.current).map(|i| i.video_id != video_id).unwrap_or(true) {
                    return;
                }
                let again = !denied && q.retried.as_deref() != Some(video_id);
                if again {
                    q.retried = Some(video_id.to_owned());
                }
                q.spotify_retry_pending_generation = Some(scheduled_generation);
                again
            };
            tracing::warn!(video_id, denied, again, "Spotify did not stream this track");
            let wait = if again {
                self.emit_notice("Spotify stream interrupted; retrying this track…");
                std::time::Duration::from_millis(2500)
            } else {
                if self.refused.lock().add(video_id) {
                    self.emit_notice(
                        "Spotify won't stream to Duskytunes with this account. Playing from YouTube Music instead.",
                    );
                }
                std::time::Duration::ZERO
            };
            let me = self.clone();
            let video_id = video_id.to_owned();
            // Runs as its own task, because starting the track replaces the watcher we are in.
            tokio::spawn(async move {
                tokio::time::sleep(wait).await;
                let gen = {
                    let mut q = me.queue.lock().await;
                    if !spotify_retry_is_current(
                        me.generation.load(Ordering::SeqCst),
                        scheduled_generation,
                        q.items.get(q.current).map(|i| i.video_id.as_str()),
                        &video_id,
                    ) {
                        if q.items.get(q.current).map(|i| i.video_id.as_str())
                            == Some(video_id.as_str())
                            && q.retried.as_deref() == Some(&video_id)
                        {
                            q.spotify_retry_pending_generation = None;
                        }
                        return;
                    }
                    let Ok(gen) = me.generation.compare_exchange(
                        scheduled_generation,
                        scheduled_generation + 1,
                        Ordering::SeqCst,
                        Ordering::SeqCst,
                    ) else {
                        q.spotify_retry_pending_generation = None;
                        return;
                    };
                    q.spotify_retry_pending_generation = Some(gen + 1);
                    q.lookahead_loaded = None;
                    gen + 1
                };
                let started = me.start_current(gen).await;
                {
                    let mut q = me.queue.lock().await;
                    if me.generation.load(Ordering::SeqCst) == gen
                        && q.items.get(q.current).map(|i| i.video_id.as_str())
                            == Some(video_id.as_str())
                    {
                        q.spotify_retry_pending_generation = None;
                    }
                }
                if started {
                    me.prime_lookahead(gen).await;
                } else if me.generation.load(Ordering::SeqCst) == gen {
                    let _ = me.player.stop();
                    me.drop_spotify_stream();
                    me.emit("playback-state", "paused");
                    me.media_set_playing(false);
                    me.persist_queue().await;
                }
            });
        })
    }

    fn history_enabled(&self) -> bool {
        self.db.get_setting("enable_history").map(|v| v != "false").unwrap_or(true)
    }

    fn autoplay_enabled(&self) -> bool {
        self.db.get_setting("autoplay").map(|v| v != "false").unwrap_or(true)
    }

    async fn extend_queue_radio(self: &std::sync::Arc<Self>, gen: u64) -> usize {
        const AUTOPLAY_BATCH: usize = 20;
        if !self.autoplay_enabled() || self.lt.is_guest().await {
            return 0;
        }
        enum AutoplaySource {
            Radio { last_video: String, seed: String },
            Soundcloud { id: u64 },
        }
        let (source, existing) = {
            let q = self.queue.lock().await;
            if q.repeat != RepeatMode::Off {
                return 0;
            }
            if q.items.len().saturating_sub(q.current) > 2 {
                return 0;
            }
            let Some(last) = q.items.last() else { return 0 };
            let existing: HashSet<String> = q.items.iter().map(|i| i.video_id.clone()).collect();
            if let Some(id) = crate::spotify::sc_track_id(&last.video_id) {
                (AutoplaySource::Soundcloud { id }, existing)
            } else {
                if q.radio_seed.is_none()
                    && (crate::local::is_local_song(&last.video_id)
                        || crate::radio::is_radio_id(&last.video_id)
                        || crate::spotify::is_spotify_id(&self.streamed_as(&last.video_id)))
                {
                    return 0;
                }
                let seed = q
                    .radio_seed
                    .clone()
                    .unwrap_or_else(|| format!("RDAMVM{}", self.streamed_as(&last.video_id)));
                (
                    AutoplaySource::Radio { last_video: self.streamed_as(&last.video_id), seed },
                    existing,
                )
            }
        };
        let fresh: Vec<SongItem> = match &source {
            AutoplaySource::Radio { last_video, seed } => {
                let Some(client) = self.clients.get(innertube::METADATA_CLIENT) else { return 0 };
                match self.it.next(client, Some(last_video), Some(seed)).await {
                    Ok(next) => next.items,
                    Err(e) => {
                        tracing::warn!(error = %e, "autoplay radio fetch failed");
                        return 0;
                    }
                }
            }
            AutoplaySource::Soundcloud { id } => match self.soundcloud.related(*id).await {
                Ok(tracks) => tracks.iter().map(crate::soundcloud_bridge::track_to_song).collect(),
                Err(e) => {
                    tracing::warn!(error = %e, "autoplay soundcloud related fetch failed");
                    return 0;
                }
            },
        };
        if self.generation.load(Ordering::SeqCst) != gen {
            return 0;
        }
        let added = {
            let mut q = self.queue.lock().await;
            merge_radio(&mut q.items, fresh, existing, AUTOPLAY_BATCH)
        };
        if added > 0 {
            tracing::info!(added, "autoplay extended the queue");
            self.emit_queue().await;
            self.persist_queue().await;
            self.lt_broadcast_queue().await;
            self.prime_lookahead(gen).await;
        }
        added
    }

    async fn persist_queue(&self) {
        let (index_json, blob) = {
            let q = self.queue.lock().await;
            let fingerprint = queue_fingerprint(&q.items);
            let index_json = serde_json::json!({
                "current": q.current,
                "playedFrom": q.played_from,
                "repeat": q.repeat,
                // Which item list these numbers were true for. `queue_json` and `queue_index` are two separate
                // writes, so a kill between them, or two `persist_queue` calls landing out of order, can pair
                // a pointer with rows it was never valid for.
                "fp": fingerprint.to_string(),
            })
            .to_string();
            let persist_fp = persist_fingerprint(&q);
            let changed =
                self.last_persisted_fingerprint.swap(persist_fp, Ordering::Relaxed) != persist_fp;
            let blob = changed.then(|| {
                serde_json::json!({
                    "items": &q.items,
                    "current": q.current,
                    "playedFrom": q.played_from,
                    "repeat": q.repeat,
                    "shuffleOrig": &q.shuffle_orig,
                    "radioSeed": &q.radio_seed,
                    "sourceName": &q.source_name,
                    "radio": q.radio,
                })
                .to_string()
            });
            (index_json, blob)
        };
        if let Some(blob) = blob {
            self.db.set_setting("queue_json", &blob);
        }
        self.db.set_setting("queue_index", &index_json);
    }

    pub async fn restore_queue(self: &std::sync::Arc<Self>) {
        let Some(json) = self.db.get_setting("queue_json") else { return };
        let Ok(saved) = serde_json::from_str::<serde_json::Value>(&json) else { return };
        let items: Vec<SongItem> = saved
            .get("items")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        if items.is_empty() {
            return;
        }
        let mut current = (saved.get("current").and_then(serde_json::Value::as_u64).unwrap_or(0)
            as usize)
            .min(items.len() - 1);
        let mut played_from =
            (saved.get("playedFrom").and_then(serde_json::Value::as_u64).unwrap_or(current as u64)
                as usize)
                .min(current);
        let mut repeat: RepeatMode = saved
            .get("repeat")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        let shuffle_orig: Option<Vec<SongItem>> =
            saved.get("shuffleOrig").and_then(|v| serde_json::from_value(v.clone()).ok()).flatten();
        let radio_seed: Option<String> =
            saved.get("radioSeed").and_then(|v| v.as_str()).map(str::to_owned);
        let source_name: Option<String> =
            saved.get("sourceName").and_then(|v| v.as_str()).map(str::to_owned);
        let radio = saved.get("radio").and_then(serde_json::Value::as_bool).unwrap_or(false);
        let items_fp = queue_fingerprint(&items).to_string();
        if let Some(idx) = self
            .db
            .get_setting("queue_index")
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .filter(|idx| idx.get("fp").and_then(|v| v.as_str()) == Some(items_fp.as_str()))
        {
            if let Some(c) = idx.get("current").and_then(serde_json::Value::as_u64) {
                current = (c as usize).min(items.len() - 1);
            }
            if let Some(p) = idx.get("playedFrom").and_then(serde_json::Value::as_u64) {
                played_from = (p as usize).min(current);
            }
            if let Some(r) = idx.get("repeat").and_then(|v| serde_json::from_value(v.clone()).ok())
            {
                repeat = r;
            }
        }
        let pos = self.db.get_setting("queue_position").and_then(|s| s.parse::<f64>().ok());
        if let Some(p) = pos.filter(|p| *p > 0.0) {
            *self.pending_seek.lock() = Some((items[current].video_id.clone(), p));
        }
        {
            let mut q = self.queue.lock().await;
            q.current = current;
            q.played_from = played_from;
            q.items = items;
            q.edits.clear();
            q.repeat = repeat;
            q.shuffle_orig = shuffle_orig;
            q.radio_seed = radio_seed;
            q.source_name = source_name;
            q.radio = radio;
        }
        if repeat == RepeatMode::One {
            let _ = self.player.set_loop_file(true);
        }
        if let Some(item) = self.current_item().await {
            // Restored, not playing — announce the track but leave playback paused.
            self.media_set_playing(false);
            self.emit_now_playing(&item, "restored");
            self.refresh_rating(&item.video_id, self.generation.load(Ordering::SeqCst));
            self.emit("playback-state", "paused");
        }
        self.emit_queue().await;
    }

    fn record_position(&self, pos: f64) {
        self.latest_position.store(pos.to_bits(), Ordering::Relaxed);
        let now = now_secs() as u64;
        if now.saturating_sub(self.last_pos_persist.load(Ordering::Relaxed)) >= 5 {
            self.last_pos_persist.store(now, Ordering::Relaxed);
            self.db.set_setting("queue_position", &pos.to_string());
        }
        if now.saturating_sub(self.last_media_push.load(Ordering::Relaxed)) >= 1 {
            self.last_media_push.store(now, Ordering::Relaxed);
            // Never ask mpv anything here — this runs on the event pump, and `mpv_get_property` is
            // synchronous on mpv's core lock. `is_playing` is kept current by `PlayerEvent::Playing`,
            // which mpv now pushes (it derives from `idle-active`, not just `pause`).
            let playing = self.is_playing.load(Ordering::Relaxed);
            if let Some(m) = &self.media {
                m.set_playback(playing, pos);
            }
            if let Some(d) = &self.discord {
                d.set_position(pos);
            }
            self.lastfm.set_position(pos);
        }
    }

    async fn hear(&self, pos: f64) {
        let speed = self.audio_fx().speed;
        let q = self.queue.lock().await;
        let Some(song) = q.items.get(q.current) else { return };
        let mut ear = self.ear.lock();
        self.note_heard(ear.turn(&q.cpn, &song.video_id));
        let heard = ear.hear(std::time::Instant::now(), pos, speed, q.duration);
        if let Heard::Play(secs) = heard {
            let wanted = !crate::radio::is_radio_id(&song.video_id)
                && self.db.get_setting("keep_listens").as_deref() != Some("false");
            let row = wanted.then(|| self.db.add_listen(song, now_secs(), secs)).flatten();
            ear.saved_as(row.unwrap_or(-1), secs);
        }
        self.note_heard(heard);
    }
    fn note_heard(&self, heard: Heard) {
        if let Heard::More(row, secs) = heard {
            self.db.grow_listen(row, secs);
        }
    }

    pub fn flush_position(&self) {
        let left = self.ear.lock().rest();
        self.note_heard(left);
        let pos = f64::from_bits(self.latest_position.load(Ordering::Relaxed));
        self.db.set_setting("queue_position", &pos.to_string());
    }

    /// Force-clear everything playback remembers about how to get a stream: the SQLite URL + lyrics
    /// cache, mpv's on-disk audio bytes, the stored PoToken, and the per-video WEB_REMIX blacklist.
    pub async fn clear_caches(&self, rotate_identity: bool) -> bool {
        self.db.clear_stream_cache();
        self.db.delete_setting("potoken_session");
        if let Ok(entries) = std::fs::read_dir(&self.paths.cache_dir) {
            for e in entries.flatten() {
                let _ = std::fs::remove_file(e.path());
            }
        }
        self.orchestrator.clear_web_remix_failures().await;
        if !rotate_identity {
            return false;
        }
        self.db.delete_setting("visitor_data");
        self.it.set_visitor_data(None);
        self.last_visitor_try.store(0, Ordering::Relaxed);
        match self.it.fetch_visitor_data().await {
            Ok(vd) => {
                self.it.set_visitor_data(Some(vd.clone()));
                self.db.set_setting("visitor_data", &vd);
                tracing::info!("playback caches force-cleared; visitorData re-bootstrapped");
                true
            }
            Err(e) => {
                tracing::warn!(error = %e, "visitorData refresh during cache clear failed");
                false
            }
        }
    }

    pub async fn apply_sync(self: &std::sync::Arc<Self>, cmd: SyncCommand) {
        match cmd {
            SyncCommand::HostSeed => self.lt_host_seed().await,
            SyncCommand::Release => {}
            SyncCommand::ApplyState(state) => self.lt_apply_state(state).await,
            SyncCommand::ChangeTrack { track, position_ms, playing, queue } => {
                self.lt_apply_change_track(track, position_ms, playing, queue).await;
            }
            SyncCommand::Play { position_ms, server_time_ms } => {
                self.lt_apply_play(position_ms, server_time_ms);
            }
            SyncCommand::Pause { position_ms } => self.lt_apply_pause(position_ms),
            SyncCommand::Seek { position_ms } => {
                let _ = self.player.seek(position_ms as f64 / 1000.0);
            }
            SyncCommand::SyncQueue { queue } => self.lt_mirror_queue(queue).await,
            SyncCommand::GuestAdd { track } => self.lt_enqueue_track(track).await,
        }
    }

    async fn lt_apply_state(self: &std::sync::Arc<Self>, state: listen_protocol::RoomState) {
        let Some(track) = state.current_track else { return };
        let already_loaded = {
            let q = self.queue.lock().await;
            q.items.get(q.current).map(|i| i.video_id == track.id).unwrap_or(false)
        };
        if already_loaded && !self.player.is_idle() {
            let target = state.position_ms as f64 / 1000.0;
            if state.is_playing {
                // Only correct meaningful drift — avoid a re-buffer glitch when we're already synced
                // (e.g. the post-join auto re-sync after the initial compensation nailed it).
                if (self.current_position() - target).abs() > 0.35 {
                    let _ = self.player.seek(target);
                }
                let _ = self.player.play();
            } else {
                if target > 0.5 {
                    let _ = self.player.seek(target);
                }
                let _ = self.player.pause();
            }
            self.lt_mirror_queue(state.queue).await;
        } else {
            self.lt_apply_change_track(track, state.position_ms, state.is_playing, state.queue)
                .await;
        }
    }

    async fn lt_apply_change_track(
        self: &std::sync::Arc<Self>,
        track: Track,
        position_ms: i64,
        playing: bool,
        upcoming: Vec<Track>,
    ) {
        let t0 = std::time::Instant::now();
        let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        {
            let mut q = self.queue.lock().await;
            let mut items = vec![track_to_song(&track)];
            items.extend(upcoming.iter().map(track_to_song));
            q.items = items;
            q.edits.clear();
            q.current = 0;
            q.played_from = 0;
            q.lookahead_loaded = None;
            q.shuffle_orig = None;
            q.radio_seed = None;
            q.source_name = None;
        }
        let data = match self.resolve(&track.id, false).await {
            Ok(d) => d,
            Err(e) => {
                self.emit_error(&track.id, &e.to_string());
                return;
            }
        };
        if self.generation.load(Ordering::SeqCst) != gen {
            return;
        }
        let target_ms =
            if playing { position_ms + t0.elapsed().as_millis() as i64 } else { position_ms };
        let pos = target_ms as f64 / 1000.0;
        let mut options = data.mpv_options.clone();
        if pos > 0.5 {
            options.push(player::starting_at(pos));
        }
        if let Err(e) = self.player.load(
            &data.stream_url,
            &data.headers,
            loudness_gain(data.loudness_db),
            &media_title(&track.title, &track.artist),
            &options,
        ) {
            self.emit_error(&track.id, &e.to_string());
            return;
        }
        let _ = if playing { self.player.play() } else { self.player.pause() };
        if let Some(item) = self.current_item().await {
            self.emit_now_playing(&item, "listen-together");
        }
        if !playing {
            self.emit("playback-state", "paused");
        }
        self.emit_queue().await;
        // The elapsed-compensation above still can't see mpv's own decode/buffer startup. Fire one
        // delayed re-sync so the guest snaps to the host's live position once audio is actually
        // flowing.
        if playing {
            let lt = self.lt.clone();
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
                lt.request_sync().await;
            });
        }
    }

    fn lt_apply_play(&self, position_ms: i64, server_time_ms: i64) {
        let target = if server_time_ms > 0 {
            position_ms + (now_ms() - server_time_ms).max(0)
        } else {
            position_ms
        };
        let cur_ms = (self.current_position() * 1000.0) as i64;
        if (cur_ms - target).abs() > 2000 {
            let _ = self.player.seek(target as f64 / 1000.0);
        }
        let _ = self.player.play();
    }

    fn lt_apply_pause(&self, position_ms: i64) {
        let cur_ms = (self.current_position() * 1000.0) as i64;
        if (cur_ms - position_ms).abs() > 2000 {
            let _ = self.player.seek(position_ms as f64 / 1000.0);
        }
        let _ = self.player.pause();
    }

    async fn lt_broadcast_current_track(&self, position_ms: i64, playing: bool) {
        if !self.lt.is_host().await {
            return;
        }
        let (track, queue) = {
            let q = self.queue.lock().await;
            let Some(cur) = q.items.get(q.current) else { return };
            let track = song_to_track(cur);
            let queue: Vec<Track> =
                q.items.iter().skip(q.current + 1).take(50).map(song_to_track).collect();
            (track, queue)
        };
        let mut p = Playback::new(PlaybackKind::ChangeTrack);
        p.track = Some(track);
        p.position_ms = position_ms;
        p.playing = playing;
        p.queue = Some(queue);
        self.lt.broadcast_playback(p).await;
    }

    async fn lt_host_seed(&self) {
        let position_ms = (self.current_position() * 1000.0) as i64;
        // `is_idle` only says whether a file is loaded — it's still false while paused, so seeding
        // from it would tell guests to play a song the host has paused.
        let playing = self.is_playing.load(Ordering::Relaxed);
        self.lt_broadcast_current_track(position_ms, playing).await;
    }

    pub async fn lt_on_play_state(&self, playing: bool) {
        if !self.lt.is_host().await {
            return;
        }
        let pos_ms = (self.current_position() * 1000.0) as i64;
        let p = if playing {
            let mut p = Playback::at(PlaybackKind::Play, pos_ms);
            p.playing = true;
            p
        } else {
            Playback::at(PlaybackKind::Pause, pos_ms)
        };
        self.lt.broadcast_playback(p).await;
    }

    pub async fn user_seek(&self, position: f64) -> Result<(), String> {
        if self.lt.is_guest().await {
            return Ok(());
        }
        let position = position.max(0.0);
        let sought = self.player.seek(position).map_err(|e| e.to_string());
        if let Err(e) = sought {
            let item = self.current_item().await.filter(|_| self.player.is_idle());
            let Some(item) = item else { return Err(e) };
            *self.pending_seek.lock() = Some((item.video_id, position));
            self.note_position_sample(position);
            return Ok(());
        }
        if self.lt.is_host().await {
            self.lt
                .broadcast_playback(Playback::at(PlaybackKind::Seek, (position * 1000.0) as i64))
                .await;
        }
        Ok(())
    }

    pub async fn toggle_shuffle(self: &std::sync::Arc<Self>) {
        if self.lt.is_guest().await {
            self.emit_guest_hint();
            return;
        }
        {
            let mut q = self.queue.lock().await;
            if q.items.is_empty() {
                return;
            }
            if let Some(orig) = q.shuffle_orig.take() {
                let playing = q.items[q.current].video_id.clone();
                let fallback = q.current;
                let heard: HashSet<String> =
                    q.items[..=q.current].iter().map(|i| i.video_id.clone()).collect();
                let (items, idx) = unshuffled(orig, &heard, &playing, fallback);
                q.items = items;
                q.current = idx;
                q.played_from = idx;
            } else {
                q.shuffle_orig = Some(q.items.clone());
                let current = q.current;
                shuffle_upcoming(&mut q.items, current);
            }
            if q.lookahead_loaded.take().is_some() {
                let _ = self.player.clear_playlist();
            }
        }
        self.emit_queue().await;
        self.persist_queue().await;
        let gen = self.generation.load(Ordering::SeqCst);
        self.prime_lookahead(gen).await;
        self.extend_queue_radio(gen).await;
        self.lt_broadcast_queue().await;
    }

    pub async fn set_stop_after_current(self: &std::sync::Arc<Self>, enabled: bool) {
        self.stop_after_current.store(enabled, Ordering::SeqCst);
        if enabled {
            // Repeat-one would never reach EOF, which makes "stop after" misleading. Treat this
            // explicit user intent as stronger and return repeat to Off.
            let repeat_was_one = {
                let mut q = self.queue.lock().await;
                let was = q.repeat == RepeatMode::One;
                if was {
                    q.repeat = RepeatMode::Off;
                }
                q.lookahead_loaded = None;
                q.lookahead_client = None;
                q.lookahead_gain = None;
                q.lookahead_playback_ping = None;
                was
            };
            if repeat_was_one {
                let _ = self.player.set_loop_file(false);
                self.emit_queue().await;
                self.persist_queue().await;
            }
            if let Err(error) = self.player.clear_playlist() {
                tracing::debug!(%error, "clearing primed lookahead for stop-after-current failed");
            }
        } else {
            let gen = self.generation.load(Ordering::SeqCst);
            self.prime_lookahead(gen).await;
        }
        self.emit("stop-after-current", enabled);
    }

    pub async fn set_repeat(self: &std::sync::Arc<Self>, mode: RepeatMode) {
        if self.lt.is_guest().await {
            self.emit_guest_hint();
            return;
        }
        if mode == RepeatMode::One && self.stop_after_current.swap(false, Ordering::SeqCst) {
            self.emit("stop-after-current", false);
        }
        {
            let mut q = self.queue.lock().await;
            q.repeat = mode;
        }
        let _ = self.player.set_loop_file(mode == RepeatMode::One);
        self.emit_queue().await;
        self.persist_queue().await;
        if !self.stop_after_current.load(Ordering::SeqCst) {
            self.prime_lookahead(self.generation.load(Ordering::SeqCst)).await;
        }
    }

    pub async fn play_next(
        self: &std::sync::Arc<Self>,
        items: Vec<SongItem>,
        from: Option<String>,
    ) {
        self.enqueue(items, true, from, None).await;
    }

    pub async fn add_to_queue(
        self: &std::sync::Arc<Self>,
        items: Vec<SongItem>,
        from: Option<String>,
        continuation: Option<String>,
    ) {
        self.enqueue(items, false, from, continuation).await;
    }

    async fn enqueue(
        self: &std::sync::Arc<Self>,
        items: Vec<SongItem>,
        next: bool,
        from: Option<String>,
        continuation: Option<String>,
    ) {
        if items.is_empty() {
            return;
        }
        if self.lt.is_guest().await {
            for item in items {
                self.lt.suggest(song_to_track(&item)).await;
            }
            return;
        }
        let items = match self.lt.is_host().await {
            false => items,
            true => {
                let by = self.lt.my_username().await.unwrap_or_else(|| "Host".into());
                items
                    .into_iter()
                    .map(|mut i| {
                        i.queued_by = Some(by.clone());
                        i
                    })
                    .collect()
            }
        };
        let block_id = self.insert_queued(items, next, from.clone()).await;
        if let Some(token) = continuation {
            // After `insert_queued`: an add to an empty queue starts playback, which bumps the
            // generation the walk has to match.
            let gen = self.generation.load(Ordering::SeqCst);
            let me = self.clone();
            if let Some(block_id) = block_id {
                tokio::spawn(async move {
                    me.fill_playlist(gen, token, Fill::Queued { from, block_id, next }).await;
                });
            }
        }
    }

    pub async fn lt_enqueue_track(self: &std::sync::Arc<Self>, track: Track) {
        self.insert_queued(vec![track_to_song(&track)], true, None).await;
    }

    async fn insert_queued(
        self: &std::sync::Arc<Self>,
        mut items: Vec<SongItem>,
        next: bool,
        from: Option<String>,
    ) -> Option<u64> {
        if items.is_empty() {
            return None;
        }
        let block_id = Some(NEXT_QUEUE_BLOCK_ID.fetch_add(1, Ordering::Relaxed));
        for item in &mut items {
            item.queued = next;
            item.queued_end = !next;
            item.queued_from = from.clone();
            item.queue_block_id = block_id;
        }
        let dedupe = self.db.get_setting("prevent_duplicates").as_deref() == Some("true");
        let was_empty = {
            let mut q = self.queue.lock().await;
            let was_empty = q.items.is_empty();
            let before = q.items.get(q.current + 1).map(|i| i.video_id.clone());
            let ids: HashSet<&str> = items.iter().map(|i| i.video_id.as_str()).collect();
            let qm = &mut *q;
            let mut removed = dedupe
                && drop_duplicates(&mut qm.items, &mut qm.current, &mut qm.played_from, &ids);
            let cur = qm.current;
            let n = qm.items.len();
            let mut i = 0;
            qm.items.retain(|it| {
                let keep = i <= cur
                    || !((it.queued || it.queued_end) && ids.contains(it.video_id.as_str()));
                i += 1;
                keep
            });
            removed |= qm.items.len() != n;
            if removed {
                if let Some(orig) = qm.shuffle_orig.as_mut() {
                    let kept: HashSet<String> =
                        qm.items.iter().map(|i| i.video_id.clone()).collect();
                    orig.retain(|i| kept.contains(&i.video_id));
                }
            }
            let at = if next { guest_insert_index(&q.items, q.current) } else { enqueue_at(&q) };
            // The snapshot takes the new tracks too, or turning shuffle off would delete them. It
            // takes them in their real order: that's what un-shuffle restores.
            if let Some(orig) = q.shuffle_orig.as_mut() {
                orig.extend(items.iter().cloned());
                if from.is_some() {
                    use rand::seq::SliceRandom;
                    items.shuffle(&mut rand::thread_rng());
                }
            }
            q.items.splice(at..at, items);
            // Drop the primed lookahead when what plays next moved (an append past the tail
            // retargets a primed repeat-all wrap from index 0 to the new item) or when a different
            // song now sits in the primed slot — otherwise the gapless advance plays the wrong one.
            let expected = next_index(q.items.len(), q.current, q.repeat);
            let after = q.items.get(q.current + 1).map(|i| i.video_id.clone());
            if q.lookahead_loaded.is_some()
                && (removed || q.lookahead_loaded != expected || before != after)
            {
                q.lookahead_loaded = None;
                let _ = self.player.clear_playlist();
            }
            was_empty
        };
        if was_empty {
            self.play_index(0).await;
            self.lt_broadcast_queue().await;
            return block_id;
        }
        self.emit_queue().await;
        self.persist_queue().await;
        self.prime_lookahead(self.generation.load(Ordering::SeqCst)).await;
        self.lt_broadcast_queue().await;
        block_id
    }

    pub async fn remove_from_queue(self: &std::sync::Arc<Self>, index: usize) -> bool {
        self.take_from_queue(index, true).await
    }

    async fn take_from_queue(self: &std::sync::Arc<Self>, index: usize, by_hand: bool) -> bool {
        if self.lt.is_guest().await {
            return false;
        }
        let stale_lookahead = {
            let mut q = self.queue.lock().await;
            if index >= q.items.len() || index == q.current {
                return false;
            }
            let after = q.before(index);
            let played = index < q.current;
            let song = q.items.remove(index);
            if by_hand {
                q.edited(Edit::Out(vec![(song, after, played)]));
            }
            if index < q.current {
                q.current -= 1;
                if index < q.played_from {
                    q.played_from -= 1;
                }
            }
            match q.lookahead_loaded {
                Some(i) if i == index => {
                    q.lookahead_loaded = None;
                    let _ = self.player.clear_playlist();
                    true
                }
                Some(i) if i > index => {
                    q.lookahead_loaded = Some(i - 1);
                    false
                }
                _ => false,
            }
        };
        self.emit_queue().await;
        self.persist_queue().await;
        if stale_lookahead {
            self.prime_lookahead(self.generation.load(Ordering::SeqCst)).await;
        }
        self.lt_broadcast_queue().await;
        true
    }

    pub async fn move_in_queue(self: &std::sync::Arc<Self>, from: usize, to: usize) -> bool {
        if self.lt.is_guest().await {
            return false;
        }
        let stale_lookahead = {
            let mut q = self.queue.lock().await;
            let first = q.current + 1;
            if from < first || from >= q.items.len() || to < first || to >= q.items.len() {
                return false;
            }
            if from == to {
                return false;
            }
            let before = q.items.get(first).map(|i| i.video_id.clone());
            let after = q.before(from);
            let item = q.items.remove(from);
            q.edited(Edit::Moved { id: item.video_id.clone(), after });
            q.items.insert(to, item);
            let expected = next_index(q.items.len(), q.current, q.repeat);
            let stale = q.lookahead_loaded.is_some()
                && (q.lookahead_loaded != expected
                    || before != q.items.get(first).map(|i| i.video_id.clone()));
            if stale {
                q.lookahead_loaded = None;
                let _ = self.player.clear_playlist();
            }
            stale
        };
        self.emit_queue().await;
        self.persist_queue().await;
        if stale_lookahead {
            self.prime_lookahead(self.generation.load(Ordering::SeqCst)).await;
        }
        self.lt_broadcast_queue().await;
        true
    }

    pub async fn clear_queued(self: &std::sync::Arc<Self>) -> bool {
        if self.lt.is_guest().await {
            return false;
        }
        {
            let mut q = self.queue.lock().await;
            let cur = q.current;
            let (mut kept, mut out) = (Vec::with_capacity(q.items.len()), Vec::new());
            let mut after: Option<String> = None;
            for (i, item) in std::mem::take(&mut q.items).into_iter().enumerate() {
                let before = after.replace(item.video_id.clone());
                if i <= cur || !(item.queued || item.queued_end) {
                    kept.push(item);
                } else {
                    out.push((item, before, false));
                }
            }
            q.items = kept;
            if out.is_empty() {
                return false;
            }
            q.edited(Edit::Out(out));
            if q.lookahead_loaded.take().is_some() {
                let _ = self.player.clear_playlist();
            }
        }
        self.emit_queue().await;
        self.persist_queue().await;
        self.prime_lookahead(self.generation.load(Ordering::SeqCst)).await;
        self.lt_broadcast_queue().await;
        true
    }

    pub async fn undo_queue(self: &std::sync::Arc<Self>) -> bool {
        if self.lt.is_guest().await {
            return false;
        }
        {
            let mut q = self.queue.lock().await;
            if !q.undo() {
                return false;
            }
            if q.lookahead_loaded.take().is_some() {
                let _ = self.player.clear_playlist();
            }
        }
        self.emit_queue().await;
        self.persist_queue().await;
        self.prime_lookahead(self.generation.load(Ordering::SeqCst)).await;
        self.lt_broadcast_queue().await;
        true
    }

    async fn lt_broadcast_queue(&self) {
        if !self.lt.is_host().await {
            return;
        }
        let queue: Vec<Track> = {
            let q = self.queue.lock().await;
            q.items.iter().skip(q.current + 1).take(50).map(song_to_track).collect()
        };
        let mut p = Playback::new(PlaybackKind::SyncQueue);
        p.queue = Some(queue);
        self.lt.broadcast_playback(p).await;
    }

    async fn lt_mirror_queue(&self, upcoming: Vec<Track>) {
        {
            let mut q = self.queue.lock().await;
            let keep = q.current + 1;
            q.items.truncate(keep);
            q.items.extend(upcoming.iter().map(track_to_song));
        }
        self.emit_queue().await;
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn song_to_track(s: &SongItem) -> Track {
    Track {
        id: s.video_id.clone(),
        title: s.title.clone(),
        artist: s.artists.clone(),
        thumbnail: s.thumbnail.clone(),
        duration_ms: parse_duration_ms(s.duration.as_deref()),
        queued_by: s.queued_by.clone(),
    }
}

fn track_to_song(t: &Track) -> SongItem {
    SongItem {
        video_id: t.id.clone(),
        title: t.title.clone(),
        artists: t.artist.clone(),
        artist_id: None,
        artist_runs: Vec::new(),
        album: None,
        album_id: None,
        duration: if t.duration_ms > 0 { Some(format_duration(t.duration_ms)) } else { None },
        play_count: None,
        thumbnail: t.thumbnail.clone(),
        set_video_id: None,
        added_by: None,
        added_by_avatar: None,
        rating: None,
        queued_by: t.queued_by.clone(),
        queued: false,
        queued_end: false,
        queued_from: None,
        queue_block_id: None,
        autoplay: false,
        is_video: false,
        is_upload: false,
        explicit: false,
    }
}

fn enqueue_at(q: &QueueState) -> usize {
    let mut at = (q.current + 1).min(q.items.len());
    while q.items.get(at).map(|i| i.queued || i.queued_end).unwrap_or(false) {
        at += 1;
    }
    at
}

fn drop_duplicates(
    items: &mut Vec<SongItem>,
    current: &mut usize,
    played_from: &mut usize,
    ids: &HashSet<&str>,
) -> bool {
    let mut removed = false;
    for i in (0..items.len()).rev() {
        if i != *current && ids.contains(items[i].video_id.as_str()) {
            items.remove(i);
            if i < *current {
                *current -= 1;
                if i < *played_from {
                    *played_from -= 1;
                }
            }
            removed = true;
        }
    }
    removed
}

fn guest_insert_index(items: &[SongItem], current: usize) -> usize {
    let mut at = (current + 1).min(items.len());
    while items.get(at).map(|i| i.queued).unwrap_or(false) {
        at += 1;
    }
    at
}

fn is_foreign_track_id(id: &str) -> bool {
    crate::spotify::spotify_track_id(id).is_some()
        || crate::spotify::sc_track_id(id).is_some()
        || crate::spotify::tidal_track_id(id).is_some()
}

fn known_meta(s: &str) -> String {
    let s = s.trim();
    if s.eq_ignore_ascii_case("unknown") || s.eq_ignore_ascii_case("unknown artist") {
        String::new()
    } else {
        s.to_owned()
    }
}

fn primary_artist(artists: &str) -> &str {
    artists
        .split([',', '&', '•'])
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(artists)
}

fn norm_title(s: &str) -> String {
    let base = s.split(['(', '[']).next().unwrap_or(s);
    let base = base.split(" - ").next().unwrap_or(base);
    norm(base)
}

fn norm(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_alphanumeric() { c.to_lowercase().next().unwrap_or(c) } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn loosely_eq(a: &str, b: &str) -> bool {
    !a.is_empty() && !b.is_empty() && (a == b || a.contains(b) || b.contains(a))
}

fn pick_stand_in(
    title: &str,
    artists: &str,
    length_ms: i64,
    hits: Vec<SongItem>,
) -> Option<SongItem> {
    const APART_MS: i64 = 4000;
    let want = norm_title(title);
    let mut good = rank_song_matches(title, artists, hits);
    good.retain(|i| loosely_eq(&norm_title(&i.title), &want));
    let by = norm(primary_artist(artists));
    let theirs = |i: &&SongItem| by.is_empty() || loosely_eq(&norm(&i.artists), &by);
    let long = |i: &&SongItem| {
        let ms = parse_duration_ms(i.duration.as_deref());
        length_ms > 0 && ms > 0 && (ms - length_ms).abs() <= APART_MS
    };
    good.iter().filter(theirs).find(long).or_else(|| good.iter().find(theirs)).cloned()
}

fn crossfade_secs(value: Option<&str>) -> u32 {
    value.and_then(|v| v.parse().ok()).unwrap_or(0).min(12)
}

fn rank_song_matches(title: &str, artists: &str, items: Vec<SongItem>) -> Vec<SongItem> {
    let want_title = norm_title(title);
    let want_artist = norm(primary_artist(artists));
    let mut scored: Vec<(u8, SongItem)> = items
        .into_iter()
        .filter(|i| !i.is_video && !i.video_id.is_empty())
        .map(|i| {
            let t = loosely_eq(&norm_title(&i.title), &want_title);
            let a = loosely_eq(&norm(&i.artists), &want_artist);
            (u8::from(t) * 2 + u8::from(a), i)
        })
        .filter(|(s, _)| *s > 0)
        .collect();
    scored.sort_by_key(|(s, _)| std::cmp::Reverse(*s));
    scored.into_iter().map(|(_, i)| i).collect()
}

fn radio_seed_for(source_id: &str) -> String {
    let id = source_id.strip_prefix("VL").unwrap_or(source_id);
    // A mix id already *is* a radio playlist; wrapping it in another `RDAMPL` asks for a playlist
    // YouTube has never heard of.
    if id.starts_with("RD") {
        id.to_owned()
    } else {
        format!("RDAMPL{id}")
    }
}

fn splice_radio_into(
    q: &mut QueueState,
    items: Vec<SongItem>,
    seed: String,
    title: Option<String>,
) {
    let carried = upcoming_queued(&q.items, q.current);
    q.items.truncate(q.current + 1);
    q.items.extend(carried);
    let mut seen: HashSet<String> = q.items.iter().map(|i| i.video_id.clone()).collect();
    for item in items {
        if seen.insert(item.video_id.clone()) {
            q.items.push(item);
        }
    }
    q.radio_seed = Some(seed);
    q.source_name = title;
    q.radio = true;
    if q.shuffle_orig.is_some() {
        q.shuffle_orig = Some(q.items.clone());
        let cur = q.current;
        shuffle_upcoming(&mut q.items, cur);
    }
}

fn merge_radio(
    items: &mut Vec<SongItem>,
    fresh: Vec<SongItem>,
    mut existing: HashSet<String>,
    cap: usize,
) -> usize {
    let mut added = 0;
    for mut item in fresh {
        if added >= cap {
            break;
        }
        if !existing.insert(item.video_id.clone()) {
            continue;
        }
        item.autoplay = true;
        items.push(item);
        added += 1;
    }
    added
}

fn next_index(len: usize, current: usize, repeat: RepeatMode) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let next = current + 1;
    if next < len {
        Some(next)
    } else if repeat == RepeatMode::All {
        Some(0)
    } else {
        None
    }
}

fn unshuffled(
    orig: Vec<SongItem>,
    heard: &HashSet<String>,
    playing_id: &str,
    fallback: usize,
) -> (Vec<SongItem>, usize) {
    let idx = orig
        .iter()
        .position(|i| i.video_id == playing_id)
        .unwrap_or_else(|| fallback.min(orig.len().saturating_sub(1)));
    let mut items = orig;
    let mut i = 0;
    items.retain(|it| {
        let keep = i <= idx || !heard.contains(&it.video_id);
        i += 1;
        keep
    });
    let tail = items.split_off((idx + 1).min(items.len()));
    let (queued, rest): (Vec<_>, Vec<_>) =
        tail.into_iter().partition(|it| it.queued || it.queued_end);
    items.extend(queued);
    items.extend(rest);
    (items, idx)
}

fn upcoming_queued(items: &[SongItem], current: usize) -> Vec<SongItem> {
    items.iter().skip(current + 1).filter(|i| i.queued || i.queued_end).cloned().collect()
}

fn shuffle_upcoming(items: &mut [SongItem], current: usize) {
    use rand::seq::SliceRandom;
    let mut start = current + 1;
    while items.get(start).map(|i| i.queued || i.queued_end).unwrap_or(false) {
        start += 1;
    }
    let mut i = current + 1;
    while i < start {
        let Some(from) = items[i].queued_from.clone() else {
            i += 1;
            continue;
        };
        let mut end = i + 1;
        while end < start && items[end].queued_from.as_deref() == Some(from.as_str()) {
            end += 1;
        }
        items[i..end].shuffle(&mut rand::thread_rng());
        i = end;
    }
    if start < items.len() {
        items[start..].shuffle(&mut rand::thread_rng());
        items[start..].sort_by_key(|i| i.autoplay);
    }
}

fn append_page(q: &mut QueueState, page: Vec<SongItem>, playing: bool) {
    if let Some(orig) = q.shuffle_orig.as_mut() {
        orig.extend(page.iter().cloned());
    }
    if playing {
        q.items.extend(page);
        if q.shuffle_orig.is_some() {
            let pivot = q.lookahead_loaded.filter(|&i| i > q.current).unwrap_or(q.current);
            shuffle_upcoming(&mut q.items, pivot);
        }
    } else {
        let at = page
            .first()
            .and_then(|item| item.queue_block_id)
            .and_then(|block_id| queued_block_end(q, block_id))
            .unwrap_or_else(|| enqueue_at(q));
        q.items.splice(at..at, page);
    }
}

fn queued_block_end(q: &QueueState, block_id: u64) -> Option<usize> {
    q.items
        .iter()
        .enumerate()
        .skip(q.current + 1)
        .filter(|(_, item)| {
            (item.queued || item.queued_end) && item.queue_block_id == Some(block_id)
        })
        .map(|(index, _)| index + 1)
        .next_back()
}

fn is_mix(source_id: Option<&str>) -> bool {
    source_id.is_some_and(|id| id.strip_prefix("VL").unwrap_or(id).starts_with("RD"))
}

fn shuffle_new_queue(items: &mut [SongItem], start: usize) -> usize {
    if !items.is_empty() {
        items.swap(0, start.min(items.len() - 1));
        shuffle_upcoming(items, 0);
    }
    0
}

fn parse_duration_ms(s: Option<&str>) -> i64 {
    let Some(s) = s else { return 0 };
    let parts: Vec<i64> = s.split(':').filter_map(|p| p.trim().parse().ok()).collect();
    let secs = match parts.as_slice() {
        [s] => *s,
        [m, s] => m * 60 + s,
        [h, m, s] => h * 3600 + m * 60 + s,
        _ => 0,
    };
    secs * 1000
}

fn format_duration(ms: i64) -> String {
    let total = ms / 1000;
    match total / 3600 {
        0 => format!("{}:{:02}", total / 60, total % 60),
        h => format!("{}:{:02}:{:02}", h, (total % 3600) / 60, total % 60),
    }
}

/// Fill a missing item duration from the player response's `lengthSeconds` (e.g. "167") — the
/// exact length of the cut we stream. Never overwrites an existing duration.
fn backfill_metadata(
    item: &mut SongItem,
    length_seconds: Option<&str>,
    author: Option<&str>,
    thumbnail: Option<&str>,
    is_video: Option<bool>,
) {
    if item.duration.is_none() {
        if let Some(secs) = length_seconds.and_then(|s| s.trim().parse::<i64>().ok()) {
            item.duration = Some(format_duration(secs * 1000));
        }
    }
    if item.thumbnail.as_ref().is_none_or(|t| t.trim().is_empty()) {
        if let Some(thumb) = thumbnail.map(str::trim).filter(|s| !s.is_empty()) {
            item.thumbnail = Some(thumb.to_owned());
        }
    }
    // YouTube's own media-type verdict outranks whatever the row was parsed with: a card played
    // from a shelf never carried the flag, an album row keeps it after being swapped to its audio
    // id, and a mirrored or restored row has no flag at all.
    if let Some(is_video) = is_video {
        item.is_video = is_video;
    }
    if let Some(author) = author.map(str::trim).filter(|a| !a.is_empty()) {
        if item.artists.trim().is_empty() || item.artists.contains('•') {
            item.artists = author.to_owned();
            // The per-artist links belong to the string we just replaced; the UI renders them in
            // place of `artists` when they're there, so a stale set would put the bad line back.
            item.artist_runs.clear();
        }
    }
}

pub fn saved_volume(db: &Db) -> i64 {
    let v = db.get_setting("volume").and_then(|s| s.parse().ok());
    v.filter(|v| (0..=100).contains(v)).unwrap_or(100)
}

fn read_personal(db: &Db) -> serde_json::Value {
    db.get_setting(PERSONAL_JSON_KEY)
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}))
}

fn validate_personal_blob(blob: &serde_json::Value) -> Result<String, String> {
    if !blob.is_object() {
        return Err("personal store must be a JSON object".into());
    }
    let json = serde_json::to_string(blob).map_err(|e| e.to_string())?;
    if json.len() > MAX_PERSONAL_BYTES {
        return Err(format!(
            "personal store too large: {} bytes (max {MAX_PERSONAL_BYTES})",
            json.len()
        ));
    }
    Ok(json)
}

fn loudness_gain(loudness_db: Option<f64>) -> Option<f64> {
    let gain = TARGET_LUFS - (loudness_db? - 14.0);
    (gain < -0.05).then(|| gain.max(-24.0))
}

fn media_title(title: &str, artists: &str) -> String {
    match (title.trim(), artists.trim()) {
        ("", "") => "Duskytunes".to_owned(),
        (t, "") => t.to_owned(),
        ("", a) => a.to_owned(),
        (t, a) => format!("{a} – {t}"),
    }
}

/// The per-file mpv options for a Spotify track. librespot writes raw S16LE / 44100 Hz / stereo
/// PCM into a FIFO that mpv can't probe, so the rawaudio demuxer must be told the exact format.
fn spotify_mpv_options() -> Vec<String> {
    vec![
        "demuxer=rawaudio".to_owned(),
        "demuxer-rawaudio-format=s16le".to_owned(),
        "demuxer-rawaudio-rate=44100".to_owned(),
        "demuxer-rawaudio-channels=2".to_owned(),
    ]
}

const TARGET_LUFS: f64 = -7.0;

/// Fingerprint of a queue's track list: what `emit_queue` compares to decide whether the UI
/// already has these rows.
fn queue_fingerprint(items: &[SongItem]) -> u64 {
    let mut hasher = DefaultHasher::new();
    items.len().hash(&mut hasher);
    for item in items {
        item.video_id.hash(&mut hasher);
        item.set_video_id.hash(&mut hasher);
        item.queued.hash(&mut hasher);
        item.queued_end.hash(&mut hasher);
        item.queued_from.hash(&mut hasher);
        item.queued_by.hash(&mut hasher);
        item.autoplay.hash(&mut hasher);
    }
    hasher.finish()
}

fn persist_fingerprint(q: &QueueState) -> u64 {
    let mut hasher = DefaultHasher::new();
    queue_fingerprint(&q.items).hash(&mut hasher);
    q.shuffle_orig.is_some().hash(&mut hasher);
    q.radio_seed.hash(&mut hasher);
    q.source_name.hash(&mut hasher);
    q.radio.hash(&mut hasher);
    hasher.finish()
}

impl AppState {
    fn metadata_client(&self) -> Result<&innertube::YouTubeClient, String> {
        self.clients.get(innertube::METADATA_CLIENT).ok_or_else(|| "metadata client missing".into())
    }

    pub async fn search(&self, query: &str) -> Result<Vec<SongItem>, String> {
        let client = self.metadata_client()?;
        let result = self.it.search_songs(client, query).await.map_err(|e| e.to_string())?;
        Ok(result.items)
    }

    pub async fn search_page(&self, query: &str) -> Result<innertube::SearchResult, String> {
        let client = self.metadata_client()?;
        self.it.search_songs(client, query).await.map_err(|e| e.to_string())
    }

    pub async fn search_page_more(&self, token: &str) -> Result<innertube::SearchResult, String> {
        let client = self.metadata_client()?;
        self.it.search_songs_continuation(client, token).await.map_err(|e| e.to_string())
    }

    pub async fn search_all(&self, query: &str) -> Result<innertube::SearchResults, String> {
        let client = self.metadata_client()?;
        self.it.search_all(client, query).await.map_err(|e| e.to_string())
    }

    pub async fn search_suggestions(&self, input: &str) -> Result<Vec<String>, String> {
        let client = self.metadata_client()?;
        self.it.search_suggestions(client, input).await.map_err(|e| e.to_string())
    }

    pub async fn search_cards(
        &self,
        query: &str,
        category: &str,
    ) -> Result<Vec<innertube::BrowseItem>, String> {
        let client = self.metadata_client()?;
        self.it.search_cards(client, query, category).await.map_err(|e| e.to_string())
    }

    pub async fn search_cards_page(
        &self,
        query: &str,
        category: &str,
    ) -> Result<innertube::SearchCardPage, String> {
        let client = self.metadata_client()?;
        self.it.search_cards_page(client, query, category).await.map_err(|e| e.to_string())
    }

    pub async fn search_cards_more(
        &self,
        token: &str,
    ) -> Result<innertube::SearchCardPage, String> {
        let client = self.metadata_client()?;
        self.it.search_cards_continuation(client, token).await.map_err(|e| e.to_string())
    }

    pub async fn search_all_more(&self, token: &str) -> Result<innertube::SearchResults, String> {
        let client = self.metadata_client()?;
        self.it.search_all_continuation(client, token).await.map_err(|e| e.to_string())
    }

    pub async fn home(&self, params: Option<&str>) -> Result<innertube::HomePage, String> {
        let client = self.metadata_client()?;
        self.it.home(client, params).await.map_err(|e| e.to_string())
    }

    pub async fn home_more(&self, token: &str) -> Result<innertube::HomePage, String> {
        let client = self.metadata_client()?;
        self.it.home_continuation(client, token).await.map_err(|e| e.to_string())
    }

    pub async fn library_albums(&self) -> Result<Vec<innertube::BrowseItem>, String> {
        if !self.it.is_logged_in() {
            return Ok(Vec::new());
        }
        let client = self.metadata_client()?;
        self.it.library_albums(client).await.map_err(|e| e.to_string())
    }

    pub async fn library_artists(&self) -> Result<Vec<innertube::BrowseItem>, String> {
        if !self.it.is_logged_in() {
            return Ok(Vec::new());
        }
        let client = self.metadata_client()?;
        self.it.library_artists(client).await.map_err(|e| e.to_string())
    }

    pub async fn playlist_more(
        &self,
        token: &str,
    ) -> Result<innertube::PlaylistContinuation, String> {
        let client = self.metadata_client()?;
        self.it.playlist_continuation(client, token).await.map_err(|e| e.to_string())
    }

    pub async fn album(&self, id: &str) -> Result<innertube::AlbumPage, String> {
        if let Some(key) = id.strip_prefix(crate::local::ALBUM_PREFIX) {
            return Ok(crate::local::album_page(&self.db, key));
        }
        if let Some(name) = id.strip_prefix(crate::local::ARTIST_PREFIX) {
            return Ok(crate::local::artist_page(&self.db, name));
        }
        let client = self.metadata_client()?;
        self.it.album(client, id).await.map_err(|e| e.to_string())
    }

    pub async fn artist(&self, id: &str) -> Result<innertube::ArtistPage, String> {
        let client = self.metadata_client()?;
        self.it.artist(client, id).await.map_err(|e| e.to_string())
    }

    pub async fn browse_grid(
        &self,
        id: &str,
        params: Option<&str>,
    ) -> Result<Vec<innertube::BrowseItem>, String> {
        let client = self.metadata_client()?;
        self.it.browse_grid(client, id, params).await.map_err(|e| e.to_string())
    }

    pub fn set_volume(&self, volume: i64) -> Result<(), String> {
        if !(0..=100).contains(&volume) {
            return Err("Volume must be between 0 and 100.".into());
        }
        self.player.set_volume(volume).map_err(|e| e.to_string())?;
        self.emit("volume", volume);
        Ok(())
    }

    pub fn set_playback_params(&self, speed: f64, semitones: i32) -> Result<(), String> {
        self.set_audio_fx(AudioFx { speed, semitones, ..self.audio_fx() })
    }

    pub fn audio_fx(&self) -> AudioFx {
        *self.audio_fx.read()
    }

    pub fn set_audio_fx(&self, fx: AudioFx) -> Result<(), String> {
        validate_audio_fx(&fx)?;
        self.player.set_fx(&fx).map_err(|e| e.to_string())?;
        *self.audio_fx.write() = fx;
        if let Ok(serialized) = serde_json::to_string(&fx) {
            self.db.set_setting(AUDIO_FX_SETTING_KEY, &serialized);
        }
        self.emit("audio-fx", fx);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        append_page, backfill_metadata, drop_duplicates, enqueue_at, format_duration,
        guest_insert_index, is_mix, loudness_gain, merge_radio, next_index, parse_duration_ms,
        persist_fingerprint, queue_fingerprint, radio_seed_for, read_personal, resolve_backoff,
        should_clear_retry_guard, shuffle_new_queue, shuffle_upcoming, splice_radio_into,
        spotify_mpv_options, spotify_retry_is_current, unshuffled, upcoming_queued,
        validate_personal_blob, NetworkRetryBudget, QueueState, RepeatMode, PERSONAL_JSON_KEY,
        RESOLVE_FAILURE_CAP,
    };
    use crate::db::Db;

    #[test]
    fn resolve_backoff_grows_then_caps() {
        use std::time::Duration;
        assert_eq!(resolve_backoff(1), Duration::from_secs(1));
        assert_eq!(resolve_backoff(2), Duration::from_secs(2));
        assert_eq!(resolve_backoff(3), Duration::from_secs(4));
        assert_eq!(resolve_backoff(4), Duration::from_secs(8));
        assert_eq!(resolve_backoff(RESOLVE_FAILURE_CAP + 10), Duration::from_secs(8));
    }

    #[test]
    fn audio_fx_persistence_round_trip_and_invalid_fallback() {
        use super::{read_saved_audio_fx, AUDIO_FX_SETTING_KEY};
        let db = Db::open(std::path::Path::new(":memory:")).unwrap();
        let mut fx = player::AudioFx::default();
        fx.eq.enabled = true;
        fx.eq.bands[10].gain = 8.5;
        fx.eq.bands[10].q = 1.6;
        fx.eq.bands[10].frequency = 1150.0;
        db.set_setting(AUDIO_FX_SETTING_KEY, &serde_json::to_string(&fx).unwrap());
        assert_eq!(read_saved_audio_fx(&db), fx);

        db.set_setting(AUDIO_FX_SETTING_KEY, "not json");
        assert_eq!(read_saved_audio_fx(&db), player::AudioFx::default());

        fx.eq.bands[10].gain = 30.0;
        db.set_setting(AUDIO_FX_SETTING_KEY, &serde_json::to_string(&fx).unwrap());
        assert_eq!(read_saved_audio_fx(&db), player::AudioFx::default());
    }

    #[test]
    fn personal_round_trips_and_rejects_bad_blobs() {
        let db = Db::open(std::path::Path::new(":memory:")).unwrap();
        assert_eq!(read_personal(&db), serde_json::json!({}));
        let blob = serde_json::json!({
            "picks": [{ "id": "VL123", "kind": "playlist", "title": "Mix", "lastUsedAt": 42 }],
            "pins": ["VL123"],
            "recent": { "VL123": { "id": "VL123", "kind": "playlist", "at": 99 } },
            "home": { "order": ["@recent", "@familiar"], "hidden": [], "seen": ["Listen again"] }
        });
        db.set_setting(PERSONAL_JSON_KEY, &validate_personal_blob(&blob).unwrap());
        assert_eq!(read_personal(&db), blob);
        assert!(validate_personal_blob(&serde_json::json!([1, 2, 3])).is_err());
        assert!(validate_personal_blob(&serde_json::json!("nope")).is_err());
        assert!(validate_personal_blob(&serde_json::json!(7)).is_err());
        // Over a MiB is refused so a corrupt client can't wedge the store.
        let huge = serde_json::json!({ "x": "y".repeat(1024 * 1024) });
        assert!(validate_personal_blob(&huge).is_err());
        db.set_setting(PERSONAL_JSON_KEY, "[1,2,3]");
        assert_eq!(read_personal(&db), serde_json::json!({}));
        db.set_setting(PERSONAL_JSON_KEY, "not json at all");
        assert_eq!(read_personal(&db), serde_json::json!({}));
    }

    #[test]
    fn queue_fingerprint_tracks_the_rows_not_their_metadata() {
        let row = |id: &str| innertube::SongItem { video_id: id.into(), ..Default::default() };
        let a = vec![row("a"), row("b"), row("c")];
        assert_eq!(queue_fingerprint(&a), queue_fingerprint(&[row("a"), row("b"), row("c")]));
        assert_ne!(queue_fingerprint(&a), queue_fingerprint(&[row("a"), row("c"), row("b")]));
        assert_ne!(queue_fingerprint(&a), queue_fingerprint(&[row("a"), row("b")]));
        assert_ne!(
            queue_fingerprint(&a),
            queue_fingerprint(&[row("a"), row("b"), row("c"), row("d")])
        );
        let mut patched = a.clone();
        patched[0].duration = Some("3:11".into());
        assert_eq!(queue_fingerprint(&a), queue_fingerprint(&patched));
        assert_ne!(
            queue_fingerprint(&a).to_string(),
            queue_fingerprint(&[row("a"), row("b")]).to_string()
        );
    }

    #[test]
    fn queue_fingerprint_distinguishes_same_video_id_rows_by_queue_metadata() {
        let row = |queued_from: Option<&str>| innertube::SongItem {
            video_id: "x".into(),
            queued_from: queued_from.map(Into::into),
            ..Default::default()
        };
        let a = vec![row(Some("Chill Mix")), row(None)];
        let b = vec![row(None), row(Some("Chill Mix"))];
        assert_ne!(queue_fingerprint(&a), queue_fingerprint(&b));

        let row2 = |set_video_id: Option<&str>| innertube::SongItem {
            video_id: "x".into(),
            set_video_id: set_video_id.map(Into::into),
            ..Default::default()
        };
        let c = vec![row2(Some("1")), row2(Some("2"))];
        let d = vec![row2(Some("2")), row2(Some("1"))];
        assert_ne!(queue_fingerprint(&c), queue_fingerprint(&d));
    }

    #[test]
    fn persist_fingerprint_changes_when_shuffle_toggles_with_identical_items() {
        let mut q = QueueState {
            items: vec![innertube::SongItem { video_id: "a".into(), ..Default::default() }],
            ..QueueState::default()
        };
        let off = persist_fingerprint(&q);
        q.shuffle_orig = Some(q.items.clone());
        let on = persist_fingerprint(&q);
        assert_ne!(off, on);
    }

    #[test]
    fn durations_round_trip_past_an_hour() {
        assert_eq!(format_duration(191_000), "3:11");
        assert_eq!(format_duration(5_468_000), "1:31:08");
        assert_eq!(parse_duration_ms(Some("1:31:08")), 5_468_000);
        assert_eq!(parse_duration_ms(Some("3:11")), 191_000);
    }
    use std::collections::HashSet;

    fn song(id: &str, by: Option<&str>) -> innertube::SongItem {
        innertube::SongItem {
            video_id: id.into(),
            title: id.into(),
            artists: String::new(),
            artist_id: None,
            artist_runs: Vec::new(),
            album: None,
            album_id: None,
            duration: None,
            play_count: None,
            thumbnail: None,
            set_video_id: None,
            added_by: None,
            added_by_avatar: None,
            rating: None,
            queued: by.is_some(),
            queued_end: false,
            queued_from: None,
            queue_block_id: None,
            queued_by: by.map(Into::into),
            autoplay: false,
            is_video: false,
            is_upload: false,
            explicit: false,
        }
    }

    #[test]
    fn player_response_repairs_a_missing_or_bogus_artist() {
        let with = |artists: &str, runs: Vec<&str>| innertube::SongItem {
            artists: artists.into(),
            artist_runs: runs
                .into_iter()
                .map(|t| innertube::models::metadata::ArtistRun {
                    text: t.into(),
                    id: Some("UCstale".into()),
                })
                .collect(),
            ..song("v", None)
        };

        let mut it = with("", vec![]);
        backfill_metadata(&mut it, None, Some("Delara"), None, None);
        assert_eq!(it.artists, "Delara");

        for bogus in [
            "Miley Cyrus • Plastic Hearts • 2020",
            "late night slow • 29M views",
            "Song • Dua Lipa",
        ] {
            let mut it = with(bogus, vec![bogus]);
            backfill_metadata(&mut it, None, Some("Dua Lipa"), None, None);
            assert_eq!(it.artists, "Dua Lipa", "{bogus} should have been replaced");
            assert!(it.artist_runs.is_empty(), "{bogus}: stale links must not survive the swap");
        }

        let mut it = with("Nicki Minaj, Ice Spice & Aqua", vec!["Nicki Minaj", " & ", "Aqua"]);
        backfill_metadata(&mut it, None, Some("Nicki Minaj"), None, None);
        assert_eq!(it.artists, "Nicki Minaj, Ice Spice & Aqua");
        assert_eq!(it.artist_runs.len(), 3);

        for author in [None, Some(""), Some("   ")] {
            let mut it = with("", vec![]);
            backfill_metadata(&mut it, None, author, None, None);
            assert_eq!(it.artists, "");
        }
    }

    #[test]
    fn player_response_fills_only_a_missing_duration() {
        let mut it = song("v", None);
        backfill_metadata(&mut it, Some("191"), None, None, None);
        assert_eq!(it.duration.as_deref(), Some("3:11"));
        let mut it = innertube::SongItem { duration: Some("3:02".into()), ..song("v", None) };
        backfill_metadata(&mut it, Some("191"), None, None, None);
        assert_eq!(it.duration.as_deref(), Some("3:02"));
        let mut it = song("v", None);
        backfill_metadata(&mut it, Some("not-a-number"), None, None, None);
        assert_eq!(it.duration, None);
    }

    #[test]
    fn player_response_fills_only_a_missing_thumbnail() {
        let mut it = song("v", None);
        backfill_metadata(&mut it, None, None, Some("https://img.test/art.jpg"), None);
        assert_eq!(it.thumbnail.as_deref(), Some("https://img.test/art.jpg"));
        let mut it = innertube::SongItem {
            thumbnail: Some("https://existing.test/art.jpg".into()),
            ..song("v", None)
        };
        backfill_metadata(&mut it, None, None, Some("https://img.test/art.jpg"), None);
        assert_eq!(it.thumbnail.as_deref(), Some("https://existing.test/art.jpg"));
        let mut it = song("v", None);
        backfill_metadata(&mut it, None, None, Some("   "), None);
        assert_eq!(it.thumbnail, None);
    }

    #[test]
    fn player_response_settles_whether_the_track_is_a_video() {
        let mut it = song("v", None);
        backfill_metadata(&mut it, None, None, None, Some(true));
        assert!(it.is_video);
        backfill_metadata(&mut it, None, None, None, Some(false));
        assert!(!it.is_video);
        it.is_video = true;
        backfill_metadata(&mut it, None, None, None, None);
        assert!(it.is_video);
    }

    #[test]
    fn guest_adds_stack_fifo_after_current() {
        let solo = |id: &str| innertube::SongItem { queued: true, ..song(id, None) };
        let items = vec![song("a", None), song("b", None), song("c", None)];
        assert_eq!(guest_insert_index(&items, 0), 1);
        let items = vec![song("a", None), song("g1", Some("kim")), song("b", None)];
        assert_eq!(guest_insert_index(&items, 0), 2);
        let items = vec![song("a", None), solo("s1"), song("b", None)];
        assert_eq!(guest_insert_index(&items, 0), 2);
        let items = vec![song("a", None)];
        assert_eq!(guest_insert_index(&items, 0), 1);
        assert_eq!(guest_insert_index(&[], 0), 0);
    }

    #[test]
    fn radio_replaces_the_tail_but_keeps_history_and_manual_adds() {
        let ids = |items: &[innertube::SongItem]| {
            items.iter().map(|i| i.video_id.clone()).collect::<Vec<_>>()
        };
        let mut q = QueueState {
            items: vec![
                song("done", None),
                song("now", None),
                song("mine", Some("me")),
                song("old1", None),
                song("old2", None),
            ],
            current: 1,
            ..QueueState::default()
        };
        let page = vec![
            song("now", None),
            song("r1", None),
            song("done", None),
            song("mine", None),
            song("old1", None),
        ];
        splice_radio_into(&mut q, page, "RDAMVMnow".into(), Some("Now Radio".into()));

        assert_eq!(ids(&q.items), ["done", "now", "mine", "r1", "old1"]);
        assert_eq!(q.current, 1);
        assert_eq!(q.radio_seed.as_deref(), Some("RDAMVMnow"));
        assert_eq!(q.source_name.as_deref(), Some("Now Radio"));
        assert!(q.items.iter().all(|i| !i.autoplay));
    }

    #[test]
    fn radio_started_under_shuffle_stays_shuffled_and_restorable() {
        let mut items = vec![song("now", None)];
        let mut q = QueueState {
            shuffle_orig: Some(items.clone()),
            items: std::mem::take(&mut items),
            current: 0,
            ..QueueState::default()
        };
        let page: Vec<_> = (0..50).map(|i| song(&format!("r{i}"), None)).collect();
        splice_radio_into(&mut q, page, "RDAMVMnow".into(), None);

        assert_eq!(q.items[0].video_id, "now");
        let orig = q.shuffle_orig.as_ref().unwrap();
        assert_eq!(orig.len(), 51);
        let mut a: Vec<_> = orig.iter().map(|i| i.video_id.clone()).collect();
        let mut b: Vec<_> = q.items.iter().map(|i| i.video_id.clone()).collect();
        a.sort();
        b.sort();
        assert_eq!(a, b);
    }

    #[test]
    fn next_index_wraps_only_on_repeat_all() {
        assert_eq!(next_index(3, 2, RepeatMode::Off), None);
        assert_eq!(next_index(3, 2, RepeatMode::All), Some(0));
        assert_eq!(next_index(3, 2, RepeatMode::One), None);
        assert_eq!(next_index(3, 0, RepeatMode::Off), Some(1));
        assert_eq!(next_index(0, 0, RepeatMode::All), None);
        assert_eq!(next_index(1, 0, RepeatMode::All), Some(0));
    }

    #[test]
    fn appended_page_mixes_into_the_tail_but_leaves_the_primed_slot() {
        let ids = |items: &[innertube::SongItem]| {
            items.iter().map(|i| i.video_id.clone()).collect::<Vec<_>>()
        };
        let page = || (0..100).map(|i| song(&format!("p{i}"), None)).collect::<Vec<_>>();
        let mut tail_positions = Vec::new();

        for _ in 0..20 {
            let items = vec![song("a", None), song("b", None), song("c", None)];
            let mut q = QueueState {
                shuffle_orig: Some(items.clone()),
                items,
                current: 0,
                lookahead_loaded: Some(1),
                ..QueueState::default()
            };
            append_page(&mut q, page(), true);

            assert_eq!(q.items.len(), 103);
            assert_eq!(q.items[0].video_id, "a");
            assert_eq!(q.items[1].video_id, "b");
            assert_eq!(ids(q.shuffle_orig.as_ref().unwrap()).len(), 103);
            assert_eq!(ids(q.shuffle_orig.as_ref().unwrap())[..3], ["a", "b", "c"]);
            let mut sorted = ids(&q.items);
            sorted.sort();
            let mut expected = ids(q.shuffle_orig.as_ref().unwrap());
            expected.sort();
            assert_eq!(sorted, expected);

            tail_positions.push(q.items.iter().position(|i| i.video_id == "c").unwrap());
        }
        assert!(tail_positions.iter().any(|&p| p != 2), "page was appended, not mixed in");
    }

    #[test]
    fn appended_page_keeps_order_when_shuffle_is_off() {
        let mut q = QueueState {
            items: vec![song("a", None), song("b", None)],
            current: 0,
            ..QueueState::default()
        };
        append_page(&mut q, vec![song("c", None), song("d", None)], true);
        let ids: Vec<_> = q.items.iter().map(|i| i.video_id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "c", "d"]);
        assert!(q.shuffle_orig.is_none());
    }

    #[test]
    fn appended_page_joins_the_add_to_queue_block_it_belongs_to() {
        let added = |id: &str| innertube::SongItem { queued_end: true, ..song(id, None) };
        let items = vec![song("a", None), added("x1"), song("b", None)];
        let mut q = QueueState {
            shuffle_orig: Some(items.clone()),
            items,
            current: 0,
            ..QueueState::default()
        };
        append_page(&mut q, vec![added("x2"), added("x3")], false);
        let ids: Vec<_> = q.items.iter().map(|i| i.video_id.as_str()).collect();
        assert_eq!(ids, ["a", "x1", "x2", "x3", "b"]);
        assert_eq!(q.shuffle_orig.as_ref().unwrap().len(), 5);
    }

    #[test]
    fn appended_page_stays_with_the_exact_add_to_queue_insertion() {
        let added = |id: &str, block_id| innertube::SongItem {
            queued_end: true,
            queued_from: Some("Same playlist".into()),
            queue_block_id: Some(block_id),
            ..song(id, None)
        };
        let items = vec![song("playing", None), added("first-1", 1), added("second-1", 2)];
        let mut q = QueueState { items, current: 0, ..QueueState::default() };
        append_page(&mut q, vec![added("first-2", 1)], false);
        let ids: Vec<_> = q.items.iter().map(|item| item.video_id.as_str()).collect();
        assert_eq!(ids, ["playing", "first-1", "first-2", "second-1"]);
    }

    #[test]
    fn network_retry_budget_resets_for_the_next_queue_item() {
        let mut budget = NetworkRetryBudget::default();
        for _ in 0..3 {
            assert!(budget.take());
        }
        assert!(!budget.take());
        budget.reset();
        assert!(budget.take());
    }

    #[test]
    fn spotify_retry_requires_the_original_generation() {
        assert!(spotify_retry_is_current(8, 8, Some("spotify:track:a"), "spotify:track:a"));
        assert!(!spotify_retry_is_current(9, 8, Some("spotify:track:a"), "spotify:track:a"));
        assert!(!spotify_retry_is_current(8, 8, Some("spotify:track:b"), "spotify:track:a"));
    }

    #[test]
    fn position_does_not_clear_retry_guard_during_spotify_retry() {
        assert!(!should_clear_retry_guard(4.0, Some(8), 8));
        assert!(should_clear_retry_guard(4.0, None, 8));
        assert!(should_clear_retry_guard(4.0, Some(7), 8));
        assert!(!should_clear_retry_guard(2.9, None, 8));
    }

    #[test]
    fn the_played_run_follows_the_pointer_backwards_only() {
        let mut q = QueueState {
            items: vec![song("a", None), song("b", None), song("c", None), song("d", None)],
            current: 1,
            played_from: 1,
            ..QueueState::default()
        };
        q.seek_to(3);
        assert_eq!((q.played_from, q.current), (1, 3));
        q.seek_to(0);
        assert_eq!((q.played_from, q.current), (0, 0));
    }

    #[test]
    fn dropping_a_duplicate_before_the_current_track_moves_the_current_index() {
        let mut items =
            vec![song("dup", None), song("a", None), song("b", None), song("dup", None)];
        let mut current = 1;
        let mut played_from = 0;
        let ids = HashSet::from(["dup"]);
        assert!(drop_duplicates(&mut items, &mut current, &mut played_from, &ids));

        let left: Vec<_> = items.iter().map(|i| i.video_id.as_str()).collect();
        assert_eq!(left, ["a", "b"]);
        assert_eq!(current, 0);
        assert_eq!(played_from, 0);
        assert_eq!(guest_insert_index(&items, current), 1);

        let mut items = vec![song("a", None), song("b", None)];
        let mut current = 0;
        let mut played_from = 0;
        assert!(!drop_duplicates(
            &mut items,
            &mut current,
            &mut played_from,
            &HashSet::from(["a"])
        ));
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn only_an_end_long_before_the_end_is_a_broken_stream() {
        use super::too_early;
        assert!(too_early(40.0, 200.0));
        assert!(!too_early(197.0, 200.0) && !too_early(12.0, 20.0));
        assert!(!too_early(500.0, 0.0));
    }

    #[test]
    fn queue_changes_can_be_taken_back() {
        use super::Edit;
        let ids = |q: &QueueState| {
            q.items.iter().map(|s| s.video_id.clone()).collect::<Vec<_>>().concat()
        };
        let of = |ids: &str, current| QueueState {
            items: ids.chars().map(|c| song(&c.to_string(), None)).collect(),
            current,
            ..QueueState::default()
        };
        let some = |s: &str| Some(s.to_string());

        let mut q = of("abde", 1);
        assert!(!q.undo());
        q.edited(Edit::Out(vec![(song("c", None), some("b"), false)]));
        assert!(q.undo());
        assert_eq!(ids(&q), "abcde");

        let mut q = of("abde", 2);
        q.edited(Edit::Out(vec![(song("c", None), some("b"), false)]));
        assert!(q.undo());
        assert_eq!((ids(&q).as_str(), q.current), ("abdce", 2));

        let mut q = QueueState { played_from: 1, ..of("bcd", 1) };
        q.edited(Edit::Out(vec![(song("a", None), None, true)]));
        assert!(q.undo());
        assert_eq!((ids(&q).as_str(), q.current, q.played_from), ("abcd", 2, 2));

        let mut q = of("ad", 0);
        let out = vec![(song("b", None), some("a"), false), (song("c", None), some("b"), false)];
        q.edited(Edit::Out(out));
        assert!(q.undo());
        assert_eq!(ids(&q), "abcd");

        let mut q = of("acdb", 0);
        q.edited(Edit::Moved { id: "b".into(), after: some("a") });
        assert!(q.undo());
        assert_eq!(ids(&q), "abcd");
        q.edited(Edit::Moved { id: "gone".into(), after: some("a") });
        assert!(!q.undo());
        assert_eq!(ids(&q), "abcd");
    }

    #[test]
    fn add_to_queue_goes_behind_the_manual_block_but_ahead_of_the_context() {
        let queued = |id: &str| innertube::SongItem { queued: true, ..song(id, None) };
        let added = |id: &str| innertube::SongItem { queued_end: true, ..song(id, None) };

        let q = QueueState {
            items: vec![song("a", None), song("b", None), song("c", None)],
            current: 0,
            ..QueueState::default()
        };
        assert_eq!(enqueue_at(&q), 1);

        let q = QueueState {
            items: vec![song("a", None), queued("mine"), added("x1"), song("b", None)],
            current: 0,
            ..QueueState::default()
        };
        assert_eq!(enqueue_at(&q), 3);

        let q = QueueState {
            items: vec![song("r1", None), song("r2", None), song("r3", None)],
            current: 0,
            radio: true,
            ..QueueState::default()
        };
        assert_eq!(enqueue_at(&q), 1);

        let q = QueueState { items: vec![song("a", None)], current: 0, ..QueueState::default() };
        assert_eq!(enqueue_at(&q), 1);
    }

    #[test]
    fn mixes_are_not_walked() {
        assert!(is_mix(Some("VLRDCLAK5uy_abc")));
        assert!(is_mix(Some("RDAMVMxyz")));
        assert!(!is_mix(Some("VLPL123")));
        assert!(!is_mix(Some("VLOLAK5uy_abc")));
        assert!(!is_mix(None));
    }

    #[test]
    fn unshuffle_restores_order_and_current() {
        let orig = vec![song("a", None), song("b", None), song("c", None), song("d", None)];
        let heard = |ids: &[&str]| ids.iter().map(|s| (*s).to_owned()).collect::<HashSet<String>>();
        let ids = |items: &[innertube::SongItem]| {
            items.iter().map(|i| i.video_id.clone()).collect::<Vec<_>>()
        };
        let (items, idx) = unshuffled(orig.clone(), &heard(&["c"]), "c", 9);
        assert_eq!(ids(&items), ["a", "b", "c", "d"]);
        assert_eq!(idx, 2);
        let (items, idx) = unshuffled(orig.clone(), &heard(&["a", "b", "c", "d"]), "c", 9);
        assert_eq!(ids(&items), ["a", "b", "c"]);
        assert_eq!(idx, 2);
        let (items, idx) = unshuffled(orig.clone(), &heard(&["a", "c"]), "a", 9);
        assert_eq!(ids(&items), ["a", "b", "d"]);
        assert_eq!(idx, 0);
        let (_, idx) = unshuffled(orig, &HashSet::new(), "zz", 9);
        assert_eq!(idx, 3);

        let with_adds = vec![
            song("a", None),
            song("b", None),
            song("c", None),
            innertube::SongItem { queued: true, ..song("mine1", None) },
            innertube::SongItem { queued: true, ..song("mine2", None) },
        ];
        let (items, idx) = unshuffled(with_adds, &heard(&["a"]), "a", 9);
        assert_eq!(ids(&items), ["a", "mine1", "mine2", "b", "c"]);
        assert_eq!(idx, 0);
    }

    #[test]
    fn play_collection_defaults_to_sequential_unless_explicitly_shuffled() {
        let resolve =
            |shuffle: Option<bool>, start: Option<usize>, was_shuffled: bool| match shuffle {
                Some(true) => true,
                Some(false) => false,
                None => {
                    if start.is_some() {
                        was_shuffled
                    } else {
                        false
                    }
                }
            };
        assert!(!resolve(Some(false), None, true));
        assert!(!resolve(None, None, true));
        assert!(!resolve(Some(false), None, false));
        assert!(resolve(Some(true), None, false));
        assert!(resolve(Some(true), None, true));
        assert!(resolve(None, Some(2), true));
        assert!(!resolve(None, Some(2), false));
    }

    #[test]
    fn shuffle_preserves_prefix_and_multiset() {
        let ids: Vec<String> = (0..10).map(|i| format!("t{i}")).collect();
        let mut items: Vec<_> = ids.iter().map(|id| song(id, None)).collect();
        shuffle_upcoming(&mut items, 2);
        for (i, id) in ids.iter().take(3).enumerate() {
            assert_eq!(&items[i].video_id, id);
        }
        let mut got: Vec<_> = items.iter().map(|i| i.video_id.clone()).collect();
        got.sort();
        let mut want = ids;
        want.sort();
        assert_eq!(got, want);
    }

    #[test]
    fn new_queue_shuffle_plays_clicked_track_first() {
        let ids: Vec<String> = (0..10).map(|i| format!("t{i}")).collect();
        let mut items: Vec<_> = ids.iter().map(|id| song(id, None)).collect();
        let cur = shuffle_new_queue(&mut items, 7);
        assert_eq!(cur, 0);
        assert_eq!(items[0].video_id, "t7");
        let mut got: Vec<_> = items.iter().map(|i| i.video_id.clone()).collect();
        got.sort();
        let mut want = ids;
        want.sort();
        assert_eq!(got, want);
        let mut empty: Vec<innertube::SongItem> = vec![];
        assert_eq!(shuffle_new_queue(&mut empty, 3), 0);
        let mut one = vec![song("only", None)];
        assert_eq!(shuffle_new_queue(&mut one, 5), 0);
        assert_eq!(one[0].video_id, "only");
    }

    #[test]
    fn manual_adds_survive_context_switch() {
        let solo = |id: &str| innertube::SongItem { queued: true, ..song(id, None) };
        let items = vec![solo("q0"), song("b", None), solo("q1"), song("c", None), solo("q2")];
        let carried = upcoming_queued(&items, 1);
        let ids: Vec<_> = carried.iter().map(|i| i.video_id.as_str()).collect();
        assert_eq!(ids, ["q1", "q2"]);
        assert!(upcoming_queued(&[song("a", None)], 0).is_empty());
    }

    #[test]
    fn shuffle_leaves_manual_queue_block_in_place() {
        let solo = |id: &str| innertube::SongItem { queued: true, ..song(id, None) };
        let mut items = vec![song("now", None), solo("q1"), solo("q2")];
        items.extend((0..8).map(|i| song(&format!("t{i}"), None)));
        shuffle_upcoming(&mut items, 0);
        assert_eq!(items[1].video_id, "q1");
        assert_eq!(items[2].video_id, "q2");
        assert_eq!(items.len(), 11);
    }

    #[test]
    fn shuffle_randomizes_a_play_next_album_but_not_loose_adds() {
        let solo = |id: &str| innertube::SongItem { queued: true, ..song(id, None) };
        let from = |id: &str, name: &str| innertube::SongItem {
            queued: true,
            queued_from: Some(name.into()),
            ..song(id, None)
        };
        let mut moved = false;
        for _ in 0..20 {
            let mut items = vec![song("now", None), solo("q1"), solo("q2")];
            items.extend((0..12).map(|i| from(&format!("a{i}"), "Album")));
            items.extend((0..4).map(|i| song(&format!("t{i}"), None)));
            shuffle_upcoming(&mut items, 0);
            assert_eq!(items[1].video_id, "q1");
            assert_eq!(items[2].video_id, "q2");
            let block: Vec<_> = items[3..15].iter().map(|i| i.video_id.clone()).collect();
            assert!(block.iter().all(|id| id.starts_with('a')), "the block kept its place");
            moved |= block != (0..12).map(|i| format!("a{i}")).collect::<Vec<_>>();
            let mut sorted = block;
            sorted.sort();
            sorted.dedup();
            assert_eq!(sorted.len(), 12, "nothing lost or duplicated");
        }
        assert!(moved, "the album block was never shuffled");
    }

    #[test]
    fn shuffle_keeps_autoplay_after_queue_tracks() {
        let auto = |id: &str| innertube::SongItem { autoplay: true, ..song(id, None) };
        let mut items = vec![song("now", None)];
        items.extend((0..4).map(|i| song(&format!("p{i}"), None)));
        items.extend((0..4).map(|i| auto(&format!("a{i}"))));
        shuffle_upcoming(&mut items, 0);
        let flags: Vec<bool> = items[1..].iter().map(|i| i.autoplay).collect();
        assert_eq!(flags, [false, false, false, false, true, true, true, true]);
        assert_eq!(items.len(), 9);
    }

    #[test]
    fn radio_seed_from_source() {
        assert_eq!(radio_seed_for("VLRDCLAK5uy_x"), "RDCLAK5uy_x");
        assert_eq!(radio_seed_for("VLPL123"), "RDAMPLPL123");
        assert_eq!(radio_seed_for("OLAK5uy_x"), "RDAMPLOLAK5uy_x");
    }

    #[test]
    fn autoplay_merge_dedupes_and_caps() {
        let mut items = vec![song("a", None), song("b", None)];
        let existing: std::collections::HashSet<String> =
            items.iter().map(|i| i.video_id.clone()).collect();
        let fresh = vec![
            song("a", None),
            song("c", None),
            song("c", None),
            song("d", None),
            song("e", None),
        ];
        let added = merge_radio(&mut items, fresh, existing.clone(), 2);
        assert_eq!(added, 2);
        let ids: Vec<_> = items.iter().map(|i| i.video_id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "c", "d"]);
        assert!(items[2].autoplay && items[3].autoplay);
        assert!(!items[0].autoplay && !items[1].autoplay);
        assert_eq!(merge_radio(&mut items.clone(), vec![song("a", None)], existing, 20), 0);
    }

    #[test]
    fn loudness_gain_attenuates_only_above_the_target() {
        assert_eq!(loudness_gain(Some(7.77)).map(|g| (g * 100.0).round()), Some(-77.0));
        for l in [7.0, 6.85, 6.35, 0.11, -5.0] {
            assert_eq!(loudness_gain(Some(l)), None, "loudnessDb {l} should not attenuate");
        }
        assert_eq!(loudness_gain(Some(40.0)), Some(-24.0));
        assert_eq!(loudness_gain(None), None);
    }

    // The FIFO carries raw PCM mpv can't probe; these exact options are the whole contract with
    // librespot's `pipe` backend (S16LE / 44100 / stereo). A typo would fail playback silently.
    #[test]
    fn songs_spotify_refuses_play_from_elsewhere() {
        let mut refused = super::SpotifyRefusals::default();
        assert!(!refused.covers("spotify:track:a"));
        assert!(refused.add("spotify:track:a"), "the first is told to the listener");
        assert!(refused.covers("spotify:track:a") && !refused.covers("spotify:track:b"));
        refused.streamed();
        assert!(!refused.add("spotify:track:b"), "the rest are not");
        assert!(!refused.covers("spotify:track:c"), "a song that streamed breaks the row");
        refused.add("spotify:track:c");
        assert!(refused.covers("spotify:track:d"));
    }

    #[test]
    fn spotify_mpv_options_are_the_rawaudio_demuxer_settings() {
        assert_eq!(
            spotify_mpv_options(),
            vec![
                "demuxer=rawaudio",
                "demuxer-rawaudio-format=s16le",
                "demuxer-rawaudio-rate=44100",
                "demuxer-rawaudio-channels=2",
            ]
        );
    }

    #[test]
    #[ignore = "needs a real Spotify Premium session + audio device; run manually on the rig"]
    fn spotify_premium_playback_manual() {}
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct TidalCredentials {
    #[serde(default)]
    pub device_id: Option<String>,
    #[serde(default)]
    pub device_secret: Option<String>,
    #[serde(default)]
    pub pkce_id: Option<String>,
    #[serde(default)]
    pub pkce_secret: Option<String>,
    #[serde(default)]
    pub pkce_redirect: Option<String>,
}

impl From<TidalCredentials> for duskytunes_tidal::Credentials {
    fn from(c: TidalCredentials) -> Self {
        fn pick(set: Option<String>, shipped: Option<String>) -> Option<String> {
            match set {
                Some(v) if !v.trim().is_empty() => Some(v),
                _ => shipped,
            }
        }
        let shipped = duskytunes_tidal::Credentials::default();
        duskytunes_tidal::Credentials {
            device_id: pick(c.device_id, shipped.device_id),
            device_secret: pick(c.device_secret, shipped.device_secret),
            pkce_id: pick(c.pkce_id, shipped.pkce_id),
            pkce_secret: pick(c.pkce_secret, shipped.pkce_secret),
            pkce_redirect: pick(c.pkce_redirect, shipped.pkce_redirect),
        }
    }
}

#[cfg(test)]
mod tidal_credentials_tests {
    use super::TidalCredentials;

    #[test]
    fn an_empty_stored_blob_keeps_the_shipped_pair() {
        let shipped = duskytunes_tidal::Credentials::default();
        let merged: duskytunes_tidal::Credentials = TidalCredentials::default().into();
        assert_eq!(merged, shipped, "a blank row must not disarm sign-in");
        let blanks = TidalCredentials {
            device_id: Some("   ".into()),
            device_secret: Some(String::new()),
            ..Default::default()
        };
        let merged: duskytunes_tidal::Credentials = blanks.into();
        assert_eq!(merged, shipped);
    }

    #[test]
    fn one_set_field_overrides_only_itself() {
        let merged: duskytunes_tidal::Credentials =
            TidalCredentials { device_id: Some("mine".into()), ..Default::default() }.into();
        assert_eq!(merged.device_id.as_deref(), Some("mine"));
        assert_eq!(merged.device_secret, duskytunes_tidal::Credentials::default().device_secret);
    }
}

#[cfg(test)]
mod foreign_radio_tests {
    fn hit(id: &str, title: &str, artists: &str) -> innertube::SongItem {
        innertube::SongItem {
            video_id: id.into(),
            title: title.into(),
            artists: artists.into(),
            ..Default::default()
        }
    }

    #[test]
    fn foreign_track_ids_are_recognised() {
        assert!(super::is_foreign_track_id("spotify:track:6rqhFgbbKwnb9MLmUQDhG6"));
        assert!(super::is_foreign_track_id("sc:track:123"));
        assert!(super::is_foreign_track_id("tidal:track:456"));
        assert!(!super::is_foreign_track_id("dQw4w9WgXcQ"));
        assert!(!super::is_foreign_track_id("spotify:album:abc"));
    }

    #[test]
    fn primary_artist_takes_the_first_name() {
        assert_eq!(super::primary_artist("Daft Punk, Pharrell Williams"), "Daft Punk");
        assert_eq!(super::primary_artist("Future & Metro Boomin"), "Future");
        assert_eq!(super::primary_artist("Aqua"), "Aqua");
    }

    #[test]
    fn placeholder_metadata_never_matches() {
        assert_eq!(super::known_meta("Unknown"), "");
        assert_eq!(super::known_meta(" Unknown Artist "), "");
        assert_eq!(super::known_meta("Tainy, Bad Bunny"), "Tainy, Bad Bunny");
        let ranked = super::rank_song_matches(
            "MOJABI GHOST",
            &super::known_meta("Unknown"),
            vec![
                hit("bogus", "B. Unknown", "Unknown Artist"),
                hit("real", "MOJABI GHOST", "Tainy & Bad Bunny"),
            ],
        );
        let ids: Vec<&str> = ranked.iter().map(|i| i.video_id.as_str()).collect();
        assert_eq!(ids, ["real"]);
    }

    #[test]
    fn a_stand_in_is_the_same_song_of_the_same_length() {
        let long = |mut i: innertube::SongItem, d: &str| {
            i.duration = Some(d.into());
            i
        };
        let hits = || {
            vec![
                long(hit("live", "Song (Live)", "Band"), "5:40"),
                long(hit("other", "Another", "Band"), "3:20"),
                long(hit("cover", "Song", "Somebody Else"), "3:20"),
                long(hit("right", "Song", "Band & Friend"), "3:21"),
            ]
        };
        let pick = |title, by, ms| super::pick_stand_in(title, by, ms, hits()).map(|i| i.video_id);
        assert_eq!(pick("Song (feat. Friend)", "Band, Friend", 200_000).as_deref(), Some("right"));
        assert_eq!(pick("Song", "Band", 0).as_deref(), Some("live"));
        assert_eq!(pick("Unheard", "Band", 200_000), None);
        assert_eq!(pick("Song", "Nobody", 200_000), None, "never somebody else's");
        assert_eq!(super::crossfade_secs(Some("6")), 6);
        assert_eq!(super::crossfade_secs(Some("99")), 12);
        assert_eq!(super::crossfade_secs(None), 0);
    }

    #[test]
    fn song_matches_prefer_title_and_artist_and_drop_strangers() {
        let mut video = hit("vid", "Get Lucky", "Daft Punk");
        video.is_video = true;
        let ranked = super::rank_song_matches(
            "Get Lucky (feat. Pharrell Williams)",
            "Daft Punk, Pharrell Williams",
            vec![
                hit("cover", "Get Lucky", "Some Cover Band"),
                video,
                hit("other", "Around the World", "Daft Punk"),
                hit("stranger", "Barbie Girl", "Aqua"),
                hit("official", "Get Lucky (Radio Edit)", "Daft Punk • Pharrell Williams"),
            ],
        );
        let ids: Vec<&str> = ranked.iter().map(|i| i.video_id.as_str()).collect();
        assert_eq!(ids, ["official", "cover", "other"]);
    }
}
