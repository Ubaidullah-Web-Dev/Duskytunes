//! The highlight behind the pointer in a list. There is only one: it glides from row to row, and
//! every row draws the part of it that lies on itself. How it looks and moves is up to the
//! interface.

use super::fade::{still, Fade};
use crate::face::{now as worn, Face};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::border::Radius;
use iced::{
    gradient, window, Background, Border, Color, Element, Event, Length, Radians, Rectangle,
    Renderer, Size, Theme, Vector,
};
use iced_wgpu::shining;
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

const COME: Duration = Duration::from_millis(220);

#[derive(Debug, Clone, Copy, Default)]
struct Spring {
    at: f32,
    speed: f32,
}
impl Spring {
    fn step(&mut self, to: f32, stiff: f32, damp: f32, dt: f32) {
        let n = (dt / 0.004).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as usize {
            self.speed += ((to - self.at) * stiff - self.speed * damp * stiff.sqrt()) * h;
            self.at += self.speed * h;
        }
    }
    fn rests(&self, to: f32) -> bool {
        (self.at - to).abs() < 0.3 && self.speed.abs() < 5.0
    }
}

#[derive(Default)]
struct Glide {
    edges: [Spring; 4],
    x: Spring,
    goal: [f32; 4],
    goal_x: f32,
    clear: Fade,
    held: bool,
    was_held: bool,
    last: Option<Instant>,
    moving: bool,
    place: u32,
}

thread_local! {
    static GLIDE: RefCell<Glide> = RefCell::default();
    /// How far the row being drawn is lit, for the parts inside it that move along.
    static HOT: Cell<f32> = const { Cell::new(0.0) };
}

thread_local! {
    static PLACE: Cell<u32> = const { Cell::new(0) };
}
/// A menu or a dialog lies over the page, and the page may be scrolled. A highlight in one of them
/// must not show in the other, even where both have a row at the same coordinates.
pub struct Place(u32);
pub fn place(id: u32) -> Place {
    Place(PLACE.replace(id))
}
impl Drop for Place {
    fn drop(&mut self) {
        PLACE.set(self.0);
    }
}

/// Draws something while the parts inside it know how lit it is.
pub fn lit<T>(k: f32, draw: impl FnOnce() -> T) -> T {
    let was = HOT.replace(k);
    let out = draw();
    HOT.set(was);
    out
}

pub fn hot() -> f32 {
    HOT.get()
}

/// The colour of words on a row that may be selected.
pub fn chosen(c: Color) -> Color {
    let k = hot();
    if k > 0.0 && worn() == Face::Desktop {
        Color { a: c.a, ..crate::theme::mix(c, Color::WHITE, k) }
    } else {
        c
    }
}

fn edges(b: Rectangle) -> [f32; 4] {
    [b.x, b.y, b.x + b.width, b.y + b.height]
}

impl Glide {
    /// Once per frame, whichever row asks first.
    fn tick(&mut self, now: Instant) {
        if self.last == Some(now) {
            return;
        }
        let dt = self.last.map_or(0.0, |l| now.saturating_duration_since(l).as_secs_f32());
        self.last = Some(now);
        self.was_held = std::mem::take(&mut self.held);
        let fading = self.clear.step(self.was_held, now, COME);
        // Something is selected or it is not, there is nothing in between.
        let jump = still() || dt > 0.4 || worn() == Face::Desktop;
        let (stiff, damp) = match worn() {
            Face::Comic => (700.0, 1.05),
            Face::Material => (520.0, 1.35),
            Face::Glass | Face::Ink => (260.0, 1.9),
            Face::Minimal => (420.0, 2.0),
            Face::Metro => (330.0, 2.0),
            Face::Cosmos => (240.0, 2.0),
            Face::Scrapbook => (170.0, 2.0),
            Face::Deco => (300.0, 2.0),
            Face::Cinema => (380.0, 2.0),
            Face::Summit => (640.0, 1.0),
            Face::Piano => (520.0, 1.0),
            Face::Departures => (340.0, 1.0),
            Face::Pool => (380.0, 1.0),
            Face::Gallery => (300.0, 1.0),
            Face::Mercury => (320.0, 2.0),
            Face::Dither => (300.0, 2.0),
            Face::Blueprint => (640.0, 2.0),
            Face::Cards => (520.0, 1.7),
            Face::Prix => (760.0, 1.3),
            Face::Chrono => (460.0, 1.5),
            _ => (620.0, 1.8),
        };
        if worn() == Face::Desktop {
            self.clear.at = f32::from(self.was_held);
        }
        self.moving = fading;
        for i in 0..4 {
            let to = self.goal[i];
            if jump {
                self.edges[i] = Spring { at: to, speed: 0.0 };
                continue;
            }
            // The edge in front runs ahead, so the shape stretches on its way.
            let ahead = (to > self.edges[i].at) == (i >= 2);
            self.edges[i].step(to, if ahead { stiff } else { stiff * 0.55 }, damp, dt);
            if self.edges[i].rests(to) {
                self.edges[i] = Spring { at: to, speed: 0.0 };
            } else {
                self.moving = true;
            }
        }
        if jump {
            self.x = Spring { at: self.goal_x, speed: 0.0 };
        } else {
            self.x.step(self.goal_x, 180.0, 2.0, dt);
        }
        self.moving |= !self.x.rests(self.goal_x) && self.was_held;
    }
    fn aim(&mut self, b: Rectangle, x: f32) {
        let goal = edges(b);
        let near = goal[1] < self.goal[3] + b.height * 2.0
            && goal[3] > self.goal[1] - b.height * 2.0
            && (goal[0] - self.goal[0]).abs() < 4.0
            && (worn() != Face::Scrapbook || goal == self.goal)
            && self.place == PLACE.get();
        // Far away or gone for a while: open where the pointer is instead of flying there.
        if self.clear.at <= 0.02 || !near {
            let mid = b.y + b.height / 2.0;
            let start = match worn() {
                // The light comes from the left.
                Face::Cinema => [goal[0], goal[1], goal[0] + 60.0, goal[3]],
                Face::Arcade | Face::Desktop => goal,
                Face::Material | Face::Comic => {
                    [x - 40.0, mid - b.height * 0.3, x + 40.0, mid + b.height * 0.3]
                }
                _ => [x - 60.0, goal[1], x + 60.0, goal[3]],
            };
            let start = [
                start[0].max(goal[0]),
                start[1].max(goal[1]),
                start[2].min(goal[2]),
                start[3].min(goal[3]),
            ];
            self.edges = start.map(|at| Spring { at, speed: 0.0 });
            self.x = Spring { at: x, speed: 0.0 };
        }
        self.goal = goal;
        self.goal_x = x;
        self.place = PLACE.get();
        self.held = true;
    }
    fn is_on(&self, row: &Rectangle) -> bool {
        self.place == PLACE.get() && self.clear.at > 0.0 && self.shape().intersects(row)
    }
    fn shape(&self) -> Rectangle {
        let [x, y, r, b] =
            self.edges.map(
                |e| {
                    if worn() == Face::Arcade {
                        (e.at / 6.0).round() * 6.0
                    } else {
                        e.at
                    }
                },
            );
        Rectangle { x, y, width: (r - x).max(0.0), height: (b - y).max(0.0) }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Look {
    pub accent: Color,
    pub ink: Color,
    /// A second, loud colour for the interfaces that have one.
    pub loud: Color,
    pub ground: Color,
    pub radius: f32,
    /// The corners above and below, where the row lies in the end of a panel.
    pub ends: Option<(f32, f32)>,
}

pub struct Hover<'a, M> {
    content: Element<'a, M>,
    look: Look,
    firm: bool,
    calm: bool,
}
impl<M> Hover<'_, M> {
    /// The corners of the panel that the row lies in.
    pub fn ends(mut self, above: f32, below: f32) -> Self {
        self.look.ends = Some((above, below));
        self
    }
    /// Keeps the content where it is, for rows with a control at their right edge.
    pub fn firm(mut self) -> Self {
        self.firm = true;
        self
    }
    /// A click on the row itself does nothing, so it does not answer one either.
    pub fn calm(mut self, on: bool) -> Self {
        self.calm = on;
        self
    }
}
pub fn hover<'a, M>(look: Look, content: impl Into<Element<'a, M>>) -> Hover<'a, M> {
    Hover { content: content.into(), look, firm: false, calm: false }
}

#[derive(Default)]
struct State {
    hot: Fade,
    over: bool,
    x: f32,
}

fn quad(r: &mut Renderer, bounds: Rectangle, border: Border, back: impl Into<Background>) {
    if bounds.width > 0.0 && bounds.height > 0.0 {
        r.fill_quad(renderer::Quad { bounds, border, ..renderer::Quad::default() }, back);
    }
}
fn clear(c: Color, a: f32) -> Color {
    Color { a: c.a * a, ..c }
}
fn plain(radius: impl Into<Radius>) -> Border {
    Border { radius: radius.into(), ..Border::default() }
}
/// The part of `all` that lies on `row`, with these corners above and below. Where the end of the
/// highlight is only a little past the row its corners are divided between both rows, so they never
/// jump from round to square.
fn slice(all: Rectangle, row: Rectangle, (above, below): (f32, f32)) -> (Rectangle, Radius) {
    // How far the edge has moved in at this distance from the end. Below zero the corners are cut.
    let inset = |round: f32, from: f32| {
        let m = round.abs();
        match m - from.max(0.0) {
            left if left <= 0.0 => 0.0,
            left if round < 0.0 => left,
            left => m - (m * m - left * left).max(0.0).sqrt(),
        }
    };
    let (top, foot) = (all.y, all.y + all.height);
    let (row_top, row_foot) = (row.y, row.y + row.height);
    let mut head = inset(above, row_top - top);
    let mut tail = inset(below, foot - row_foot);
    let mut side: f32 = 0.0;
    if row_top > top + 0.01 {
        side = side.max(inset(below, foot - row_top));
        tail = tail.min(foot - row_top);
    }
    if foot > row_foot + 0.01 {
        side = side.max(inset(above, row_foot - top));
        head = head.min(row_foot - top);
    }
    let head = head.max(0.0).copysign(above);
    let tail = tail.max(0.0).copysign(below);
    let left = (all.x + side).max(row.x);
    let right = (all.x + all.width - side).min(row.x + row.width);
    let (y, end) = (top.max(row_top), foot.min(row_foot));
    let part = Rectangle { x: left, y, width: (right - left).max(0.0), height: (end - y).max(0.0) };
    let radius = Radius { top_left: head, top_right: head, bottom_left: tail, bottom_right: tail };
    (part, radius)
}

/// Light around `x`, fading out to both sides.
fn beam(b: Rectangle, x: f32, c: Color, edge: Color) -> Background {
    let at = ((x - b.x) / b.width.max(1.0)).clamp(0.05, 0.95);
    let g = gradient::Linear::new(Radians(std::f32::consts::FRAC_PI_2));
    g.add_stop(0.0, edge).add_stop(at, c).add_stop(1.0, edge).into()
}

impl Look {
    /// The light of the projector in Cinema. Its colour is the one that words take on in it.
    fn projected(&self, g: &Glide) -> shining::Light {
        let all = g.shape();
        let dark = crate::theme::luma(self.ground) < 0.3;
        let color = if dark {
            crate::theme::mix(self.accent, Color::from_rgb8(255, 250, 238), 0.86)
        } else {
            crate::theme::deep(self.accent, 5.0)
        };
        shining::Light {
            at: iced::Point::new(all.x + 5.0, all.center_y()),
            // Words it does not reach stand a little in the dark.
            dim: if dark { 0.22 } else { 0.08 } * g.clear.at,
            wide: 5.0,
            spread: all.height * 0.0022,
            reach: (g.x.at - all.x + 150.0).max(210.0).min(all.width.max(1.0) * 1.2),
            color: clear(color, g.clear.at),
        }
    }
    fn corners(&self, high: f32) -> (f32, f32) {
        self.ends.unwrap_or_else(|| {
            let own = match worn() {
                Face::Material => self.radius.max(18.0),
                Face::Mercury => 14f32.min(high / 2.0),
                Face::Cards => 7.0,
                Face::Cinema => 2.0,
                _ => self.radius,
            };
            (own, own)
        })
    }
    /// The part of the highlight that lies on the row `row`.
    fn draw(&self, r: &mut Renderer, row: Rectangle, g: &Glide, page: &Rectangle) {
        let all = g.shape();
        let inside = all.y >= row.y - 0.5 && all.y + all.height <= row.y + row.height + 0.5;
        // Outlines and pictures would show where they are cut, so on the way from one row to the next
        // each row draws all of them and shows its part.
        let whole = matches!(
            worn(),
            Face::Glass
                | Face::Arcade
                | Face::Comic
                | Face::Cards
                | Face::Blueprint
                | Face::Prix
                | Face::Summit
                | Face::Piano
                | Face::Departures
                | Face::Pool
                | Face::Gallery
                | Face::Dither
        );
        if inside || !whole {
            return self.paint(r, row, g);
        }
        if let Some(part) = row.intersection(page).filter(|p| p.intersects(&all)) {
            r.with_layer(part, |r| self.paint(r, all, g));
        }
    }
    fn paint(&self, r: &mut Renderer, row: Rectangle, g: &Glide) {
        let (all, k) = (g.shape(), g.clear.at);
        let Some(b) = all.intersection(&row) else { return };
        let ends = self.corners(row.height);
        let (part, corners) = slice(all, row, ends);
        let widest = ends.0.max(ends.1);
        let bar = |w: f32| Rectangle { width: w.min(b.width), ..b };
        let under = |h: f32| {
            let (a, z) = (all.x.max(row.x), (all.x + all.width).min(row.x + row.width));
            Rectangle { x: a, y: row.y + row.height - h, width: z - a, height: h }
        };
        match worn() {
            Face::Lithic => {
                quad(r, part, plain(corners), clear(self.accent, 0.10 * k));
                // It stops where a corner is cut away.
                let (head, foot) = (corners.top_left.abs(), corners.bottom_left.abs());
                let high = (part.height - head - foot).max(0.0);
                let bar = Rectangle { y: part.y + head, height: high, ..bar(3.0) };
                quad(r, bar, plain(0.0), clear(self.accent, k));
            }
            Face::Minimal => {
                if g.goal[3] == row.y + row.height {
                    quad(r, under(1.5), plain(0.0), clear(self.ink, k));
                }
            }
            Face::Material => {
                quad(r, part, plain(corners), clear(self.accent, 0.17 * k));
            }
            Face::Glass => {
                let line = Border { color: clear(self.ink, 0.28 * k), width: 1.0, radius: corners };
                let light = beam(b, g.x.at, clear(self.ink, 0.22 * k), clear(self.ink, 0.05 * k));
                quad(r, b, line, light);
            }
            Face::Magazine => {
                quad(r, bar(5.0), plain(0.0), clear(self.accent, k));
                if g.goal[3] == row.y + row.height {
                    quad(r, under(2.0), plain(0.0), clear(self.accent, k));
                }
            }
            Face::Arcade => {
                let line = Border { color: clear(self.accent, k), width: 3.0, radius: 0.0.into() };
                quad(r, b, line, clear(self.accent, 0.14 * k));
            }
            Face::Comic => {
                let line = Border { color: clear(self.ink, k), width: 3.0, radius: 0.0.into() };
                quad(r, b, line, clear(self.loud, 0.24 * k));
            }
            Face::Ink => {
                let (c, none) = (clear(self.ink, 0.15 * k), clear(self.ink, 0.0));
                quad(r, b, plain(0.0), beam(b, g.x.at, c, none));
                if g.goal[3] == row.y + row.height {
                    let (u, none) = (under(3.0), clear(self.accent, 0.0));
                    quad(r, u, plain(1.5), beam(u, g.x.at, clear(self.accent, k), none));
                }
            }
            Face::Cosmos => {
                // A star on the line below that follows the pointer and draws a tail behind it.
                let (c, none) = (clear(self.accent, 0.13 * k), clear(self.accent, 0.0));
                quad(r, b, plain(0.0), beam(b, g.x.at, c, none));
                if g.goal[3] == row.y + row.height {
                    let u = under(1.5);
                    let x = g.x.at.clamp(u.x + 8.0, (u.x + u.width - 8.0).max(u.x + 8.0));
                    quad(r, u, plain(0.0), beam(u, x, clear(self.accent, k), none));
                    let tail = (g.x.speed * 0.16).clamp(-220.0, 220.0);
                    if tail.abs() > 6.0 {
                        let (from, to) = if tail > 0.0 { (x - tail, x) } else { (x, x - tail) };
                        let (from, to) = (from.max(u.x), to.min(u.x + u.width));
                        let t = Rectangle { x: from, y: u.y - 1.0, width: to - from, height: 3.0 };
                        let light = gradient::Linear::new(Radians(std::f32::consts::FRAC_PI_2))
                            .add_stop(0.0, if tail > 0.0 { none } else { clear(self.ink, k) })
                            .add_stop(1.0, if tail > 0.0 { clear(self.ink, k) } else { none });
                        quad(r, t, plain(1.5), Background::from(light));
                    }
                    let d = 24.0;
                    let at =
                        Rectangle { x: x - d / 2.0, y: u.y + 0.75 - d / 2.0, width: d, height: d };
                    let p = [9.0, (x - row.x) * 0.012, 0.3];
                    let inks = [clear(self.ink, k), clear(self.accent, k)];
                    // The star stands half in the next row.
                    r.with_layer(at.expand(2.0), |r| {
                        super::scene::scene(super::scene::Kind::Star, &p, &inks).paint(r, at);
                    });
                }
            }
            Face::Desktop => {
                use super::scene::{scene, Kind};
                quad(r, b, plain(0.0), clear(crate::theme::deep(self.accent, 6.5), k));
                r.with_layer(b, |r| {
                    let dots = [clear(Color::from_rgb8(255, 224, 130), k)];
                    scene(Kind::Ants, &[], &dots).live(!still()).paint(r, b);
                });
            }
            Face::Summit => {
                // Somebody walks through the snow along its lower edge.
                use super::scene::{scene, Kind};
                let dark = crate::theme::luma(self.ground) < 0.3;
                let inks = [
                    clear(self.accent, if dark { 0.85 } else { 0.8 }),
                    clear(self.ink, if dark { 0.06 } else { 0.05 }),
                ];
                scene(Kind::Prints, &[k, g.x.at - b.x], &inks).round(widest).paint(r, b);
            }
            Face::Piano => {
                // Strings are struck below the words, and they swing until they are still.
                use super::scene::{scene, Kind};
                let dark = crate::theme::luma(self.ground) < 0.3;
                let inks = [
                    clear(self.accent, if dark { 0.8 } else { 0.72 }),
                    clear(self.ink, if dark { 0.05 } else { 0.04 }),
                    clear(self.accent, if dark { 0.1 } else { 0.08 }),
                ];
                scene(Kind::Strings, &[k, g.x.at - b.x], &inks).round(widest).paint(r, b);
            }
            Face::Departures => {
                // A long flap turns over below the words.
                use super::scene::{scene, Kind};
                let dark = crate::theme::luma(self.ground) < 0.3;
                let back = if dark { 0.09 } else { 0.07 };
                let inks = [
                    clear(self.ink, back),
                    clear(self.ink, 0.16),
                    clear(self.accent, if dark { 0.13 } else { 0.1 }),
                ];
                scene(Kind::Turned, &[k, g.x.at - b.x], &inks).round(widest).paint(r, b);
            }
            Face::Pool => {
                // Water runs over the row from where the pointer is.
                use super::scene::{scene, Kind};
                let g_at = g.x.at;
                let g = crate::face::basin(self.ground, self.ink, self.accent);
                let inks = [clear(g.water, if g.night { 0.3 } else { 0.17 }), clear(g.light, 0.6)];
                scene(Kind::Wash, &[g_at - b.x, k], &inks).round(widest).paint(r, b);
            }
            Face::Gallery => {
                // A lamp follows the pointer along the row.
                use super::scene::{scene, Kind};
                let hall = crate::face::hall(self.ground, self.ink, self.accent);
                let dark = crate::theme::luma(self.ground) < 0.3;
                let light = if dark { 0.13 } else { 0.5 };
                let inks = [clear(hall.light, light), clear(self.accent, 1.0)];
                scene(Kind::Beam, &[g.x.at - b.x, k], &inks).paint(r, b);
            }
            Face::Mercury => {
                // A drop runs along the left edge, from row to row.
                use super::scene::{scene, Kind};
                quad(r, part, plain(corners), clear(self.accent, 0.085 * k));
                let at = Rectangle { x: b.x - 7.0, width: 22.0, ..b };
                let inks = crate::face::metal(self.accent).map(|c| clear(c, 1.0));
                scene(Kind::Wet, &[(g.edges[1].at + g.edges[3].at) / 2.0 - b.y, k], &inks)
                    .paint(r, at);
            }
            Face::Dither => {
                // Dots gather where the pointer is. They stay faint, so that everything can be read.
                use super::scene::{scene, Kind};
                let p = [g.x.at - b.x, k, 3.0, 260.0, 0.34, b.height / 2.0];
                scene(Kind::Crowd, &p, &[clear(self.accent, 0.24)]).paint(r, b);
                quad(r, bar(3.0), plain(0.0), clear(self.accent, k));
            }
            Face::Blueprint => {
                // The cross of a drawing table: marks in the corners, and a hair where the pointer is.
                quad(r, b, plain(0.0), clear(self.accent, 0.09 * k));
                let (c, long) = (clear(self.accent, k), 15.0 * k.clamp(0.0, 1.0));
                let mut line = |x: f32, y: f32, width: f32, height: f32, c: Color| {
                    quad(r, Rectangle { x, y, width, height }, plain(0.0), c);
                };
                let (right, low) = (b.x + b.width, b.y + b.height);
                for (x, way) in [(b.x + 3.5, -1.0), (right - 4.5, 1.0)] {
                    let from = if way < 0.0 { b.x } else { right - long };
                    line(from, b.y + 3.5, long, 1.2, c);
                    line(from, low - 4.7, long, 1.2, c);
                    line(x, b.y, 1.2, long, c);
                    line(x, low - long, 1.2, long, c);
                }
                let x = g.x.at.clamp(b.x + 18.0, (right - 18.0).max(b.x + 18.0));
                line(x - 0.5, b.y, 1.0, b.height, clear(self.accent, 0.42 * k));
                for y in [b.y, low - 6.0] {
                    line(x - 1.1, y, 2.2, 6.0, c);
                }
            }
            Face::Cards => {
                // The outline of a card: a line inside its edge, and a pip in two corners.
                use super::scene::{scene, Kind};
                quad(r, part, plain(corners), clear(self.accent, 0.1 * k));
                let inner = b.shrink(4.0);
                let line =
                    Border { color: clear(self.accent, 0.45 * k), width: 1.0, radius: 4.0.into() };
                quad(r, inner, line, Color::TRANSPARENT);
                let size = 13.0 * k.clamp(0.0, 1.0);
                let ink = clear(self.accent, k);
                let mut pip = |x: f32, y: f32, turn: f32| {
                    let at = iced::Point::new(x, y);
                    let area = Rectangle::new(at, iced::Size::ZERO).expand(size / 2.0);
                    if size > 2.0 {
                        scene(Kind::Suit, &[1.0, turn + 2.0 * (1.0 - k)], &[ink]).paint(r, area);
                    }
                };
                pip(inner.x + 1.0, inner.y + 1.0, 0.0);
                let end = Vector::new(inner.width - 1.0, inner.height - 1.0);
                pip(inner.x + end.x, inner.y + end.y, std::f32::consts::PI);
            }
            Face::Prix => {
                // A plate that leans forward, with its front in full colour. It stays narrow at both
                // ends, or it runs into the text of a row.
                use super::scene::{scene, Kind};
                let lean = (b.height * 0.24).min(8.0);
                let back = clear(self.accent, 0.15 * k);
                scene(Kind::Slant, &[lean], &[back]).paint(r, b);
                let mut bar = |x: f32, wide: f32, a: f32| {
                    let area = Rectangle { x: b.x + x, width: wide + lean, ..b };
                    scene(Kind::Slant, &[lean], &[clear(self.accent, a * k)]).paint(r, area);
                };
                // The air behind it catches up while it comes in.
                let late = 9.0 * (1.0 - k.min(1.0));
                bar(b.width - lean - 4.0, 4.0, 1.0);
                bar(late, 2.0, 0.6);
                bar(late * 2.0 + 4.0, 1.5, 0.35);
            }
            Face::Chrono => {
                // Minutes along the lower edge, which rise around the hand under the pointer.
                let far = clear(self.accent, 0.03 * k);
                quad(r, part, plain(corners), beam(b, g.x.at, clear(self.accent, 0.15 * k), far));
                if g.goal[3] == row.y + row.height {
                    const STEP: f32 = 7.0;
                    let u = under(1.0);
                    let x = g.x.at.clamp(u.x + 10.0, (u.x + u.width - 10.0).max(u.x + 10.0));
                    let from = ((x - 170.0 - u.x) / STEP).max(1.0) as i32;
                    let to = ((x + 170.0 - u.x) / STEP).min(u.width / STEP - 1.0) as i32;
                    for i in from..=to {
                        let at = u.x + i as f32 * STEP;
                        let near = (-((at - x) / 58.0).powi(2)).exp();
                        let bold = i % 5 == 0;
                        let h = (2.0 + 9.0 * near) * if bold { 1.0 } else { 0.62 } * k;
                        let w = if bold { 1.6 } else { 1.0 };
                        let mark =
                            Rectangle { x: at - w / 2.0, y: u.y + 1.0 - h, width: w, height: h };
                        let c = crate::theme::mix(self.ink, self.accent, near);
                        quad(r, mark, plain(0.0), clear(c, near.powf(0.6) * 0.75 * k));
                    }
                    let h = 16.0 * k;
                    let bounds = Rectangle { x: x - 1.25, y: u.y + 1.0 - h, width: 2.5, height: h };
                    let q = renderer::Quad {
                        bounds,
                        border: plain(1.0),
                        snap: false,
                        ..Default::default()
                    };
                    r.fill_quad(q, clear(self.accent, k));
                }
            }
            Face::Cinema => {
                // The projector stands at the left end of the row and shines behind the words, as
                // far as the pointer is.
                use super::scene::{scene, Kind};
                let dark = crate::theme::luma(self.ground) < 0.3;
                let far = gradient::Linear::new(Radians(std::f32::consts::FRAC_PI_2))
                    .add_stop(0.0, clear(self.accent, if dark { 0.12 } else { 0.2 } * k))
                    .add_stop(1.0, clear(self.accent, if dark { 0.03 } else { 0.09 } * k));
                quad(r, part, plain(corners), Background::from(far));
                let l = self.projected(g);
                let p = [l.at.x - b.x, l.at.y - b.y, l.spread, l.reach, 1.0, l.wide];
                let white = Color::from_rgb8(255, 250, 240);
                let (light, dust) = if dark {
                    (clear(crate::theme::mix(self.accent, self.ink, 0.25), 0.42 * k), self.ink)
                } else {
                    (clear(white, 0.95 * k), self.accent)
                };
                scene(Kind::Ray, &p, &[light, clear(dust, 0.8 * k)]).live(!still()).paint(r, b);
                let tall = 14.0f32.min(b.height);
                let lens = Rectangle { y: l.at.y - tall / 2.0, height: tall, ..bar(4.0) };
                if let Some(lens) = lens.intersection(&b) {
                    quad(r, lens, plain(1.5), clear(self.accent, k));
                }
            }
            Face::Deco => {
                // A spotlight on the row. A line of gold runs from it to both ends, and a diamond
                // with each.
                let none = clear(self.accent, 0.0);
                quad(r, b, plain(0.0), beam(b, g.x.at, clear(self.accent, 0.2 * k), none));
                if g.goal[3] == row.y + row.height {
                    let u = under(1.0);
                    let x = g.x.at.clamp(u.x, u.x + u.width);
                    let far = k * k * (3.0 - 2.0 * k);
                    let (from, to) = (x - (x - u.x) * far, x + (u.x + u.width - x) * far);
                    let line = Rectangle { x: from, width: to - from, ..u };
                    quad(r, line, plain(0.0), clear(self.accent, k));
                    let all = Rectangle { y: u.y - 8.0, height: 16.0, ..u };
                    r.with_layer(all.expand(8.0), |r| {
                        for x in [from, to] {
                            let at =
                                Rectangle { x: x - 8.0, y: u.y - 7.5, width: 16.0, height: 16.0 };
                            let gem = [clear(self.accent, k)];
                            super::scene::scene(super::scene::Kind::Gem, &[7.0, 0.0, 0.2], &gem)
                                .paint(r, at);
                        }
                    });
                }
            }
            // Every row has its own stroke of the marker, see `Hover::draw`.
            Face::Scrapbook => {}
            Face::Metro => {
                // A line below, and a station on it that follows the pointer.
                quad(r, b, plain(0.0), clear(self.ink, 0.06 * k));
                if g.goal[3] == row.y + row.height {
                    let (u, d) = (under(5.0), 15.0);
                    quad(r, u, plain(2.5), clear(self.accent, k));
                    let x =
                        g.x.at.clamp(u.x + d / 2.0, (u.x + u.width - d / 2.0).max(u.x + d / 2.0));
                    let at = Rectangle {
                        x: x - d / 2.0,
                        y: row.y + row.height - d,
                        width: d,
                        height: d,
                    };
                    let edge = Border { color: clear(self.ink, k), width: 3.5, radius: 7.5.into() };
                    quad(r, at, edge, clear(self.ground, k));
                }
            }
        }
    }
    /// How far the content moves aside for the highlight.
    fn aside(&self) -> f32 {
        match worn() {
            Face::Minimal => 10.0,
            Face::Magazine => 14.0,
            _ => 0.0,
        }
    }
}

impl<M> Widget<M, Theme, Renderer> for Hover<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], r, limits)
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], l, r, op);
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        r: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let b = layout.bounds();
        let s = tree.state.downcast_mut::<State>();
        let here = cursor.position_over(b).filter(|p| viewport.contains(*p));
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            s.over = here.is_some();
            let mut more = s.hot.step(s.over, *now, COME);
            more |= GLIDE.with_borrow_mut(|g| {
                g.tick(*now);
                if let Some(p) = here {
                    s.x = p.x;
                    let was = (g.goal, g.goal_x);
                    g.aim(b, p.x);
                    return g.moving || was != (g.goal, g.goal_x) || g.clear.at < 1.0;
                }
                g.moving && g.shape().intersects(&b)
            });
            if more && b.intersects(viewport) {
                shell.request_redraw();
            } else if s.over && worn() == Face::Cinema && !still() {
                // The dust floats on.
                shell.request_redraw_at(*now + crate::ui::viz::PACE);
            }
        } else if here.is_some() != s.over
            || here.is_some_and(|p| {
                matches!(
                    worn(),
                    Face::Glass
                        | Face::Ink
                        | Face::Metro
                        | Face::Cosmos
                        | Face::Deco
                        | Face::Cinema
                        | Face::Chrono
                ) && (p.x - s.x).abs() > 3.0
            })
        {
            shell.request_redraw();
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            r,
            clipboard,
            shell,
            viewport,
        );
        if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event {
            if let Some(at) = here.filter(|_| !self.calm && !shell.is_event_captured()) {
                let (above, below) = self.look.corners(b.height);
                super::tap::tapped(at, b, above.max(below));
                shell.request_redraw();
            }
        }
    }
    fn draw(
        &self,
        tree: &Tree,
        r: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let s = tree.state.downcast_ref::<State>();
        let k = if worn() == Face::Desktop { f32::from(s.over) } else { s.hot.at };
        let (c, t) = (self.content.as_widget(), &tree.children[0]);
        let light = |r: &mut Renderer| {
            GLIDE.with_borrow(|g| {
                let b = layout.bounds();
                if g.is_on(&b) {
                    self.look.draw(r, b, g, viewport);
                }
            });
        };
        if worn() == Face::Scrapbook && k > 0.0 {
            let b = layout.bounds();
            let (x, wide) = GLIDE.with_borrow(|g| {
                let s = g.shape();
                if g.goal == edges(b) {
                    (s.x, s.width)
                } else {
                    (b.x, b.width)
                }
            });
            // It is swiped out from the pointer to both ends, and fades when the pointer leaves.
            let tall = (b.height - 8.0).min(44.0);
            let area = Rectangle { x, y: b.center_y() - tall / 2.0, width: wide, height: tall };
            let dark = crate::theme::luma(self.look.ground) < 0.3;
            let c = clear(self.look.loud, k * if dark { 0.2 } else { 0.38 });
            let p = [1.0, (b.y * 0.13) % 29.0, 2.5];
            super::scene::scene(super::scene::Kind::Marker, &p, &[c]).paint(r, area);
        }
        // Behind the words, but rows with a solid ground of their own would hide it there.
        let solid = matches!(worn(), Face::Material | Face::Comic);
        if !solid {
            light(r);
        }
        let bulb = GLIDE.with_borrow(|g| {
            let on = worn() == Face::Cinema && g.is_on(&layout.bounds());
            on.then(|| self.look.projected(g))
        });
        let shine = |draw: &mut dyn FnMut()| match bulb {
            Some(light) => shining::lit(light, draw),
            None => draw(),
        };
        // Pictures are drawn after all plain surfaces of a layer. In a layer of its own the row keeps
        // its buttons in front of the highlight.
        let here = GLIDE.with_borrow(|g| g.is_on(&layout.bounds()));
        let above = !solid && (here || worn() == Face::Scrapbook && k > 0.0);
        let content = |r: &mut Renderer| {
            let aside = if self.firm { 0.0 } else { self.look.aside() * k };
            let aside = Vector::new(aside, 0.0);
            if aside.x == 0.0 {
                return shine(&mut || c.draw(t, r, theme, style, layout, cursor, viewport));
            }
            shine(&mut || {
                r.with_translation(aside, |r| {
                    c.draw(t, r, theme, style, layout, cursor, &(*viewport - aside));
                });
            });
        };
        lit(k, || match above {
            true => r.with_layer(*viewport, content),
            false => content(r),
        });
        if solid {
            r.with_layer(*viewport, light);
        }
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        r: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, r)
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        r: &Renderer,
        viewport: &Rectangle,
        t: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, r, viewport, t)
    }
}

impl<'a, M: 'a> From<Hover<'a, M>> for Element<'a, M> {
    fn from(h: Hover<'a, M>) -> Self {
        Element::new(h)
    }
}

/// Two things in one place: `rest` rolls out and `hot` rolls in while the row around them is under
/// the pointer.
pub struct Swap<'a, M> {
    rest: Element<'a, M>,
    hot: Element<'a, M>,
    size: Size,
}
pub fn swap<'a, M>(
    size: Size,
    rest: impl Into<Element<'a, M>>,
    hot: impl Into<Element<'a, M>>,
) -> Swap<'a, M> {
    Swap { rest: rest.into(), hot: hot.into(), size }
}

impl<M> Widget<M, Theme, Renderer> for Swap<'_, M> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.rest), Tree::new(&self.hot)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.rest, &self.hot]);
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.size.width), Length::Fixed(self.size.height))
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, _: &layout::Limits) -> layout::Node {
        let limits = layout::Limits::new(Size::ZERO, self.size);
        let parts = [&mut self.rest, &mut self.hot].into_iter().zip(&mut tree.children);
        let nodes = parts
            .map(|(e, t)| {
                let node = e.as_widget_mut().layout(t, r, &limits);
                node.align(iced::Alignment::Center, iced::Alignment::Center, self.size)
            })
            .collect();
        layout::Node::with_children(self.size, nodes)
    }
    fn draw(
        &self,
        tree: &Tree,
        r: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let k = HOT.get();
        let mut parts = layout.children();
        let (Some(rest), Some(hot)) = (parts.next(), parts.next()) else { return };
        let (a, z) = (self.rest.as_widget(), self.hot.as_widget());
        if k <= 0.0 {
            return a.draw(&tree.children[0], r, theme, style, rest, cursor, viewport);
        }
        if k >= 1.0 {
            return z.draw(&tree.children[1], r, theme, style, hot, cursor, viewport);
        }
        let Some(clip) = layout.bounds().intersection(viewport) else { return };
        let h = self.size.height;
        r.with_layer(clip, |r| {
            r.with_translation(Vector::new(0.0, -h * k), |r| {
                a.draw(&tree.children[0], r, theme, style, rest, cursor, &Rectangle::INFINITE);
            });
            r.with_translation(Vector::new(0.0, h * (1.0 - k)), |r| {
                z.draw(&tree.children[1], r, theme, style, hot, cursor, &Rectangle::INFINITE);
            });
        });
    }
}

/// Words over several lines that change colour on a selected row, as a `label` does by itself.
/// The text inside must not have a colour of its own.
pub struct Words<'a, M> {
    text: Element<'a, M>,
    color: Color,
}
pub fn words<'a, M>(color: Color, text: impl Into<Element<'a, M>>) -> Words<'a, M> {
    Words { text: text.into(), color }
}

impl<M> Widget<M, Theme, Renderer> for Words<'_, M> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.text)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.text));
    }
    fn size(&self) -> Size<Length> {
        self.text.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.text.as_widget().size_hint()
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.text.as_widget_mut().layout(&mut tree.children[0], r, limits)
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        self.text.as_widget_mut().operate(&mut tree.children[0], l, r, op);
    }
    fn draw(
        &self,
        tree: &Tree,
        r: &mut Renderer,
        theme: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let style = renderer::Style { text_color: chosen(self.color) };
        self.text.as_widget().draw(&tree.children[0], r, theme, &style, layout, cursor, viewport);
    }
}
impl<'a, M: 'a> From<Words<'a, M>> for Element<'a, M> {
    fn from(w: Words<'a, M>) -> Self {
        Element::new(w)
    }
}

impl<'a, M: 'a> From<Swap<'a, M>> for Element<'a, M> {
    fn from(s: Swap<'a, M>) -> Self {
        Element::new(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(i: f32) -> Rectangle {
        Rectangle { x: 0.0, y: i * 60.0, width: 800.0, height: 56.0 }
    }
    #[test]
    fn it_glides_to_the_next_row_and_opens_in_a_far_one() {
        let t = Instant::now();
        let ms = |n: u64| t + Duration::from_millis(n);
        let mut g = Glide::default();
        g.tick(t);
        g.aim(row(0.0), 400.0);
        assert!(g.shape().width < 200.0, "it opens at the pointer");
        for i in 1..80 {
            g.tick(ms(i * 16));
            g.aim(row(0.0), 400.0);
        }
        assert_eq!(g.shape(), row(0.0));
        assert!(!g.moving, "at rest it asks for no frames");
        g.aim(row(1.0), 400.0);
        g.tick(ms(80 * 16));
        let mid = g.shape();
        assert!(mid.y < 60.0 && mid.y + mid.height > 56.0, "on its way: {mid:?}");
        g.aim(row(9.0), 400.0);
        assert!(g.shape().y >= 540.0, "too far to fly");
        for i in 81..140 {
            g.tick(ms(i * 16));
        }
        assert_eq!(g.clear.at, 0.0, "it goes when nobody points at a row");
    }

    #[test]
    fn it_stays_in_the_menu_it_is_in() {
        let mut g = Glide::default();
        let t = Instant::now();
        {
            let _menu = place(7);
            for i in 0..40 {
                g.tick(t + Duration::from_millis(i * 16));
                g.aim(row(1.0), 400.0);
            }
            assert!(g.is_on(&row(1.0)));
        }
        assert!(!g.is_on(&row(1.0)), "the page behind has a row there too");
    }

    #[test]
    fn corners_do_not_jump_between_two_rows() {
        let row = |n: f32| Rectangle { x: 0.0, y: n * 38.0, width: 300.0, height: 38.0 };
        for round in [18.0, -8.0] {
            let at = |y: f32| Rectangle { y, ..row(0.0) };
            assert_eq!(slice(at(0.0), row(0.0), (round, round)).1, Radius::from(round));
            // From one row to the next in small steps.
            let mut last = slice(at(0.0), row(0.0), (round, round));
            for i in 1..=1520 {
                let y = i as f32 / 40.0;
                let here = slice(at(y), row(0.0), (round, round));
                if here.0.height > 1.0 {
                    let foot = (here.1.bottom_left - last.1.bottom_left).abs();
                    let wide = (here.0.width - last.0.width).abs();
                    assert!(foot < 1.8 && wide < 6.0, "{round} at {y}: {foot} {wide}");
                }
                last = here;
            }
            assert_eq!(slice(at(38.0), row(1.0), (round, round)).1, Radius::from(round));
        }
    }
}
