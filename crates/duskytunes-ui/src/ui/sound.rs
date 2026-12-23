//! SoundDialog.qml: tempo, pitch, reverb, bass and width with presets, and the 20-band equaliser.

use super::kit::*;
use crate::app::{App, Message, Pending};
use crate::theme::{self, alpha, fs, Palette};
use crate::widgets::label;
use iced::widget::canvas::{self, Action, Frame, Geometry, Path, Stroke, Text};
use iced::widget::{column, container, image, mouse_area, opaque, row, space, stack, Canvas};
use iced::{alignment, mouse, window, Center, Color, Fill, Font, Point, Rectangle, Renderer, Size, Task};
use serde::{Deserialize, Serialize};
use std::time::Duration;

const BANDS: [f64; 20] = [
    32.0, 45.0, 64.0, 90.0, 125.0, 180.0, 250.0, 350.0, 500.0, 700.0, 1000.0, 1400.0, 2000.0, 2800.0, 4000.0, 5600.0, 8000.0,
    11000.0, 15000.0, 19000.0,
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
        Eq { enabled: false, bands: BANDS.map(|frequency| Band { frequency, gain: 0.0, q: 1.0 }).to_vec() }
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
}
impl Default for Fx {
    fn default() -> Self {
        Fx { speed: 1.0, semitones: 0, reverb: 0.0, bass: 0.0, width: 0.0, eq: Eq::default() }
    }
}

const PRESETS: [(&str, [f64; 5]); 5] = [
    ("Flat", [1.0, 0.0, 0.0, 0.0, 0.0]),
    ("Slowed + Reverb", [0.85, 0.0, 0.6, 0.0, 0.0]),
    ("Nightcore", [1.25, 2.0, 0.0, 0.0, 0.0]),
    ("Bass Boost", [1.0, 0.0, 0.0, 8.0, 0.0]),
    ("Wide", [1.0, 0.0, 0.0, 0.0, 0.8]),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Knob {
    Tempo,
    Pitch,
    Reverb,
    Bass,
    Width,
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
        }
    }
    fn knobs(&self) -> [f64; 5] {
        [self.speed, self.semitones as f64, self.reverb, self.bass, self.width]
    }
    fn preset(&mut self, p: [f64; 5]) {
        [self.speed, self.reverb, self.bass, self.width] = [p[0], p[2], p[3], p[4]];
        self.semitones = p[1] as i64;
    }
}

/// The drawn response at a frequency.
fn db_at(bands: &[Band], hz: f64) -> f64 {
    let sum: f64 = bands
        .iter()
        .map(|b| {
            let octaves = (hz / b.frequency.max(1.0)).log2();
            b.gain * (-0.5 * (octaves * b.q.max(0.3)).powi(2)).exp()
        })
        .sum();
    sum.clamp(-18.0, 18.0)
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
    if v > 0.0 { format!("+{s}") } else { s }
}

pub struct Sound {
    pub fx: Fx,
    eq_open: bool,
    band: usize,
    /// Changes wait 80 ms for the next one, so a drag does not rebuild the audio chain per pixel.
    seq: u64,
    dirty: bool,
}

#[derive(Debug, Clone)]
pub enum Snd {
    Open,
    /// The window as it looked before the dialog, or nothing when that took too long.
    Shot(Option<window::Screenshot>),
    Blurred(image::Handle),
    Close,
    Turn(Knob, f64),
    Preset(usize),
    ShowEq(bool),
    EqOn(bool),
    EqFlat,
    Gain(usize, f64),
    Frequency(f64),
    Q(f64),
    Apply(u64),
}

/// The window's picture, small and soft: drawn stretched, it is the blur behind a dialog.
fn soften(shot: window::Screenshot) -> Option<image::Handle> {
    let (w, h) = (shot.size.width, shot.size.height);
    let full = ::image::RgbaImage::from_raw(w, h, shot.rgba.to_vec())?;
    let scale = shot.scale_factor.max(1.0);
    let small = ::image::imageops::thumbnail(&full, (w / 4).max(1), (h / 4).max(1));
    let soft = ::image::imageops::fast_blur(&small, 3.2 * scale);
    Some(image::Handle::from_rgba(soft.width(), soft.height(), soft.into_raw()))
}

impl App {
    pub fn sound(&mut self, m: Snd) -> Task<Message> {
        match m {
            Snd::Open => {
                if self.sound.is_some() {
                    return Task::none();
                }
                let late = async { tokio::time::sleep(Duration::from_millis(140)).await };
                let late = Task::perform(late, |_| Message::Sound(Snd::Shot(None)));
                return match self.window() {
                    Some(id) => Task::batch([window::screenshot(id).map(|s| Message::Sound(Snd::Shot(Some(s)))), late]),
                    None => late,
                };
            }
            Snd::Shot(shot) => {
                if self.sound.is_none() {
                    let mut fx: Fx = serde_json::from_value(self.pb.audio_fx.clone()).unwrap_or_default();
                    if fx.eq.bands.len() != BANDS.len() {
                        fx.eq = Eq::default();
                    }
                    self.sound = Some(Sound { fx, eq_open: false, band: 10, seq: 0, dirty: false });
                    self.backdrop = None;
                }
                // A late picture still shows the window from before the dialog.
                let Some(s) = shot.filter(|_| self.backdrop.is_none()) else { return Task::none() };
                let work = async { tokio::task::spawn_blocking(move || soften(s)).await.ok().flatten() };
                return Task::perform(work, |h| h.map_or(Message::Noop, |h| Message::Sound(Snd::Blurred(h))));
            }
            Snd::Blurred(h) => {
                self.backdrop = self.sound.is_some().then_some(h);
                return Task::none();
            }
            Snd::Close => {
                self.send_fx();
                self.sound = None;
                self.backdrop = None;
                return Task::none();
            }
            _ => {}
        }
        let Some(s) = &mut self.sound else { return Task::none() };
        match m {
            Snd::ShowEq(on) => {
                s.eq_open = on;
                return Task::none();
            }
            Snd::Apply(seq) => {
                if seq == s.seq {
                    self.send_fx();
                }
                return Task::none();
            }
            Snd::Turn(k, v) => s.fx.turn(k, v),
            Snd::Preset(i) => s.fx.preset(PRESETS[i].1),
            Snd::EqOn(on) => s.fx.eq.enabled = on,
            Snd::EqFlat => s.fx.eq = Eq::default(),
            Snd::Gain(i, v) => {
                s.band = i;
                s.fx.eq.bands[i].gain = tenths(v).clamp(-12.0, 12.0);
            }
            Snd::Frequency(p) => s.fx.eq.bands[s.band].frequency = hz_at(p).round(),
            Snd::Q(v) => s.fx.eq.bands[s.band].q = tenths(v).clamp(0.3, 10.0),
            Snd::Open | Snd::Shot(_) | Snd::Blurred(_) | Snd::Close => {}
        }
        s.dirty = true;
        s.seq += 1;
        let seq = s.seq;
        let wait = async { tokio::time::sleep(Duration::from_millis(80)).await };
        Task::perform(wait, move |_| Message::Sound(Snd::Apply(seq)))
    }

    fn send_fx(&mut self) {
        let Some(s) = self.sound.as_mut().filter(|s| s.dirty) else { return };
        s.dirty = false;
        let fx = serde_json::to_value(&s.fx).unwrap_or_default();
        self.pb.audio_fx = fx.clone();
        self.request("set_audio_fx", fx, Pending::Report);
    }
}

/// FxRow: a name, a slider and its value.
#[allow(clippy::too_many_arguments)]
fn fx_row<'a>(l: &Look, name: &str, wide: bool, value: String, from: f64, to: f64, v: f64, msg: impl Fn(f64) -> Snd + 'a) -> El<'a> {
    let mut head = container(label(name).size(fs::MD).color(l.p.ink));
    if wide {
        head = head.width(64);
    }
    let bar = track(l, to - from, v - from, 12.0, move |x| Message::Sound(msg(x + from)), Message::Noop);
    let value = label(value).font(theme::MONO).size(fs::XS).color(l.ink_muted());
    row![head, bar, container(value).width(56).align_x(iced::Right)].spacing(12).align_y(Center).into()
}

pub fn view<'a>(app: &'a App, s: &'a Sound) -> El<'a> {
    let l = &app.look;
    let head = row![
        label("Sound").font(theme::DISPLAY).size(fs::XL).color(l.p.ink),
        chip(l, if s.eq_open { "EFFECTS" } else { "20-BAND EQ" }, s.eq_open, Message::Sound(Snd::ShowEq(!s.eq_open))),
        ib("close").size(fs::MD).on(l, Some(Message::Sound(Snd::Close)))
    ]
    .spacing(12)
    .align_y(Center);
    let (body, width) = if s.eq_open {
        (equaliser(app, s), 944f32.min(app.size.width - 48.0))
    } else {
        (effects(l, s), 480.0)
    };
    let card = container(column![head, body].spacing(20)).padding(24).width(width).style(plate(l.p.paper, l.line(), l.t.shape.radius_card));
    let behind: El = match &app.backdrop {
        Some(h) => image(h.clone()).width(Fill).height(Fill).content_fit(iced::ContentFit::Fill).into(),
        None => space().into(),
    };
    // Without the blurred picture the page would show through sharply: cover it more.
    let scrim = alpha(l.scrim(), if app.backdrop.is_some() { 0.5 } else { 0.72 });
    let catcher = opaque(mouse_area(container(space()).width(Fill).height(Fill).style(bg(scrim))).on_press(Message::Sound(Snd::Close)));
    stack![behind, catcher, container(opaque(card)).center(Fill)].width(Fill).height(Fill).into()
}

fn effects<'a>(l: &Look, s: &Sound) -> El<'a> {
    let fx = &s.fx;
    let pct = |v: f64| format!("{:.0}%", v * 100.0);
    let r = |name: &str, value: String, from: f64, to: f64, v: f64, k: Knob| fx_row(l, name, true, value, from, to, v, move |x| Snd::Turn(k, x));
    let rows = column![
        r("Tempo", format!("{:.2}\u{d7}", fx.speed), 0.25, 2.0, fx.speed, Knob::Tempo),
        r("Pitch", format!("{} st", signed(fx.semitones as f64, fx.semitones.to_string())), -12.0, 12.0, fx.semitones as f64, Knob::Pitch),
        r("Reverb", pct(fx.reverb), 0.0, 1.0, fx.reverb, Knob::Reverb),
        r("Bass", format!("{} dB", signed(fx.bass, format!("{:.0}", fx.bass))), -6.0, 12.0, fx.bass, Knob::Bass),
        r("Width", pct(fx.width), 0.0, 1.0, fx.width, Knob::Width),
    ]
    .spacing(16);
    let now = fx.knobs();
    let chips = PRESETS.iter().enumerate().map(|(i, (name, p))| chip(l, name, now == *p, Message::Sound(Snd::Preset(i))));
    column![
        rows,
        hline(l.line()),
        column![eyebrow("PRESETS", l.ink_faint()), row(chips).spacing(8).wrap().vertical_spacing(8)].spacing(12)
    ]
    .spacing(20)
    .into()
}

fn equaliser<'a>(app: &App, s: &Sound) -> El<'a> {
    let l = &app.look;
    let eq = &s.fx.eq;
    let b = eq.bands[s.band];
    let switches = row![
        space::horizontal(),
        chip(l, if eq.enabled { "ON" } else { "BYPASS" }, eq.enabled, Message::Sound(Snd::EqOn(!eq.enabled))),
        chip(l, "FLAT", false, Message::Sound(Snd::EqFlat))
    ]
    .spacing(12);
    let pic = Pic { eq: eq.clone(), band: s.band, p: l.p, accent: l.accent, muted: l.ink_muted(), faint: l.ink_faint(), line: l.line_strong(), radius: l.radius() };
    let graph = container(Canvas::new(Graph(pic.clone())).width(Fill).height(Fill))
        .padding(12)
        .width(Fill)
        .height((app.size.height * 0.13).clamp(96.0, 152.0))
        .style(plate_bare(l.p.paper_lift, l.radius()));
    let faders = Canvas::new(Faders(pic)).width(Fill).height((app.size.height * 0.19).clamp(136.0, 188.0));
    let words = column![
        label(format!("BAND {} / 20", s.band + 1)).font(theme::MONO).size(fs::MICRO).color(l.ink_muted()),
        label(format!("{} dB", signed(b.gain, format!("{:.1}", b.gain)))).font(theme::DISPLAY).size(fs::LG).color(l.p.ink)
    ]
    .spacing(4)
    .width(108);
    let tune = row![
        words,
        fx_row(l, "Frequency", false, format!("{:.0} Hz", b.frequency), 0.0, 1.0, place(b.frequency), Snd::Frequency),
        fx_row(l, "Q", false, format!("{:.1}", b.q), 0.3, 10.0, b.q, Snd::Q)
    ]
    .spacing(16)
    .align_y(Center);
    column![column![switches, graph, faders, tune].spacing(12), hline(l.line())].spacing(20).into()
}

#[derive(Clone)]
struct Pic {
    eq: Eq,
    band: usize,
    p: Palette,
    accent: Color,
    muted: Color,
    faint: Color,
    line: Color,
    radius: f32,
}

struct Graph(Pic);
impl canvas::Program<Message> for Graph {
    type State = ();
    fn draw(&self, _: &(), renderer: &Renderer, _: &iced::Theme, b: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, b.size());
        let (w, h) = (b.width, b.height);
        let on = self.0.eq.enabled;
        let y = |db: f64| h / 2.0 - db as f32 * h / 42.0;
        let line = |f: &mut Frame, a: Point, z: Point, c: Color| f.stroke(&Path::line(a, z), Stroke::default().with_color(c).with_width(1.0));
        for db in [-12.0, -6.0, 0.0, 6.0, 12.0] {
            let c = alpha(self.0.muted, if db == 0.0 { 0.38 } else { 0.16 });
            line(&mut f, Point::new(0.0, y(db)), Point::new(w, y(db)), c);
        }
        for hz in [100.0, 1000.0, 10000.0] {
            let x = w * place(hz) as f32;
            line(&mut f, Point::new(x, 0.0), Point::new(x, h), alpha(self.0.muted, 0.16));
        }
        let bands = &self.0.eq.bands;
        let curve = Path::new(|p| {
            p.move_to(Point::new(0.0, y(db_at(bands, 20.0))));
            let steps = (w / 2.0).max(1.0) as usize;
            (1..=steps).for_each(|i| {
                let t = i as f64 / steps as f64;
                p.line_to(Point::new(w * t as f32, y(db_at(bands, hz_at(t)))));
            });
        });
        f.stroke(&curve, Stroke::default().with_color(alpha(self.0.accent, if on { 0.95 } else { 0.28 })).with_width(2.0));
        let hz = bands[self.0.band].frequency;
        let x = (w * place(hz) as f32).clamp(0.0, w);
        line(&mut f, Point::new(x, 0.0), Point::new(x, h), alpha(self.0.muted, if on { 0.8 } else { 0.3 }));
        f.fill(&Path::circle(Point::new(x, y(db_at(bands, hz.max(20.0)))), 4.4), self.0.accent);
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
    fn update(&self, held: &mut Option<usize>, ev: &canvas::Event, b: Rectangle, cursor: mouse::Cursor) -> Option<Action<Message>> {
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
    fn mouse_interaction(&self, held: &Option<usize>, b: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if held.is_some() || cursor.is_over(b) { mouse::Interaction::ResizingVertically } else { mouse::Interaction::None }
    }
    fn draw(&self, _: &Option<usize>, renderer: &Renderer, _: &iced::Theme, b: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, b.size());
        let pic = &self.0;
        let slot = b.width / 20.0;
        let th = b.height - TOP - FOOT;
        let mut write = |f: &mut Frame, s: String, x: f32, y: f32, color: Color, font: Font, from: alignment::Vertical| {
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
                let r = Path::rounded_rectangle(Point::new(x + 1.0, 1.0), Size::new(slot - 2.0, b.height - 2.0), pic.radius.into());
                f.fill(&r, pic.p.paper_lift);
            }
            if on || band.gain.abs() > 0.05 {
                let c = if on { pic.p.ink } else { pic.faint };
                write(&mut f, signed(band.gain, format!("{:.1}", band.gain)), mid, 4.0, c, theme::MONO, alignment::Vertical::Top);
            }
            f.fill_rectangle(Point::new(mid - 1.0, TOP), Size::new(2.0, th), pic.line);
            let y = TOP + (12.0 - band.gain as f32) / 24.0 * th;
            let zero = TOP + th / 2.0;
            let c = alpha(pic.accent, if pic.eq.enabled { 1.0 } else { 0.35 });
            f.fill_rectangle(Point::new(mid - 1.5, y.min(zero)), Size::new(3.0, (y - zero).abs().max(0.5)), c);
            let (kw, kh) = ((slot - 8.0).max(12.0), 5.2);
            let ky = (y - kh / 2.0).clamp(TOP, TOP + th - kh);
            let knob = Path::rounded_rectangle(Point::new(mid - kw / 2.0, ky), Size::new(kw, kh), (kh / 2.0).into());
            f.fill(&knob, if on { pic.accent } else { pic.muted });
            let (c, font) = if on { (pic.p.ink, theme::MONO_BOLD) } else { (pic.muted, theme::MONO) };
            write(&mut f, short_hz(band.frequency), mid, b.height - 4.0, c, font, alignment::Vertical::Bottom);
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
        assert_eq!(fx.knobs(), [1.25, -12.0, 0.33, 8.0, 0.0]);
        // Whole numbers on the wire, or the daemon refuses the pitch.
        assert_eq!(serde_json::to_value(&fx).unwrap()["semitones"].to_string(), "-12");
        fx.preset(PRESETS[2].1);
        assert_eq!(fx.knobs(), PRESETS[2].1);
    }
    #[test]
    fn the_axis_goes_both_ways() {
        for hz in [20.0, 440.0, 20000.0] {
            assert!((hz_at(place(hz)) - hz).abs() < 0.01);
        }
        assert_eq!((short_hz(1000.0), short_hz(5600.0), short_hz(45.0)), ("1k".into(), "5.6k".into(), "45".into()));
    }
    #[test]
    fn the_curve_peaks_at_a_raised_band() {
        let mut eq = Eq::default();
        eq.bands[10].gain = 6.0;
        assert!((db_at(&eq.bands, 1000.0) - 6.0).abs() < 1e-9 && db_at(&eq.bands, 60.0).abs() < 0.01);
    }
    #[test]
    fn a_press_picks_the_band_and_a_drag_keeps_it() {
        let size = Size::new(400.0, 158.0);
        assert_eq!(Faders::gain(Point::new(45.0, TOP), size, None), (2, 12.0));
        assert_eq!(Faders::gain(Point::new(390.0, 900.0), size, Some(2)), (2, -12.0));
        assert_eq!(Faders::gain(Point::new(-5.0, TOP + 50.0), size, None), (0, 0.0));
    }
}
