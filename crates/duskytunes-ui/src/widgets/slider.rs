//! How each interface draws a slider: a short line with something on it to take hold of. The one in
//! the settings lies on its side, those of the equalizer stand.

use super::scene::{scene, Kind};
use crate::face::{self, steps, Face};
use crate::theme::{alpha, deep, metal, mix};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::border::Radius;
use iced::{window, Border, Color, Element, Event, Length, Rectangle, Renderer, Size, Theme};
use std::f32::consts::TAU;

#[derive(Clone, Copy)]
pub struct Inks {
    pub accent: Color,
    pub on_accent: Color,
    pub ink: Color,
    /// What is behind it.
    pub paper: Color,
    pub loud: Color,
}

/// Where it stands and where it rests, from 0 to 1. `hot`: how near the pointer is.
#[derive(Clone, Copy)]
pub struct At {
    pub at: f32,
    pub rest: Option<f32>,
    pub hot: f32,
    pub held: bool,
}

/// From its end to the first place its handle can be at.
pub fn inset() -> f32 {
    match face::now() {
        Face::Lithic => 0.0,
        Face::Minimal => 8.0,
        Face::Material => 3.0,
        Face::Glass => 13.0,
        Face::Magazine => 5.0,
        Face::Arcade => 6.0,
        Face::Comic => 13.0,
        Face::Ink => 8.0,
        Face::Metro => 9.0,
        Face::Cosmos => 11.0,
        Face::Scrapbook => 5.0,
        Face::Deco => 8.0,
        Face::Desktop => 7.0,
        Face::Cinema => 9.0,
        Face::Summit => 7.0,
        Face::Piano => 7.0,
        Face::Departures => 9.0,
        Face::Pool => 10.0,
        Face::Gallery => 10.0,
        Face::Mercury => 11.0,
        Face::Dither => 8.0,
        Face::Blueprint => 9.0,
        Face::Cards => 10.0,
        Face::Prix => 9.0,
        Face::Chrono => 6.0,
    }
}
pub fn height() -> f32 {
    match face::now() {
        Face::Material | Face::Comic => 28.0,
        Face::Glass | Face::Deco | Face::Cosmos | Face::Metro | Face::Cinema | Face::Chrono => 24.0,
        Face::Scrapbook
        | Face::Desktop
        | Face::Prix
        | Face::Cards
        | Face::Blueprint
        | Face::Dither
        | Face::Mercury
        | Face::Gallery
        | Face::Pool
        | Face::Departures
        | Face::Piano
        | Face::Summit => 26.0,
        _ => 20.0,
    }
}

/// Whether its picture still waits for a shader.
pub fn waits() -> bool {
    let kind = match face::now() {
        Face::Comic => Kind::Burst,
        Face::Ink => Kind::Stroke,
        Face::Scrapbook => Kind::Pencil,
        Face::Summit => Kind::Cord,
        Face::Piano => Kind::Hammer,
        Face::Departures => Kind::Thrust,
        Face::Pool => Kind::Buoys,
        Face::Gallery => Kind::Nail,
        Face::Mercury => Kind::Bead,
        Face::Dither => Kind::Sift,
        Face::Blueprint => Kind::Caliper,
        Face::Cards => Kind::Stack,
        Face::Prix => Kind::Revs,
        _ => return false,
    };
    super::scene::waits(kind)
}

/// Lets everything be drawn as if the slider lay on its side.
struct Hand<'r> {
    r: &'r mut Renderer,
    b: Rectangle,
    up: bool,
}

impl Hand<'_> {
    /// `a`: where it begins along the slider. `off`: how far its middle is beside the line.
    fn place(&self, a: f32, long: f32, off: f32, thick: f32) -> Rectangle {
        let b = self.b;
        if self.up {
            let x = b.center_x() + off - thick / 2.0;
            Rectangle { x, y: b.y + b.height - a - long, width: thick, height: long }
        } else {
            let y = b.center_y() + off - thick / 2.0;
            Rectangle { x: b.x + a, y, width: long, height: thick }
        }
    }
    fn part(&mut self, at: [f32; 4], c: Color, border: Border) {
        let [a, long, off, thick] = at;
        if long <= 0.0 || thick <= 0.0 {
            return;
        }
        let bounds = self.place(a, long, off, thick);
        let q = renderer::Quad { bounds, border, snap: false, ..renderer::Quad::default() };
        self.r.fill_quad(q, c);
    }
    /// A bar between two places on the line.
    fn bar(&mut self, a: f32, z: f32, thick: f32, round: f32, c: Color) {
        self.part([a, z - a, 0.0, thick], c, edge(Color::TRANSPARENT, 0.0, round));
    }
    /// Something with its middle at `a`.
    fn knob(&mut self, a: f32, (long, thick): (f32, f32), c: Color, border: Border) {
        self.part([a - long / 2.0, long, 0.0, thick], c, border);
    }
    fn ends(&self, first: f32, last: f32) -> Radius {
        let (f, l) = (first, last);
        if self.up {
            Radius { top_left: l, top_right: l, bottom_right: f, bottom_left: f }
        } else {
            Radius { top_left: f, bottom_left: f, top_right: l, bottom_right: l }
        }
    }
}

fn edge(color: Color, width: f32, radius: f32) -> Border {
    Border { color, width, radius: radius.into() }
}

pub fn paint(r: &mut Renderer, b: Rectangle, c: Inks, s: At, up: bool) {
    let (long, wide) = if up { (b.height, b.width) } else { (b.width, b.height) };
    let ends = inset();
    let on = |k: f32| ends + (long - 2.0 * ends) * k.clamp(0.0, 1.0);
    let x = on(s.at);
    let rest = s.rest.map(on);
    let (lo, hi) = rest.map_or((0.0, x), |z| (x.min(z), x.max(z)));
    let (k, held) = (s.hot, s.held);
    // The bands of the equalizer can be narrow.
    let u = if up { (wide / 28.0).clamp(0.5, 1.0) } else { 1.0 };
    let none = Color::TRANSPARENT;
    let mut h = Hand { r, b, up };
    match face::now() {
        Face::Lithic => {
            let thick = 4.0 + 3.0 * k;
            h.bar(0.0, long, thick, 0.0, alpha(c.ink, 0.2));
            if let Some(z) = rest {
                h.bar(z - 1.0, z + 1.0, thick + 4.0, 0.0, c.accent);
            }
            // The filled part ends in a slant.
            let tip = -thick.min(hi - lo);
            let forth = rest.is_none_or(|z| x >= z);
            let radius = match (up, forth) {
                (false, true) => Radius { bottom_right: tip, ..Radius::default() },
                (false, false) => Radius { bottom_left: tip, ..Radius::default() },
                (true, true) => Radius { top_right: tip, ..Radius::default() },
                (true, false) => Radius { bottom_right: tip, ..Radius::default() },
            };
            let border = Border { radius, ..Border::default() };
            h.part([lo, hi - lo, 0.0, thick], c.accent, border);
            if up {
                let stone = mix(alpha(c.ink, 0.62), c.accent, k);
                h.knob(x, (8.0, 20.0 * u + 4.0 * k), stone, edge(none, 0.0, -3.0));
            } else if k > 0.0 {
                let at = x.clamp(1.5, long - 1.5);
                h.knob(at, (3.0, thick + 9.0 * k), alpha(c.ink, k), edge(none, 0.0, 0.0));
            }
        }
        Face::Minimal => {
            // One thin line and an open ring.
            h.bar(0.0, long, 1.0, 0.0, alpha(c.ink, 0.28));
            h.bar(lo, hi, 2.0, 0.0, c.accent);
            if let Some(z) = rest {
                h.bar(z - 0.5, z + 0.5, 9.0, 0.0, alpha(c.ink, 0.5));
            }
            let d = 12.0 + 3.0 * k;
            let fill = mix(c.paper, c.accent, if held { 1.0 } else { 0.0 });
            h.knob(x, (d, d), fill, edge(c.accent, 1.5, d / 2.0));
        }
        Face::Material => {
            // Two thick pieces with a gap for the handle, which gets thinner while it is held.
            let thick = 16.0 * u;
            let gap = 6.0;
            let rail = mix(c.paper, c.accent, 0.24);
            let round = thick / 2.0;
            for (a, z, first, last) in [(0.0, x - gap, round, 2.0), (x + gap, long, 2.0, round)] {
                let radius = h.ends(first.min((z - a) / 2.0), last.min((z - a) / 2.0));
                h.part([a, z - a, 0.0, thick], rail, Border { radius, ..Border::default() });
            }
            let (a, z) = match rest {
                Some(z) if x < z => (x + gap, z),
                Some(z) => (z, x - gap),
                None => (0.0, x - gap),
            };
            let first = if rest.is_none() { round } else { 2.0 };
            let radius = h.ends(first.min((z - a).max(0.0) / 2.0), 2.0);
            h.part([a, z - a, 0.0, thick], c.accent, Border { radius, ..Border::default() });
            if long - 8.0 > x + gap {
                h.knob(long - 8.0, (4.0, 4.0), c.accent, edge(none, 0.0, 2.0));
            }
            let slim = if held { 2.0 } else { 4.0 };
            let tall = (24.0 + 4.0 * k) * u;
            h.knob(x, (slim, tall), c.accent, edge(none, 0.0, slim / 2.0));
        }
        Face::Glass => {
            // A bead of liquid in a tube. It stretches while it is pulled.
            h.bar(0.0, long, 8.0, 4.0, alpha(c.ink, 0.14));
            h.bar(lo, hi, 8.0, 4.0, alpha(c.accent, 0.9));
            if let Some(z) = rest {
                h.knob(z, (2.0, 14.0 * u), alpha(c.ink, 0.4), edge(none, 0.0, 1.0));
            }
            let pull = if held { 7.0 } else { 3.0 * k };
            let (l, t) = if up { (15.0, 24.0 * u + pull) } else { (24.0 + pull, 17.0) };
            let round = l.min(t) / 2.0;
            h.knob(x, (l + 2.0, t + 2.0), alpha(Color::BLACK, 0.16), edge(none, 0.0, round + 1.0));
            let rim = edge(alpha(c.accent, 0.35 + 0.65 * k), 1.0, round);
            h.knob(x, (l, t), Color { a: 0.94, ..Color::WHITE }, rim);
            let shine = if up { (4.0, t - 12.0) } else { (l - 12.0, 4.0) };
            h.knob(x, shine, alpha(c.accent, 0.4), edge(none, 0.0, 2.0));
        }
        Face::Magazine => {
            // A double rule as in print, and the cursor that stands between letters.
            let bare = edge(none, 0.0, 0.0);
            h.part([0.0, long, 3.5, 1.0], alpha(c.ink, 0.6), bare);
            h.part([lo, hi - lo, 0.0, 3.0], c.accent, bare);
            h.part([0.0, long, 0.0, 1.0], alpha(c.ink, 0.35), bare);
            if let Some(z) = rest {
                h.part([z - 0.5, 1.0, 1.0, 9.0], alpha(c.ink, 0.7), bare);
            }
            let tall = (18.0 + 3.0 * k) * u;
            let ink = if held { c.accent } else { c.ink };
            h.knob(x, (2.5, tall), ink, bare);
            for off in [-tall / 2.0, tall / 2.0] {
                h.part([x - 4.5, 9.0, off, 1.8], ink, bare);
            }
        }
        Face::Arcade => {
            // Blocks that light up one after the other.
            const PITCH: f32 = 8.0;
            let bare = edge(none, 0.0, 0.0);
            let n = (long / PITCH).floor().max(1.0);
            let (first, tall) = ((long - n * PITCH) / 2.0 + 1.0, 10.0 * u.max(0.8));
            for i in 0..n as usize {
                let a = first + i as f32 * PITCH;
                let mid = a + PITCH / 2.0 - 1.0;
                let lit = hi - lo > 3.0 && mid >= lo - 1.0 && mid <= hi + 1.0;
                let c = if lit { c.accent } else { alpha(c.ink, 0.22) };
                h.part([a, PITCH - 2.0, 0.0, tall], c, bare);
            }
            if let Some(z) = rest {
                let a = first + ((z - first) / PITCH).round() * PITCH - 2.0;
                h.part([a, 2.0, 0.0, tall + 6.0], c.ink, bare);
            }
            let a = (first + ((x - first) / PITCH).round() * PITCH - 1.0).clamp(5.0, long - 5.0);
            let tall = 18.0 * u;
            h.knob(a, (10.0, tall), c.ink, bare);
            h.knob(a, (6.0, tall - 4.0), if held { Color::WHITE } else { c.loud }, bare);
            let shine = alpha(Color::WHITE, 0.55 + 0.45 * k);
            h.part([a - 3.0, 2.0, 5.0 - tall / 2.0, 4.0], shine, bare);
        }
        Face::Comic => {
            // A tube with a thick outline and its shadow, and a star that bangs into the end.
            let t = 11.0 * u;
            let off = if up { 2.0 } else { 2.5 };
            h.part([1.0, long, off, t], c.ink, edge(none, 0.0, t / 2.0));
            h.part([0.0, long, 0.0, t], c.paper, edge(c.ink, 2.5, t / 2.0));
            if hi - lo > 5.0 {
                let round = if rest.is_some() { 0.0 } else { t / 2.0 - 2.5 };
                h.bar(lo + 2.5, hi, t - 5.0, round, c.accent);
            }
            if let Some(z) = rest {
                h.bar(z - 1.25, z + 1.25, t + 5.0, 0.0, c.ink);
            }
            let d = (27.0 + 5.0 * k) * u;
            let star = h.place(x - d / 2.0, d, 0.0, d);
            let fill = if held { Color::WHITE } else { c.loud };
            scene(Kind::Burst, &[11.0, 0.7, 2.6], &[fill, c.ink]).paint(h.r, star);
        }
        Face::Ink => {
            // One stroke of the brush that ends in a drop, still wet.
            h.bar(0.0, long, 1.0, 0.5, alpha(c.ink, 0.35));
            if let Some(z) = rest {
                h.knob(z, (5.0, 5.0), c.ink, edge(none, 0.0, 2.5));
            }
            if up {
                h.bar(lo, hi, 4.0, 2.0, alpha(c.ink, 0.72));
                let far = hi - lo;
                h.part(
                    [lo + far * 0.1, far * 0.6, 1.4, 3.0],
                    alpha(c.ink, 0.5),
                    edge(none, 0.0, 1.5),
                );
            } else if hi - lo > 6.0 {
                let area = h.place(lo, hi - lo, 0.0, wide);
                scene(Kind::Stroke, &[1.0, 7.0, 2.0], &[c.ink]).paint(h.r, area);
            }
            let (d, wet) = (12.0 + 1.5 * k, 20.0 + 6.0 * k);
            let area = h.place(x - 16.0, 32.0, 0.0, 32.0);
            h.r.with_layer(area, |r| {
                let mut h = Hand { r, b, up };
                h.knob(x, (wet * u, wet * u), alpha(c.accent, 0.2), edge(none, 0.0, wet * u / 2.0));
                h.knob(x, (d, d), c.accent, edge(none, 0.0, d / 2.0));
                h.part([x - 2.5, 3.0, -2.5, 2.0], alpha(Color::WHITE, 0.5), edge(none, 0.0, 1.0));
            });
        }
        Face::Metro => {
            // A line between two stations. The handle is where you change trains.
            h.bar(4.0, long - 4.0, 5.0, 2.5, alpha(c.ink, 0.28));
            h.bar(lo.max(4.0), hi, 6.0, 3.0, c.accent);
            for a in [Some(5.0), rest, Some(long - 5.0)].into_iter().flatten() {
                h.knob(a, (9.0, 9.0), c.paper, edge(c.ink, 2.0, 4.5));
            }
            let (l, t) = (12.0 + k, (21.0 + 2.0 * k) * u);
            h.knob(x, (l, t), c.paper, edge(c.ink, 3.0, l / 2.0));
            if held {
                h.knob(x, (4.0, t - 9.0), c.accent, edge(none, 0.0, 2.0));
            }
        }
        Face::Cosmos => {
            // A planet on its way. Its moon goes round it as it is moved.
            let mut a = 3.0;
            while a < long - 2.0 {
                if a < lo || a > hi {
                    h.knob(a, (1.8, 1.8), alpha(c.ink, 0.55), edge(none, 0.0, 0.9));
                }
                a += 8.0;
            }
            h.bar(lo, hi, 1.6, 0.8, c.accent);
            if let Some(z) = rest {
                h.knob(z, (9.0, 9.0), c.ink, edge(none, 0.0, -4.5));
            }
            let (d, far) = (12.0, (9.5 + 1.5 * k) * u.max(0.8));
            let ring = edge(alpha(c.accent, 0.45 + 0.4 * k), 1.0, far);
            h.knob(x, (2.0 * far, 2.0 * far), alpha(c.paper, 0.75), ring);
            h.knob(x, (d, d), c.accent, edge(none, 0.0, d / 2.0));
            h.part([x - 1.0, 6.5, 0.0, 10.0], alpha(c.paper, 0.3), edge(none, 0.0, 3.2));
            let turn = s.at * TAU * 3.0 - 0.9;
            let (sin, cos) = turn.sin_cos();
            h.part([x + cos * far - 2.0, 4.0, sin * far, 4.0], c.ink, edge(none, 0.0, 2.0));
        }
        Face::Scrapbook => {
            // A pencil that colours the line in as it is pulled along.
            h.bar(0.0, long, 1.3, 0.6, alpha(c.ink, 0.55));
            if let Some(z) = rest {
                h.bar(z - 0.8, z + 0.8, 11.0, 0.8, alpha(c.ink, 0.75));
            }
            if up {
                h.bar(lo, hi, 7.0, 1.5, alpha(c.accent, 0.5));
                h.part([lo, hi - lo, 1.5, 3.0], alpha(c.accent, 0.3), edge(none, 0.0, 1.5));
            } else if hi - lo > 4.0 {
                let area = h.place(lo - 2.0, hi - lo + 2.0, 0.0, 12.0);
                scene(Kind::Marker, &[1.0, 3.0, 1.2], &[alpha(c.accent, 0.62)]).paint(h.r, area);
            }
            // Its point is on the line.
            let tip = h.place(x, 0.0, 0.0, 0.0);
            let (lean, size) = if up { (-0.72, 2.9 * u) } else { (-1.02 + 0.16 * k, 3.5) };
            let room = size * 9.4;
            let area = Rectangle {
                x: tip.x - 5.0,
                y: tip.y - room,
                width: room + 5.0,
                height: room + 6.0,
            };
            let grey = |v: u8| Color::from_rgb8(v, v, v);
            let inks = [
                c.accent,
                Color::from_rgb8(240, 214, 170),
                grey(48),
                grey(186),
                Color::from_rgb8(232, 146, 156),
                Color::from_rgb8(40, 28, 14),
            ];
            h.r.with_layer(area, |r| {
                scene(Kind::Pencil, &[5.0, room, lean, size], &inks).paint(r, area);
            });
        }
        Face::Desktop => {
            // A groove with marks beside it, and a key that is pushed along it.
            use crate::face::{RAISED, SUNK};
            let well = mix(c.paper, c.ink, 0.2);
            let off = if up { 0.0 } else { -3.0 };
            h.part([0.0, long, off, 6.0], well, edge(c.ink, 1.0, SUNK));
            if hi - lo > 2.0 {
                h.part(
                    [lo.max(1.0), hi - lo - 1.0, off, 4.0],
                    deep(c.accent, 6.5),
                    edge(none, 0.0, 0.0),
                );
            }
            let n = if long > 260.0 { 20 } else { 10 };
            for i in 0..=n {
                let a = (on(i as f32 / n as f32) - 0.5).round();
                let tall = if i % 5 == 0 { 5.0 } else { 3.0 };
                let mark = alpha(c.ink, if i % 5 == 0 { 0.6 } else { 0.36 });
                if up {
                    if wide > 24.0 {
                        h.part([a, 1.0, 10.0 + tall / 2.0, tall], mark, edge(none, 0.0, 0.0));
                    }
                } else {
                    h.part([a, 1.0, 8.0 + tall / 2.0, tall], mark, edge(none, 0.0, 0.0));
                }
            }
            if let Some(z) = rest {
                h.part([z - 1.0, 2.0, off, 12.0], c.ink, edge(none, 0.0, 0.0));
            }
            let thumb = mix(c.paper, Color::WHITE, 0.14 * k + if held { 0.1 } else { 0.0 });
            let tall = if up { 20.0 * u } else { 19.0 };
            h.part([(x - 6.0).round(), 12.0, off, tall], thumb, edge(c.ink, 1.0, RAISED));
            h.part(
                [(x - 0.5).round(), 1.0, off, tall - 9.0],
                alpha(c.ink, 0.5),
                edge(none, 0.0, 0.0),
            );
        }
        Face::Summit => {
            // A rope with a link of metal on it.
            let touched = k.max(f32::from(held));
            let p = [7.0, long - 7.0, x, touched, f32::from(up), rest.unwrap_or(-1.0)];
            let g = face::alp(c.paper, c.ink, c.accent);
            let inks = [
                g.red,
                alpha(c.ink, 0.28),
                alpha(c.ink, 0.4),
                g.metal,
                alpha(Color::BLACK, if g.night { 0.6 } else { 0.32 }),
                if g.night { g.halo } else { Color::WHITE },
            ];
            super::scene::scene(Kind::Cord, &p, &inks).paint(h.r, h.b);
        }
        Face::Piano => {
            // A hammer that rests on its string.
            let touched = k.max(f32::from(held));
            let p = [7.0, long - 7.0, x, touched, f32::from(up), rest.unwrap_or(-1.0)];
            let g = face::grand(c.paper, c.ink, c.accent);
            let head = if g.night { g.ivory } else { mix(g.ivory, g.ebony, 0.1) };
            let inks = [
                g.brass,
                alpha(c.ink, 0.3),
                alpha(c.ink, 0.4),
                head,
                alpha(Color::BLACK, if g.night { 0.6 } else { 0.4 }),
                g.felt,
            ];
            super::scene::scene(Kind::Hammer, &p, &inks).paint(h.r, h.b);
        }
        Face::Departures => {
            // The lever between the seats of the pilots.
            let touched = k.max(f32::from(held));
            let p = [9.0, long - 9.0, x, touched, f32::from(up), rest.unwrap_or(-1.0)];
            let g = face::airport(c.paper, c.ink, c.accent);
            let slot = mix(c.paper, c.ink, 0.24);
            let marks = mix(c.paper, c.ink, 0.42);
            let lever = if g.night { mix(c.paper, c.ink, 0.34) } else { g.upper };
            let inks = [alpha(c.accent, 1.0), slot, marks, lever, alpha(Color::BLACK, 0.34)];
            super::scene::scene(Kind::Thrust, &p, &inks).paint(h.r, h.b);
        }
        Face::Pool => {
            // A rope with balls, and the large one is pushed.
            let touched = k.max(f32::from(held));
            let p = [10.0, long - 10.0, x, touched, f32::from(up), rest.unwrap_or(-1.0)];
            let g = face::basin(c.paper, c.ink, c.accent);
            let paint = alpha(c.accent, 1.0);
            let quiet = [mix(c.paper, c.ink, 0.3), mix(c.paper, c.ink, 0.16)];
            let shade = alpha(Color::BLACK, 0.3);
            // Two colours that can be told apart.
            let warm = !(0.23..0.94).contains(&crate::theme::to_hsl(c.accent).0);
            let other = if warm { g.white } else { g.red };
            let inks = [paint, other, quiet[0], quiet[1], g.white, g.red, shade];
            super::scene::scene(Kind::Buoys, &p, &inks).paint(h.r, h.b);
        }
        Face::Gallery => {
            let touched = k.max(f32::from(held));
            let p = [10.0, long - 10.0, x, touched, f32::from(up), rest.unwrap_or(-1.0)];
            let hall = face::hall(c.paper, c.ink, c.accent);
            let inks = [c.accent, hall.frame, alpha(c.ink, 0.34), hall.mat, hall.shade];
            super::scene::scene(Kind::Nail, &p, &inks).paint(h.r, h.b);
        }
        Face::Mercury => {
            let touched = k.max(f32::from(held));
            let p = [11.0, long - 11.0, x, touched, f32::from(up), rest.unwrap_or(-1.0)];
            let [dark, bright] = face::metal(c.accent);
            let inks = [dark, bright, alpha(c.ink, 0.28), alpha(Color::BLACK, 0.3)];
            super::scene::scene(Kind::Bead, &p, &inks).paint(h.r, h.b);
        }
        Face::Dither => {
            // The dots stand closer the further it is pushed.
            let touched = k.max(f32::from(held));
            let p = [8.0, long - 8.0, x, touched, f32::from(up), rest.unwrap_or(-1.0), 2.0];
            let inks = [c.accent, alpha(c.ink, 0.7), c.ink, c.paper];
            super::scene::scene(Kind::Sift, &p, &inks).paint(h.r, h.b);
        }
        Face::Blueprint => {
            // A caliper: the value is what lies between its jaws.
            let touched = k.max(f32::from(held));
            let p = [9.0, long - 9.0, x, touched, f32::from(up), s.rest.unwrap_or(-1.0)];
            let inks = [c.accent, alpha(c.ink, 0.6), c.paper, c.ink];
            super::scene::scene(Kind::Caliper, &p, &inks).paint(h.r, h.b);
        }
        Face::Cards => {
            // The frame line of a card, and a small card on it. Its suit follows the value.
            let full = ((x - 10.0) / (long - 20.0).max(1.0)).clamp(0.0, 1.0);
            let on = f32::from(up);
            let touched = k.max(f32::from(held));
            let p = [10.0, long - 10.0, x, touched, on, rest.unwrap_or(-1.0), full];
            let light = Color::from_rgb8(252, 248, 238);
            let red = crate::ui::faces::cards::rich(c.accent, 5.2);
            let black = Color::from_rgb8(20, 22, 32);
            let shadow = Color::from_rgba8(0, 0, 0, 0.4);
            let inks = [c.accent, alpha(c.ink, 0.36), light, red, black, shadow];
            super::scene::scene(Kind::Stack, &p, &inks).paint(h.r, h.b);
        }
        Face::Prix => {
            // The lamps on the wheel that tell when to change gear.
            let hot = mix(c.accent, Color::WHITE, 0.24);
            // With a middle, both sides are the same. Without one the last lamps are brighter.
            let last = if rest.is_some() { 2.0 } else { 0.82 };
            let on = f32::from(up);
            let p =
                [lo - 1.0, hi, x, k.max(f32::from(held)), on, 12.0 * u, last, rest.unwrap_or(-1.0)];
            let inks = [c.accent, alpha(c.ink, 0.22), hot, c.paper, c.ink];
            super::scene::scene(Kind::Revs, &p, &inks).paint(h.r, h.b);
        }
        Face::Chrono => {
            // The marks of a dial, laid out straight, and a polished baton on them.
            let flat = edge(none, 0.0, 0.0);
            let n = ((long - 12.0) / 6.0).floor().max(2.0);
            let pitch = (long - 12.0) / n;
            for i in 0..=n as usize {
                let a = 6.0 + i as f32 * pitch;
                let lit = a >= lo - 0.5 && a <= hi + 0.5;
                let bold = i % 5 == 0;
                let tall = if bold { 12.0 } else { 7.0 } * u;
                let ink = if lit { c.accent } else { alpha(c.ink, if bold { 0.55 } else { 0.34 }) };
                h.knob(a, (if bold { 1.8 } else { 1.1 }, tall), ink, flat);
            }
            if let Some(z) = rest {
                h.knob(z, (2.0, 18.0 * u), alpha(c.ink, 0.8), flat);
            }
            let (wide, tall) = (7.0 + 2.0 * k, (21.0 + 2.0 * k) * u.max(0.8));
            h.knob(x, (wide + 4.0, tall + 4.0), c.paper, edge(none, 0.0, 2.0));
            let (light, dark) =
                (mix(c.accent, Color::WHITE, 0.34), mix(c.accent, Color::BLACK, 0.14));
            h.knob(x, (wide, tall), if held { light } else { dark }, edge(none, 0.0, 1.0));
            h.part([x - wide / 2.0, wide / 2.0, 0.0, tall], light, edge(none, 0.0, 1.0));
        }
        Face::Cinema => {
            // A strip of film with a row of holes, and the gate that one picture is in.
            h.bar(0.0, long, 9.0, 1.5, alpha(c.ink, 0.2));
            h.bar(lo, hi, 9.0, 1.5, c.accent);
            let n = (long / 8.0).floor().max(1.0);
            let pitch = long / n;
            for i in 0..n as usize {
                let a = (i as f32 + 0.5) * pitch;
                h.knob(a, (3.6, 3.6), c.paper, edge(none, 0.0, 1.0));
            }
            if let Some(z) = rest {
                h.knob(z, (2.0, 16.0 * u), alpha(c.ink, 0.6), edge(none, 0.0, 0.0));
            }
            let (l, t) = (17.0 + 2.0 * k, (20.0 + 2.0 * k) * u.max(0.8));
            h.knob(x, (l, t), c.paper, edge(if held { c.accent } else { c.ink }, 2.4, 2.5));
            h.knob(x, (2.0, t - 9.0), c.accent, edge(none, 0.0, 0.0));
        }
        Face::Deco => {
            // The lever of a lift, on a double line with a diamond at both ends.
            let [light, plain, dark] = metal(c.accent);
            for off in [-2.0, 2.0] {
                h.part([5.0, long - 10.0, off, 1.0], alpha(plain, 0.55), edge(none, 0.0, 0.0));
            }
            h.bar(lo.max(5.0), hi, 5.0, 0.0, plain);
            h.bar(lo.max(5.0), hi, 1.0, 0.0, light);
            for a in [Some(4.0), rest, Some(long - 4.0)].into_iter().flatten() {
                h.knob(a, (8.0, 8.0), plain, edge(none, 0.0, -4.0));
            }
            let (l, t) = (14.0, 22.0 * u);
            if k > 0.0 {
                let more = 6.0 * k;
                let halo = edge(alpha(plain, 0.8 * k), 1.0, steps(4.0));
                h.knob(x, (l + more, t + more), alpha(c.paper, k), halo);
            }
            h.knob(
                x,
                (l, t),
                if held { light } else { mix(plain, light, 0.6) },
                edge(dark, 1.4, steps(3.0)),
            );
            h.knob(x, (2.0, t - 10.0), c.on_accent, edge(none, 0.0, 1.0));
        }
    }
}

/// The bands of the equalizer, all beside each other. It is only the picture: they are dragged by
/// what lies over it.
pub struct Columns {
    pub at: Vec<f32>,
    pub picked: usize,
    pub inks: Inks,
    /// What is left free above and below.
    pub room: (f32, f32),
    pub ground: (Color, Radius),
}

impl<M> Widget<M, Theme, Renderer> for Columns {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Length::Fill, Length::Fill)
    }
    fn update(
        &mut self,
        _: &mut Tree,
        event: &Event,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        if matches!(event, Event::Window(window::Event::RedrawRequested(_))) && waits() {
            shell.request_redraw();
        }
    }
    fn draw(
        &self,
        _: &Tree,
        r: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let b = layout.bounds();
        let slot = b.width / self.at.len().max(1) as f32;
        let (top, foot) = (self.room.0 - inset(), self.room.1 - inset());
        for (i, at) in self.at.iter().enumerate() {
            let x = b.x + i as f32 * slot;
            let on = i == self.picked;
            if on {
                let bounds = Rectangle {
                    x: x + 1.0,
                    y: b.y + 1.0,
                    width: slot - 2.0,
                    height: b.height - 2.0,
                };
                let border = Border { radius: self.ground.1, ..Border::default() };
                r.fill_quad(
                    renderer::Quad { bounds, border, ..renderer::Quad::default() },
                    self.ground.0,
                );
            }
            let height = b.height - top - foot;
            let area = Rectangle { x: x + 3.0, y: b.y + top, width: slot - 6.0, height };
            let at = At { at: *at, rest: Some(0.5), hot: f32::from(on), held: false };
            paint(r, area, self.inks, at, true);
        }
    }
}

impl<'a, M: 'a> From<Columns> for Element<'a, M> {
    fn from(c: Columns) -> Self {
        Element::new(c)
    }
}
