//! The Sound window: an equaliser drawn over the music it shapes, simple or band by band, with
//! ready-made curves and one's own, and the effects beside it.

mod curve;

use super::kit::*;
use crate::app::{App, Menu, MenuItem, Message, Modal, Pending};
use crate::playback::ToastKind;
use crate::theme::{self, alpha, fs, Palette};
use crate::widgets::label;
pub use curve::Profile;
use iced::widget::canvas::{self, Action, Frame, Geometry, Path, Stroke, Text};
use iced::widget::{column, container, row, space, Canvas};
use iced::{alignment, mouse, Center, Color, Fill, Font, Point, Rectangle, Renderer, Size, Task};
use serde::{Deserialize, Serialize};
use std::time::Duration;

const BANDS: [f64; 20] = [
    32.0, 45.0, 64.0, 90.0, 125.0, 180.0, 250.0, 350.0, 500.0, 700.0, 1000.0, 1400.0, 2000.0,
    2800.0, 4000.0, 5600.0, 8000.0, 11000.0, 15000.0, 19000.0,
];

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Band {
    pub frequency: f64,
    pub gain: f64,
    pub q: f64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Eq {
    pub enabled: bool,
    pub bands: Vec<Band>,
}
impl Default for Eq {
    fn default() -> Self {
        Eq {
            enabled: false,
            bands: BANDS.map(|frequency| Band { frequency, gain: 0.0, q: 1.0 }).to_vec(),
        }
    }
}
/// What `set_audio_fx` takes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fx {
    pub speed: f64,
    /// Whole semitones: the daemon refuses a fraction.
    pub semitones: i64,
    pub reverb: f64,
    pub bass: f64,
    pub width: f64,
    #[serde(default)]
    pub eq: Eq,
    /// Output level in dB.
    #[serde(default)]
    pub preamp: f64,
    /// The daemon makes room for what is boosted.
    #[serde(default = "yes")]
    pub headroom: bool,
    /// How much of each side the other ear hears.
    #[serde(default)]
    pub crossfeed: f64,
}
fn yes() -> bool {
    true
}
impl Default for Fx {
    fn default() -> Self {
        Fx {
            speed: 1.0,
            semitones: 0,
            reverb: 0.0,
            bass: 0.0,
            width: 0.0,
            eq: Eq::default(),
            preamp: 0.0,
            headroom: true,
            crossfeed: 0.0,
        }
    }
}

/// Tempo, pitch and reverb together.
const TRICKS: [(&str, [f64; 3]); 4] = [
    ("As recorded", [1.0, 0.0, 0.0]),
    ("Slowed + Reverb", [0.85, 0.0, 0.6]),
    ("Nightcore", [1.25, 2.0, 0.0]),
    ("Concert hall", [1.0, 0.0, 0.45]),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Knob {
    Tempo,
    Pitch,
    Reverb,
    Bass,
    Width,
    Blend,
    Level,
}

fn hundredths(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}
fn tenths(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

impl Fx {
    pub fn turn(&mut self, k: Knob, v: f64) {
        match k {
            Knob::Tempo => self.speed = hundredths((v / 0.05).round() * 0.05).clamp(0.25, 2.0),
            Knob::Pitch => self.semitones = v.round().clamp(-12.0, 12.0) as i64,
            Knob::Reverb => self.reverb = hundredths(v).clamp(0.0, 1.0),
            Knob::Bass => self.bass = v.round().clamp(-6.0, 12.0),
            Knob::Width => self.width = hundredths(v).clamp(0.0, 1.0),
            Knob::Blend => self.crossfeed = hundredths(v).clamp(0.0, 1.0),
            Knob::Level => self.preamp = tenths((v * 2.0).round() / 2.0).clamp(-12.0, 12.0),
        }
    }
    fn trick(&self) -> [f64; 3] {
        [self.speed, self.semitones as f64, self.reverb]
    }
    fn play(&mut self, p: [f64; 3]) {
        [self.speed, self.reverb] = [p[0], p[2]];
        self.semitones = p[1] as i64;
    }
    /// Within what the daemon takes; nothing if it is not numbers at all.
    pub fn tidy(mut self) -> Option<Self> {
        let all = [self.speed, self.reverb, self.bass, self.width, self.preamp, self.crossfeed];
        let sound = |b: &Band| b.frequency.is_finite() && b.gain.is_finite() && b.q.is_finite();
        if all.iter().any(|v| !v.is_finite())
            || self.eq.bands.len() != BANDS.len()
            || !self.eq.bands.iter().all(sound)
        {
            return None;
        }
        self.speed = self.speed.clamp(0.25, 2.0);
        self.semitones = self.semitones.clamp(-12, 12);
        self.reverb = self.reverb.clamp(0.0, 1.0);
        self.bass = self.bass.clamp(-6.0, 12.0);
        self.width = self.width.clamp(0.0, 1.0);
        self.crossfeed = self.crossfeed.clamp(0.0, 1.0);
        self.preamp = self.preamp.clamp(-12.0, 12.0);
        for b in &mut self.eq.bands {
            b.frequency = b.frequency.clamp(20.0, 20_000.0);
            b.gain = b.gain.clamp(-12.0, 12.0);
            b.q = b.q.clamp(0.3, 10.0);
        }
        Some(self)
    }
    /// Whether the sound is shaped at all.
    pub fn shapes(&self) -> bool {
        (self.eq.enabled && self.eq.bands.iter().any(|b| b.gain != 0.0))
            || self.bass != 0.0
            || self.width > 0.0
            || self.crossfeed > 0.0
            || self.trick() != TRICKS[0].1
    }
}

/// 20 Hz..20 kHz on a 0..1 log axis, and back.
fn place(hz: f64) -> f64 {
    (hz.max(20.0) / 20.0).ln() / 1000f64.ln()
}
fn hz_at(place: f64) -> f64 {
    20.0 * 1000f64.powf(place.clamp(0.0, 1.0))
}
fn short_hz(hz: f64) -> String {
    match hz {
        h if h >= 1000.0 && h % 1000.0 == 0.0 => format!("{}k", h / 1000.0),
        h if h >= 1000.0 => format!("{:.1}k", h / 1000.0),
        h => format!("{h:.0}"),
    }
}
fn signed(v: f64, s: String) -> String {
    if v > 0.0 {
        format!("+{s}")
    } else {
        s
    }
}

pub struct Sound {
    pub fx: Fx,
    effects: bool,
    band: usize,
    /// The name being typed for what is set now.
    naming: Option<String>,
    /// While something is dragged it is heard every so often, and the last of it for certain.
    seq: u64,
    sent: std::time::Instant,
    dirty: bool,
}
/// The filters are rebuilt for a change, so not for every pixel.
const PACE: Duration = Duration::from_millis(60);

#[derive(Debug, Clone)]
pub enum Snd {
    Open,
    Close,
    Effects(bool),
    Turn(Knob, f64),
    Trick(usize),
    Headroom(bool),
    EqOn(bool),
    /// One of the ready-made curves.
    Preset(usize),
    /// One of one's own.
    Mine(usize),
    Forget(usize),
    Full(bool),
    Tone(usize, f64),
    Gain(usize, f64),
    Pick(usize),
    Frequency(f64),
    Q(f64),
    Name(Option<String>),
    Save,
    Paste,
    File,
    Got(Option<(String, String)>),
    Copy,
    /// The presets from the player bar, without opening anything.
    Menu,
    Apply(u64),
    Playing,
}

impl App {
    fn fx(&self) -> Fx {
        let fx: Option<Fx> = serde_json::from_value(self.pb.audio_fx.clone()).ok();
        fx.and_then(Fx::tidy).unwrap_or_else(|| Fx {
            // An equaliser of another size does not take the rest along.
            speed: self.pb.audio_fx["speed"].as_f64().unwrap_or(1.0),
            ..Fx::default()
        })
    }
    pub fn show_sound(&mut self) {
        self.sound = Some(Sound {
            fx: self.fx(),
            effects: false,
            band: 10,
            naming: None,
            seq: 0,
            sent: std::time::Instant::now(),
            dirty: false,
        });
        self.ask_playing();
    }
    /// What is really playing: its codec and bitrate.
    pub fn ask_playing(&mut self) {
        self.request("get_stream_info", serde_json::json!({}), Pending::Stream);
    }
    /// Whether anything on screen says it.
    pub fn stream_shown(&self) -> bool {
        self.sound.is_some() || self.page() == crate::app::Page::Settings
    }
    /// `Opus, 134 kbps, 48 kHz`
    pub fn stream_words(&self) -> Option<String> {
        let num = |k: &str| self.stream.get(k).and_then(serde_json::Value::as_f64).unwrap_or(0.0);
        let codec = crate::app::text(&self.stream, "codec");
        self.pb.now.as_ref()?;
        if codec.is_empty() {
            return None;
        }
        let mut said = match codec {
            "opus" => "Opus".to_string(),
            "vorbis" => "Vorbis".to_string(),
            c => c.to_uppercase(),
        };
        if num("bitrate") > 0.0 {
            said += &format!(", {:.0} kbps", num("bitrate") / 1000.0);
        }
        if num("sampleRate") > 0.0 {
            said += &format!(", {} kHz", num("sampleRate") / 1000.0);
        }
        if self.stream.get("swapped").and_then(serde_json::Value::as_bool) == Some(true) {
            said += ", official audio";
        }
        Some(said)
    }
    pub fn profiles(&self) -> Vec<Profile> {
        let v = self.prefs.get("soundProfiles").cloned();
        v.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
    }
    fn keep_profiles(&mut self, all: &[Profile]) {
        self.prefs.set("soundProfiles", serde_json::to_value(all).unwrap_or_default());
        self.prefs.save();
    }
    /// What the sound is called right now, if it is shaped.
    pub fn sound_name(&self) -> Option<String> {
        let own;
        let fx = match &self.sound {
            Some(s) => &s.fx,
            None => {
                own = self.fx();
                &own
            }
        };
        fx.shapes().then(|| self.name_of(fx))
    }
    fn name_of(&self, fx: &Fx) -> String {
        if let Some(p) = self.profiles().iter().find(|p| p.is_on(fx)) {
            return p.name.clone();
        }
        let plain = !fx.eq.enabled || fx.eq.bands.iter().all(|b| b.gain == 0.0);
        if plain {
            let trick = TRICKS.iter().skip(1).find(|t| t.1 == fx.trick());
            return trick.map_or("Effects", |t| t.0).into();
        }
        let known = curve::presets().iter().find(|p| curve::alike(&p.1, &fx.eq));
        known.map_or("Custom", |p| p.0).into()
    }
    fn sound_items(&self) -> Vec<MenuItem> {
        let fx = self.fx();
        let now = fx.eq.enabled.then(|| self.name_of(&fx));
        let item = |name: &str, msg| MenuItem {
            icon: if now.as_deref() == Some(name) { "check-circle" } else { "sound" },
            label: name.to_string(),
            danger: false,
            msg: Message::Sound(msg),
        };
        let mine = self.profiles();
        let mut all: Vec<MenuItem> =
            mine.iter().take(6).enumerate().map(|(i, p)| item(&p.name, Snd::Mine(i))).collect();
        let ready = curve::presets().iter().enumerate();
        all.extend(ready.take(9).map(|(i, p)| item(p.0, Snd::Preset(i))));
        all.push(MenuItem {
            icon: "dashboard",
            label: "Open the equalizer".into(),
            danger: false,
            msg: Message::Sound(Snd::Open),
        });
        all
    }

    pub fn sound(&mut self, m: Snd) -> Task<Message> {
        match m {
            Snd::Open => return self.open_modal(Modal::Sound),
            Snd::Close => {
                self.send_fx();
                self.sound = None;
                self.backdrop = None;
                return Task::none();
            }
            Snd::Menu => {
                self.menu = Some(Menu { at: self.pressed.get(), items: self.sound_items() });
                return Task::none();
            }
            // From that menu, with the window shut.
            Snd::Preset(_) | Snd::Mine(_) if self.sound.is_none() => {
                self.show_sound();
                let _ = self.sound(m);
                self.send_fx();
                let name = self.sound_name().unwrap_or_else(|| "Flat".into());
                self.sound = None;
                return self.say(format!("Sound: {name}"), ToastKind::Info);
            }
            Snd::Full(on) => {
                self.prefs.set("soundFull", on);
                self.prefs.save();
                return Task::none();
            }
            Snd::Paste => {
                return iced::clipboard::read()
                    .map(|t| Message::Sound(Snd::Got(t.map(|t| (t, String::new())))))
            }
            Snd::File => return Task::perform(open_file(), |f| Message::Sound(Snd::Got(f))),
            Snd::Got(None) => return Task::none(),
            Snd::Got(Some((text, name))) => {
                let new = curve::import(&text, &name);
                if new.is_empty() {
                    let hint = "No equalizer profile in there. AutoEq, Equalizer APO, ArchiveTune and Duskytunes profiles work.";
                    return self.say(hint, ToastKind::Error);
                }
                let said = match &new[..] {
                    [one] => format!("Added \u{201c}{}\u{201d}", one.name),
                    more => format!("Added {} profiles", more.len()),
                };
                let mut all = self.profiles();
                // The same name again replaces the old one.
                all.retain(|p| !new.iter().any(|n| n.name == p.name));
                let first = all.len();
                all.extend(new);
                all.truncate(60);
                self.keep_profiles(&all);
                let on = self.sound(Snd::Mine(first));
                return Task::batch([on, self.say(said, ToastKind::Info)]);
            }
            Snd::Copy => {
                let Some(fx) = self.sound.as_ref().map(|s| s.fx.clone()) else {
                    return Task::none();
                };
                let one = Profile::of(&self.name_of(&fx), &fx);
                let copy = iced::clipboard::write(curve::export(&[one]));
                return Task::batch([copy, self.say("Profile copied", ToastKind::Info)]);
            }
            Snd::Save => {
                let Some(s) = &mut self.sound else { return Task::none() };
                let name = s.naming.take().unwrap_or_default();
                if name.trim().is_empty() {
                    return Task::none();
                }
                let new = Profile::of(&name, &s.fx);
                let mut all = self.profiles();
                all.retain(|p| p.name != new.name);
                all.push(new);
                self.keep_profiles(&all);
                return Task::none();
            }
            Snd::Forget(i) => {
                let mut all = self.profiles();
                if i < all.len() {
                    all.remove(i);
                    self.keep_profiles(&all);
                }
                return Task::none();
            }
            Snd::Playing => {
                self.ask_playing();
                return Task::none();
            }
            _ => {}
        }
        let mine = if let Snd::Mine(i) = m { self.profiles().into_iter().nth(i) } else { None };
        let Some(s) = &mut self.sound else { return Task::none() };
        match m {
            Snd::Effects(on) => {
                s.effects = on;
                return Task::none();
            }
            Snd::Name(name) => {
                let opened = s.naming.is_none() && name.is_some();
                s.naming = name;
                return if opened {
                    iced::widget::operation::focus("sound-name")
                } else {
                    Task::none()
                };
            }
            Snd::Pick(i) => {
                s.band = i.min(s.fx.eq.bands.len() - 1);
                return Task::none();
            }
            Snd::Apply(seq) => {
                if seq == s.seq {
                    self.send_fx();
                }
                return Task::none();
            }
            Snd::Turn(k, v) => s.fx.turn(k, v),
            Snd::Trick(i) => s.fx.play(TRICKS[i].1),
            Snd::Headroom(on) => s.fx.headroom = on,
            Snd::EqOn(on) => s.fx.eq.enabled = on,
            Snd::Preset(i) => s.fx.eq = curve::presets()[i].1.clone(),
            Snd::Mine(_) => match mine {
                Some(p) => p.put_on(&mut s.fx),
                None => return Task::none(),
            },
            Snd::Tone(k, v) => {
                s.fx.eq.enabled = true;
                curve::set_tone(&mut s.fx.eq.bands, k, v.clamp(-curve::MOST, curve::MOST));
            }
            Snd::Gain(i, v) => {
                s.band = i;
                s.fx.eq.enabled = true;
                s.fx.eq.bands[i].gain = tenths(v).clamp(-curve::MOST, curve::MOST);
            }
            Snd::Frequency(p) => s.fx.eq.bands[s.band].frequency = hz_at(p).round(),
            Snd::Q(v) => s.fx.eq.bands[s.band].q = tenths(v).clamp(0.3, 10.0),
            _ => return Task::none(),
        }
        s.dirty = true;
        s.seq += 1;
        if s.sent.elapsed() >= PACE {
            self.send_fx();
            return Task::none();
        }
        let seq = s.seq;
        let wait = async { tokio::time::sleep(PACE).await };
        Task::perform(wait, move |_| Message::Sound(Snd::Apply(seq)))
    }

    fn send_fx(&mut self) {
        let Some(s) = self.sound.as_mut().filter(|s| s.dirty) else { return };
        s.dirty = false;
        s.sent = std::time::Instant::now();
        let fx = serde_json::to_value(&s.fx).unwrap_or_default();
        self.pb.audio_fx = fx.clone();
        self.request("set_audio_fx", fx, Pending::Report);
    }
}

/// A profile from a file, with the file's name.
async fn open_file() -> Option<(String, String)> {
    let out = tokio::process::Command::new("zenity")
        .args(["--file-selection", "--title=Open an equalizer profile"])
        .output()
        .await
        .ok()?;
    let path = std::path::PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    // Such files are a page of text.
    if !out.status.success() || std::fs::metadata(&path).ok()?.len() > 512 * 1024 {
        return None;
    }
    let text = tokio::fs::read(&path).await.ok()?;
    let name = path.file_stem()?.to_string_lossy().replace(" ParametricEQ", "");
    Some((String::from_utf8_lossy(&text).into_owned(), name.replace(" GraphicEQ", "")))
}

/// FxRow: a name, a slider and its value.
#[allow(clippy::too_many_arguments)]
fn fx_row<'a>(
    l: &Look,
    name: &str,
    wide: bool,
    value: String,
    from: f64,
    to: f64,
    v: f64,
    msg: impl Fn(f64) -> Snd + 'a,
) -> El<'a> {
    let mut head = container(label(name).size(fs::MD).color(l.p.ink));
    if wide {
        head = head.width(64);
    }
    // What can be less than nothing is drawn from its zero.
    let rest = if from < 0.0 { -from } else { 0.0 };
    let turn = move |x| Message::Sound(msg(x + from));
    let bar = track_from(l, to - from, rest, v - from, turn, Message::Noop);
    let value = label(value).font(theme::mono()).size(fs::XS).color(l.ink_muted());
    row![head, bar, container(value).width(56).align_x(iced::Right)]
        .spacing(12)
        .align_y(Center)
        .into()
}

pub fn view<'a>(app: &'a App, s: &'a Sound) -> El<'a> {
    let l = &app.look;
    let room = app.size.width - 32.0;
    let slim = room < 620.0;
    let tab =
        |name: &str, on: bool| chip(l, name, s.effects == on, Message::Sound(Snd::Effects(on)));
    let said = if s.fx.shapes() { app.name_of(&s.fx) } else { "Nothing changed".into() };
    let words = column![
        label("Sound").font(theme::display()).size(fs::XL).color(l.p.ink),
        label(said).size(fs::SM).color(l.ink_muted())
    ]
    .spacing(2);
    let head = row![
        words,
        space::horizontal(),
        tab("Equalizer", false),
        tab("Effects", true),
        ib("close").size(fs::MD).on(l, Some(Message::Sound(Snd::Close)))
    ]
    .spacing(8)
    .align_y(Center);
    let body = if s.effects { effects(l, s, slim) } else { equaliser(app, s, slim) };
    let all = column![head, body, footer(app, s)].spacing(18);
    let width = if s.effects { 620.0 } else { 900.0f32 };
    let tall = app.size.height - 48.0;
    let inner = super::frame::vscroll(l, "sound", container(all).padding(24).width(Fill))
        .height(iced::Shrink);
    let card = container(inner).width(width.min(room)).max_height(tall).style(plate(
        l.p.paper,
        l.line(),
        l.slab(),
    ));
    super::overlay::modal(
        app,
        0.5,
        Message::Sound(Snd::Close),
        super::overlay::sheet(l, card, l.slab(), false),
    )
}

/// What comes in, and what the boosts cost.
fn footer<'a>(app: &'a App, s: &Sound) -> El<'a> {
    let l = &app.look;
    let mut words = vec![app.stream_words().unwrap_or_else(|| "Nothing is playing".into())];
    let kept = curve::headroom(&s.fx);
    if kept >= 0.1 {
        words.push(format!("{kept:.1} dB kept free so the boosts stay clean"));
    }
    let mut r = row![].spacing(8).align_y(Center);
    for (i, w) in words.into_iter().enumerate() {
        if i > 0 {
            r = r.push(label("\u{b7}").size(fs::XS).color(l.ink_faint()));
        }
        r = r.push(label(w).size(fs::XS).color(l.ink_faint()));
    }
    column![hline(l.line_soft()), r].spacing(12).into()
}

fn effects<'a>(l: &Look, s: &Sound, slim: bool) -> El<'a> {
    let fx = &s.fx;
    let pct = |v: f64| format!("{:.0}%", v * 100.0);
    let r = |name: &str, value: String, from: f64, to: f64, v: f64, k: Knob| {
        fx_row(l, name, true, value, from, to, v, move |x| Snd::Turn(k, x))
    };
    let db = |v: f64| format!("{} dB", signed(v, format!("{v:.0}")));
    let space = column![
        eyebrow("Body and space", l.ink_faint()),
        r("Bass", db(fx.bass), -6.0, 12.0, fx.bass, Knob::Bass),
        r("Width", pct(fx.width), 0.0, 1.0, fx.width, Knob::Width),
        r("Blend", pct(fx.crossfeed), 0.0, 1.0, fx.crossfeed, Knob::Blend),
        label(
            "Blend is for headphones: each ear hears a little of the other side, as from speakers."
        )
        .size(fs::XS)
        .color(l.ink_faint()),
    ]
    .spacing(14);
    let st = format!("{} st", signed(fx.semitones as f64, fx.semitones.to_string()));
    let time = column![
        eyebrow("Time and pitch", l.ink_faint()),
        r("Tempo", format!("{:.2}\u{d7}", fx.speed), 0.25, 2.0, fx.speed, Knob::Tempo),
        r("Pitch", st, -12.0, 12.0, fx.semitones as f64, Knob::Pitch),
        r("Reverb", pct(fx.reverb), 0.0, 1.0, fx.reverb, Knob::Reverb),
    ]
    .spacing(14);
    let chips = TRICKS
        .iter()
        .enumerate()
        .map(|(i, (name, p))| chip(l, name, fx.trick() == *p, Message::Sound(Snd::Trick(i))));
    let chips = row(chips).spacing(8).wrap().vertical_spacing(8);
    let _ = slim;
    column![space, hline(l.line_soft()), time, chips].spacing(20).into()
}

fn equaliser<'a>(app: &'a App, s: &'a Sound, slim: bool) -> El<'a> {
    let l = &app.look;
    let eq = &s.fx.eq;
    let full = app.prefs.get("soundFull").and_then(serde_json::Value::as_bool).unwrap_or(false);
    let pic = Pic {
        eq: eq.clone(),
        fx: s.fx.clone(),
        full,
        live: app.playing(),
        band: s.band,
        p: l.p,
        accent: l.accent,
        muted: l.ink_muted(),
        faint: l.ink_faint(),
        line: l.line_strong(),
        radius: l.radius(),
    };
    let tall = (app.size.height * 0.27).clamp(140.0, 250.0);
    let graph = container(Canvas::new(Graph(pic.clone())).width(Fill).height(Fill))
        .width(Fill)
        .height(tall)
        .style(plate_bare(l.p.paper_lift, l.radius()));

    // The curves to choose from, one's own first.
    let mine = app.profiles();
    let look = |on: bool| (l.accent, l.on_accent(l.accent), l.ink_muted(), on);
    let own = mine.iter().enumerate().map(|(i, p)| {
        let on = eq.enabled && p.is_on(&s.fx);
        let c = curve_chip(l, &p.name, &p.fx.eq, look(on), Snd::Mine(i));
        if on {
            // The one that is on can be thrown away.
            let away = ib("trash").dia(32.0).tip("Forget this profile");
            row![c, away.on(l, Some(Message::Sound(Snd::Forget(i))))].align_y(Center).into()
        } else {
            c
        }
    });
    let taken = mine.iter().any(|p| p.is_on(&s.fx));
    let ready = curve::presets().iter().enumerate().map(|(i, (name, curve))| {
        let on = eq.enabled && !taken && curve::alike(curve, eq);
        curve_chip(l, name, curve, look(on), Snd::Preset(i))
    });
    let chips = row(own.chain(ready)).spacing(8).wrap().vertical_spacing(8);

    let mode = |name: &str, on: bool| chip(l, name, full == on, Message::Sound(Snd::Full(on)));
    let power = row![
        toggle(l, eq.enabled, Message::Sound(Snd::EqOn(!eq.enabled))),
        label(if eq.enabled { "On" } else { "Off" }).size(fs::SM).color(l.ink_muted())
    ]
    .spacing(8)
    .align_y(Center);
    let act = |icon: &'static str, tip: &'static str, m: Snd| {
        ib(icon).tip(tip).on(l, Some(Message::Sound(m)))
    };
    let keep: El = match &s.naming {
        Some(name) => row![
            container(field(
                l,
                "sound-name",
                "Name this sound\u{2026}",
                name,
                fs::SM,
                |n| Message::Sound(Snd::Name(Some(n))),
                Message::Sound(Snd::Save)
            ))
            .width(170),
            act("check-circle", "Save", Snd::Save),
            act("close", "Never mind", Snd::Name(None)),
        ]
        .spacing(4)
        .align_y(Center)
        .into(),
        None => row![
            act("add", "Save this sound", Snd::Name(Some(String::new()))),
            act("folder", "Open a profile (AutoEq, Equalizer APO, ArchiveTune)", Snd::File),
            act("download", "Paste a profile", Snd::Paste),
            act("link", "Copy this profile", Snd::Copy),
        ]
        .spacing(2)
        .align_y(Center)
        .into(),
    };
    let tools =
        row![power, space::horizontal().width(8), mode("Simple", false), mode("Full", true)]
            .spacing(8)
            .align_y(Center);
    let tools: El = if slim {
        column![tools, keep].spacing(8).into()
    } else {
        row![tools, space::horizontal(), keep].align_y(Center).into()
    };

    let fine: El = if full { bands(app, s, pic, slim) } else { tones(l, eq) };
    let level = fx_row(
        l,
        "Level",
        true,
        format!("{} dB", signed(s.fx.preamp, format!("{:.1}", s.fx.preamp))),
        -12.0,
        12.0,
        s.fx.preamp,
        |v| Snd::Turn(Knob::Level, v),
    );
    let room = row![
        toggle(l, s.fx.headroom, Message::Sound(Snd::Headroom(!s.fx.headroom))),
        label("Automatic headroom").size(fs::SM).color(l.p.ink)
    ]
    .spacing(10)
    .align_y(Center);
    let room = tipped(l, room, "Lowers the level before boosting, so loud songs do not distort");
    let signal: El = if slim {
        column![level, room].spacing(12).into()
    } else {
        row![container(level).width(Fill), room].spacing(28).align_y(Center).into()
    };
    column![graph, chips, hline(l.line_soft()), tools, fine, signal].spacing(16).into()
}

/// Bass, middle and treble.
fn tones<'a>(l: &Look, eq: &Eq) -> El<'a> {
    let row_of = |k: usize, name: &str| {
        let v = tenths(curve::tone(&eq.bands, k));
        let v = if v == 0.0 { 0.0 } else { v };
        let said = format!("{} dB", signed(v, format!("{v:.1}")));
        fx_row(l, name, true, said, -12.0, 12.0, v, move |x| Snd::Tone(k, x))
    };
    column![row_of(0, "Bass"), row_of(1, "Middle"), row_of(2, "Treble")].spacing(14).into()
}

/// Every band by itself.
fn bands<'a>(app: &App, s: &Sound, pic: Pic, slim: bool) -> El<'a> {
    let l = &app.look;
    let b = s.fx.eq.bands[s.band];
    let faders =
        Canvas::new(Faders(pic)).width(Fill).height((app.size.height * 0.19).clamp(136.0, 188.0));
    let words = row![
        label(short_hz(b.frequency)).font(theme::bold()).size(fs::SM).color(l.p.ink),
        label(format!("{} dB", signed(b.gain, format!("{:.1}", b.gain))))
            .font(theme::mono())
            .size(fs::SM)
            .color(l.accent)
    ]
    .spacing(10)
    .width(110);
    let at = fx_row(
        l,
        "Centre",
        false,
        format!("{:.0} Hz", b.frequency),
        0.0,
        1.0,
        place(b.frequency),
        Snd::Frequency,
    );
    let q = fx_row(l, "Narrow", false, format!("{:.1}", b.q), 0.3, 10.0, b.q, Snd::Q);
    let tune: El = if slim {
        column![words, at, q].spacing(10).into()
    } else {
        row![words, at, q].spacing(16).align_y(Center).into()
    };
    column![faders, tune].spacing(12).into()
}

/// A curve to choose: its shape, then its name.
fn curve_chip<'a>(
    l: &Look,
    name: &str,
    eq: &Eq,
    (accent, on_it, muted, on): (Color, Color, Color, bool),
    msg: Snd,
) -> El<'a> {
    let t = l.t.clone();
    let c = if on { on_it } else { muted };
    let shape = Canvas::new(Shape { eq: eq.clone(), c }).width(30).height(16);
    let face = row![shape, label(name).size(fs::SM)].spacing(8).align_y(Center);
    iced::widget::button(container(face).center_y(Fill))
        .padding([0, 12])
        .height(32)
        .on_press(Message::Sound(msg))
        .style(move |_, st| {
            use iced::widget::button::{Status, Style};
            let hot = matches!(st, Status::Hovered | Status::Pressed);
            Style {
                background: if on { Some(accent) } else { hot.then(|| t.tint10()) }
                    .map(iced::Background::Color),
                text_color: if on {
                    on_it
                } else if hot {
                    t.p.ink
                } else {
                    t.ink_muted()
                },
                border: border(if on || hot { accent } else { t.line() }, 1.0, t.radius()),
                snap: true,
                ..Style::default()
            }
        })
        .into()
}

struct Shape {
    eq: Eq,
    c: Color,
}
impl canvas::Program<Message> for Shape {
    type State = ();
    fn draw(
        &self,
        _: &(),
        r: &Renderer,
        _: &iced::Theme,
        b: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut f = Frame::new(r, b.size());
        let y = |db: f64| b.height * (0.5 - db.clamp(-6.5, 6.5) as f32 / 14.0);
        let line = Path::new(|p| {
            for i in 0..=14 {
                let t = i as f64 / 14.0;
                let db = curve::db_at(&self.eq.bands, 30.0 * 550f64.powf(t));
                let at = Point::new(b.width * t as f32, y(db));
                if i == 0 {
                    p.move_to(at);
                } else {
                    p.line_to(at);
                }
            }
        });
        f.stroke(&line, Stroke::default().with_color(self.c).with_width(2.0));
        vec![f.into_geometry()]
    }
}

#[derive(Clone)]
struct Pic {
    eq: Eq,
    fx: Fx,
    /// Twenty handles, or three.
    full: bool,
    live: bool,
    band: usize,
    p: Palette,
    accent: Color,
    muted: Color,
    faint: Color,
    line: Color,
    radius: f32,
}

/// The curve over the sound it shapes. Its handles can be dragged.
struct Graph(Pic);

#[derive(Default)]
struct Hand {
    held: Option<usize>,
    over: Option<usize>,
}

/// Where the three handles of the simple mode sit.
const TONES: [f64; 3] = [70.0, 950.0, 9000.0];
/// From the middle to the edge, in dB.
const REACH: f32 = 15.0;

impl Graph {
    fn y(h: f32, db: f64) -> f32 {
        h / 2.0 - db as f32 / REACH * h / 2.0
    }
    /// Every handle: where it is, and what it says.
    fn handles(&self, size: Size) -> Vec<(Point, f64)> {
        let bands = &self.0.eq.bands;
        let at =
            |hz: f64, db: f64| Point::new(size.width * place(hz) as f32, Self::y(size.height, db));
        if self.0.full {
            bands
                .iter()
                .map(|b| (at(b.frequency, curve::db_at(bands, b.frequency)), b.gain))
                .collect()
        } else {
            (0..3)
                .map(|k| (at(TONES[k], curve::db_at(bands, TONES[k])), curve::tone(bands, k)))
                .collect()
        }
    }
    /// The handle a point is closest to, sideways: the curve need not be hit exactly.
    fn nearest(&self, at: Point, size: Size) -> usize {
        let far = |p: &Point| (p.x - at.x).abs();
        let all = self.handles(size);
        (0..all.len()).min_by(|a, b| far(&all[*a].0).total_cmp(&far(&all[*b].0))).unwrap_or(0)
    }
    fn set(&self, i: usize, db: f64) -> Message {
        Message::Sound(if self.0.full { Snd::Gain(i, db) } else { Snd::Tone(i, db) })
    }
}

impl canvas::Program<Message> for Graph {
    type State = Hand;
    fn update(
        &self,
        hand: &mut Hand,
        ev: &canvas::Event,
        b: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        let canvas::Event::Mouse(ev) = ev else {
            return super::viz::beat(self.0.live, ev);
        };
        let db = |p: Point| (0.5 - (p.y - b.y) / b.height) as f64 * 2.0 * REACH as f64;
        match ev {
            mouse::Event::ButtonPressed(mouse::Button::Left) => {
                let i = self.nearest(cursor.position_in(b)?, b.size());
                hand.held = Some(i);
                let pick = self.0.full.then_some(Message::Sound(Snd::Pick(i)));
                Some(pick.map_or_else(Action::request_redraw, Action::publish).and_capture())
            }
            mouse::Event::ButtonPressed(mouse::Button::Right) => {
                // Back to nothing.
                let i = self.nearest(cursor.position_in(b)?, b.size());
                Some(Action::publish(self.set(i, 0.0)).and_capture())
            }
            mouse::Event::ButtonReleased(mouse::Button::Left) => {
                hand.held.take().map(|_| Action::request_redraw())
            }
            mouse::Event::CursorMoved { .. } => {
                if let Some(i) = hand.held {
                    let v = db(cursor.position()?);
                    // It rests at zero.
                    let v = if v.abs() < 0.4 { 0.0 } else { v };
                    return Some(Action::publish(self.set(i, v)).and_capture());
                }
                let over = cursor.position_in(b).map(|p| self.nearest(p, b.size()));
                (over != hand.over).then(|| {
                    hand.over = over;
                    Action::request_redraw()
                })
            }
            mouse::Event::WheelScrolled { delta } if self.0.full => {
                let i = self.nearest(cursor.position_in(b)?, b.size());
                if i != self.0.band {
                    return Some(Action::publish(Message::Sound(Snd::Pick(i))).and_capture());
                }
                let (mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. }) =
                    delta;
                let q = self.0.eq.bands[i].q + if *y > 0.0 { 0.2 } else { -0.2 };
                Some(Action::publish(Message::Sound(Snd::Q(q))).and_capture())
            }
            _ => None,
        }
    }
    fn mouse_interaction(
        &self,
        hand: &Hand,
        b: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        match (hand.held, cursor.is_over(b)) {
            (Some(_), _) => mouse::Interaction::Grabbing,
            (_, true) => mouse::Interaction::Grab,
            _ => mouse::Interaction::None,
        }
    }
    fn draw(
        &self,
        hand: &Hand,
        renderer: &Renderer,
        _: &iced::Theme,
        b: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, b.size());
        let (w, h) = (b.width, b.height);
        let pic = &self.0;
        let on = pic.eq.enabled;
        let y = |db: f64| Self::y(h, db);
        // What is playing, where it lies: 40 bands from 50 Hz to 10 kHz.
        if pic.live {
            let levels = super::viz::levels();
            let n = levels.len().max(1) as f64;
            for (i, v) in levels.iter().enumerate() {
                let hz = |i: f64| 50.0 * 200f64.powf(i / n);
                let (a, z) = (place(hz(i as f64)) as f32 * w, place(hz(i as f64 + 1.0)) as f32 * w);
                let tall = v.clamp(0.0, 1.0) * h * 0.78;
                f.fill_rectangle(
                    Point::new(a, h - tall),
                    Size::new((z - a - 2.0).max(1.0), tall),
                    alpha(pic.muted, 0.13),
                );
            }
        }
        let write = |f: &mut Frame, s: String, at: Point, color: Color, x, y| {
            f.fill_text(Text {
                content: s,
                position: at,
                color,
                size: fs::MICRO.into(),
                font: theme::mono(),
                align_x: x,
                align_y: y,
                ..Text::default()
            });
        };
        use alignment::Vertical::{Bottom, Center as Mid};
        use iced::widget::text::Alignment as Side;
        for db in [-12.0, -6.0, 0.0, 6.0, 12.0] {
            let c = alpha(pic.muted, if db == 0.0 { 0.4 } else { 0.13 });
            f.fill_rectangle(Point::new(0.0, y(db)), Size::new(w, 1.0), c);
            if db != 0.0 {
                let said = signed(db, format!("{db:.0}"));
                write(&mut f, said, Point::new(w - 6.0, y(db)), pic.faint, Side::Right, Mid);
            }
        }
        for hz in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0] {
            let x = w * place(hz) as f32;
            f.fill_rectangle(Point::new(x, 0.0), Size::new(1.0, h), alpha(pic.muted, 0.09));
            write(
                &mut f,
                short_hz(hz),
                Point::new(x + 4.0, h - 4.0),
                pic.faint,
                Side::Left,
                Bottom,
            );
        }
        // The curve, with what the bass control adds, and the ground under it.
        let steps = (w / 3.0).max(2.0) as usize;
        let points: Vec<Point> = (0..=steps)
            .map(|i| {
                let t = i as f64 / steps as f64;
                let db = curve::whole(&pic.fx, hz_at(t));
                Point::new(w * t as f32, y(db.clamp(-REACH as f64, REACH as f64)))
            })
            .collect();
        let zero = y(0.0);
        let ground = Path::new(|p| {
            p.move_to(Point::new(0.0, zero));
            points.iter().for_each(|q| p.line_to(*q));
            p.line_to(Point::new(w, zero));
            p.close();
        });
        let line = Path::new(|p| {
            p.move_to(points[0]);
            points[1..].iter().for_each(|q| p.line_to(*q));
        });
        f.fill(&ground, alpha(pic.accent, if on { 0.2 } else { 0.06 }));
        let c = alpha(pic.accent, if on { 1.0 } else { 0.35 });
        f.stroke(&line, Stroke::default().with_color(c).with_width(2.4));

        let hot = hand.held.or(hand.over);
        for (i, (at, gain)) in self.handles(b.size()).into_iter().enumerate() {
            let chosen = hot == Some(i) || (pic.full && hot.is_none() && i == pic.band);
            let r = match (hand.held == Some(i), chosen, pic.full) {
                (true, ..) => 8.0,
                (_, true, _) => 6.5,
                (.., false) => 6.0,
                _ => 3.2,
            };
            // A cut stone, like everything here.
            let gem = |r: f32| {
                Path::new(|p| {
                    p.move_to(Point::new(at.x, at.y - r));
                    p.line_to(Point::new(at.x + r, at.y));
                    p.line_to(Point::new(at.x, at.y + r));
                    p.line_to(Point::new(at.x - r, at.y));
                    p.close();
                })
            };
            f.fill(&gem(r + 2.0), pic.p.paper_lift);
            f.fill(&gem(r), if chosen { pic.p.ink } else { c });
            if hot == Some(i) {
                let name = if pic.full {
                    short_hz(pic.eq.bands[i].frequency)
                } else {
                    ["Bass", "Middle", "Treble"][i].to_string()
                };
                let gain = if gain.abs() < 0.05 { 0.0 } else { gain };
                let said = format!("{name}  {} dB", signed(gain, format!("{gain:.1}")));
                let above = at.y > 34.0;
                let x = at.x.clamp(48.0, (w - 48.0).max(48.0));
                let spot = Point::new(x, if above { at.y - 20.0 } else { at.y + 20.0 });
                write(&mut f, said, spot, pic.p.ink, Side::Center, Mid);
            }
        }
        vec![f.into_geometry()]
    }
}

struct Faders(Pic);
const TOP: f32 = 28.0;
const FOOT: f32 = 30.0;

impl Faders {
    /// Which band and gain a point in the picture means.
    fn gain(at: Point, size: Size, held: Option<usize>) -> (usize, f64) {
        let i = held.unwrap_or(((at.x / size.width * 20.0).max(0.0) as usize).min(19));
        let t = ((at.y - TOP) / (size.height - TOP - FOOT).max(1.0)).clamp(0.0, 1.0);
        (i, 12.0 - 24.0 * t as f64)
    }
}

impl canvas::Program<Message> for Faders {
    /// The band being dragged: sliding sideways does not hand it over.
    type State = Option<usize>;
    fn update(
        &self,
        held: &mut Option<usize>,
        ev: &canvas::Event,
        b: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        let canvas::Event::Mouse(ev) = ev else { return None };
        match ev {
            mouse::Event::ButtonPressed(mouse::Button::Left) => {
                let at = cursor.position_in(b)?;
                *held = Some(Self::gain(at, b.size(), None).0);
            }
            mouse::Event::CursorMoved { .. } if held.is_some() => {}
            mouse::Event::ButtonReleased(mouse::Button::Left) => {
                *held = None;
                return None;
            }
            _ => return None,
        }
        let p = cursor.position()?;
        let (i, v) = Self::gain(Point::new(p.x - b.x, p.y - b.y), b.size(), *held);
        Some(Action::publish(Message::Sound(Snd::Gain(i, v))).and_capture())
    }
    fn mouse_interaction(
        &self,
        held: &Option<usize>,
        b: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if held.is_some() || cursor.is_over(b) {
            mouse::Interaction::ResizingVertically
        } else {
            mouse::Interaction::None
        }
    }
    fn draw(
        &self,
        _: &Option<usize>,
        renderer: &Renderer,
        _: &iced::Theme,
        b: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, b.size());
        let pic = &self.0;
        let slot = b.width / 20.0;
        let th = b.height - TOP - FOOT;
        let write = |f: &mut Frame,
                     s: String,
                     x: f32,
                     y: f32,
                     color: Color,
                     font: Font,
                     from: alignment::Vertical| {
            f.fill_text(Text {
                content: s,
                position: Point::new(x, y),
                color,
                size: fs::MICRO.into(),
                font,
                align_x: iced::widget::text::Alignment::Center,
                align_y: from,
                ..Text::default()
            });
        };
        for (i, band) in pic.eq.bands.iter().enumerate() {
            let on = i == pic.band;
            let x = i as f32 * slot;
            let mid = x + slot / 2.0;
            if on {
                let r = Path::rounded_rectangle(
                    Point::new(x + 1.0, 1.0),
                    Size::new(slot - 2.0, b.height - 2.0),
                    pic.radius.into(),
                );
                f.fill(&r, pic.p.paper_lift);
            }
            if on || band.gain.abs() > 0.05 {
                let c = if on { pic.p.ink } else { pic.faint };
                write(
                    &mut f,
                    signed(band.gain, format!("{:.1}", band.gain)),
                    mid,
                    4.0,
                    c,
                    theme::mono(),
                    alignment::Vertical::Top,
                );
            }
            f.fill_rectangle(Point::new(mid - 1.0, TOP), Size::new(2.0, th), pic.line);
            let y = TOP + (12.0 - band.gain as f32) / 24.0 * th;
            let zero = TOP + th / 2.0;
            let c = alpha(pic.accent, if pic.eq.enabled { 1.0 } else { 0.35 });
            f.fill_rectangle(
                Point::new(mid - 1.5, y.min(zero)),
                Size::new(3.0, (y - zero).abs().max(0.5)),
                c,
            );
            let (kw, kh) = ((slot - 8.0).max(12.0), 5.2);
            let ky = (y - kh / 2.0).clamp(TOP, TOP + th - kh);
            let knob = Path::rounded_rectangle(
                Point::new(mid - kw / 2.0, ky),
                Size::new(kw, kh),
                (kh / 2.0).into(),
            );
            f.fill(&knob, if on { pic.accent } else { pic.muted });
            let (c, font) =
                if on { (pic.p.ink, theme::bold()) } else { (pic.muted, theme::mono()) };
            write(
                &mut f,
                short_hz(band.frequency),
                mid,
                b.height - 4.0,
                c,
                font,
                alignment::Vertical::Bottom,
            );
        }
        vec![f.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn knobs_snap_and_stay_in_range() {
        let mut fx = Fx::default();
        fx.turn(Knob::Tempo, 1.237);
        fx.turn(Knob::Pitch, -40.0);
        fx.turn(Knob::Bass, 7.6);
        fx.turn(Knob::Reverb, 0.3333);
        fx.turn(Knob::Level, 3.3);
        assert_eq!((fx.trick(), fx.bass, fx.preamp), ([1.25, -12.0, 0.33], 8.0, 3.5));
        // Whole numbers on the wire, or the daemon refuses the pitch.
        assert_eq!(serde_json::to_value(&fx).unwrap()["semitones"].to_string(), "-12");
        fx.play(TRICKS[2].1);
        assert_eq!(fx.trick(), TRICKS[2].1);
        assert!(fx.shapes() && !Fx::default().shapes());
        let mut wild = Fx { bass: 90.0, ..Fx::default() };
        assert_eq!(wild.clone().tidy().unwrap().bass, 12.0);
        wild.width = f64::NAN;
        assert!(wild.tidy().is_none());
    }
    #[test]
    fn the_axis_goes_both_ways() {
        for hz in [20.0, 440.0, 20000.0] {
            assert!((hz_at(place(hz)) - hz).abs() < 0.01);
        }
        assert_eq!(
            (short_hz(1000.0), short_hz(5600.0), short_hz(45.0)),
            ("1k".into(), "5.6k".into(), "45".into())
        );
    }
    #[test]
    fn the_graph_takes_hold_of_the_nearest_handle() {
        let pic = |full| Pic {
            eq: Eq::default(),
            fx: Fx::default(),
            full,
            live: false,
            band: 0,
            p: crate::theme::Palette::paper_dark(),
            accent: Color::WHITE,
            muted: Color::WHITE,
            faint: Color::WHITE,
            line: Color::WHITE,
            radius: 0.0,
        };
        let size = Size::new(900.0, 200.0);
        let at = |hz| Point::new(900.0 * place(hz) as f32, 20.0);
        assert_eq!(Graph(pic(true)).nearest(at(1010.0), size), 10);
        let simple = Graph(pic(false));
        assert_eq!([40.0, 600.0, 15000.0].map(|hz| simple.nearest(at(hz), size)), [0, 1, 2]);
        assert_eq!(Graph::y(200.0, 0.0), 100.0);
    }
    #[test]
    fn a_press_picks_the_band_and_a_drag_keeps_it() {
        let size = Size::new(400.0, 158.0);
        assert_eq!(Faders::gain(Point::new(45.0, TOP), size, None), (2, 12.0));
        assert_eq!(Faders::gain(Point::new(390.0, 900.0), size, Some(2)), (2, -12.0));
        assert_eq!(Faders::gain(Point::new(-5.0, TOP + 50.0), size, None), (0, 0.0));
    }
}
