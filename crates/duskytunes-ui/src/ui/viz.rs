//! The spectrum's styles. One picture for the Audio Lab and, softer, behind Focus.

use crate::app::Message;
use crate::theme::{alpha, mix};
use iced::widget::canvas::{self, gradient::Linear, Frame, Geometry, LineCap, Path, Stroke};
use iced::{mouse, Color, Point, Rectangle, Renderer, Size};
use std::collections::VecDeque;
use std::f32::consts::PI;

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
choices! { Shape { Bars = "BARS", Curve = "CURVE", Mirror = "MIRROR", Peaks = "PEAKS", Blocks = "BLOCKS", Dots = "DOTS", Ribbon = "RIBBON", Radial = "RADIAL", Waterfall = "WATERFALL" } }
choices! { Tint { Accent = "ACCENT", Duo = "DUO", Rainbow = "RAINBOW" } }
choices! { Trace { Line = "LINE", Fill = "FILL", Stereo = "STEREO" } }
choices! { Phase { Dots = "DOTS", Lines = "LINES", Glow = "GLOW" } }

const ROWS: usize = 90;

/// What the styles remember between frames.
#[derive(Default)]
pub struct Viz {
    pub shape: Shape,
    pub tint: Tint,
    pub trace: Trace,
    pub phase: Phase,
    /// Shown behind Focus.
    pub focus: bool,
    pub levels: Vec<f32>,
    pub peaks: Vec<f32>,
    pub past: VecDeque<Vec<f32>>,
}

impl Viz {
    pub fn feed(&mut self, v: Vec<f32>) {
        self.peaks.resize(v.len(), 0.0);
        for (p, l) in self.peaks.iter_mut().zip(&v) {
            *p = (*p - 0.014).max(*l);
        }
        if self.shape == Shape::Waterfall {
            self.past.push_back(v.clone());
            while self.past.len() > ROWS {
                self.past.pop_front();
            }
        } else {
            self.past.clear();
        }
        self.levels = v;
    }
    pub fn picture(&self, live: bool, accent: Color, second: Color, grid: Option<Color>) -> Chart {
        let when = |v: &[f32]| if live { v.to_vec() } else { Vec::new() };
        Chart {
            levels: when(&self.levels),
            peaks: when(&self.peaks),
            past: if live { self.past.iter().cloned().collect() } else { Vec::new() },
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

pub struct Chart {
    levels: Vec<f32>,
    peaks: Vec<f32>,
    past: Vec<Vec<f32>>,
    shape: Shape,
    tint: Tint,
    accent: Color,
    second: Color,
    grid: Option<Color>,
    /// Where the radial style sits, and its inner radius; the middle otherwise.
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

impl canvas::Program<Message> for Chart {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &iced::Theme,
        b: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, b.size());
        let (left, right, top, bottom) = (4.0, b.width - 4.0, 8.0, b.height - 12.0);
        let (cw, ch) = (right - left, bottom - top);
        if cw <= 0.0 || ch <= 0.0 {
            return vec![f.into_geometry()];
        }
        if !matches!(self.shape, Shape::Radial | Shape::Waterfall) {
            self.grid(&mut f, (left, top, cw, ch));
        }
        let n = self.levels.len();
        if n < 2 {
            return vec![f.into_geometry()];
        }
        let slot = cw / n as f32;
        let w = (slot * 0.77).max(1.0);
        let part = |i: usize| i as f32 / (n - 1) as f32;
        let bar_x = |i: usize| left + i as f32 * slot + (slot - w) / 2.0;
        let mid = top + ch / 2.0;
        // A bar's colour is stronger towards its loud end.
        let rise = |c: Color, from: f32, to: f32| {
            Linear::new(Point::new(0.0, from), Point::new(0.0, to))
                .add_stop(0.0, self.dim(c, 0.28))
                .add_stop(1.0, self.dim(c, 0.92))
        };
        match self.shape {
            Shape::Bars | Shape::Peaks => {
                for (i, v) in self.levels.iter().enumerate() {
                    let c = self.hue(part(i));
                    let h = height(*v) * ch;
                    if *v > 0.0 {
                        f.fill_rectangle(
                            Point::new(bar_x(i), bottom - h.max(1.0)),
                            Size::new(w, h.max(1.0)),
                            rise(c, bottom, top),
                        );
                    }
                    if self.shape == Shape::Peaks && self.peaks[i] > 0.01 {
                        let y = bottom - height(self.peaks[i]) * ch - 4.0;
                        f.fill_rectangle(
                            Point::new(bar_x(i), y.max(top - 4.0)),
                            Size::new(w, 2.0),
                            self.dim(c, 1.0),
                        );
                    }
                }
            }
            Shape::Curve => {
                let at = |i: usize| {
                    Point::new(left + (i as f32 + 0.5) * slot, bottom - height(self.levels[i]) * ch)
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
            Shape::Mirror => {
                for (i, v) in self.levels.iter().enumerate() {
                    let h = (height(*v) * ch / 2.0).max(1.0);
                    let c = self.hue(part(i));
                    f.fill_rectangle(
                        Point::new(bar_x(i), mid - h),
                        Size::new(w, h),
                        rise(c, mid, top),
                    );
                    f.fill_rectangle(
                        Point::new(bar_x(i), mid),
                        Size::new(w, h),
                        rise(c, mid, bottom),
                    );
                }
            }
            Shape::Blocks => {
                let step = (ch / 16.0).max(5.0);
                let rows = (ch / step) as usize;
                for (i, v) in self.levels.iter().enumerate() {
                    let on = (height(*v) * rows as f32).round() as usize;
                    let peak = (height(self.peaks[i]) * rows as f32).round() as usize;
                    for r in 0..rows {
                        let a = if r < on {
                            0.45 + 0.5 * r as f32 / rows as f32
                        } else if r + 1 == peak {
                            0.95
                        } else {
                            0.06
                        };
                        let y = bottom - (r + 1) as f32 * step + 1.0;
                        f.fill_rectangle(
                            Point::new(bar_x(i), y),
                            Size::new(w, step - 2.0),
                            self.dim(self.hue(part(i)), a),
                        );
                    }
                }
            }
            Shape::Dots => {
                let d = w.min(6.0);
                for (i, v) in self.levels.iter().enumerate() {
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
                            mid - k * height(self.levels[i]) * half,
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
                for (i, v) in self.levels.iter().enumerate() {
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
                let bass = self.levels[..n / 6].iter().sum::<f32>() / (n / 6).max(1) as f32;
                f.stroke(
                    &Path::circle(at, (r0 - 4.0 - bass * 3.0).max(1.0)),
                    Stroke::default()
                        .with_color(self.dim(self.accent, 0.25 + 0.5 * bass))
                        .with_width(1.5),
                );
            }
            Shape::Waterfall => {
                // Newest at the right edge, notes from low to high upwards.
                let (cell_w, cell_h) = (cw / ROWS as f32, ch / n as f32);
                for (k, row) in self.past.iter().rev().enumerate() {
                    let x = right - (k + 1) as f32 * cell_w;
                    for (i, v) in row.iter().enumerate().filter(|(_, v)| **v > 0.03) {
                        let c = if self.tint == Tint::Accent {
                            mix(self.accent, self.second, v.powi(2) * 0.6)
                        } else {
                            self.hue(part(i))
                        };
                        f.fill_rectangle(
                            Point::new(x, bottom - (i + 1) as f32 * cell_h),
                            Size::new(cell_w + 0.5, cell_h + 0.5),
                            self.dim(c, height(*v)),
                        );
                    }
                }
            }
        }
        vec![f.into_geometry()]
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
    fn peaks_hang_then_fall_and_only_the_waterfall_remembers() {
        let mut v = Viz { shape: Shape::Waterfall, ..Viz::default() };
        v.feed(vec![1.0, 0.0]);
        v.feed(vec![0.0, 0.5]);
        assert!(v.peaks[0] > 0.9 && v.peaks[0] < 1.0 && v.peaks[1] == 0.5);
        (0..200).for_each(|_| v.feed(vec![0.0, 0.0]));
        assert_eq!((v.past.len(), v.peaks[0]), (ROWS, 0.0));
        v.shape = Shape::Bars;
        v.feed(vec![0.0, 0.0]);
        assert!(v.past.is_empty());
    }
    #[test]
    fn duo_always_has_two_colours() {
        let (a, b) = (Color::from_rgb(0.4, 0.8, 1.0), Color::from_rgb(1.0, 0.6, 0.2));
        assert_eq!(partner(a, b), b);
        let p = partner(a, a);
        assert!((p.r - a.r).abs() + (p.g - a.g).abs() + (p.b - a.b).abs() > 0.35, "{p:?}");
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
