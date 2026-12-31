pub mod video;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

use libmpv2::events::{Event, EventContext, PropertyData};
use libmpv2::{Format, Mpv};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{}", friendly_error(.0))]
    Mpv(#[from] libmpv2::Error),
    #[error("Pitch shifting isn't available in this build")]
    NoPitchFilter,
}

#[derive(Debug, Clone)]
pub enum PlayerEvent {
    Position(f64),
    Duration(f64),
    Playing(bool),
    TrackEnded,
    TrackFailed(String),
    Error(String),
}

const EOF: i32 = 0;

fn friendly_error(e: &libmpv2::Error) -> String {
    use libmpv2::mpv_error;
    match e {
        libmpv2::Error::Loadfile { error } => friendly_error(error),
        libmpv2::Error::Raw(code) => match *code {
            mpv_error::LoadingFailed => {
                "Couldn't load this track: the connection dropped or its stream link was refused"
                    .to_owned()
            }
            mpv_error::NothingToPlay => "This stream contains no playable audio".to_owned(),
            mpv_error::UnknownFormat => "Unrecognized audio format".to_owned(),
            mpv_error::Command => "The song isn't ready yet, try again in a moment".to_owned(),
            mpv_error::AoInitFailed => "Couldn't start audio output".to_owned(),
            other => format!("Playback failed (mpv error {other})"),
        },
        other => format!("Playback failed ({other})"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EqBand {
    pub frequency: f64,
    pub gain: f64,
    pub q: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ParametricEq {
    pub enabled: bool,
    pub bands: [EqBand; 20],
}

impl Default for ParametricEq {
    fn default() -> Self {
        const HZ: [f64; 20] = [
            32.0, 45.0, 64.0, 90.0, 125.0, 180.0, 250.0, 350.0, 500.0, 700.0, 1000.0, 1400.0,
            2000.0, 2800.0, 4000.0, 5600.0, 8000.0, 11000.0, 15000.0, 19000.0,
        ];
        Self {
            enabled: false,
            bands: std::array::from_fn(|i| EqBand { frequency: HZ[i], gain: 0.0, q: 1.0 }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AudioFx {
    pub speed: f64,
    pub semitones: i32,
    pub reverb: f64,
    #[serde(rename = "bass")]
    pub bass_db: f64,
    pub width: f64,
    #[serde(default)]
    pub eq: ParametricEq,
    #[serde(default)]
    pub preamp: f64,
    #[serde(default = "yes")]
    pub headroom: bool,
    #[serde(default)]
    pub crossfeed: f64,
}

fn yes() -> bool {
    true
}

impl AudioFx {
    pub fn boost(&self) -> f64 {
        let bands: Vec<_> = self.eq.bands.iter().filter(|b| b.gain != 0.0).collect();
        let eq = self.eq.enabled && !bands.is_empty();
        if !eq && self.bass_db == 0.0 {
            return 0.0;
        }
        (0..=240)
            .map(|i| {
                let hz = 20.0 * 1000f64.powf(i as f64 / 240.0);
                let eq: f64 = if eq { bands.iter().map(|b| peak_db(b, hz)).sum() } else { 0.0 };
                eq + shelf_db(self.bass_db, hz)
            })
            .fold(0.0, f64::max)
    }
    pub fn level(&self) -> f64 {
        self.preamp - if self.headroom { self.boost() * HEADROOM } else { 0.0 }
    }
}

const HEADROOM: f64 = 0.65;
const RATE: f64 = 48_000.0;

fn response(b: [f64; 3], a: [f64; 3], hz: f64) -> f64 {
    let w = std::f64::consts::TAU * hz / RATE;
    let size = |c: [f64; 3]| {
        let re = c[0] + c[1] * w.cos() + c[2] * (2.0 * w).cos();
        let im = c[1] * w.sin() + c[2] * (2.0 * w).sin();
        re * re + im * im
    };
    10.0 * (size(b) / size(a)).log10()
}
fn peak_db(band: &EqBand, hz: f64) -> f64 {
    let w = std::f64::consts::TAU * band.frequency / RATE;
    let (k, amp) = (w.sin() / (2.0 * band.q), 10f64.powf(band.gain / 40.0));
    let mid = -2.0 * w.cos();
    response([1.0 + k * amp, mid, 1.0 - k * amp], [1.0 + k / amp, mid, 1.0 - k / amp], hz)
}
fn shelf_db(gain: f64, hz: f64) -> f64 {
    if gain == 0.0 {
        return 0.0;
    }
    let w = std::f64::consts::TAU * BASS_HZ / RATE;
    let amp = 10f64.powf(gain / 40.0);
    let (c, k) = (w.cos(), 2.0 * amp.sqrt() * w.sin() / (2.0 * BASS_Q));
    let (up, down) = (amp + 1.0, amp - 1.0);
    let b = [amp * (up - down * c + k), 2.0 * amp * (down - up * c), amp * (up - down * c - k)];
    let a = [up + down * c + k, -2.0 * (down + up * c), up + down * c - k];
    response(b, a, hz)
}
const BASS_HZ: f64 = 110.0;
const BASS_Q: f64 = 0.6;

impl Default for AudioFx {
    fn default() -> Self {
        AudioFx {
            speed: 1.0,
            semitones: 0,
            reverb: 0.0,
            bass_db: 0.0,
            width: 0.0,
            eq: ParametricEq::default(),
            preamp: 0.0,
            headroom: true,
            crossfeed: 0.0,
        }
    }
}

struct Deck {
    mpv: Arc<Mpv>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Deck {
    fn drop(&mut self) {
        // EventContext borrows mpv's raw handle. Stop its reader before destroying that handle.
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub struct Player {
    decks: parking_lot::RwLock<[Option<Deck>; 2]>,
    on_air: Arc<AtomicUsize>,
    cache_dir: String,
    tx: tokio::sync::mpsc::UnboundedSender<PlayerEvent>,
    events: Option<UnboundedReceiver<PlayerEvent>>,
    /// Event-driven mirror of mpv `idle-active`. Lifecycle code must not synchronously query mpv
    /// from the async event pump: that can race/stall during pause and gapless transitions.
    idle_active: Arc<AtomicBool>,
    af: parking_lot::Mutex<(Option<f64>, AudioFx)>,
    level: Arc<Level>,
    looping: AtomicBool,
}

struct Level {
    set: parking_lot::Mutex<(f64, f64)>,
    fade: AtomicU64,
    fading: AtomicBool,
}

impl Level {
    fn at(&self, gain: f64) -> f64 {
        let (slider, duck) = *self.set.lock();
        slider * (gain * duck).clamp(0.0, 1.0).cbrt()
    }
}

impl Player {
    pub fn new(cache_dir: &str) -> Result<Self, Error> {
        let (tx, rx) = unbounded_channel();
        let player = Player {
            decks: parking_lot::RwLock::new([None, None]),
            on_air: Arc::new(AtomicUsize::new(0)),
            cache_dir: cache_dir.to_owned(),
            tx,
            events: Some(rx),
            idle_active: Arc::new(AtomicBool::new(true)),
            af: parking_lot::Mutex::new((None, AudioFx::default())),
            level: Arc::new(Level {
                set: parking_lot::Mutex::new((100.0, 1.0)),
                fade: AtomicU64::new(0),
                fading: AtomicBool::new(false),
            }),
            looping: AtomicBool::new(false),
        };
        let deck = player.deck(0)?;
        player.decks.write()[0] = Some(deck);
        Ok(player)
    }

    fn deck(&self, index: usize) -> Result<Deck, Error> {
        // libmpv requires LC_NUMERIC=="C" to parse internal option values; Tauri/GTK's init
        // resets the process locale from the system locale first, which makes mpv_create()
        // return null (Note: locale reset only, revisit if other LC_* categories start
        // tripping mpv too).
        unsafe {
            libc::setlocale(libc::LC_NUMERIC, c"C".as_ptr());
        }

        let mpv = Mpv::with_initializer(|init| {
            for (name, value) in [
                ("load-scripts", "no"),
                ("ytdl", "no"),
                ("osc", "no"),
                ("load-stats-overlay", "no"),
                ("load-console", "no"),
                ("load-auto-profiles", "no"),
                ("load-select", "no"),
                ("load-positioning", "no"),
                ("load-commands", "no"),
                ("load-context-menu", "no"),
                ("demuxer-max-bytes", "16MiB"),
                ("demuxer-max-back-bytes", "8MiB"),
                ("curl-buffer-size", "512KiB"),
                ("curl-max-retries", "12"),
            ] {
                let _ = init.set_option(name, value);
            }
            #[cfg(test)]
            init.set_option("ao", "null")?;
            Ok(())
        })?;
        mpv.set_property("vid", "no")?;
        mpv.set_property("gapless-audio", "yes")?;
        mpv.set_property("cache", "yes")?;
        mpv.set_property("cache-on-disk", "yes")?;
        mpv.set_property("demuxer-cache-dir", self.cache_dir.as_str())?;
        let mpv = Arc::new(mpv);

        let ev = EventContext::new(mpv.ctx);
        ev.disable_deprecated_events().ok();
        ev.observe_property("time-pos", Format::Double, 0)?;
        ev.observe_property("duration", Format::Double, 1)?;
        ev.observe_property("pause", Format::Flag, 2)?;
        ev.observe_property("idle-active", Format::Flag, 3)?;

        let stop = Arc::new(AtomicBool::new(false));
        let (tx, idle, halt) = (self.tx.clone(), self.idle_active.clone(), stop.clone());
        let on_air = self.on_air.clone();
        let thread = std::thread::Builder::new()
            .name("mpv-events".into())
            .spawn(move || event_loop(ev, tx, idle, halt, on_air, index))
            .expect("spawn mpv event thread");
        Ok(Deck { mpv, stop, thread: Some(thread) })
    }

    fn mpv(&self) -> Arc<Mpv> {
        let decks = self.decks.read();
        decks[self.on_air.load(Ordering::Acquire)].as_ref().expect("a deck is on air").mpv.clone()
    }

    pub fn crossfade(
        &self,
        url: &str,
        headers: &HashMap<String, String>,
        gain_db: Option<f64>,
        title: &str,
        options: &[String],
        secs: f64,
    ) -> Result<(), Error> {
        let old = self.on_air.load(Ordering::Acquire);
        let new = 1 - old;
        if self.decks.read()[new].is_none() {
            let deck = self.deck(new)?;
            self.decks.write()[new] = Some(deck);
        }
        let from = self.mpv();
        let to = self.decks.read()[new].as_ref().expect("just made").mpv.clone();
        let turn = self.level.fade.fetch_add(1, Ordering::AcqRel) + 1;
        let before = self.af.lock().0;
        let begin = || -> Result<(), Error> {
            self.on_air.store(new, Ordering::Release);
            to.set_property("volume", 0.0)?;
            to.set_property("pause", false)?;
            self.set_speed(self.af.lock().1.speed)?;
            to.set_property(
                "loop-file",
                if self.looping.load(Ordering::Relaxed) { "inf" } else { "no" },
            )?;
            self.apply_headers(headers)?;
            self.set_gain(gain_db)?;
            to.command(
                "loadfile",
                &[&quoted(url), "replace", "-1", &file_options(title, options)],
            )?;
            Ok(())
        };
        if let Err(e) = begin() {
            self.on_air.store(old, Ordering::Release);
            self.af.lock().0 = before;
            return Err(e);
        }
        self.idle_active.store(false, Ordering::Release);
        self.level.fading.store(true, Ordering::Release);
        let level = self.level.clone();
        let spawned = std::thread::Builder::new().name("crossfade".into()).spawn(move || {
            let mine = || level.fade.load(Ordering::Acquire) == turn;
            let step = std::time::Duration::from_millis(30);
            let asked = std::time::Instant::now();
            while mine()
                && asked.elapsed().as_secs() < 4
                && !to.get_property::<f64>("time-pos").is_ok_and(|p| p > 0.0)
            {
                std::thread::sleep(step);
            }
            let start = std::time::Instant::now();
            while mine() {
                let t = (start.elapsed().as_secs_f64() / secs).min(1.0);
                let (sin, cos) = (t * std::f64::consts::FRAC_PI_2).sin_cos();
                let _ = to.set_property("volume", level.at(sin));
                let _ = from.set_property("volume", level.at(cos));
                if t >= 1.0 {
                    break;
                }
                std::thread::sleep(step);
            }
            if mine() {
                level.fading.store(false, Ordering::Release);
                let _ = from.command("stop", &[]);
            }
        });
        if spawned.is_err() {
            self.cut();
        }
        Ok(())
    }

    fn cut(&self) {
        self.level.fade.fetch_add(1, Ordering::AcqRel);
        self.level.fading.store(false, Ordering::Release);
        let on_air = self.on_air.load(Ordering::Acquire);
        if let Some(d) = &self.decks.read()[1 - on_air] {
            let _ = d.mpv.command("stop", &[]);
        }
        let _ = self.mpv().set_property("volume", self.level.at(1.0));
    }

    pub fn drop_spare(&self) {
        self.cut();
        let spare = self.decks.write()[1 - self.on_air.load(Ordering::Acquire)].take();
        drop(spare);
    }

    pub fn duck(&self, left: f64) -> Result<(), Error> {
        self.level.set.lock().1 = left.clamp(0.0, 1.0);
        self.show_level()
    }

    fn show_level(&self) -> Result<(), Error> {
        if !self.level.fading.load(Ordering::Acquire) {
            self.mpv().set_property("volume", self.level.at(1.0))?;
        }
        Ok(())
    }

    pub fn take_events(&mut self) -> Option<UnboundedReceiver<PlayerEvent>> {
        self.events.take()
    }

    pub fn load(
        &self,
        url: &str,
        headers: &HashMap<String, String>,
        gain_db: Option<f64>,
        title: &str,
        options: &[String],
    ) -> Result<(), Error> {
        self.cut();
        self.apply_headers(headers)?;
        self.set_gain(gain_db)?;
        self.mpv()
            .command("loadfile", &[&quoted(url), "replace", "-1", &file_options(title, options)])?;
        // Close→pause can happen before mpv's property notification reaches the event thread. Mark the
        // session loaded immediately so background lifecycle can never mistake that tiny transition
        // window for an empty player.
        self.idle_active.store(false, Ordering::Release);
        Ok(())
    }

    pub fn enqueue(&self, url: &str, title: &str) -> Result<(), Error> {
        self.mpv().command("loadfile", &[&quoted(url), "append", "-1", &title_option(title)])?;
        Ok(())
    }

    pub fn clear_playlist(&self) -> Result<(), Error> {
        self.mpv().command("playlist-clear", &[])?;
        Ok(())
    }

    pub fn is_idle(&self) -> bool {
        self.mpv().get_property::<bool>("idle-active").unwrap_or(true)
    }

    pub fn media_title(&self) -> Option<String> {
        self.mpv().get_property::<String>("media-title").ok()
    }

    pub fn has_loaded_media(&self) -> bool {
        !self.idle_active.load(Ordering::Acquire)
    }

    pub fn play(&self) -> Result<(), Error> {
        self.mpv().set_property("pause", false)?;
        Ok(())
    }

    pub fn pause(&self) -> Result<(), Error> {
        self.cut();
        self.mpv().set_property("pause", true)?;
        Ok(())
    }

    pub fn stop(&self) -> Result<(), Error> {
        self.cut();
        self.mpv().command("stop", &[])?;
        self.idle_active.store(true, Ordering::Release);
        Ok(())
    }

    pub fn toggle(&self) -> Result<(), Error> {
        self.cut();
        self.mpv().command("cycle", &["pause"])?;
        Ok(())
    }

    pub fn set_loop_file(&self, on: bool) -> Result<(), Error> {
        self.looping.store(on, Ordering::Relaxed);
        self.mpv().set_property("loop-file", if on { "inf" } else { "no" })?;
        Ok(())
    }

    pub fn position(&self) -> Option<f64> {
        self.mpv().get_property::<f64>("time-pos").ok().filter(|p| p.is_finite())
    }

    pub fn decoding(&self) -> (Option<String>, Option<f64>, Option<i64>) {
        let mpv = self.mpv();
        (
            mpv.get_property("audio-codec-name").ok(),
            mpv.get_property("audio-bitrate").ok(),
            mpv.get_property("audio-params/samplerate").ok(),
        )
    }

    pub fn seek(&self, position_secs: f64) -> Result<(), Error> {
        self.cut();
        self.mpv().command("seek", &[&position_secs.to_string(), "absolute"])?;
        Ok(())
    }

    /// Set output volume (0–100).
    pub fn set_volume(&self, volume: i64) -> Result<(), Error> {
        self.level.set.lock().0 = perceptual_to_mpv(volume);
        self.show_level()
    }

    fn apply_headers(&self, headers: &HashMap<String, String>) -> Result<(), Error> {
        if let Some(ua) = headers.get("User-Agent").or_else(|| headers.get("user-agent")) {
            self.mpv().set_property("user-agent", ua.as_str())?;
        }
        let fields: String = headers
            .iter()
            .filter(|(k, _)| !k.eq_ignore_ascii_case("user-agent"))
            .map(|(k, v)| format!("{k}: {v}"))
            .collect::<Vec<_>>()
            .join(",");
        self.mpv().set_property("http-header-fields", fields.as_str())?;
        Ok(())
    }

    // Note: set on advance, so the head of a gapless track carries the old gain for the event
    // round-trip (a few ms) and the filter chain reinits mid-stream.
    pub fn set_gain(&self, gain_db: Option<f64>) -> Result<(), Error> {
        self.af.lock().0 = gain_db;
        self.apply_af()
    }

    pub fn set_speed(&self, speed: f64) -> Result<(), Error> {
        self.mpv().set_property("speed", speed.clamp(0.25, 2.0))?;
        Ok(())
    }

    pub fn set_fx(&self, fx: &AudioFx) -> Result<(), Error> {
        self.set_speed(fx.speed)?;
        let previous = std::mem::replace(&mut self.af.lock().1, *fx);
        if let Err(e) = self.apply_af() {
            // No librubberband: mpv rejected the *whole* chain, loudness gain included, so put the
            // old fx back rather than leave every later set_gain failing. (mpv never applied the
            // bad chain, so this restores what is already playing.)
            self.af.lock().1 = previous;
            let _ = self.apply_af();
            return Err(if fx.semitones == 0 { e } else { Error::NoPitchFilter });
        }
        Ok(())
    }

    fn apply_af(&self) -> Result<(), Error> {
        let (gain_db, fx) = *self.af.lock();
        self.mpv().set_property("af", af_chain(gain_db, &fx).as_str())?;
        Ok(())
    }
}

fn af_chain(gain_db: Option<f64>, fx: &AudioFx) -> String {
    let mut chain = Vec::new();
    let level = (fx.level() * 100.0).round() / 100.0;
    let start = gain_db.unwrap_or(0.0) + level;
    if gain_db.is_some() || level != 0.0 {
        chain.push(format!("lavfi=[volume={}dB]", (start * 100.0).round() / 100.0));
    }
    if fx.eq.enabled {
        let bands: Vec<String> = fx
            .eq
            .bands
            .iter()
            .filter(|b| b.gain.abs() >= 0.0001)
            .map(|b| format!("equalizer=f={}:t=q:w={}:g={}", b.frequency, b.q, b.gain))
            .collect();
        if !bands.is_empty() {
            chain.push(format!("lavfi=[{}]", bands.join(",")));
        }
    }
    if fx.semitones != 0 {
        chain.push(format!(
            "{}=pitch-scale={}",
            pitch_filter(),
            2f64.powf(fx.semitones as f64 / 12.0)
        ));
    }
    if fx.reverb > 0.0 {
        chain.push(format!(
            "lavfi=[aecho=0.8:0.9:40|80|120:{}|{}|{}]",
            0.4 * fx.reverb,
            0.3 * fx.reverb,
            0.2 * fx.reverb
        ));
    }
    if fx.bass_db != 0.0 {
        chain.push(format!("lavfi=[bass=g={}:f={BASS_HZ}:w={BASS_Q}]", fx.bass_db));
    }
    if fx.width > 0.0 {
        chain.push(format!("lavfi=[extrastereo=m={}:c=0]", 1.0 + fx.width));
    }
    if fx.crossfeed > 0.0 {
        chain.push(format!("lavfi=[crossfeed=strength={}:level_in=1]", 0.6 * fx.crossfeed));
    }
    if level > 0.0 || fx.boost() > 0.0 || fx.width > 0.0 {
        chain.push("lavfi=[alimiter=limit=0.97:attack=5:release=80:level=0:latency=1]".into());
    }
    // Otherwise ffmpeg starts one thread per core for each filter, for almost no work.
    for f in chain.iter_mut().filter(|f| f.starts_with("lavfi=[")) {
        f.push_str(ONE_THREAD);
    }
    chain.join(",")
}
const ONE_THREAD: &str = ":o=[threads=1]";

#[cfg(test)]
static NO_RUBBERBAND: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn pitch_filter() -> &'static str {
    #[cfg(test)]
    if NO_RUBBERBAND.load(std::sync::atomic::Ordering::Relaxed) {
        return "rubberband_this_build_does_not_have";
    }
    "rubberband"
}

fn event_loop(
    mut ev: EventContext,
    tx: tokio::sync::mpsc::UnboundedSender<PlayerEvent>,
    idle_active: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    on_air: Arc<AtomicUsize>,
    me: usize,
) {
    // Playback state is derived from two properties, never polled: mpv answers `mpv_get_property`
    // synchronously on its core lock, so asking it from the app's async event pump can stall that
    // pump exactly when mpv is busiest (a gapless transition opening the next stream) — and a
    // stalled pump stops draining mpv's events, so track-end is never handled and playback wedges.
    let mut paused = false;
    let mut idle = true;
    let mut playing = false;
    while !stop.load(Ordering::Acquire) {
        match ev.wait_event(1.0) {
            Some(Ok(event)) => {
                let out = match event {
                    Event::PropertyChange {
                        name: "time-pos",
                        change: PropertyData::Double(p),
                        ..
                    } => Some(PlayerEvent::Position(p)),
                    Event::PropertyChange {
                        name: "duration",
                        change: PropertyData::Double(d),
                        ..
                    } => Some(PlayerEvent::Duration(d)),
                    Event::PropertyChange {
                        name: "pause", change: PropertyData::Flag(p), ..
                    } => {
                        paused = p;
                        None
                    }
                    Event::PropertyChange {
                        name: "idle-active",
                        change: PropertyData::Flag(i),
                        ..
                    } => {
                        idle = i;
                        if on_air.load(Ordering::Acquire) == me {
                            idle_active.store(i, Ordering::Release);
                        }
                        None
                    }
                    Event::EndFile(reason) => match reason as i32 {
                        EOF => Some(PlayerEvent::TrackEnded),
                        _ => None,
                    },
                    _ => None,
                };
                let heard = on_air.load(Ordering::Acquire) == me;
                if let Some(e) = out.filter(|_| heard) {
                    if tx.send(e).is_err() {
                        break;
                    }
                }
                let now = !paused && !idle;
                if now != playing {
                    playing = now;
                    if heard && tx.send(PlayerEvent::Playing(now)).is_err() {
                        break;
                    }
                }
            }
            Some(Err(e)) => {
                // libmpv2 routes MPV_EVENT_END_FILE with an error (dead URL, 403, bad format)
                // through here instead of Event::EndFile — in our usage (no async get/set/command
                // replies) an Err from wait_event *is* a failed track.
                if on_air.load(Ordering::Acquire) == me
                    && tx.send(PlayerEvent::TrackFailed(friendly_error(&e))).is_err()
                {
                    break;
                }
            }
            None => {}
        }
    }
}

fn quoted(arg: &str) -> String {
    format!("\"{}\"", arg.replace('\\', "\\\\").replace('"', "\\\""))
}

fn title_option(title: &str) -> String {
    quoted(&format!("force-media-title=%{}%{}", title.len(), title))
}

pub fn starting_at(secs: f64) -> String {
    format!("start={secs:.3}")
}

fn file_options(title: &str, extra: &[String]) -> String {
    if extra.is_empty() {
        return title_option(title);
    }
    let mut list = format!("force-media-title=%{}%{}", title.len(), title);
    for opt in extra {
        list.push(',');
        list.push_str(opt);
    }
    quoted(&list)
}

/// Slider percent → mpv `volume` value, over a 60 dB range. mpv applies gain = (v/100)³, i.e.
/// 60·log10(v/100) dB, so v = 100·10^(−(1−s/100)^1.5) yields −60·(1−s/100)^1.5 dB: 50% is −21
/// dB, 25% is −39 dB, 1% is −59 dB. 0 stays a hard mute.
fn perceptual_to_mpv(percent: i64) -> f64 {
    if percent <= 0 {
        return 0.0;
    }
    100.0 * 10f64.powf(-(1.0 - percent.min(100) as f64 / 100.0).powf(1.5))
}

#[cfg(test)]
mod tests {
    use super::{af_chain, perceptual_to_mpv, quoted, AudioFx};

    #[test]
    fn a_crossfade_overlaps_two_songs() {
        use super::{Player, PlayerEvent};
        use std::time::Duration;
        let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
        let dir = std::env::temp_dir().join("duskytunes-fade-test");
        std::fs::create_dir_all(&dir).unwrap();
        let mut p = Player::new(dir.to_str().unwrap()).unwrap();
        let mut events = p.take_events().unwrap();
        let none = Default::default();
        let tone = |hz: u32, len: u32| format!("av://lavfi:sine=frequency={hz}:duration={len}");
        p.set_volume(100).unwrap();
        p.load(&tone(440, 60), &none, None, "one", &[]).unwrap();
        wait(600);
        let one = p.mpv();
        p.crossfade(&tone(660, 60), &none, Some(-2.0), "two", &[], 1.2).unwrap();
        wait(700);
        let two = p.mpv();
        assert!(!std::sync::Arc::ptr_eq(&one, &two));
        let volume = |m: &libmpv2::Mpv| m.get_property::<f64>("volume").unwrap();
        assert!(volume(&one) > 1.0 && volume(&one) < 99.0, "going: {}", volume(&one));
        assert!(volume(&two) > 1.0, "coming: {}", volume(&two));
        assert_eq!(p.media_title().as_deref(), Some("two"));
        assert!(two.get_property::<String>("af").unwrap().contains("volume=-2dB"));
        wait(1500);
        assert_eq!(volume(&two), 100.0);
        assert!(one.get_property::<bool>("idle-active").unwrap(), "the old song was let go");
        assert!(p.has_loaded_media());
        p.crossfade(&tone(880, 60), &none, None, "three", &[], 5.0).unwrap();
        wait(500);
        p.crossfade(&tone(220, 60), &none, None, "four", &[], 5.0).unwrap();
        wait(300);
        p.pause().unwrap();
        wait(200);
        assert_eq!(p.media_title().as_deref(), Some("four"));
        assert_eq!(volume(&p.mpv()), 100.0);
        p.drop_spare();
        let mut ends = 0;
        while let Ok(e) = events.try_recv() {
            ends += usize::from(matches!(e, PlayerEvent::TrackEnded | PlayerEvent::TrackFailed(_)));
        }
        assert_eq!(ends, 0, "nobody was told of the end of a song that was faded out");
    }

    #[test]
    fn chain_builds_each_effect() {
        let plain = |gain, fx: &AudioFx| {
            let c = af_chain(gain, fx);
            assert_eq!(c.matches("lavfi=[").count(), c.matches(super::ONE_THREAD).count(), "{c}");
            c.replace(super::ONE_THREAD, "")
        };
        assert_eq!(plain(None, &AudioFx::default()), "");
        assert_eq!(plain(Some(-3.5), &AudioFx::default()), "lavfi=[volume=-3.5dB]");
        assert_eq!(plain(None, &fx(0.0, 0.0, 0.0, 12)), "rubberband=pitch-scale=2");
        assert!(plain(None, &fx(0.0, 0.0, 0.0, 1)).ends_with("1.0594630943592953"));
        assert_eq!(
            plain(None, &fx(1.0, 0.0, 0.0, 0)),
            "lavfi=[aecho=0.8:0.9:40|80|120:0.4|0.3|0.2]"
        );
        assert_eq!(
            plain(None, &fx(0.5, 0.0, 0.0, 0)),
            "lavfi=[aecho=0.8:0.9:40|80|120:0.2|0.15|0.1]"
        );
        assert_eq!(plain(None, &fx(0.0, -8.0, 0.0, 0)), "lavfi=[bass=g=-8:f=110:w=0.6]");
        assert_eq!(
            plain(None, &fx(0.0, 0.0, 0.5, 0)),
            format!("lavfi=[extrastereo=m=1.5:c=0],{LIMIT}")
        );
        assert_eq!(
            plain(Some(-6.0), &fx(1.0, -6.0, 0.5, -12)),
            "lavfi=[volume=-6dB],rubberband=pitch-scale=0.5,\
             lavfi=[aecho=0.8:0.9:40|80|120:0.4|0.3|0.2],\
             lavfi=[bass=g=-6:f=110:w=0.6],\
             lavfi=[extrastereo=m=1.5:c=0],"
                .to_owned()
                + LIMIT
        );
    }
    const LIMIT: &str = "lavfi=[alimiter=limit=0.97:attack=5:release=80:level=0:latency=1]";

    #[test]
    fn a_boost_makes_its_own_room() {
        let band = super::EqBand { frequency: 1000.0, gain: 6.0, q: 1.0 };
        assert!((super::peak_db(&band, 1000.0) - 6.0).abs() < 1e-6);
        assert!(super::peak_db(&band, 60.0).abs() < 0.1);
        assert!(
            (super::shelf_db(8.0, 20.0) - 8.0).abs() < 0.6
                && super::shelf_db(8.0, 5000.0).abs() < 0.1
        );
        let mut fx = fx(0.0, 0.0, 0.0, 0);
        fx.eq.enabled = true;
        fx.eq.bands[10].gain = 6.0;
        assert!((fx.boost() - 6.0).abs() < 0.05, "{}", fx.boost());
        assert!((fx.level() + 6.0 * super::HEADROOM).abs() < 0.05);
        fx.eq.bands[11].gain = 6.0;
        assert!(fx.boost() > 8.0);
        assert!(af_chain(None, &fx).ends_with(&format!("{LIMIT}{}", super::ONE_THREAD)));
        fx.headroom = false;
        assert_eq!(fx.level(), 0.0);
        fx.headroom = true;
        fx.eq.bands.iter_mut().for_each(|b| b.gain = -3.0);
        assert_eq!(fx.boost(), 0.0);
        assert!(!af_chain(None, &fx).contains("alimiter"));
        let old = r#"{"speed":1,"semitones":0,"reverb":0,"bass":4,"width":0}"#;
        let old: AudioFx = serde_json::from_str(old).unwrap();
        assert!(old.headroom && old.preamp == 0.0 && old.crossfeed == 0.0);
    }

    fn fx(reverb: f64, bass_db: f64, width: f64, semitones: i32) -> AudioFx {
        AudioFx { semitones, reverb, bass_db, width, ..AudioFx::default() }
    }

    #[test]
    fn mpv_keeps_the_gain_through_pitch_changes_and_failures() {
        use super::{AudioFx, Error, Player, NO_RUBBERBAND};
        use std::sync::atomic::Ordering;

        let dir = std::env::temp_dir().join("duskytunes-af-test");
        std::fs::create_dir_all(&dir).unwrap();
        let p = Player::new(dir.to_str().unwrap()).expect("libmpv");
        let af = || p.mpv().get_property::<String>("af").unwrap();
        let pitch = |semitones| AudioFx { semitones, ..AudioFx::default() };

        p.set_gain(Some(-7.7)).unwrap();
        assert!(af().contains("volume=-7.7dB"), "gain missing: {}", af());
        p.set_fx(&pitch(2)).unwrap();
        assert!(af().contains("volume=-7.7dB"), "pitch dropped the gain: {}", af());
        assert!(af().contains("rubberband"), "pitch missing: {}", af());
        p.set_fx(&pitch(0)).unwrap();
        assert!(af().contains("volume=-7.7dB"), "reset dropped the gain: {}", af());
        assert!(!af().contains("rubberband"), "pitch 0 left a filter behind: {}", af());

        p.set_fx(&pitch(-5)).unwrap();
        p.set_gain(Some(-2.5)).unwrap();
        assert!(af().contains("volume=-2.5dB"), "retune missed: {}", af());
        assert!(af().contains("rubberband"), "retune dropped the pitch: {}", af());
        p.set_fx(&pitch(0)).unwrap();

        let before = af();
        NO_RUBBERBAND.store(true, Ordering::Relaxed);
        let err = p.set_fx(&pitch(3)).unwrap_err();
        NO_RUBBERBAND.store(false, Ordering::Relaxed);
        assert!(matches!(err, Error::NoPitchFilter), "rejection must surface: {err}");
        assert_eq!(err.to_string(), "Pitch shifting isn't available in this build");
        assert_eq!(af(), before, "a rejected pitch changed the live chain");
        assert!(af().contains("volume=-2.5dB"), "normalization lost: {}", af());
        p.set_gain(Some(-4.0)).unwrap();
        let after = af();
        assert!(after.contains("volume=-4dB"), "retune after a rejection failed: {after}");
        assert!(!after.contains("rubberband"), "stored pitch survived the rollback: {after}");

        p.set_gain(None).unwrap();
        p.set_fx(&AudioFx {
            reverb: 1.0,
            bass_db: 8.0,
            width: 0.8,
            crossfeed: 0.5,
            ..AudioFx::default()
        })
        .unwrap();
        let live = af();
        assert!(live.contains("aecho"), "reverb missing from live chain: {live}");
        assert!(live.contains("bass"), "bass missing from live chain: {live}");
        for f in ["extrastereo", "crossfeed", "alimiter"] {
            assert!(live.contains(f), "{f} missing from live chain: {live}");
        }
    }

    #[test]
    fn parametric_eq_is_neutral_until_enabled_and_gained() {
        let mut fx = AudioFx { headroom: false, ..AudioFx::default() };
        assert_eq!(af_chain(None, &fx), "");
        fx.eq.enabled = true;
        assert_eq!(af_chain(None, &fx), "");
        fx.eq.bands[10].gain = 3.0;
        let chain = af_chain(Some(-4.0), &fx);
        assert!(chain.starts_with("lavfi=[volume=-4dB]"));
        assert!(chain.contains("lavfi=[equalizer=f=1000:t=q:w=1:g=3]"));
        fx.eq.enabled = false;
        assert!(!af_chain(None, &fx).contains("equalizer="));
    }

    #[test]
    fn paths_survive_mpvs_command_parser() {
        assert_eq!(quoted("/music/My music/a, b.mp3"), "\"/music/My music/a, b.mp3\"");
        assert_eq!(quoted(r#"/m/say "hi".mp3"#), r#""/m/say \"hi\".mp3""#);
        assert_eq!(quoted(r"C:\Music\x.mp3"), r#""C:\\Music\\x.mp3""#);
        assert_eq!(quoted("https://x/y?a=1&b=2"), "\"https://x/y?a=1&b=2\"");
    }

    #[test]
    fn a_song_can_begin_in_the_middle_and_still_repeats_from_the_top() {
        let wait = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
        let p = crate::Player::new("").unwrap();
        p.set_loop_file(true).unwrap();
        let from = [crate::starting_at(8.5)];
        let tone = "av://lavfi:sine=duration=10";
        p.load(tone, &Default::default(), None, "one", &from).unwrap();
        wait(700);
        let at = p.position().unwrap();
        assert!((8.5..9.9).contains(&at), "began at {at}");
        wait(1500);
        let at = p.position().unwrap();
        assert!(at < 3.0, "came round to {at}");
    }

    #[test]
    fn errors_reach_the_user_in_words() {
        let player = crate::Player::new("").unwrap();
        let e = player.seek(30.0).unwrap_err().to_string();
        assert!(e.contains("isn't ready yet"), "{e}");
    }

    #[test]
    fn volume_curve() {
        let db = |s| 60.0 * (perceptual_to_mpv(s) / 100.0).log10();
        assert_eq!(perceptual_to_mpv(0), 0.0);
        assert_eq!(perceptual_to_mpv(100), 100.0);
        assert!((db(50) + 21.21).abs() < 0.01);
        assert!((db(1) + 59.10).abs() < 0.01);
        assert!((1..=100).all(|s| perceptual_to_mpv(s) > perceptual_to_mpv(s - 1)));
        assert!(db(100) - db(99) < db(2) - db(1));
    }
}
