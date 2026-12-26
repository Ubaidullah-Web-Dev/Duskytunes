//! What is playing right now. Tracks stay plain JSON as the daemon sends them. [`Track`] reads both
//! shapes: now playing (`videoId`) and queue rows (`video_id`).

use serde_json::{json, Value};
use std::collections::HashSet;

use crate::ids;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Effect {
    pub toast: Option<(String, ToastKind)>,
    pub open_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Playback {
    pub offline: bool,
    /// The ids of the downloaded songs.
    pub saved: HashSet<String>,
    pub now: Option<Value>,
    pub queue_items: Vec<Value>,
    pub current_index: usize,
    pub shuffle: bool,
    pub repeat: String,
    pub source_name: String,
    pub position: f64,
    pub duration: f64,
    pub paused: bool,
    pub volume: f64,
    pub stop_after_current: bool,
    pub sleep_until: Option<f64>,
    pub rating: String,
    pub last_error: Option<String>,
    pub provider: String,
    pub audio_fx: Value,
    pub auth: Value,
    pub spotify: Value,
    pub soundcloud: Value,
    pub tidal: Value,
    pub lt: Value,
    pub settings: Value,
    pub seek_drag: Option<f64>,
    pub vol_drag: bool,
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            offline: false,
            saved: HashSet::new(),
            now: None,
            queue_items: Vec::new(),
            current_index: 0,
            shuffle: false,
            repeat: "off".into(),
            source_name: String::new(),
            position: 0.0,
            duration: 0.0,
            paused: false,
            volume: 100.0,
            stop_after_current: false,
            sleep_until: None,
            rating: "indifferent".into(),
            last_error: None,
            provider: "youtube".into(),
            audio_fx: json!({ "speed": 1, "semitones": 0, "reverb": 0, "bass": 0, "width": 0 }),
            auth: json!({ "signedIn": false }),
            spotify: json!({ "signedIn": false, "stored": false, "name": null, "premium": null }),
            soundcloud: json!({ "signedIn": false, "name": null, "error": "" }),
            tidal: json!({ "signedIn": false, "name": null, "quality": null, "hasCredentials": false }),
            lt: json!({ "role": "none" }),
            settings: json!({}),
            seek_drag: None,
            vol_drag: false,
        }
    }
}

pub fn duration_to_seconds(d: &str) -> Option<f64> {
    if d.is_empty() {
        return None;
    }
    let mut total = 0.0;
    for part in d.split(':') {
        total = total * 60.0 + part.trim().parse::<f64>().ok()?;
    }
    Some(total)
}

pub fn clamp_position(duration: f64, position: f64) -> f64 {
    let max = if duration > 0.0 { duration } else { f64::INFINITY };
    let p = if position.is_finite() { position } else { 0.0 };
    p.clamp(0.0, max)
}

pub fn fmt_time(secs: f64) -> String {
    let s = if secs > 0.0 && secs.is_finite() { secs.floor() as u64 } else { 0 };
    format!("{}:{:02}", s / 60, s % 60)
}

fn str_of(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn msg_of(data: &Value) -> String {
    match data.get("message") {
        Some(Value::String(s)) => s.clone(),
        Some(v) if !v.is_null() => v.to_string(),
        _ => data.as_str().map(str::to_string).unwrap_or_else(|| data.to_string()),
    }
}

impl Playback {
    pub fn shown_position(&self) -> f64 {
        self.seek_drag.unwrap_or(self.position)
    }

    pub fn speed(&self) -> f64 {
        self.audio_fx.get("speed").and_then(Value::as_f64).filter(|s| *s > 0.0).unwrap_or(1.0)
    }

    pub fn set_saved(&mut self, ids: &Value) {
        let ids = ids.as_array().into_iter().flatten().filter_map(Value::as_str);
        self.saved = ids.map(str::to_owned).collect();
    }
    /// Whether this can be opened or played right now.
    pub fn within_reach(&self, item: &Value) -> bool {
        if !self.offline {
            return true;
        }
        let song = Track(item).id();
        let id = if song.is_empty() { str_of(item, "id") } else { song };
        ids::is_local(&id)
            || ids::is_smart_playlist(&id)
            || id.starts_with(ids::LOCAL_PLAYLIST)
            || self.saved.contains(&id)
    }

    pub fn load_snapshot(&mut self, snap: &Value, soloist_active: bool) {
        self.offline = snap.get("online").and_then(Value::as_bool) == Some(false);
        self.set_saved(&snap["saved"]);
        if let Some(q) = snap.get("queue").filter(|_| !soloist_active) {
            self.set_queue(q);
        }
        if let Some(pb) = snap.get("playback").filter(|_| !soloist_active) {
            // Volume first, because the slider is out of date either way.
            self.volume = pb.get("volume").and_then(Value::as_f64).unwrap_or(self.volume);
        }
        self.sleep_until = snap.pointer("/playback/sleepTimer/until").and_then(Value::as_f64);
        // A newer now-playing event may have arrived before this snapshot. Keep that one.
        if let Some(pb) = snap.get("playback").filter(|_| !soloist_active && self.now.is_none()) {
            self.now = pb.get("now").filter(|n| !n.is_null()).cloned();
            self.duration = pb.get("duration").and_then(Value::as_f64).unwrap_or(0.0);
            if self.duration <= 0.0 {
                // Restored but not loaded yet. The track still knows how long it is.
                let text =
                    self.now.as_ref().and_then(|n| n.get("duration")).and_then(Value::as_str);
                self.duration = text.and_then(duration_to_seconds).unwrap_or(0.0);
            }
            self.position = clamp_position(
                self.duration,
                pb.get("position").and_then(Value::as_f64).unwrap_or(0.0),
            );
            self.paused = pb.get("paused").and_then(Value::as_bool).unwrap_or(false);
            self.stop_after_current =
                pb.get("stopAfterCurrent").and_then(Value::as_bool).unwrap_or(false);
            self.rating = self
                .now
                .as_ref()
                .and_then(|n| n.get("rating"))
                .and_then(Value::as_str)
                .unwrap_or("indifferent")
                .to_string();
        }
        for (k, slot) in [
            ("settings", &mut self.settings),
            ("auth", &mut self.auth),
            ("spotify", &mut self.spotify),
            ("soundcloud", &mut self.soundcloud),
            ("tidal", &mut self.tidal),
            ("audioFx", &mut self.audio_fx),
            ("lt", &mut self.lt),
        ] {
            if let Some(v) = snap.get(k).filter(|v| !v.is_null()) {
                *slot = v.clone();
            }
        }
        if let Some(p) = snap.get("provider").and_then(Value::as_str).filter(|p| !p.is_empty()) {
            self.provider = p.to_string();
        }
    }

    pub fn set_queue(&mut self, q: &Value) {
        self.queue_items = q.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
        self.current_index = q.get("currentIndex").and_then(Value::as_u64).unwrap_or(0) as usize;
        self.shuffle = q.get("shuffle").and_then(Value::as_bool).unwrap_or(false);
        self.repeat = q.get("repeat").and_then(Value::as_str).unwrap_or("off").to_string();
        self.source_name = str_of(q, "sourceName");
    }

    pub fn apply_event(&mut self, name: &str, data: &Value) -> Option<Effect> {
        let toast = |m: String, k: ToastKind| Some(Effect { toast: Some((m, k)), open_url: None });
        match name {
            "now-playing" => {
                let changed = self.now.as_ref().map(|n| str_of(n, "videoId"))
                    != Some(str_of(data, "videoId"));
                self.now = Some(data.clone());
                if changed {
                    self.duration = data
                        .get("duration")
                        .and_then(Value::as_str)
                        .and_then(duration_to_seconds)
                        .unwrap_or(0.0);
                    self.position = 0.0;
                }
                self.last_error = None;
                self.rating =
                    data.get("rating").and_then(Value::as_str).unwrap_or("indifferent").to_string();
                None
            }
            "rating" => {
                if self.now.as_ref().map(|n| str_of(n, "videoId")) == Some(str_of(data, "videoId"))
                {
                    self.rating = str_of(data, "rating");
                }
                None
            }
            "queue-changed" => {
                self.set_queue(data);
                None
            }
            "queue-index" => {
                let idx = data.get("currentIndex").and_then(Value::as_u64).unwrap_or(0) as usize;
                if let Some(cur) = data.get("current").filter(|c| !c.is_null()) {
                    if let Some(slot) = self.queue_items.get_mut(idx) {
                        *slot = cur.clone();
                    }
                }
                self.current_index = idx;
                self.shuffle = data.get("shuffle").and_then(Value::as_bool).unwrap_or(self.shuffle);
                if let Some(r) = data.get("repeat").and_then(Value::as_str) {
                    self.repeat = r.to_string();
                }
                self.source_name = str_of(data, "sourceName");
                None
            }
            "position" => {
                if self.seek_drag.is_none() {
                    let p = data.get("position").and_then(Value::as_f64).unwrap_or(0.0);
                    self.position = clamp_position(self.duration, p);
                }
                None
            }
            "duration" => {
                self.duration =
                    data.get("duration").and_then(Value::as_f64).unwrap_or(self.duration);
                None
            }
            "playback-state" => {
                self.paused = data.as_str() == Some("paused");
                None
            }
            "sleep-timer" => {
                self.sleep_until = data.get("until").and_then(Value::as_f64);
                None
            }
            "stop-after-current" => {
                self.stop_after_current = data.as_bool().unwrap_or(false);
                None
            }
            "volume" => {
                if !self.vol_drag {
                    self.volume = data.as_f64().unwrap_or(self.volume);
                }
                None
            }
            "audio-fx" => {
                self.audio_fx = data.clone();
                None
            }
            "provider-changed" => {
                self.provider = str_of(data, "provider");
                None
            }
            "spotify-auth" => self.spotify_auth(data),
            "soundcloud-auth" => {
                let st = str_of(data, "state");
                let name = data.get("name").cloned().unwrap_or(Value::Null);
                let named = name.as_str().map(|n| format!(" as {n}")).unwrap_or_default();
                match st.as_str() {
                    "signed_in" => {
                        self.soundcloud = json!({ "signedIn": true, "name": name, "error": "" });
                        toast(format!("Signed in to SoundCloud{named}"), ToastKind::Success)
                    }
                    "signed_out" => {
                        self.soundcloud = json!({ "signedIn": false, "name": null, "error": "" });
                        None
                    }
                    "waiting" => {
                        self.soundcloud = json!({ "signedIn": false, "name": null, "error":
                            "Finish signing in at soundcloud.com in your browser \u{2014} Duskytunes picks the session up automatically." });
                        toast(
                            "Opened soundcloud.com in your browser \u{2014} sign in there and Duskytunes will connect".into(),
                            ToastKind::Info,
                        )
                    }
                    "expired" => {
                        self.soundcloud = json!({ "signedIn": false, "name": null, "error": "" });
                        toast(
                            "No SoundCloud sign-in was completed in the browser".into(),
                            ToastKind::Info,
                        )
                    }
                    "restore_failed" | "error" => {
                        let why = data
                            .get("message")
                            .and_then(Value::as_str)
                            .unwrap_or("SoundCloud sign-in failed")
                            .to_string();
                        self.soundcloud = json!({ "signedIn": false, "name": null, "error": why });
                        toast(why, ToastKind::Error)
                    }
                    _ => None,
                }
            }
            "tidal-auth" => self.tidal_auth(data),
            "playback-error" => {
                let m = msg_of(data);
                self.last_error = Some(m.clone());
                toast(m, ToastKind::Error)
            }
            "playback-notice" => toast(msg_of(data), ToastKind::Info),
            "cover-error" => toast(msg_of(data), ToastKind::Error),
            "auth-changed" => {
                self.auth = json!({
                    "signedIn": data.get("signedIn").and_then(Value::as_bool).unwrap_or(false),
                    "name": data.get("name").cloned().unwrap_or(Value::Null),
                    "avatar": data.get("avatar").cloned().unwrap_or(Value::Null),
                });
                None
            }
            "lt-state" => {
                self.lt = data.clone();
                None
            }
            "lt-notice" => toast(
                data.as_str().map(str::to_string).unwrap_or_else(|| data.to_string()),
                ToastKind::Info,
            ),
            _ => None,
        }
    }

    fn spotify_auth(&mut self, data: &Value) -> Option<Effect> {
        let st = str_of(data, "state");
        let name = data.get("name").cloned().unwrap_or(Value::Null);
        match st.as_str() {
            "url" => {
                self.spotify["flow"] = json!("browser");
                self.spotify["error"] = json!("");
                Some(Effect {
                    toast: Some((
                        "Opening Spotify sign-in in your browser".into(),
                        ToastKind::Info,
                    )),
                    open_url: data.get("url").and_then(Value::as_str).map(str::to_string),
                })
            }
            "signed_in" => {
                let premium = data.get("premium").cloned().unwrap_or(json!(true));
                let named = name.as_str().map(|n| format!(" as {n}")).unwrap_or_default();
                self.spotify = json!({ "signedIn": true, "stored": true, "name": name, "premium": premium,
                    "flow": "", "error": "" });
                Some(Effect {
                    toast: Some((format!("Signed in to Spotify{named}"), ToastKind::Success)),
                    open_url: None,
                })
            }
            "restored" => {
                let keep = self.spotify.get("name").cloned().unwrap_or(Value::Null);
                let premium = data.get("premium").cloned().unwrap_or(json!(true));
                self.spotify = json!({ "signedIn": true, "stored": true, "name": keep, "premium": premium,
                    "flow": "", "error": "" });
                None
            }
            "restore_failed" => {
                let why = data
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("Spotify sign-in no longer works");
                self.spotify["signedIn"] = json!(false);
                self.spotify["stored"] = json!(true);
                self.spotify["error"] = json!(why);
                None
            }
            "signed_out" => {
                self.spotify =
                    json!({ "signedIn": false, "stored": false, "name": null, "premium": null });
                None
            }
            "error" => {
                let m = data
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("Spotify sign-in failed")
                    .to_string();
                self.spotify["flow"] = json!("");
                self.spotify["error"] = json!(m);
                Some(Effect { toast: Some((m, ToastKind::Error)), open_url: None })
            }
            _ => None,
        }
    }

    fn tidal_auth(&mut self, data: &Value) -> Option<Effect> {
        let st = str_of(data, "state");
        let has_creds = self.tidal.get("hasCredentials").and_then(Value::as_bool).unwrap_or(false);
        let keep_quality = self.tidal.get("quality").cloned().unwrap_or(Value::Null);
        let name = data.get("name").cloned().unwrap_or(Value::Null);
        match st.as_str() {
            "signed_in" => {
                let quality =
                    data.get("quality").filter(|q| !q.is_null()).cloned().unwrap_or(keep_quality);
                let named = name.as_str().map(|n| format!(" as {n}")).unwrap_or_default();
                self.tidal = json!({ "signedIn": true, "name": name, "quality": quality, "hasCredentials": true,
                    "code": "", "url": "", "error": "" });
                Some(Effect {
                    toast: Some((format!("Signed in to TIDAL{named}"), ToastKind::Success)),
                    open_url: None,
                })
            }
            "signed_out" => {
                self.tidal = json!({ "signedIn": false, "name": null, "quality": null, "hasCredentials": has_creds,
                    "code": "", "url": "", "error": "" });
                None
            }
            "waiting" => {
                let code = str_of(data, "code");
                let url = str_of(data, "url");
                self.tidal = json!({ "signedIn": false, "name": null, "quality": null, "hasCredentials": true,
                    "code": code, "url": url, "error": "" });
                let c = if code.is_empty() { "the code".to_string() } else { code };
                let u = if url.is_empty() { "link.tidal.com".to_string() } else { url.clone() };
                Some(Effect {
                    toast: Some((
                        format!("Enter {c} at {u} to finish signing in"),
                        ToastKind::Info,
                    )),
                    open_url: Some(url).filter(|u| !u.is_empty()),
                })
            }
            "expired" => {
                self.tidal = json!({ "signedIn": false, "name": null, "quality": null, "hasCredentials": true,
                    "code": "", "url": "", "error": "" });
                Some(Effect {
                    toast: Some((
                        "The TIDAL code expired before it was approved".into(),
                        ToastKind::Info,
                    )),
                    open_url: None,
                })
            }
            _ => {
                let m = str_of(data, "message");
                self.tidal = json!({ "signedIn": false, "name": null, "quality": null, "hasCredentials": has_creds,
                    "code": "", "url": "", "error": m });
                (!m.is_empty())
                    .then(|| Effect { toast: Some((m, ToastKind::Error)), open_url: None })
            }
        }
    }
}

pub struct Track<'a>(pub &'a Value);

impl Track<'_> {
    fn s(&self, a: &str, b: &str) -> String {
        self.0
            .get(a)
            .or_else(|| self.0.get(b))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    }
    pub fn id(&self) -> String {
        self.s("videoId", "video_id")
    }
    pub fn title(&self) -> String {
        self.s("title", "name")
    }
    pub fn artists(&self) -> String {
        let a = self.s("artists", "artist");
        if !a.is_empty() {
            return a;
        }
        self.0
            .get("artist_runs")
            .or_else(|| self.0.get("artistRuns"))
            .and_then(Value::as_array)
            .map(|runs| {
                runs.iter()
                    .filter_map(|r| r.get("text").and_then(Value::as_str))
                    .collect::<String>()
            })
            .unwrap_or_default()
    }
    pub fn thumbnail(&self) -> String {
        self.s("thumbnail", "thumbnailUrl")
    }
    pub fn duration(&self) -> String {
        self.s("duration", "length")
    }
    pub fn explicit(&self) -> bool {
        self.0.get("explicit").and_then(Value::as_bool).unwrap_or(false)
    }
    pub fn album(&self) -> String {
        self.s("album", "albumName")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_and_times() {
        assert_eq!(duration_to_seconds("2:53"), Some(173.0));
        assert_eq!(duration_to_seconds("1:02:03"), Some(3723.0));
        assert_eq!(duration_to_seconds("x"), None);
        assert_eq!(fmt_time(173.9), "2:53");
        assert_eq!(fmt_time(f64::NAN), "0:00");
        assert_eq!(clamp_position(100.0, 150.0), 100.0);
        assert_eq!(clamp_position(0.0, -3.0), 0.0);
    }

    #[test]
    fn now_playing_resets_duration_only_on_track_change() {
        let mut p = Playback::default();
        p.apply_event("now-playing", &json!({"videoId":"a","duration":"3:00"}));
        assert_eq!(p.duration, 180.0);
        p.apply_event("position", &json!({"position": 42.0}));
        p.apply_event("now-playing", &json!({"videoId":"a","duration":"3:00","title":"t"}));
        assert_eq!(p.position, 42.0, "same track keeps its position");
        p.apply_event("now-playing", &json!({"videoId":"b","duration":"1:00"}));
        assert_eq!((p.duration, p.position), (60.0, 0.0));
    }

    #[test]
    fn position_ignored_while_dragging_and_clamped() {
        let mut p = Playback { duration: 100.0, ..Default::default() };
        p.seek_drag = Some(10.0);
        p.apply_event("position", &json!({"position": 50.0}));
        assert_eq!(p.position, 0.0);
        p.seek_drag = None;
        p.apply_event("position", &json!({"position": 500.0}));
        assert_eq!(p.position, 100.0);
    }

    #[test]
    fn queue_index_patches_the_current_row() {
        let mut p = Playback::default();
        p.apply_event(
            "queue-changed",
            &json!({"items":[{"video_id":"a"},{"video_id":"b"}],"currentIndex":0}),
        );
        p.apply_event(
            "queue-index",
            &json!({"currentIndex":1,"current":{"video_id":"b","duration":"2:00"},
            "shuffle":true,"repeat":"all","sourceName":"Mix"}),
        );
        assert_eq!(p.current_index, 1);
        assert_eq!(p.queue_items[1]["duration"], "2:00");
        assert!(p.shuffle);
        assert_eq!((p.repeat.as_str(), p.source_name.as_str()), ("all", "Mix"));
    }

    #[test]
    fn errors_toast_and_auth_flows_update_state() {
        let mut p = Playback::default();
        let e = p
            .apply_event("playback-error", &json!({"message":"Couldn't start audio output"}))
            .unwrap();
        assert_eq!(e.toast.unwrap().1, ToastKind::Error);
        assert_eq!(p.last_error.as_deref(), Some("Couldn't start audio output"));
        let e = p.apply_event("spotify-auth", &json!({"state":"url","url":"https://x"})).unwrap();
        assert_eq!(e.open_url.as_deref(), Some("https://x"));
        p.apply_event("spotify-auth", &json!({"state":"signed_in","name":"U"}));
        assert_eq!(p.spotify["signedIn"], true);
        p.apply_event("playback-state", &json!("paused"));
        assert!(p.paused);
    }

    #[test]
    fn snapshot_seeds_everything() {
        let mut p = Playback::default();
        p.load_snapshot(
            &json!({"playback":{"now":{"videoId":"x","rating":"like"},"position":3.0,"duration":90.0,
                "paused":true,"volume":40},"queue":{"items":[{"video_id":"x"}],"currentIndex":0},
                "auth":{"signedIn":true}}),
            false,
        );
        assert!(p.paused && p.volume == 40.0 && p.rating == "like");
        assert_eq!(p.queue_items.len(), 1);
        assert_eq!(p.auth["signedIn"], true);
    }
}
