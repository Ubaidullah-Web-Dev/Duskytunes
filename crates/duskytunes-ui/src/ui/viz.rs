//! The spectrum's styles. One picture for the Audio Lab and, softer, behind Focus.

use crate::app::Message;
use crate::theme::{alpha, mix};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget};
use iced::advanced::{renderer, Clipboard, Shell};
use iced::widget::canvas::{self, gradient::Linear, Frame, Geometry, LineCap, Path, Stroke};
use iced::{
    gradient, mouse, Color, Element, Fill, Length, Point, Rectangle, Renderer, Size, Vector,
};
use std::collections::VecDeque;
use std::f32::consts::PI;
use std::sync::Mutex;
use std::time::{Duration, Instant};

macro_rules! choices {
    ($(#[$m:meta])* $name:ident { $($v:ident = $key:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
        pub enum $name { #[default] $($v),+ }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$v),+];
            pub fn key(self) -> &'static str { match self { $($name::$v => $key),+ } }
            pub fn parse(s: &str) -> Self { Self::ALL.iter().copied().find(|x| x.key().eq_ignore_ascii_case(s)).unwrap_or_default() }
            pub fn next(self) -> Self {
                let i = Self::ALL.iter().position(|x| *x == self).unwrap_or(0);
                Self::ALL[(i + 1) % Self::ALL.len()]
            }
        }
    };
}
// The first of each is what the QML client drew.
choices! { Shape { Bars = "BARS", Curve = "CURVE", Mirror = "MIRROR", Peaks = "PEAKS", Blocks = "BLOCKS", Dots = "DOTS", Ribbon = "RIBBON", Radial = "RADIAL", Waterfall = "WATERFALL", Helios = "HELIOS", Colonnade = "COLONNADE", Lyre = "LYRE" } }
choices! { Tint { Accent = "ACCENT", Duo = "DUO", Rainbow = "RAINBOW" } }
choices! { Trace { Line = "LINE", Fill = "FILL", Stereo = "STEREO" } }
choices! { Phase { Dots = "DOTS", Lines = "LINES", Glow = "GLOW" } }

const ROWS: usize = 90;

/// How long one analysed frame lasts.
const FRAME: f32 = 1.0 / 30.0;

/// The sound as last heard. The analyser writes it from its own task and the pictures read it while
/// they draw, so thirty frames a second never wake the application or rebuild a page.
struct Feed {
    levels: Vec<f32>,
    last: Vec<f32>,
    peaks: Vec<f32>,
    past: VecDeque<Vec<f32>>,
    at: Option<Instant>,
    /// Loudness heard since it was last asked for: its sum, and of how many frames.
    loud: (f32, u32),
}

static FEED: Mutex<Feed> = Mutex::new(Feed {
    levels: Vec::new(),
    last: Vec::new(),
    peaks: Vec::new(),
    past: VecDeque::new(),
    at: None,
    loud: (0.0, 0),
});

fn feed() -> std::sync::MutexGuard<'static, Feed> {
    FEED.lock().unwrap_or_else(|e| e.into_inner())
}

/// A new frame of levels from the analyser.
pub fn hear(v: Vec<f32>) {
    feed().hear(v, Instant::now());
}

/// How loud it was on the whole since the last time this was asked, if anybody listened.
pub fn loudness() -> Option<f32> {
    let (sum, n) = std::mem::take(&mut feed().loud);
    (n > 3).then(|| sum / n as f32)
}

/// The levels as they stand now, for a picture of its own.
pub fn levels() -> Vec<f32> {
    feed().levels_at(Instant::now())
}

/// Whether the picture is what is being looked at, and not one thing on a page among others.
static CLOSE_UP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn close_up(on: bool) {
    CLOSE_UP.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// When a picture of the sound needs its next frame: at the display's pace in a full-screen view,
/// about as often as there is news on a page (each frame draws the whole window), while there is something to hear, seldom while the track is silent, never once it has come to rest.
pub fn beat(live: bool, ev: &canvas::Event) -> Option<canvas::Action<Message>> {
    let canvas::Event::Window(iced::window::Event::RedrawRequested(now)) = ev else { return None };
    let f = feed();
    let wait = match f.loudness(*now) {
        k if k > 0.0 && f.levels.iter().chain(&f.last).any(|v| *v > 0.0) => {
            if CLOSE_UP.load(std::sync::atomic::Ordering::Relaxed) {
                14
            } else {
                24
            }
        }
        _ if live => 120,
        _ => return None,
    };
    Some(canvas::Action::request_redraw_at(*now + Duration::from_millis(wait)))
}

impl Feed {
    fn hear(&mut self, v: Vec<f32>, now: Instant) {
        self.peaks.resize(v.len(), 0.0);
        for (p, l) in self.peaks.iter_mut().zip(&v) {
            *p = (*p - 0.014).max(*l);
        }
        self.loud.0 += v.iter().sum::<f32>() / v.len().max(1) as f32;
        self.loud.1 += 1;
        self.past.push_back(v.clone());
        while self.past.len() > ROWS {
            self.past.pop_front();
        }
        self.last = std::mem::replace(&mut self.levels, v);
        self.at = Some(now);
    }
    /// 1 while it is fed; sinks to 0 when the music stops.
    fn loudness(&self, now: Instant) -> f32 {
        let Some(at) = self.at else { return 0.0 };
        let idle = now.saturating_duration_since(at).as_secs_f32() - 0.15;
        (1.0 - idle.max(0.0) / 0.6).clamp(0.0, 1.0).powi(2)
    }
    /// Between two analysed frames the bars move on evenly, so it is smooth at any refresh rate.
    fn levels_at(&self, now: Instant) -> Vec<f32> {
        let k = self.loudness(now);
        if k <= 0.0 {
            return vec![0.0; self.levels.len()];
        }
        let since = self.at.map_or(1.0, |at| now.saturating_duration_since(at).as_secs_f32());
        let t = (since / FRAME).min(1.0);
        let was = |i: usize| self.last.get(i).copied().unwrap_or(0.0);
        self.levels.iter().enumerate().map(|(i, v)| (was(i) + (v - was(i)) * t) * k).collect()
    }
}

/// The styles chosen.
#[derive(Default)]
pub struct Viz {
    pub shape: Shape,
    pub tint: Tint,
    pub trace: Trace,
    pub phase: Phase,
    /// The picture on Home, once one was chosen.
    pub hero: Option<Shape>,
    /// The one shown in the other interfaces instead of their own picture of the sound.
    pub face: Option<Shape>,
    /// Shown behind Focus.
    pub focus: bool,
}

impl Viz {
    pub fn picture(&self, live: bool, accent: Color, second: Color, grid: Option<Color>) -> Chart {
        Chart {
            live,
            shape: self.shape,
            tint: self.tint,
            accent,
            second: partner(accent, second),
            grid,
            ring: None,
            strength: 1.0,
        }
    }
}

/// How a rectangle is filled: evenly, or shaded between stops from left to right or downwards.
#[derive(Clone, Copy)]
enum Ink {
    Flat(Color),
    Across([(f32, Color); 3]),
    Down([(f32, Color); 3]),
}

type Pen<'a> = &'a mut dyn FnMut(Rectangle, Ink);

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rectangle {
    Rectangle { x, y, width, height }
}

pub struct Chart {
    live: bool,
    pub shape: Shape,
    tint: Tint,
    accent: Color,
    second: Color,
    grid: Option<Color>,
    /// Where the round styles sit, and their inner radius; the middle otherwise.
    pub ring: Option<(Point, f32)>,
    pub strength: f32,
}

/// The other end of DUO: the skin's second colour, or, where a skin has only one, the accent
/// turned to a neighbour.
pub fn partner(accent: Color, second: Color) -> Color {
    let far =
        (accent.r - second.r).abs() + (accent.g - second.g).abs() + (accent.b - second.b).abs();
    if far > 0.35 {
        second
    } else {
        turned(accent, 0.36)
    }
}

/// The accent turned around the colour wheel, its lightness and strength kept readable.
fn turned(c: Color, by: f32) -> Color {
    let (max, min) = (c.r.max(c.g).max(c.b), c.r.min(c.g).min(c.b));
    let d = max - min;
    let h = if d < 0.001 {
        0.0
    } else if max == c.r {
        ((c.g - c.b) / d).rem_euclid(6.0)
    } else if max == c.g {
        (c.b - c.r) / d + 2.0
    } else {
        (c.r - c.g) / d + 4.0
    } / 6.0;
    let (h, s, v) = (
        (h + by).rem_euclid(1.0) * 6.0,
        (if max > 0.0 { d / max } else { 0.0 }).max(0.55),
        max.max(0.6),
    );
    let f = |n: f32| {
        let k = (n + h).rem_euclid(6.0);
        v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    Color { r: f(5.0), g: f(3.0), b: f(1.0), a: c.a }
}

fn height(v: f32) -> f32 {
    v.clamp(0.0, 1.0).powf(0.78)
}

/// A smooth line through the points, continuing the path from its last point.
fn smooth(p: &mut canvas::path::Builder, pts: &[Point]) {
    for w in pts.windows(2) {
        p.quadratic_curve_to(w[0], Point::new((w[0].x + w[1].x) / 2.0, (w[0].y + w[1].y) / 2.0));
    }
    if let Some(l) = pts.last() {
        p.line_to(*l);
    }
}

impl Chart {
    /// The colour `at` of the way from low to high notes.
    fn hue(&self, at: f32) -> Color {
        match self.tint {
            Tint::Accent => self.accent,
            Tint::Duo => mix(self.accent, self.second, at),
            Tint::Rainbow => turned(self.accent, at * 0.8),
        }
    }
    fn dim(&self, c: Color, a: f32) -> Color {
        alpha(c, a * self.strength)
    }
    /// Left to right through the tint, for shapes drawn in one piece.
    fn across(&self, left: f32, right: f32, a: f32) -> Linear {
        (0..=6).fold(Linear::new(Point::new(left, 0.0), Point::new(right, 0.0)), |g, i| {
            let at = i as f32 / 6.0;
            g.add_stop(at, self.dim(self.hue(at), a))
        })
    }
    fn grid(&self, f: &mut Frame, (left, top, w, h): (f32, f32, f32, f32)) {
        let Some(c) = self.grid else { return };
        let grid = Stroke::default().with_color(c).with_width(1.0);
        for i in 1..4 {
            let y = top + h * i as f32 / 4.0;
            f.stroke(&Path::line(Point::new(left, y), Point::new(left + w, y)), grid);
        }
        for i in 1..8 {
            let x = left + w * i as f32 / 8.0;
            f.stroke(&Path::line(Point::new(x, top), Point::new(x, top + h)), grid);
        }
    }
}

/// Where a picture may draw: a margin on the sides, more under it.
fn field(b: Size) -> (f32, f32, f32, f32) {
    (4.0, b.width - 4.0, 8.0, b.height - 12.0)
}

impl Chart {
    /// The picture as an element. Styles made of rectangles alone go to the renderer as boxes, which
    /// costs a fraction of tessellating them.
    pub fn view<'a>(self, height: impl Into<Length>) -> Element<'a, Message> {
        let height = height.into();
        if self.shape.square() {
            Element::new(Slabs { chart: self, height })
        } else {
            canvas::Canvas::new(self).width(Fill).height(height).into()
        }
    }

    fn slabs(&self, b: Size, pen: Pen<'_>) {
        let (left, right, top, bottom) = field(b);
        let (cw, ch) = (right - left, bottom - top);
        if cw <= 0.0 || ch <= 0.0 {
            return;
        }
        if let Some(c) = self.grid.filter(|_| !self.shape.free()) {
            for i in 1..4 {
                pen(rect(left, top + ch * i as f32 / 4.0, cw, 1.0), Ink::Flat(c));
            }
            for i in 1..8 {
                pen(rect(left + cw * i as f32 / 8.0, top, 1.0, ch), Ink::Flat(c));
            }
        }
        let (mut levels, peaks) = {
            let f = feed();
            (f.levels_at(Instant::now()), f.peaks.clone())
        };
        if self.shape.stands() && levels.len() < 2 {
            levels = vec![0.0; crate::spectrum::BANDS];
        }
        let n = levels.len();
        if n < 2 {
            return;
        }
        let slot = cw / n as f32;
        let w = (slot * 0.77).max(1.0);
        let part = |i: usize| i as f32 / (n - 1) as f32;
        let bar_x = |i: usize| left + i as f32 * slot + (slot - w) / 2.0;
        // A bar's colour is stronger towards its loud end.
        let rise = |c: Color, v: f32, up: bool| {
            let (quiet, loud) = (self.dim(c, 0.28), self.dim(c, 0.28 + 0.64 * v));
            let (a, b) = if up { (loud, quiet) } else { (quiet, loud) };
            Ink::Down([(0.0, a), (0.5, mix(a, b, 0.5)), (1.0, b)])
        };
        match self.shape {
            Shape::Bars | Shape::Peaks => {
                for (i, v) in levels.iter().enumerate().filter(|(_, v)| **v > 0.0) {
                    let (c, v) = (self.hue(part(i)), height(*v));
                    let h = (v * ch).max(1.0);
                    pen(rect(bar_x(i), bottom - h, w, h), rise(c, v, true));
                    if self.shape == Shape::Peaks && peaks[i] > 0.01 {
                        let y = bottom - height(peaks[i]) * ch - 4.0;
                        pen(rect(bar_x(i), y.max(top - 4.0), w, 2.0), Ink::Flat(self.dim(c, 1.0)));
                    }
                }
            }
            Shape::Mirror => {
                let mid = top + ch / 2.0;
                for (i, v) in levels.iter().enumerate() {
                    let (c, v) = (self.hue(part(i)), height(*v));
                    let h = (v * ch / 2.0).max(1.0);
                    pen(rect(bar_x(i), mid - h, w, h), rise(c, v, true));
                    pen(rect(bar_x(i), mid, w, h), rise(c, v, false));
                }
            }
            Shape::Blocks => {
                let step = (ch / 16.0).max(5.0);
                let rows = (ch / step) as usize;
                for (i, v) in levels.iter().enumerate() {
                    let on = (height(*v) * rows as f32).round() as usize;
                    let peak = (height(peaks[i]) * rows as f32).round() as usize;
                    for r in 0..rows {
                        let a = if r < on {
                            0.45 + 0.5 * r as f32 / rows as f32
                        } else if r + 1 == peak && on > 0 {
                            0.95
                        } else {
                            0.06
                        };
                        let y = bottom - (r + 1) as f32 * step + 1.0;
                        let c = self.dim(self.hue(part(i)), a);
                        pen(rect(bar_x(i), y, w, step - 2.0), Ink::Flat(c));
                    }
                }
            }
            Shape::Waterfall => {
                // Newest at the right edge, notes from low to high upwards.
                let (cell_w, cell_h) = (cw / ROWS as f32, ch / n as f32);
                for (k, row) in feed().past.iter().rev().enumerate() {
                    let x = right - (k + 1) as f32 * cell_w;
                    for (i, v) in row.iter().enumerate().filter(|(_, v)| **v > 0.03) {
                        let c = if self.tint == Tint::Accent {
                            mix(self.accent, self.second, v.powi(2) * 0.6)
                        } else {
                            self.hue(part(i))
                        };
                        pen(
                            rect(x, bottom - (i + 1) as f32 * cell_h, cell_w, cell_h),
                            Ink::Flat(self.dim(c, height(*v))),
                        );
                    }
                }
            }
            Shape::Helios => {
                let (at, r) = self
                    .ring
                    .unwrap_or((Point::new(b.width / 2.0, b.height / 2.0), b.height * 0.42));
                self.sun(pen, at, r, b.width, &levels);
            }
            Shape::Colonnade => self.columns(pen, b, &levels),
            _ => {}
        }
    }
}

/// A chart of rectangles, drawn as the renderer's own boxes.
struct Slabs {
    chart: Chart,
    height: Length,
}

impl Widget<Message, iced::Theme, Renderer> for Slabs {
    fn size(&self) -> Size<Length> {
        Size::new(Fill, self.height)
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Fill, self.height)
    }
    fn update(
        &mut self,
        _: &mut Tree,
        event: &iced::Event,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if !layout.bounds().intersects(viewport) {
            return;
        }
        if let Some(a) = beat(self.chart.live, event) {
            shell.request_redraw_at(a.into_inner().1);
        }
    }
    fn draw(
        &self,
        _: &Tree,
        r: &mut Renderer,
        _: &iced::Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;
        let b = layout.bounds();
        let Some(clip) = b.intersection(viewport) else { return };
        let shade = |angle: f32, stops: [(f32, Color); 3]| {
            stops
                .into_iter()
                .fold(gradient::Linear::new(iced::Radians(angle)), |g, (at, c)| g.add_stop(at, c))
        };
        self.chart.slabs(b.size(), &mut |q, ink| {
            let Some(bounds) = (q + Vector::new(b.x, b.y)).intersection(&clip) else { return };
            // Boxes may lie between pixels: snapped, a slow movement would jerk.
            let quad = renderer::Quad { bounds, snap: false, ..renderer::Quad::default() };
            match ink {
                Ink::Flat(c) => r.fill_quad(quad, c),
                Ink::Across(s) => r.fill_quad(quad, shade(PI / 2.0, s)),
                Ink::Down(s) => r.fill_quad(quad, shade(PI, s)),
            }
        });
    }
}

impl canvas::Program<Message> for Chart {
    type State = ();
    fn update(
        &self,
        _: &mut (),
        ev: &canvas::Event,
        _: Rectangle,
        _: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        beat(self.live, ev)
    }
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &iced::Theme,
        b: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, b.size());
        let (left, right, top, bottom) = field(b.size());
        let (cw, ch) = (right - left, bottom - top);
        if cw <= 0.0 || ch <= 0.0 {
            return vec![f.into_geometry()];
        }
        if !self.shape.free() {
            self.grid(&mut f, (left, top, cw, ch));
        }
        let mut levels = levels();
        if self.shape.stands() && levels.len() < 2 {
            levels = vec![0.0; crate::spectrum::BANDS];
        }
        let n = levels.len();
        if n < 2 {
            return vec![f.into_geometry()];
        }
        let slot = cw / n as f32;
        let w = (slot * 0.77).max(1.0);
        let part = |i: usize| i as f32 / (n - 1) as f32;
        let mid = top + ch / 2.0;
        // A bar's colour is stronger towards its loud end.
        let rise = |c: Color, from: f32, to: f32| {
            Linear::new(Point::new(0.0, from), Point::new(0.0, to))
                .add_stop(0.0, self.dim(c, 0.28))
                .add_stop(1.0, self.dim(c, 0.92))
        };
        match self.shape {
            Shape::Curve => {
                let at = |i: usize| {
                    Point::new(left + (i as f32 + 0.5) * slot, bottom - height(levels[i]) * ch)
                };
                let area = Path::new(|p| {
                    p.move_to(Point::new(left, bottom));
                    (0..n).for_each(|i| p.line_to(at(i)));
                    p.line_to(Point::new(right, bottom));
                    p.close();
                });
                let line = Path::new(|p| {
                    p.move_to(at(0));
                    (1..n).for_each(|i| p.line_to(at(i)));
                });
                if self.tint == Tint::Accent {
                    f.fill(&area, rise(self.accent, bottom, top));
                } else {
                    f.fill(&area, self.across(left, right, 0.5));
                }
                f.stroke(
                    &line,
                    Stroke {
                        style: canvas::Gradient::from(self.across(left, right, 0.92)).into(),
                        width: 1.5,
                        ..Stroke::default()
                    },
                );
            }
            Shape::Dots => {
                let d = w.min(6.0);
                for (i, v) in levels.iter().enumerate() {
                    let c = self.hue(part(i));
                    let x = left + (i as f32 + 0.5) * slot;
                    let y = bottom - height(*v) * ch;
                    f.fill_rectangle(
                        Point::new(x - 0.5, y),
                        Size::new(1.0, bottom - y),
                        self.dim(c, 0.22),
                    );
                    f.fill(
                        &Path::circle(Point::new(x, y), d / 2.0 + height(*v) * 2.5),
                        self.dim(c, 0.95),
                    );
                }
            }
            Shape::Ribbon => {
                let half = ch / 2.0;
                let edge = |k: f32| -> Vec<Point> {
                    let ends = |x: f32| Point::new(x, mid);
                    let inner = (0..n).map(|i| {
                        Point::new(
                            left + (i as f32 + 0.5) * slot,
                            mid - k * height(levels[i]) * half,
                        )
                    });
                    std::iter::once(ends(left)).chain(inner).chain([ends(right)]).collect()
                };
                for (k, a) in [(1.0, 0.22), (0.66, 0.35), (0.33, 0.6)] {
                    let (up, mut down) = (edge(k), edge(-k));
                    down.reverse();
                    let body = Path::new(|p| {
                        p.move_to(up[0]);
                        smooth(p, &up);
                        smooth(p, &down);
                        p.close();
                    });
                    f.fill(&body, self.across(left, right, a));
                }
            }
            Shape::Radial => {
                let (at, r0) = self.ring.unwrap_or((
                    Point::new(b.width / 2.0, b.height / 2.0),
                    b.width.min(b.height) * 0.2,
                ));
                let reach =
                    if self.ring.is_some() { r0 * 0.55 } else { b.width.min(b.height) * 0.29 };
                // Low notes at the bottom, the same up both sides.
                let width = (PI * r0 / n as f32 * 0.55).clamp(1.5, 10.0);
                for (i, v) in levels.iter().enumerate() {
                    let a = PI * (i as f32 + 0.5) / n as f32;
                    let stroke = Stroke::default()
                        .with_color(self.dim(self.hue(part(i)), 0.35 + 0.6 * height(*v)))
                        .with_width(width)
                        .with_line_cap(LineCap::Round);
                    for side in [1.0, -1.0] {
                        let (x, y) = (side * a.sin(), a.cos());
                        let far = r0 + 2.0 + height(*v) * reach;
                        f.stroke(
                            &Path::line(
                                Point::new(at.x + x * r0, at.y + y * r0),
                                Point::new(at.x + x * far, at.y + y * far),
                            ),
                            stroke,
                        );
                    }
                }
                let bass = levels[..n / 6].iter().sum::<f32>() / (n / 6).max(1) as f32;
                f.stroke(
                    &Path::circle(at, (r0 - 4.0 - bass * 3.0).max(1.0)),
                    Stroke::default()
                        .with_color(self.dim(self.accent, 0.25 + 0.5 * bass))
                        .with_width(1.5),
                );
            }
            Shape::Lyre => self.strings(&mut f, b.size(), &levels),
            // The rest are `slabs`.
            _ => {}
        }
        vec![f.into_geometry()]
    }
}

impl Shape {
    /// As it is written on a button.
    pub fn name(self) -> String {
        super::kit::sentence(self.key())
    }
    /// Has a place of its own instead of standing on a grid.
    pub fn free(self) -> bool {
        use Shape::*;
        matches!(self, Radial | Waterfall | Helios | Colonnade | Lyre)
    }
    /// Made of rectangles alone.
    fn square(self) -> bool {
        use Shape::*;
        matches!(self, Bars | Mirror | Peaks | Blocks | Waterfall | Helios | Colonnade)
    }
    /// Something to look at even in silence.
    pub fn stands(self) -> bool {
        matches!(self, Shape::Helios | Shape::Colonnade | Shape::Lyre)
    }
}

/// Which ruins stand on the page: another song, other ruins.
static RUINS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(5);
pub fn ruins_of(song: &str) {
    let n = song.bytes().fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32);
    RUINS.store(n, std::sync::atomic::Ordering::Relaxed);
}
/// The same number from 0 to 1 every time it is asked for.
fn roll(seed: u32, i: u32, k: u32) -> f32 {
    let mut h = seed ^ i.wrapping_mul(0x9E37_79B1) ^ k.wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) >> 8) as f32 / (1 << 24) as f32
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ruin {
    Whole,
    Cracked,
    Broken,
    Stump,
}
fn ruin(seed: u32, i: usize) -> Ruin {
    match roll(seed, i as u32, 0) {
        r if r < 0.36 => Ruin::Whole,
        r if r < 0.6 => Ruin::Cracked,
        r if r < 0.88 => Ruin::Broken,
        _ => Ruin::Stump,
    }
}

/// The band for line `i` of `n` across a sun: the lowest notes at its equator, the highest at its poles.
fn band_of(i: usize, n: usize) -> usize {
    let d = i as f32 + 0.5 - n as f32 / 2.0;
    let k = (d.abs() - 0.5) as usize * 2 + usize::from(d > 0.0);
    k.min(n - 1)
}

/// The level at 0..1 along the bands.
fn level_at(levels: &[f32], t: f32) -> f32 {
    let p = (t * levels.len() as f32 - 0.5).clamp(0.0, (levels.len() - 1) as f32);
    let i = p as usize;
    let next = levels[(i + 1).min(levels.len() - 1)];
    levels[i] + (next - levels[i]) * (p - i as f32)
}

impl Chart {
    /// A sun engraved in level lines, one for each band. A line shoots out on both sides as its
    /// notes sound.
    fn sun(&self, pen: Pen<'_>, at: Point, r: f32, width: f32, levels: &[f32]) {
        let n = levels.len();
        let pitch = 2.0 * r / n as f32;
        // The strongest ray runs right across the picture.
        let reach = at.x.max(width - at.x) * 1.05;
        for i in 0..n {
            let y = (i as f32 + 0.5) * pitch - r;
            let chord = (r * r - y * y).max(0.0).sqrt();
            // Broad lines at the top, fine ones at the foot.
            let thick = (pitch * (0.84 - 0.5 * i as f32 / n as f32)).max(1.0);
            let band = band_of(i, n);
            let v = height(levels[band]);
            let c = self.hue(band as f32 / (n - 1) as f32);
            let top = at.y + y - thick / 2.0;
            pen(rect(at.x - chord, top, chord * 2.0, thick), Ink::Flat(self.dim(c, 0.95)));
            let ray = v * v * reach;
            if ray < 1.0 {
                continue;
            }
            let (near, far) = (self.dim(c, 0.95), self.dim(c, 0.0));
            let part = self.dim(c, 0.55);
            pen(
                rect(at.x + chord, top, ray, thick),
                Ink::Across([(0.0, near), (0.35, part), (1.0, far)]),
            );
            pen(
                rect(at.x - chord - ray, top, ray, thick),
                Ink::Across([(0.0, far), (0.65, part), (1.0, near)]),
            );
        }
    }

    /// A colonnade in ruins. Every column stands by itself, whole, cracked, snapped off or down to
    /// a stump, and which is which comes with the song. The sound climbs it as light, raises it a
    /// little, and lifts the loose drums of a broken one off each other.
    fn columns(&self, pen: Pen<'_>, b: Size, levels: &[f32]) {
        const FLUTES: usize = 5;
        let n = ((b.width / 58.0) as usize).clamp(6, 30);
        let slot = b.width / n as f32;
        let w = slot * 0.54;
        let seed = RUINS.load(std::sync::atomic::Ordering::Relaxed);
        let chance = |i: usize, k: u32| roll(seed, i as u32, k);
        let state = |i: usize| ruin(seed, i);
        let cap = (slot * 0.085).clamp(2.0, 6.0);
        let mut put = |x: f32, y: f32, w: f32, h: f32, c: Color| {
            if w > 0.4 && h > 0.4 {
                pen(rect(x, y, w, h), Ink::Flat(c));
            }
        };
        // Two whole ones side by side may still carry their lintel, and then move as one.
        let carries = |i: usize| {
            i + 1 < n
                && state(i) == Ruin::Whole
                && state(i + 1) == Ruin::Whole
                && chance(i, 1) < 0.7
        };
        let level = |i: usize| height(level_at(levels, (i as f32 + 0.5) / n as f32));
        let mut under = false;
        for i in 0..n {
            let (ruin, t, x) = (state(i), (i as f32 + 0.5) / n as f32, (i as f32 + 0.5) * slot);
            let second = std::mem::take(&mut under);
            let lintel = !second && carries(i);
            under = lintel;
            let first = if second { i - 1 } else { i };
            let v = if second || lintel { level(first).max(level(first + 1)) } else { level(i) };
            let c = self.hue(t);
            // How high it stands by itself, and how much of the rest the sound adds.
            let r = chance(first, 2);
            let (stand, grow, drums) = match ruin {
                Ruin::Whole | Ruin::Cracked => (0.52 + 0.14 * r, 0.3, 5),
                Ruin::Broken => (0.26 + 0.26 * r, 0.16, 4),
                Ruin::Stump => (0.13 + 0.06 * r, 0.05, 2),
            };
            let glow = 0.5 + 0.45 * v;
            // The foot.
            let floor = b.height;
            put(x - w * 0.68, floor - cap, w * 1.36, cap, self.dim(c, glow));
            put(
                x - w * 0.59,
                floor - cap * 1.75 - 1.0,
                w * 1.18,
                cap * 0.75,
                self.dim(c, glow * 0.85),
            );
            let mut y = floor - cap * 1.75 - 3.0;
            let whole = matches!(ruin, Ruin::Whole | Ruin::Cracked);
            let head = if whole { cap * 2.6 + 4.0 } else { 0.0 };
            let shaft = (b.height * (stand + grow * v) - (floor - y) - head).max(4.0);
            let loose = if whole { 1.2 } else { 1.2 + 7.0 * v * v };
            let tall =
                (shaft - if whole { loose * (drums - 1) as f32 } else { 0.0 }) / drums as f32;
            let each = w / FLUTES as f32;
            let cracked = 1 + (chance(i, 3) * (drums - 1) as f32) as usize;
            let chipped = (chance(i, 4) * drums as f32) as usize;
            for d in 0..drums {
                let up = d as f32 / drums as f32;
                // As they came to rest, a little beside each other.
                let askew = if whole { 0.02 } else { 0.05 + 0.12 * up };
                let left = x - w / 2.0 + (chance(i, 10 + d as u32) - 0.5) * w * askew * 2.0;
                let lit = ((v * 1.25 - up) * 4.0).clamp(0.0, 1.0);
                let last = d + 1 == drums;
                for k in 0..FLUTES {
                    // Lit from the left.
                    let a = (0.26 + 0.66 * lit) * (1.0 - 0.14 * k as f32);
                    let (fx, fw) = (left + k as f32 * each, (each - 1.0).max(1.0));
                    let ink = self.dim(c, a);
                    // Where it snapped every flute ends somewhere else.
                    let lost =
                        if last && !whole { chance(i, 20 + k as u32) * tall * 0.85 } else { 0.0 };
                    let edge = k == 0 || k == FLUTES - 1;
                    if edge
                        && d == chipped
                        && ruin != Ruin::Whole
                        && (chance(i, 5) < 0.5) == (k == 0)
                    {
                        // A piece is out of its side.
                        put(fx, y - tall * 0.3, fw, tall * 0.3, ink);
                        put(fx, y - tall, fw, tall * 0.25, ink);
                        continue;
                    }
                    if ruin == Ruin::Cracked && (d == cracked || d + 1 == cracked) {
                        // The crack runs down across two drums in steps.
                        let part = (k as f32 + chance(i, 30 + k as u32)) / FLUTES as f32;
                        let at = y - tall * if d == cracked { part } else { 1.0 - part * 0.6 };
                        let gap = 2.2 + 2.0 * chance(i, 40 + k as u32) + 2.5 * v;
                        put(fx, (at + gap / 2.0).min(y), fw, (y - at - gap / 2.0).max(0.0), ink);
                        put(fx, y - tall, fw, (at - gap / 2.0 - y + tall).max(0.0), ink);
                        continue;
                    }
                    put(fx, y - tall + lost, fw, tall - lost, ink);
                }
                y -= tall + if last { 0.0 } else { loose };
            }
            if whole {
                // The capital: the cushion in two steps and its slab, which may have lost a corner.
                let lost = if ruin == Ruin::Cracked { w * (0.2 + 0.4 * chance(i, 6)) } else { 0.0 };
                put(
                    x - w * 0.54,
                    y - cap * 0.6 - 1.0,
                    w * 1.08,
                    cap * 0.6,
                    self.dim(c, glow * 0.8),
                );
                put(
                    x - w * 0.62,
                    y - cap * 1.3 - 2.0,
                    w * 1.24,
                    cap * 0.7,
                    self.dim(c, glow * 0.9),
                );
                put(x - w * 0.72, y - cap * 2.3 - 3.0, w * 1.44 - lost, cap, self.dim(c, glow));
                y -= cap * 2.3 + 3.0;
            }
            if lintel {
                // One in three has broken off on its way across.
                let whole = chance(i, 7) < 0.67;
                let long =
                    slot * if whole { 1.0 } else { 0.62 } + w * if whole { 1.6 } else { 0.8 };
                let (at, high) = (x - w * 0.8, cap * 1.5);
                put(at, y - high - 1.0, long, high, self.dim(c, glow * 0.8));
                put(
                    at - 2.0,
                    y - high - cap * 0.7 - 2.0,
                    long * 0.98 + 4.0,
                    cap * 0.7,
                    self.dim(c, glow),
                );
                if !whole {
                    put(at + long, y - high * 0.6 - 1.0, cap, high * 0.6, self.dim(c, glow * 0.7));
                }
            }
            if !whole {
                // What came down lies about, and a stump's last drum beside it.
                let side = if chance(i, 8) < 0.5 { -1.0 } else { 1.0 };
                for k in 0..3 {
                    let size = 2.0 + cap * chance(i, 50 + k);
                    let far = w * (0.74 + 0.2 * k as f32 * chance(i, 53 + k));
                    let hop = v * v * 4.0 * chance(i, 56 + k);
                    put(
                        x + side * far - size / 2.0,
                        floor - size * 0.8 - hop,
                        size,
                        size * 0.8,
                        self.dim(c, 0.55),
                    );
                }
                if ruin == Ruin::Stump && slot > 40.0 {
                    let (long, thick) = (w * 0.62, w * 0.3);
                    let at = x + side * w * 0.95 - long / 2.0;
                    for k in 0..3 {
                        let a = (0.6 - 0.14 * k as f32) * (0.6 + 0.4 * v);
                        let h = thick / 3.0;
                        put(at, floor - thick + k as f32 * h, long, h - 1.0, self.dim(c, a));
                    }
                }
            }
        }
    }

    /// The strings of a lyre: each swings as wide as its notes are loud.
    fn strings(&self, f: &mut Frame, b: Size, levels: &[f32]) {
        let n = levels.len();
        let slot = b.width / n as f32;
        // Only its place in the swing depends on the clock.
        let t = (crate::clock::now_ms() % 60_000.0) as f32 / 1000.0;
        for (i, v) in levels.iter().enumerate() {
            let at = i as f32 / (n - 1) as f32;
            let (c, v) = (self.hue(at), height(*v));
            let x = (i as f32 + 0.5) * slot;
            let swing = (t * (26.0 + 22.0 * at) + i as f32 * 1.7).sin() * v * slot * 2.4;
            let mid = b.height / 2.0;
            let line = Path::new(|p| {
                p.move_to(Point::new(x, 0.0));
                p.quadratic_curve_to(
                    Point::new(x + swing, mid * 0.5),
                    Point::new(x + swing / 2.0, mid),
                );
                p.quadratic_curve_to(Point::new(x, mid * 1.5), Point::new(x, b.height));
            });
            let shine = Linear::new(Point::new(0.0, 0.0), Point::new(0.0, b.height))
                .add_stop(0.0, self.dim(c, 0.12))
                .add_stop(0.5, self.dim(c, 0.3 + 0.65 * v))
                .add_stop(1.0, self.dim(c, 0.12));
            f.stroke(
                &line,
                Stroke {
                    style: canvas::Gradient::from(shine).into(),
                    width: 1.2 + 2.2 * v,
                    ..Stroke::default()
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn styles_go_round_and_are_read_back() {
        let mut s = Shape::default();
        for _ in Shape::ALL {
            assert_eq!(Shape::parse(s.key()), s);
            s = s.next();
        }
        assert_eq!((s, Shape::parse("nonsense")), (Shape::Bars, Shape::Bars));
    }
    #[test]
    fn peaks_hang_then_fall_and_the_past_is_kept_short() {
        let mut f = Feed {
            levels: vec![],
            last: vec![],
            peaks: vec![],
            past: VecDeque::new(),
            at: None,
            loud: (0.0, 0),
        };
        let t = Instant::now();
        f.hear(vec![1.0, 0.0], t);
        f.hear(vec![0.0, 0.5], t);
        assert!(f.peaks[0] > 0.9 && f.peaks[0] < 1.0 && f.peaks[1] == 0.5);
        (0..200).for_each(|_| f.hear(vec![0.0, 0.0], t));
        assert_eq!((f.past.len(), f.peaks[0]), (ROWS, 0.0));
    }
    #[test]
    fn levels_glide_between_frames_and_sink_when_the_music_stops() {
        let t = Instant::now();
        let ms = |n| t + Duration::from_millis(n);
        let mut f = Feed {
            levels: vec![],
            last: vec![],
            peaks: vec![],
            past: VecDeque::new(),
            at: None,
            loud: (0.0, 0),
        };
        assert_eq!(f.loudness(t), 0.0);
        f.hear(vec![0.0], t);
        f.hear(vec![1.0], t);
        assert_eq!(f.levels_at(t), [0.0]);
        let half = f.levels_at(ms(17))[0];
        assert!((half - 0.5).abs() < 0.05, "{half}");
        assert_eq!(f.levels_at(ms(40)), [1.0]);
        let sinking = f.levels_at(ms(400))[0];
        assert!(sinking > 0.0 && sinking < 1.0);
        assert_eq!(f.levels_at(ms(900)), [0.0]);
    }
    #[test]
    fn every_band_has_one_line_on_the_sun() {
        let mut all: Vec<usize> = (0..40).map(|i| band_of(i, 40)).collect();
        assert_eq!((all[19], all[20]), (0, 1), "the bass is at the equator");
        all.sort_unstable();
        assert_eq!(all, (0..40).collect::<Vec<_>>());
    }
    #[test]
    fn duo_always_has_two_colours() {
        let (a, b) = (Color::from_rgb(0.4, 0.8, 1.0), Color::from_rgb(1.0, 0.6, 0.2));
        assert_eq!(partner(a, b), b);
        let p = partner(a, a);
        assert!((p.r - a.r).abs() + (p.g - a.g).abs() + (p.b - a.b).abs() > 0.35, "{p:?}");
    }
    #[test]
    fn every_song_has_its_own_ruins_and_keeps_them() {
        let row = |seed| (0..24).map(|i| ruin(seed, i)).collect::<Vec<_>>();
        assert_eq!(row(7), row(7));
        assert!(row(7) != row(8));
        for kind in [Ruin::Whole, Ruin::Cracked, Ruin::Broken, Ruin::Stump] {
            let n = (0..1000).filter(|i| ruin(7, *i) == kind).count();
            assert!((60..450).contains(&n), "{kind:?} {n}");
        }
        assert!((0..500).all(|i| (0.0..1.0).contains(&roll(3, i, 2))));
    }

    #[test]
    fn a_full_turn_of_the_wheel_is_the_same_colour() {
        let c = Color::from_rgb(0.2, 0.8, 0.5);
        for by in [0.0, 1.0] {
            let t = turned(c, by);
            assert!((t.r - c.r).abs() + (t.g - c.g).abs() + (t.b - c.b).abs() < 0.01, "{t:?}");
        }
    }
}
