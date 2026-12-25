//! libmpv wrapper. YouTube-agnostic: takes a fully-resolved URL + headers, never
//! a videoId. Gapless via mpv's internal playlist (1-track lookahead fed by the orchestrator).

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
    /// mpv refused a chain carrying the pitch filter, which means this libmpv was built without
    /// librubberband. Its own answer is `Raw(-9)`, so it needs saying in words: this one reaches
    /// the user as a toast.
    #[error("Pitch shifting isn't available in this build")]
    NoPitchFilter,
}

/// Events pumped from mpv's event thread.
#[derive(Debug, Clone)]
pub enum PlayerEvent {
    Position(f64),
    Duration(f64),
    /// Playback started or stopped, emitted only on a real change.
    ///
    /// Derived from mpv's `pause` **and** `idle-active`, because `pause` alone is a trap: it starts
    /// out `false` and a `loadfile` doesn't touch it, so starting a track sets `false` → `false`
    /// and fires **no** property event at all. `idle-active` is the one that actually flips when a
    /// file starts (and when the playlist runs dry). Anything reading playback state off `pause`
    /// alone never hears that a track began, and only recovers on a manual pause/unpause.
    Playing(bool),
    /// One track finished normally (EOF) — orchestrator advances the queue.
    TrackEnded,
    /// One track died (end-file with error, e.g. its URL 403'd). mpv may have auto-advanced
    /// into the next playlist entry or gone idle — the orchestrator asks [`Player::is_idle`].
    TrackFailed(String),
    Error(String),
}

/// mpv end-file reasons (from `mpv_end_file_reason`).
const EOF: i32 = 0;

/// User-facing message for a failed track — raw mpv codes ("Raw(-13)") mean nothing to users.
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

/// The user-tunable audio effects the Sound dialog drives (spec section 7). Applied as one mpv
/// `af` chain alongside the loudness gain; `speed` is mpv's `speed` property, not part of the
/// chain. Serialized `{speed, semitones, reverb, bass, width}` for the socket — `bass_db` is
/// `bass` on the wire.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AudioFx {
    /// Tempo multiplier, 0.25–2.0 (mpv `speed`: time-stretch, pitch preserved).
    pub speed: f64,
    /// Pitch shift in semitones, −12..=12, via the rubberband filter.
    pub semitones: i32,
    /// Reverb depth 0..1: scales the echo decays; 0 omits the filter.
    pub reverb: f64,
    /// Bass shelf gain, −6..+12 dB; 0 omits the filter.
    #[serde(rename = "bass")]
    pub bass_db: f64,
    /// Stereo width 0..1; 0 omits the filter.
    pub width: f64,
    #[serde(default)]
    pub eq: ParametricEq,
    /// Output level in dB, −12..+12, on top of the automatic headroom.
    #[serde(default)]
    pub preamp: f64,
    /// Make room for the boosts before they are applied, so they do not run into the ceiling.
    #[serde(default = "yes")]
    pub headroom: bool,
    /// 0..1: how much of each side the other ear hears, as from speakers. For headphones.
    #[serde(default)]
    pub crossfeed: f64,
}

fn yes() -> bool {
    true
}

impl AudioFx {
    /// How far the equaliser and the bass shelf lift the loudest part of the spectrum, in dB.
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
    /// The level the whole chain starts from. Music seldom peaks where it is boosted, so most of
    /// the boost is set aside and the limiter takes the few peaks left: all of it would only make
    /// everything quieter.
    pub fn level(&self) -> f64 {
        self.preamp - if self.headroom { self.boost() * HEADROOM } else { 0.0 }
    }
}

const HEADROOM: f64 = 0.65;
const RATE: f64 = 48_000.0;

/// |H| in dB of a two-pole filter at `hz`.
fn response(b: [f64; 3], a: [f64; 3], hz: f64) -> f64 {
    let w = std::f64::consts::TAU * hz / RATE;
    let size = |c: [f64; 3]| {
        let re = c[0] + c[1] * w.cos() + c[2] * (2.0 * w).cos();
        let im = c[1] * w.sin() + c[2] * (2.0 * w).sin();
        re * re + im * im
    };
    10.0 * (size(b) / size(a)).log10()
}
/// ffmpeg's `equalizer` with `t=q`.
fn peak_db(band: &EqBand, hz: f64) -> f64 {
    let w = std::f64::consts::TAU * band.frequency / RATE;
    let (k, amp) = (w.sin() / (2.0 * band.q), 10f64.powf(band.gain / 40.0));
    let mid = -2.0 * w.cos();
    response([1.0 + k * amp, mid, 1.0 - k * amp], [1.0 + k / amp, mid, 1.0 - k / amp], hz)
}
/// ffmpeg's `bass` as [`af_chain`] sets it up.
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
    /// Everything off: speed 1×, no pitch shift, no effects — the same filterless path playback
    /// took before the Sound dialog existed.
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

/// One libmpv core and the thread that reads its events.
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

/// The player: one mpv core, and a second one only once a crossfade needs it. Everything below
/// speaks to the deck that is *on air*; the other only ever fades out. Each deck's event loop runs
/// on a dedicated OS thread and pumps [`PlayerEvent`]s, while its deck is on air, into a channel
/// taken once via [`Player::take_events`].
pub struct Player {
    decks: parking_lot::RwLock<[Option<Deck>; 2]>,
    on_air: Arc<AtomicUsize>,
    cache_dir: String,
    tx: tokio::sync::mpsc::UnboundedSender<PlayerEvent>,
    events: Option<UnboundedReceiver<PlayerEvent>>,
    /// Event-driven mirror of mpv `idle-active`. Lifecycle code must not synchronously query mpv
    /// from the async event pump: that can race/stall during pause and gapless transitions.
    idle_active: Arc<AtomicBool>,
    /// `(loudness gain dB, audio-fx)`. mpv's `af` is one global chain, so everything that writes
    /// to it — the loudness gain and every effect in [`AudioFx`] — has to be re-applied together:
    /// a bare `set_property("af", ...)` from any one of them would drop the others' filters.
    af: parking_lot::Mutex<(Option<f64>, AudioFx)>,
    level: Arc<Level>,
    looping: AtomicBool,
}

/// What the volume is made of: the slider, the sleep timer's fade, and which fade is running.
struct Level {
    /// `(slider as mpv's volume, how much of it the sleep timer leaves)`.
    set: parking_lot::Mutex<(f64, f64)>,
    /// Counts up to call off a running crossfade.
    fade: AtomicU64,
    /// A crossfade is setting the volumes, step by step.
    fading: AtomicBool,
}

impl Level {
    /// mpv's `volume` for a deck heard at `gain` (0–1). mpv cubes the property.
    fn at(&self, gain: f64) -> f64 {
        let (slider, duck) = *self.set.lock();
        slider * (gain * duck).clamp(0.0, 1.0).cbrt()
    }
}

impl Player {
    /// Create a player with a disk audio cache under `cache_dir`.
    pub fn new(cache_dir: &str) -> Result<Self, Error> {
        let (tx, rx) = unbounded_channel();
        // mpv starts idle. `load()` flips this eagerly after a successful loadfile command and the
        // observed `idle-active` property remains authoritative thereafter.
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

        // The scripts mpv ships are for its own window: each is a Lua state and a thread. An
        // option this mpv is too old to know is no reason not to play.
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
                // Ten minutes of music either way; the default is sized for video.
                ("demuxer-max-bytes", "16MiB"),
                ("demuxer-max-back-bytes", "8MiB"),
                // mpv sets 4 MiB aside for the download alone. A song needs far less.
                ("curl-buffer-size", "512KiB"),
                // A weak connection deserves more than the usual five tries.
                ("curl-max-retries", "12"),
            ] {
                let _ = init.set_option(name, value);
            }
            #[cfg(test)]
            init.set_option("ao", "null")?;
            Ok(())
        })?;
        mpv.set_property("vid", "no")?; // audio only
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

    /// The core on air.
    fn mpv(&self) -> Arc<Mpv> {
        let decks = self.decks.read();
        decks[self.on_air.load(Ordering::Acquire)].as_ref().expect("a deck is on air").mpv.clone()
    }

    /// Start `url` on the other deck and let the two songs overlap for `secs`: the new one is the
    /// current track from here on, for every method and event. The old one fades out by itself and
    /// is let go; [`Self::load`], pausing, seeking and stopping cut it short.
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
            // The old song is still playing, untouched.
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
            // The new song may still be opening. Until it is heard the old one keeps its level.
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
            // Called off, both decks are in someone else's hands already.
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

    /// End a running crossfade now: the song on air at its own level, the other silent.
    fn cut(&self) {
        self.level.fade.fetch_add(1, Ordering::AcqRel);
        self.level.fading.store(false, Ordering::Release);
        let on_air = self.on_air.load(Ordering::Acquire);
        if let Some(d) = &self.decks.read()[1 - on_air] {
            let _ = d.mpv.command("stop", &[]);
        }
        let _ = self.mpv().set_property("volume", self.level.at(1.0));
    }

    /// Let go of the second core. For when crossfading is turned off.
    pub fn drop_spare(&self) {
        self.cut();
        let spare = self.decks.write()[1 - self.on_air.load(Ordering::Acquire)].take();
        drop(spare);
    }

    /// How much of the volume is left, 0–1, under the slider: the sleep timer's fade.
    pub fn duck(&self, left: f64) -> Result<(), Error> {
        self.level.set.lock().1 = left.clamp(0.0, 1.0);
        self.show_level()
    }

    /// The slider moved. A running crossfade reads it on its next step by itself.
    fn show_level(&self) -> Result<(), Error> {
        if !self.level.fading.load(Ordering::Acquire) {
            self.mpv().set_property("volume", self.level.at(1.0))?;
        }
        Ok(())
    }

    /// Take the event receiver (once).
    pub fn take_events(&mut self) -> Option<UnboundedReceiver<PlayerEvent>> {
        self.events.take()
    }

    /// Load and play a fresh URL, replacing the playlist. `title` names the stream for mpv
    /// (and so for the PipeWire node); without it mpv uses the URL, which for a signed
    /// googlevideo link puts the whole token into the audio graph.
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
        // Close→pause can happen before mpv's property notification reaches the event thread.
        // Mark the session loaded immediately so background lifecycle can never mistake that tiny
        // transition window for an empty player. The observed property corrects this on failure/EOF.
        self.idle_active.store(false, Ordering::Release);
        Ok(())
    }

    /// Append the next track for a gapless transition (the one-track lookahead).
    ///
    /// Note: mpv's `http-header-fields`/`user-agent` are global properties, so appended tracks
    /// inherit the currently-set headers. Ordinary direct-URL streams do not require per-track
    /// cookies; upload-specific headers are handled before a track is loaded.
    pub fn enqueue(&self, url: &str, title: &str) -> Result<(), Error> {
        self.mpv().command("loadfile", &[&quoted(url), "append", "-1", &title_option(title)])?;
        Ok(())
    }

    /// Clear the mpv playlist (e.g. when the user jumps to a new track).
    pub fn clear_playlist(&self) -> Result<(), Error> {
        self.mpv().command("playlist-clear", &[])?;
        Ok(())
    }

    /// True when mpv has nothing loaded (playlist exhausted or the last load failed). The
    /// orchestrator uses this after a track ends/fails to tell "gaplessly advanced into the
    /// lookahead" apart from "stalled — load the next track explicitly".
    pub fn is_idle(&self) -> bool {
        self.mpv().get_property::<bool>("idle-active").unwrap_or(true)
    }

    /// The title mpv reports for the current file (the per-file `force-media-title` once set).
    pub fn media_title(&self) -> Option<String> {
        self.mpv().get_property::<String>("media-title").ok()
    }

    /// Cheap event-driven loaded-media state for background lifecycle decisions. Unlike
    /// [`Self::is_idle`], this never takes mpv's core lock and therefore cannot turn a transient
    /// property-query failure during Pause into a false "nothing loaded" result.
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

    /// Stop the current mpv session without destroying the player. Used only for an explicit
    /// application quit: unlike Pause, Stop means there is no resumable background session.
    pub fn stop(&self) -> Result<(), Error> {
        self.cut();
        self.mpv().command("stop", &[])?;
        // The observed idle-active event remains authoritative, but flip eagerly so shutdown and
        // lifecycle code cannot race the event thread during an explicit quit.
        self.idle_active.store(true, Ordering::Release);
        Ok(())
    }

    pub fn toggle(&self) -> Result<(), Error> {
        self.cut();
        self.mpv().command("cycle", &["pause"])?;
        Ok(())
    }

    /// Loop the current file seamlessly (repeat-one). mpv restarts the file at EOF *without*
    /// emitting end-file, so the queue logic upstream never advances while this is on — by design.
    pub fn set_loop_file(&self, on: bool) -> Result<(), Error> {
        self.looping.store(on, Ordering::Relaxed);
        self.mpv().set_property("loop-file", if on { "inf" } else { "no" })?;
        Ok(())
    }

    /// Read the current mpv position for an explicit state snapshot. This is intentionally not
    /// used by the event pump; it is a low-frequency recovery path for newly opened or stale UIs.
    pub fn position(&self) -> Option<f64> {
        self.mpv().get_property::<f64>("time-pos").ok().filter(|p| p.is_finite())
    }

    /// The codec, bits a second and sample rate of what is being decoded.
    pub fn decoding(&self) -> (Option<String>, Option<f64>, Option<i64>) {
        let mpv = self.mpv();
        (
            mpv.get_property("audio-codec-name").ok(),
            mpv.get_property("audio-bitrate").ok(),
            mpv.get_property("audio-params/samplerate").ok(),
        )
    }

    /// Absolute seek in seconds.
    pub fn seek(&self, position_secs: f64) -> Result<(), Error> {
        self.cut();
        self.mpv().command("seek", &[&position_secs.to_string(), "absolute"])?;
        Ok(())
    }

    /// Set output volume (0–100). The slider percent is perceptual, not mpv's raw scale:
    /// mpv cubes its `volume` property (gain = (v/100)³), which makes a 10-step drag near
    /// the bottom jump ~18 dB while the same drag near the top moves ~3 dB. Map the percent
    /// onto a 60 dB loudness range instead (see [`perceptual_to_mpv`]), so steps stay roughly
    /// the same size and the bottom of the slider is actually quiet rather than just near-floor.
    pub fn set_volume(&self, volume: i64) -> Result<(), Error> {
        self.level.set.lock().0 = perceptual_to_mpv(volume);
        self.show_level()
    }

    fn apply_headers(&self, headers: &HashMap<String, String>) -> Result<(), Error> {
        // User-Agent has its own mpv property; everything else joins http-header-fields.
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

    /// Apply a per-track loudness gain (dB) as an mpv `volume` audio filter. Kept
    /// YouTube-agnostic: the caller computes the gain from `loudnessDb` (see `state::loudness_gain`);
    /// this just applies whatever dB it's handed.
    ///
    /// `af` is a **global** mpv property, not a per-playlist-entry one, so a gaplessly-advanced
    /// track keeps whatever the last [`Self::load`] set. The orchestrator has to call this itself
    /// on a gapless advance or every track after the first plays at the first track's gain.
    // Note: set on advance, so the head of a gapless track carries the old gain for the event
    // round-trip (a few ms) and the filter chain reinits mid-stream. If that ever clicks audibly,
    // keep one labelled filter (`af=@gain:lavfi=[volume=0dB]`) and retune it with `af-command`.
    pub fn set_gain(&self, gain_db: Option<f64>) -> Result<(), Error> {
        self.af.lock().0 = gain_db;
        self.apply_af()
    }

    /// Tempo, 0.25–2.0. Pitch is unaffected: `audio-pitch-correction` (mpv's default) time-stretches
    /// rather than resamples, so this is Metrolist's `PlaybackParameters.speed` exactly.
    pub fn set_speed(&self, speed: f64) -> Result<(), Error> {
        self.mpv().set_property("speed", speed.clamp(0.25, 2.0))?;
        Ok(())
    }

    /// Apply the full [`AudioFx`] set. Speed is mpv's own `speed` property; the pitch shift and
    /// the reverb/bass/width filters share the one `af` chain, applied together with the loudness
    /// gain. Pitch is the only part that can fail — a libmpv built without librubberband rejects
    /// the whole chain — so a rejection rolls the fx back to what was playing and re-applies it,
    /// exactly as the old pitch setter did, and surfaces [`Error::NoPitchFilter`] to the user.
    // Note: native `rubberband` only. If a Windows/macOS build ever turns up without it, wire the
    // `lavfi=[rubberband=pitch=...]` fallback here.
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

/// The whole `af` chain: loudness gain with the headroom, then the [`AudioFx`] filters in order —
/// equaliser, pitch (rubberband), reverb (`aecho`), bass shelf (`bass`), stereo width
/// (`extrastereo`), headphone blend (`crossfeed`) — and a limiter where something is boosted. Empty when
/// nothing is in play, so the default path stays exactly the filterless one it was before any of
/// this existed. Each effect is omitted at its neutral value, so a lone gain or a lone reverb is
/// just that one filter.
fn af_chain(gain_db: Option<f64>, fx: &AudioFx) -> String {
    let mut chain = Vec::new();
    // Two decimals: a level that differs by less is not worth a new filter.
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
        // Semitones → frequency multiplier (equal temperament).
        chain.push(format!(
            "{}=pitch-scale={}",
            pitch_filter(),
            2f64.powf(fx.semitones as f64 / 12.0)
        ));
    }
    if fx.reverb > 0.0 {
        // Three taps at 40/80/120 ms; their decays fall 0.4/0.3/0.2 at full depth, scaled down
        // toward silence as the depth drops.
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
        // More of what differs between the sides, up to twice. No delays: what is the same on both
        // sides, the voice above all, stays untouched, and so does the sound in mono.
        chain.push(format!("lavfi=[extrastereo=m={}:c=0]", 1.0 + fx.width));
    }
    if fx.crossfeed > 0.0 {
        chain.push(format!("lavfi=[crossfeed=strength={}:level_in=1]", 0.6 * fx.crossfeed));
    }
    if level > 0.0 || fx.boost() > 0.0 || fx.width > 0.0 {
        // The last few peaks, rounded off instead of cut off.
        chain.push("lavfi=[alimiter=limit=0.97:attack=5:release=80:level=0:latency=1]".into());
    }
    // ffmpeg would start a thread per core for every one of them, for work that takes microseconds.
    for f in chain.iter_mut().filter(|f| f.starts_with("lavfi=[")) {
        f.push_str(ONE_THREAD);
    }
    chain.join(",")
}
const ONE_THREAD: &str = ":o=[threads=1]";

/// Test seam. Set it to reproduce a libmpv built without librubberband: mpv then rejects the whole
/// `af` chain, loudness gain included, which is the failure [`Player::set_fx`] rolls back from.
/// A machine that has the filter can't reach that path any other way. Not compiled into the app.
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
    // These arrive as events; nothing has to ask.
    //
    // mpv reports the initial value of an observed property immediately, so both are seeded here
    // before anything is loaded: `pause: false`, `idle-active: true` ⇒ not playing.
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
                        // STOP/QUIT/REDIRECT are deliberate (loadfile replace, shutdown) — ignore.
                        // ERROR never reaches this arm: libmpv2 surfaces end-file-with-error as
                        // Err from wait_event (see below).
                        _ => None,
                    },
                    _ => None,
                };
                // Off the air there is nothing to tell: the song fading out ends unheard.
                let heard = on_air.load(Ordering::Acquire) == me;
                if let Some(e) = out.filter(|_| heard) {
                    // Receiver dropped ⇒ player gone ⇒ stop the thread.
                    if tx.send(e).is_err() {
                        break;
                    }
                }
                // A gapless advance never touches either property, so no spurious stop/start is
                // emitted between tracks.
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

/// Quote a filename/URL for mpv's command parser.
///
/// libmpv2's `command` builds one space-joined string and hands it to `mpv_command_string`, which
/// splits it back apart on whitespace. So `loadfile /music/My music/a, b.mp3 replace` reaches mpv
/// as six arguments and fails with INVALID_PARAMETER (-4) — which is every local file whose path
/// has a space in it. Inside double quotes mpv only treats `\` specially, so escaping those two
/// characters is the whole job (verified against libmpv: quotes, commas, `$` and backslashes all
/// round-trip byte for byte through `playlist/0/filename`).
fn quoted(arg: &str) -> String {
    format!("\"{}\"", arg.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Per-file `force-media-title` for `loadfile`'s options argument. Two parsers see it: the
/// command-string parser (libmpv2 joins the args into one line) needs the token quoted, and the
/// comma-separated option list inside needs the value length-prefixed (`%len%...`), which takes
/// any bytes verbatim. A per-file option also leaves the gapless lookahead's title untouched.
fn title_option(title: &str) -> String {
    quoted(&format!("force-media-title=%{}%{}", title.len(), title))
}

/// The per-file options argument: the media title plus any extra `key=value` pairs (a raw PCM
/// FIFO's demuxer settings), comma-joined inside one quoted token.
/// The option that lets a file begin `secs` in. A seek right after `loadfile` is refused: mpv only
/// takes one once the file is open.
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

/// Slider percent → mpv `volume` value, over a 60 dB range. mpv applies gain = (v/100)³,
/// i.e. 60·log10(v/100) dB, so v = 100·10^(−(1−s/100)^1.5) yields −60·(1−s/100)^1.5 dB:
/// 50% is −21 dB, 25% is −39 dB, 1% is −59 dB. 0 stays a hard mute.
///
/// The 1.5 exponent buys the low end its range without moving anyone's saved setting much
/// (the old linear-in-dB curve put 50% at −20 dB, this one at −21). Steps are 0.9 dB at the
/// quiet end and 0.3 dB near the top, which is the right way round: fine control is wanted
/// where a dB is loud, and the bottom of the slider needs to reach somewhere quiet.
fn perceptual_to_mpv(percent: i64) -> f64 {
    if percent <= 0 {
        return 0.0;
    }
    100.0 * 10f64.powf(-(1.0 - percent.min(100) as f64 / 100.0).powf(1.5))
}

#[cfg(test)]
mod tests {
    use super::{af_chain, perceptual_to_mpv, quoted, AudioFx};

    /// Two tones on a real libmpv: the second takes over at once for every caller, both sound for a
    /// while, and the first ends without its end being reported.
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
        // Another one right behind it, cut short by a pause: back on the first deck, at full level.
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
        // Every lavfi filter runs on one thread; without that said, for reading:
        let plain = |gain, fx: &AudioFx| {
            let c = af_chain(gain, fx);
            assert_eq!(c.matches("lavfi=[").count(), c.matches(super::ONE_THREAD).count(), "{c}");
            c.replace(super::ONE_THREAD, "")
        };
        // All off: the filterless path is preserved exactly.
        assert_eq!(plain(None, &AudioFx::default()), "");
        // Gain alone.
        assert_eq!(plain(Some(-3.5), &AudioFx::default()), "lavfi=[volume=-3.5dB]");
        // Pitch alone: one semitone up is the twelfth root of two, an octave up is ×2.
        assert_eq!(plain(None, &fx(0.0, 0.0, 0.0, 12)), "rubberband=pitch-scale=2");
        assert!(plain(None, &fx(0.0, 0.0, 0.0, 1)).ends_with("1.0594630943592953"));
        // Reverb alone: decays 0.4/0.3/0.2 scaled by the depth.
        assert_eq!(
            plain(None, &fx(1.0, 0.0, 0.0, 0)),
            "lavfi=[aecho=0.8:0.9:40|80|120:0.4|0.3|0.2]"
        );
        assert_eq!(
            plain(None, &fx(0.5, 0.0, 0.0, 0)),
            "lavfi=[aecho=0.8:0.9:40|80|120:0.2|0.15|0.1]"
        );
        // Bass alone.
        assert_eq!(plain(None, &fx(0.0, -8.0, 0.0, 0)), "lavfi=[bass=g=-8:f=110:w=0.6]");
        // Width alone, and the limiter behind it.
        assert_eq!(
            plain(None, &fx(0.0, 0.0, 0.5, 0)),
            format!("lavfi=[extrastereo=m=1.5:c=0],{LIMIT}")
        );
        // Everything at once, in chain order: gain, pitch, reverb, bass, width.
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
        // The filters' own curves: full gain at the band, nothing far from it.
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
        // Neighbours add up.
        fx.eq.bands[11].gain = 6.0;
        assert!(fx.boost() > 8.0);
        assert!(af_chain(None, &fx).ends_with(&format!("{LIMIT}{}", super::ONE_THREAD)));
        fx.headroom = false;
        assert_eq!(fx.level(), 0.0);
        // Cuts need no room and no limiter.
        fx.headroom = true;
        fx.eq.bands.iter_mut().for_each(|b| b.gain = -3.0);
        assert_eq!(fx.boost(), 0.0);
        assert!(!af_chain(None, &fx).contains("alimiter"));
        // What older versions saved is still read.
        let old = r#"{"speed":1,"semitones":0,"reverb":0,"bass":4,"width":0}"#;
        let old: AudioFx = serde_json::from_str(old).unwrap();
        assert!(old.headroom && old.preamp == 0.0 && old.crossfeed == 0.0);
    }

    /// A convenience constructor: every field but the four under test at its neutral value.
    fn fx(reverb: f64, bass_db: f64, width: f64, semitones: i32) -> AudioFx {
        AudioFx { semitones, reverb, bass_db, width, ..AudioFx::default() }
    }

    /// Everything above is string-building; this drives a real libmpv and reads `af` back out of
    /// it, because the questions that matter ("is the gain still in the chain", "what does mpv keep
    /// when it rejects a chain") are answered by mpv, not by us. Nothing is played, so no audio
    /// device is opened. One test rather than four: `NO_RUBBERBAND` is process-global and cargo
    /// runs tests in parallel.
    #[test]
    fn mpv_keeps_the_gain_through_pitch_changes_and_failures() {
        use super::{AudioFx, Error, Player, NO_RUBBERBAND};
        use std::sync::atomic::Ordering;

        let dir = std::env::temp_dir().join("duskytunes-af-test");
        std::fs::create_dir_all(&dir).unwrap();
        let p = Player::new(dir.to_str().unwrap()).expect("libmpv");
        let af = || p.mpv().get_property::<String>("af").unwrap();
        let pitch = |semitones| AudioFx { semitones, ..AudioFx::default() };

        // 1. Loudness normalization, then a pitch round trip. The gain has to survive both steps.
        p.set_gain(Some(-7.7)).unwrap();
        assert!(af().contains("volume=-7.7dB"), "gain missing: {}", af());
        p.set_fx(&pitch(2)).unwrap();
        assert!(af().contains("volume=-7.7dB"), "pitch dropped the gain: {}", af());
        assert!(af().contains("rubberband"), "pitch missing: {}", af());
        p.set_fx(&pitch(0)).unwrap();
        assert!(af().contains("volume=-7.7dB"), "reset dropped the gain: {}", af());
        assert!(!af().contains("rubberband"), "pitch 0 left a filter behind: {}", af());

        // 2. Gapless advance: the orchestrator retunes the gain for the next track. A pitch the
        // user set must not fall out of the chain when it does.
        p.set_fx(&pitch(-5)).unwrap();
        p.set_gain(Some(-2.5)).unwrap();
        assert!(af().contains("volume=-2.5dB"), "retune missed: {}", af());
        assert!(af().contains("rubberband"), "retune dropped the pitch: {}", af());
        p.set_fx(&pitch(0)).unwrap();

        // 3. A libmpv without librubberband. mpv rejects the chain wholesale, so this is also the
        // case where loudness normalization could silently disappear.
        let before = af();
        NO_RUBBERBAND.store(true, Ordering::Relaxed);
        let err = p.set_fx(&pitch(3)).unwrap_err();
        NO_RUBBERBAND.store(false, Ordering::Relaxed);
        // The user is told, in words. mpv's own answer is `Raw(-9)`, which says nothing.
        assert!(matches!(err, Error::NoPitchFilter), "rejection must surface: {err}");
        assert_eq!(err.to_string(), "Pitch shifting isn't available in this build");
        // mpv never applied the bad chain, and the rollback re-applied the good one either way.
        assert_eq!(af(), before, "a rejected pitch changed the live chain");
        assert!(af().contains("volume=-2.5dB"), "normalization lost: {}", af());
        // And the rolled-back state is clean: the next per-track retune is gain-only.
        p.set_gain(Some(-4.0)).unwrap();
        let after = af(); // mpv hands the chain back in its own escaped form, hence `contains`
        assert!(after.contains("volume=-4dB"), "retune after a rejection failed: {after}");
        assert!(!after.contains("rubberband"), "stored pitch survived the rollback: {after}");

        // 4. The reverb/bass/width filters reach the live chain and mpv accepts their syntax
        // (set_property would error otherwise — this is the only proof they parse on this build).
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
        // The bug this exists for: a space used to end the argument.
        assert_eq!(quoted("/music/My music/a, b.mp3"), "\"/music/My music/a, b.mp3\"");
        // Only backslash and double quote mean anything inside the quotes.
        assert_eq!(quoted(r#"/m/say "hi".mp3"#), r#""/m/say \"hi\".mp3""#);
        assert_eq!(quoted(r"C:\Music\x.mp3"), r#""C:\\Music\\x.mp3""#);
        // A stream URL is unchanged apart from the wrapper.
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
        assert_eq!(perceptual_to_mpv(0), 0.0); // hard mute, not just very quiet
        assert_eq!(perceptual_to_mpv(100), 100.0);
        assert!((db(50) + 21.21).abs() < 0.01);
        // The point of the curve: 1% has somewhere to go. The old 40 dB range bottomed out
        // here, which left anyone listening quietly pinned to the floor.
        assert!((db(1) + 59.10).abs() < 0.01);
        // Monotonic, and finer steps at the loud end than the quiet one.
        assert!((1..=100).all(|s| perceptual_to_mpv(s) > perceptual_to_mpv(s - 1)));
        assert!(db(100) - db(99) < db(2) - db(1));
    }
}
