use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};
use innertube::SongItem;

const APP_ID: &str = "1525891596804161727";

const SONG_URL: &str = "https://music.youtube.com/watch?v=";

const BRAND_IMAGE: &str =
    "https://raw.githubusercontent.com/Ubaidullah-Web-Dev/Duskytunes/v3.0.0/packaging/icons/512x512.png";
const BRAND_BADGE_TEXT: &str = "Duskytunes";

const CONNECT_RETRY_MIN: Duration = Duration::from_secs(1);
const CONNECT_RETRY_MAX: Duration = Duration::from_secs(120);
const IDLE_TICK: Duration = Duration::from_secs(5 * 60);
const SEEK_DRIFT_MS: i64 = 2_000;
/// Never send two updates inside this window — Discord drops the second, and does so silently.
/// Pending state is not discarded: the loop wakes when the floor expires and sends the latest.
const SEND_FLOOR: Duration = Duration::from_millis(1_500);
const DURATION_GRACE: Duration = Duration::from_millis(800);
const MIN_WAIT: Duration = Duration::from_millis(10);
const MAX_FIELD: usize = 128;
pub const DEFAULT_PRESENCE_NAME: &str = "Duskytunes";

pub fn normalize_presence_name(raw: &str) -> Result<String, String> {
    let value = raw.trim();
    if value.is_empty() {
        return Ok(DEFAULT_PRESENCE_NAME.into());
    }
    let len = value.chars().count();
    if !(2..=MAX_FIELD).contains(&len) {
        return Err("Discord presence title must be between 2 and 128 characters.".into());
    }
    Ok(value.to_owned())
}
const MAX_ASSET_URL: usize = 256;

enum Msg {
    Track(Box<Track>),
    Duration(f64),
    Position { pos: f64, at: Instant },
    Playing(bool),
    Enabled(bool),
    Name(String),
    Shutdown(Sender<()>),
}

#[derive(Clone)]
struct Track {
    video_id: String,
    title: String,
    artists: String,
    album: Option<String>,
    thumbnail: Option<String>,
}

pub struct DiscordHandle {
    tx: Sender<Msg>,
    status: Arc<AtomicU8>,
}

impl DiscordHandle {
    pub fn set_track(&self, item: &SongItem) {
        let _ = self.tx.send(Msg::Track(Box::new(Track {
            video_id: item.video_id.clone(),
            title: item.title.clone(),
            artists: item.artists.clone(),
            album: item.album.clone(),
            // Upscale here (stored thumbs are often 60px) and drop over-long URLs outright.
            // A local track's artwork is a path on this machine: Discord can't fetch it, and it
            // would put the user's directory layout on their profile. Send none.
            thumbnail: item
                .thumbnail
                .as_deref()
                .filter(|_| !crate::local::is_local_song(&item.video_id))
                .and_then(discord_thumb),
        })));
    }

    pub fn set_duration(&self, secs: f64) {
        let _ = self.tx.send(Msg::Duration(secs));
    }

    pub fn set_position(&self, pos: f64) {
        let _ = self.tx.send(Msg::Position { pos, at: Instant::now() });
    }

    pub fn set_playing(&self, playing: bool) {
        let _ = self.tx.send(Msg::Playing(playing));
    }

    pub fn set_enabled(&self, on: bool) {
        let _ = self.tx.send(Msg::Enabled(on));
    }

    pub fn set_name(&self, name: String) {
        let _ = self.tx.send(Msg::Name(name));
    }

    pub fn status(&self) -> &'static str {
        match self.status.load(Ordering::Acquire) {
            0 => "disabled",
            1 => "connecting",
            2 => "connected",
            _ => "unavailable",
        }
    }

    pub fn shutdown(&self) {
        let (ack_tx, ack_rx) = channel();
        if self.tx.send(Msg::Shutdown(ack_tx)).is_ok() {
            let _ = ack_rx.recv_timeout(Duration::from_millis(900));
        }
    }
}

pub fn spawn(enabled: bool, name: String) -> Option<DiscordHandle> {
    if APP_ID.is_empty() || !APP_ID.bytes().all(|b| b.is_ascii_digit()) {
        tracing::warn!(APP_ID, "discord rich presence disabled: APP_ID is not a Discord app id");
        return None;
    }
    let name = normalize_presence_name(&name).unwrap_or_else(|_| DEFAULT_PRESENCE_NAME.into());
    let (tx, rx) = channel::<Msg>();
    let status = Arc::new(AtomicU8::new(if enabled { 1 } else { 0 }));
    let thread_status = status.clone();
    match std::thread::Builder::new()
        .name("discord-rpc".into())
        .spawn(move || run(rx, Presence::new(enabled, name, thread_status)))
    {
        Ok(_) => Some(DiscordHandle { tx, status }),
        Err(e) => {
            tracing::warn!(error = %e, "discord-rpc thread spawn failed");
            None
        }
    }
}

fn run(rx: Receiver<Msg>, mut p: Presence) {
    let mut wait = p.sync();
    loop {
        match rx.recv_timeout(wait) {
            Ok(Msg::Shutdown(ack)) => {
                p.disconnect();
                let _ = ack.send(());
                return;
            }
            Ok(msg) => {
                p.apply(msg);
                loop {
                    match rx.try_recv() {
                        Ok(Msg::Shutdown(ack)) => {
                            p.disconnect();
                            let _ = ack.send(());
                            return;
                        }
                        Ok(msg) => p.apply(msg),
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => {
                            p.disconnect();
                            return;
                        }
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                p.disconnect();
                return;
            }
        }
        wait = p.sync();
    }
}

#[derive(Debug, PartialEq)]
enum Act {
    Idle,
    Wait(Duration),
    Push,
    Clear,
}

struct Presence {
    enabled: bool,
    status: Arc<AtomicU8>,
    client: Option<DiscordIpcClient>,
    last_connect_try: Option<Instant>,
    connect_backoff: Duration,
    name: String,
    track: Option<Track>,
    track_at: Instant,
    duration: f64,
    playing: bool,
    pos: f64,
    pos_at: Instant,
    sent: Option<Sent>,
    last_send: Option<Instant>,
}

struct Sent {
    video_id: String,
    name: String,
    start_ms: i64,
    duration: f64,
}

impl Presence {
    fn new(enabled: bool, name: String, status: Arc<AtomicU8>) -> Self {
        Presence {
            enabled,
            name,
            status,
            client: None,
            last_connect_try: None,
            connect_backoff: CONNECT_RETRY_MIN,
            track: None,
            track_at: Instant::now(),
            duration: 0.0,
            playing: false,
            pos: 0.0,
            pos_at: Instant::now(),
            sent: None,
            last_send: None,
        }
    }

    /// Best current position: the last tick, aged by wall time while playing. Ticks arrive
    /// throttled (~1s) and can queue behind slow event-pump work, so the raw value alone lies.
    fn estimate(&self) -> f64 {
        if self.playing {
            self.pos + self.pos_at.elapsed().as_secs_f64()
        } else {
            self.pos
        }
    }

    fn apply(&mut self, msg: Msg) {
        match msg {
            Msg::Track(t) => {
                self.track = Some(*t);
                self.track_at = Instant::now();
                self.pos = 0.0;
                self.pos_at = Instant::now();
                self.duration = 0.0;
            }
            Msg::Duration(secs) => self.duration = secs,
            Msg::Position { pos, at } => {
                self.pos = pos;
                self.pos_at = at;
            }
            Msg::Playing(on) => {
                if self.playing != on {
                    self.pos = self.estimate();
                    self.pos_at = Instant::now();
                    self.playing = on;
                    if on && self.enabled && self.client.is_none() {
                        self.last_connect_try = None;
                        self.connect_backoff = CONNECT_RETRY_MIN;
                    }
                }
            }
            Msg::Enabled(on) => {
                if self.enabled != on {
                    self.enabled = on;
                    if !on {
                        self.disconnect();
                    } else {
                        self.status.store(1, Ordering::Release);
                        self.last_connect_try = None;
                    }
                }
            }
            Msg::Name(name) => {
                if self.name != name {
                    self.name = name;
                }
            }
            Msg::Shutdown(_) => unreachable!("shutdown is handled by the owner loop"),
        }
    }

    fn sync(&mut self) -> Duration {
        if !self.enabled {
            return IDLE_TICK;
        }
        self.ensure_connected();

        let wait = match self.plan() {
            Act::Idle => IDLE_TICK,
            Act::Wait(d) => d,
            Act::Push => {
                if self.ensure_connected() {
                    self.push_card();
                }
                IDLE_TICK
            }
            Act::Clear => {
                self.clear_shown();
                IDLE_TICK
            }
        };
        match self.connect_backoff_remaining() {
            Some(rem) if self.client.is_none() => wait.min(rem.max(MIN_WAIT)),
            _ => wait,
        }
    }

    fn plan(&self) -> Act {
        if !self.enabled {
            return Act::Idle;
        }
        let want_card = self.playing && self.track.is_some();
        if want_card {
            if !self.wants_push() {
                return Act::Idle;
            }
            // A new track whose length mpv hasn't reported yet: hold the first push briefly.
            if self.duration <= 0.0 && self.is_new_card() {
                if let Some(rem) = DURATION_GRACE.checked_sub(self.track_at.elapsed()) {
                    return Act::Wait(rem.max(MIN_WAIT));
                }
            }
        } else if self.sent.is_none() {
            return Act::Idle;
        }
        if let Some(rem) = self.floor_remaining() {
            return Act::Wait(rem.max(MIN_WAIT));
        }
        if want_card {
            Act::Push
        } else {
            Act::Clear
        }
    }

    fn wants_push(&self) -> bool {
        let Some(track) = &self.track else { return false };
        let Some(sent) = &self.sent else { return true };
        if sent.video_id != track.video_id || sent.name != self.name {
            return true;
        }
        if (self.duration - sent.duration).abs() > 1.0 {
            return true;
        }
        let drift_ms = (self.estimate() * 1000.0) as i64 - (now_ms() - sent.start_ms);
        drift_ms.abs() > SEEK_DRIFT_MS
    }

    fn is_new_card(&self) -> bool {
        match (&self.sent, &self.track) {
            (Some(sent), Some(track)) => sent.video_id != track.video_id,
            _ => true,
        }
    }

    fn floor_remaining(&self) -> Option<Duration> {
        SEND_FLOOR.checked_sub(self.last_send?.elapsed())
    }

    fn push_card(&mut self) {
        let (Some(track), Some(mut client)) = (self.track.clone(), self.client.take()) else {
            return;
        };

        // Timestamps are epoch MILLIseconds (the crate's documented contract — Discord happens to
        // normalize second-scale values, but that's their heuristic, not the API).
        let pos = self.estimate().max(0.0);
        let start_ms = now_ms() - (pos * 1000.0) as i64;
        let end_ms = (self.duration > 0.0).then(|| start_ms + (self.duration * 1000.0) as i64);

        let mut ts = activity::Timestamps::new().start(start_ms);
        if let Some(end) = end_ms {
            ts = ts.end(end);
        }
        let mut act = activity::Activity::new()
            .name(field(&self.name))
            .activity_type(activity::ActivityType::Listening)
            .status_display_type(activity::StatusDisplayType::State)
            .details(field(&track.title))
            .timestamps(ts);
        // Route by provider so a Spotify/SoundCloud id never ships as a YouTube URL. `None` = no
        // verifiable page (local path, radio, numeric SoundCloud, or an unknown id) — no button.
        if let Some((label, url)) = listen_link(&track.video_id) {
            act = act.buttons(vec![activity::Button::new(label, url)]);
        }
        if !track.artists.is_empty() {
            act = act.state(field(&track.artists));
        }
        let mut assets = activity::Assets::new();
        match track.thumbnail.clone() {
            Some(url) => {
                assets =
                    assets.large_image(url).small_image(BRAND_IMAGE).small_text(BRAND_BADGE_TEXT);
            }
            None => assets = assets.large_image(BRAND_IMAGE),
        }
        assets = assets.large_text(art_hover(&track));
        act = act.assets(assets);

        self.last_send = Some(Instant::now());
        if client.set_activity(act).is_ok() && check_response(&mut client, "set_activity") {
            self.sent = Some(Sent {
                video_id: track.video_id,
                name: self.name.clone(),
                start_ms,
                duration: self.duration,
            });
            self.client = Some(client);
        } else {
            self.sent = None;
        }
    }

    fn clear_shown(&mut self) {
        if self.sent.take().is_none() {
            return;
        }
        if let Some(mut client) = self.client.take() {
            self.last_send = Some(Instant::now());
            if client.clear_activity().is_ok() && check_response(&mut client, "clear_activity") {
                self.client = Some(client);
            }
        }
    }

    fn connect_backoff_remaining(&self) -> Option<Duration> {
        self.connect_backoff.checked_sub(self.last_connect_try?.elapsed())
    }

    fn ensure_connected(&mut self) -> bool {
        if self.client.is_some() {
            return true;
        }
        if self.connect_backoff_remaining().is_some() {
            return false;
        }
        self.last_connect_try = Some(Instant::now());
        let mut client = DiscordIpcClient::new(APP_ID);
        match client.connect() {
            Ok(()) => {
                tracing::info!("discord rich presence connected");
                self.status.store(2, Ordering::Release);
                self.client = Some(client);
                self.connect_backoff = CONNECT_RETRY_MIN;
                self.sent = None;
                true
            }
            Err(e) => {
                tracing::debug!(error = %e, backoff = ?self.connect_backoff, "discord not available");
                self.status.store(3, Ordering::Release);
                self.connect_backoff = (self.connect_backoff * 2).min(CONNECT_RETRY_MAX);
                false
            }
        }
    }

    fn disconnect(&mut self) {
        self.status.store(if self.enabled { 3 } else { 0 }, Ordering::Release);
        self.clear_shown();
        if let Some(mut client) = self.client.take() {
            let _ = client.close();
        }
        self.sent = None;
        self.last_connect_try = None;
        self.connect_backoff = CONNECT_RETRY_MIN;
    }
}

fn check_response(client: &mut DiscordIpcClient, what: &str) -> bool {
    match client.recv() {
        Ok((_, resp)) => {
            if resp.get("evt").and_then(|v| v.as_str()) == Some("ERROR") {
                let msg =
                    resp.pointer("/data/message").and_then(|v| v.as_str()).unwrap_or("unknown");
                tracing::warn!(what, error = msg, "discord rejected the payload");
            }
            true
        }
        Err(e) => {
            tracing::debug!(what, error = %e, "discord response read failed — dropping socket");
            false
        }
    }
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as i64
}

fn field(s: &str) -> String {
    let mut out: String = match s.char_indices().nth(MAX_FIELD) {
        Some(_) => s.chars().take(MAX_FIELD - 1).chain(['…']).collect(),
        None => s.to_owned(),
    };
    while out.chars().count() < 2 {
        out.push('\u{2800}');
    }
    out
}

fn discord_thumb(url: &str) -> Option<String> {
    static WH: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"=w\d+-h\d+").expect("static regex"));
    static S: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"=s\d+").expect("static regex"));
    let sized = if WH.is_match(url) {
        WH.replace(url, "=w512-h512").into_owned()
    } else if S.is_match(url) {
        S.replace(url, "=s512").into_owned()
    } else {
        url.to_owned()
    };
    if sized.len() > MAX_ASSET_URL {
        return None;
    }
    let parsed = ::url::Url::parse(&sized).ok()?;
    let has_host = parsed.host_str().is_some_and(|h| !h.is_empty());
    if parsed.scheme() != "https"
        || !has_host
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return None;
    }
    Some(sized)
}

fn listen_link(video_id: &str) -> Option<(&'static str, String)> {
    if let Some(id) = crate::spotify::spotify_track_id(video_id) {
        return Some(("Listen on Spotify", format!("https://open.spotify.com/track/{id}")));
    }
    if is_youtube_id(video_id) {
        return Some(("Listen on YouTube Music", format!("{SONG_URL}{video_id}")));
    }
    None
}

fn is_youtube_id(id: &str) -> bool {
    id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn provider_label(video_id: &str) -> &'static str {
    if crate::local::is_local_song(video_id) {
        "Local library"
    } else if crate::radio::is_radio_id(video_id) {
        "Radio"
    } else if crate::spotify::is_sc_id(video_id) {
        "SoundCloud"
    } else if crate::spotify::is_spotify_id(video_id) {
        "Spotify"
    } else {
        "YouTube Music"
    }
}

fn art_hover(track: &Track) -> String {
    let provider = provider_label(&track.video_id);
    match track.album.as_deref().map(str::trim).filter(|a| !a.is_empty()) {
        Some(album) => field(&format!("{album} · {provider}")),
        None => field(provider),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str) -> Box<Track> {
        Box::new(Track {
            video_id: id.into(),
            title: "t".into(),
            artists: "a".into(),
            album: None,
            thumbnail: None,
        })
    }

    fn playing(id: &str, pos: f64) -> Presence {
        let mut p = Presence::new(
            true,
            DEFAULT_PRESENCE_NAME.into(),
            std::sync::Arc::new(std::sync::atomic::AtomicU8::new(1)),
        );
        p.apply(Msg::Track(track(id)));
        p.apply(Msg::Playing(true));
        p.apply(Msg::Position { pos, at: Instant::now() });
        p
    }

    fn sent_now(p: &mut Presence, pos_secs: i64) {
        p.sent = Some(Sent {
            video_id: p.track.as_ref().unwrap().video_id.clone(),
            name: p.name.clone(),
            start_ms: now_ms() - pos_secs * 1000,
            duration: p.duration,
        });
        p.last_send = Some(Instant::now() - Duration::from_secs(60));
    }

    #[test]
    fn a_new_track_waits_for_its_length_then_pushes_once() {
        let mut p = playing("old", 200.0);
        p.duration = 210.0;
        sent_now(&mut p, 200);

        p.apply(Msg::Track(track("new")));
        assert!(
            matches!(p.plan(), Act::Wait(_)),
            "must hold the push while the length is unknown, got {:?}",
            p.plan()
        );

        p.apply(Msg::Duration(185.0));
        assert_eq!(p.plan(), Act::Push, "with the length known, push immediately");

        p.sent = Some(Sent {
            video_id: "new".into(),
            name: p.name.clone(),
            start_ms: now_ms(),
            duration: 185.0,
        });
        p.last_send = Some(Instant::now());
        assert_eq!(p.plan(), Act::Idle, "one push per track change, not two");
    }

    #[test]
    fn the_grace_expires_rather_than_hanging() {
        let mut p = playing("abc", 0.0);
        p.track_at = Instant::now() - DURATION_GRACE - Duration::from_millis(50);
        assert_eq!(p.plan(), Act::Push, "grace expired — push a bar-less card");
    }

    #[test]
    fn a_late_length_repushes_the_bar() {
        let mut p = playing("abc", 1.0);
        sent_now(&mut p, 1);
        p.apply(Msg::Duration(185.0));
        assert!(p.wants_push(), "the bar's end appeared — push it");
        assert_eq!(p.plan(), Act::Push);
    }

    #[test]
    fn the_send_floor_defers_rather_than_discards() {
        let mut p = playing("abc", 1.0);
        p.duration = 185.0;
        sent_now(&mut p, 1);
        p.last_send = Some(Instant::now());
        p.apply(Msg::Position { pos: 120.0, at: Instant::now() });

        match p.plan() {
            Act::Wait(d) => assert!(d <= SEND_FLOOR, "waits out the floor, got {d:?}"),
            other => panic!("expected a deferred push, got {other:?}"),
        }
        p.last_send = Some(Instant::now() - SEND_FLOOR - Duration::from_millis(10));
        assert_eq!(p.plan(), Act::Push, "the deferred update must not be lost");
    }

    #[test]
    fn track_change_resets_the_timeline() {
        let mut p = playing("old", 187.0);
        sent_now(&mut p, 187);
        p.apply(Msg::Track(track("new")));
        assert!(p.estimate() < 0.5, "new track starts at 0, got {}", p.estimate());
        assert!(p.wants_push(), "track change must push");
    }

    #[test]
    fn steady_playback_does_not_push() {
        let mut p = playing("abc", 30.0);
        assert!(p.wants_push(), "first track must push");
        sent_now(&mut p, 30);

        p.apply(Msg::Position { pos: 31.0, at: Instant::now() });
        assert!(!p.wants_push(), "a tick on the pushed timeline must not push");
        assert_eq!(p.plan(), Act::Idle);

        p.apply(Msg::Position { pos: 120.0, at: Instant::now() });
        assert!(p.wants_push(), "a scrub must push");
    }

    #[test]
    fn aged_positions_are_corrected() {
        let mut p = playing("abc", 0.0);
        sent_now(&mut p, 13);
        p.apply(Msg::Position { pos: 10.0, at: Instant::now() - Duration::from_secs(3) });
        let est = p.estimate();
        assert!((est - 13.0).abs() < 0.2, "expected ~13, got {est}");
        assert!(!p.wants_push(), "an aged-but-on-timeline tick must not push");
    }

    #[test]
    fn pause_freezes_and_hides() {
        let mut p = playing("abc", 10.0);
        p.pos_at = Instant::now() - Duration::from_secs(3);
        p.apply(Msg::Playing(false));
        let frozen = p.estimate();
        assert!((frozen - 13.0).abs() < 0.2, "expected ~13 frozen, got {frozen}");
        assert!(!p.playing, "paused");
    }

    #[test]
    fn pausing_clears_the_card() {
        let mut p = playing("abc", 30.0);
        p.duration = 185.0;
        sent_now(&mut p, 30);
        p.apply(Msg::Playing(false));
        assert_eq!(p.plan(), Act::Clear);
        p.sent = None;
        assert_eq!(p.plan(), Act::Idle, "nothing shown, nothing to take down");
    }

    #[test]
    fn a_failed_connect_retries_soon_then_backs_off() {
        let mut p = Presence::new(
            true,
            DEFAULT_PRESENCE_NAME.into(),
            std::sync::Arc::new(std::sync::atomic::AtomicU8::new(1)),
        );
        assert!(p.connect_backoff_remaining().is_none(), "never tried — try now");

        p.last_connect_try = Some(Instant::now());
        let rem = p.connect_backoff_remaining().expect("throttled straight after a failure");
        assert!(rem <= CONNECT_RETRY_MIN, "first retry within {CONNECT_RETRY_MIN:?}, got {rem:?}");

        p.connect_backoff = CONNECT_RETRY_MAX;
        p.last_connect_try = Some(Instant::now() - CONNECT_RETRY_MAX);
        assert!(p.connect_backoff_remaining().is_none(), "the backoff still lets retries through");
    }

    #[test]
    fn custom_name_is_validated_and_marks_the_card_dirty() {
        assert_eq!(normalize_presence_name("").unwrap(), DEFAULT_PRESENCE_NAME);
        assert!(normalize_presence_name("x").is_err());
        assert!(normalize_presence_name(&"x".repeat(129)).is_err());

        let mut p = playing("a", 10.0);
        sent_now(&mut p, 10);
        assert!(!p.wants_push());
        p.apply(Msg::Name("Boom. Boom. Pow.".into()));
        assert!(p.wants_push(), "changing only the vanity title must refresh Discord");
    }

    #[test]
    fn field_clamps_to_discords_window() {
        assert_eq!(field("héllo"), "héllo");
        let long = "é".repeat(200);
        assert!(field(&long).chars().count() <= MAX_FIELD);
        assert_eq!(field("V").chars().count(), 2, "1-char fields are padded, not rejected");
    }

    #[test]
    fn thumbnails_are_upscaled_and_bounded() {
        assert_eq!(
            discord_thumb("https://lh3.googleusercontent.com/x=w60-h60-l90-rj").as_deref(),
            Some("https://lh3.googleusercontent.com/x=w512-h512-l90-rj")
        );
        assert_eq!(
            discord_thumb("https://yt3.ggpht.com/y=s176").as_deref(),
            Some("https://yt3.ggpht.com/y=s512")
        );
        let ytimg = "https://i.ytimg.com/vi/abc/maxresdefault.jpg";
        assert_eq!(
            discord_thumb(ytimg).as_deref(),
            Some(ytimg),
            "path-variant thumbs pass through"
        );
        let long = format!("https://example.com/{}", "a".repeat(300));
        assert_eq!(discord_thumb(&long), None, "over-long URLs are dropped, not sent");
        assert_eq!(discord_thumb("file:///home/u/cover.png"), None, "non-https art is dropped");
        assert_eq!(
            discord_thumb("https://user:pass@example.com/c.png"),
            None,
            "credentialed URLs are dropped"
        );
    }

    #[test]
    fn listen_link_routes_by_provider() {
        let (label, url) = listen_link("dQw4w9WgXcQ").expect("youtube ids link");
        assert_eq!(label, "Listen on YouTube Music");
        assert_eq!(url, "https://music.youtube.com/watch?v=dQw4w9WgXcQ");

        let sp = format!("{}4uLU6hMCjMI75M1A2tKUQC", crate::spotify::SPOTIFY_TRACK_PREFIX);
        let (label, url) = listen_link(&sp).expect("spotify tracks link");
        assert_eq!(label, "Listen on Spotify");
        assert_eq!(url, "https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC");
        assert!(!url.contains("youtube"), "a spotify id must not become a youtube url");

        let sc = format!("{}959028242", crate::spotify::SC_TRACK_PREFIX);
        assert_eq!(listen_link(&sc), None, "soundcloud numeric ids are omitted");

        assert_eq!(listen_link(&format!("{}Music/x.flac", crate::local::SONG_PREFIX)), None);
        assert_eq!(listen_link(&format!("{}uuid-123", crate::radio::RADIO_ID_PREFIX)), None);
        assert_eq!(listen_link("short"), None, "malformed ids get no fabricated youtube url");
    }
}
