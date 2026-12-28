//! The circuits of Grand Prix. Every song has its own: one of the shapes below, mirrored and bent by
//! the song's name, so the same song is always driven on the same track. The car is where the song
//! is. A click on the road goes there, and the car can be pulled along.

use super::fade::{still, Fade, QUICK};
use super::glide::Glide;
use super::scene::{scene, waits, Kind, Scene};
use crate::app::Message;
use crate::theme::alpha;
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self, Renderer as _};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::alignment::Vertical;
use iced::{
    window, Color, Element, Event, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Theme,
    Vector,
};
use std::f32::consts::TAU;
use std::time::Duration;

/// How wide the road is. All circuits lie in a box of 100 by 58, with a little room around it.
pub const ROAD: f32 = 5.0;
pub const BOX: Size = Size::new(100.0, 58.0);
/// Room for the kerbs and for the car where the road touches the edge.
const ROOM: f32 = 6.0;
/// Every part between two points is walked in this many steps. The shader does the same.
const STEPS: usize = 8;
/// How round the corners are: 0 runs through all points, 1 cuts every corner.
const SOFT: f32 = 0.55;

/// They start on the straight at the bottom.
#[rustfmt::skip]
const SHAPES: [&[(i8, i8)]; 10] = [
    &[(60, 57), (20, 58), (3, 47), (14, 35), (34, 39), (40, 28), (28, 20), (34, 5), (50, 3), (59, 14), (55, 25), (66, 33), (77, 25), (80, 8), (96, 6), (100, 22), (90, 33), (98, 47), (86, 57)],
    &[(10, 57), (45, 57), (85, 57), (97, 50), (92, 40), (74, 41), (62, 36), (67, 26), (84, 26), (97, 20), (94, 6), (78, 3), (60, 9), (46, 4), (34, 10), (38, 22), (46, 32), (36, 42), (22, 36), (20, 20), (10, 12), (2, 22), (3, 46)],
    &[(20, 57), (60, 57), (80, 49), (94, 57), (101, 45), (88, 34), (70, 31), (63, 20), (76, 12), (75, 2), (58, 1), (44, 6), (40, 20), (46, 34), (36, 45), (24, 37), (26, 20), (14, 9), (3, 18), (7, 36), (4, 52)],
    &[(8, 57), (50, 58), (92, 57), (99, 48), (92, 40), (80, 37), (78, 26), (90, 20), (97, 10), (88, 2), (66, 4), (60, 14), (62, 28), (54, 38), (42, 34), (42, 18), (34, 6), (18, 3), (8, 10), (12, 24), (24, 32), (20, 44), (6, 47)],
    &[(30, 58), (70, 57), (92, 58), (100, 47), (90, 37), (72, 41), (56, 45), (46, 35), (56, 25), (76, 25), (93, 22), (98, 10), (86, 2), (56, 6), (30, 2), (12, 4), (3, 16), (12, 28), (28, 26), (33, 37), (18, 43), (4, 49), (12, 58)],
    &[(15, 50), (40, 56), (72, 57), (94, 52), (99, 38), (90, 28), (76, 34), (64, 43), (52, 36), (58, 24), (72, 17), (88, 13), (85, 2), (62, 3), (46, 10), (38, 24), (28, 38), (16, 34), (20, 20), (28, 8), (16, 2), (4, 12), (2, 34)],
    &[(25, 58), (80, 58), (98, 54), (96, 42), (82, 38), (70, 44), (56, 44), (50, 33), (60, 24), (80, 25), (97, 22), (95, 8), (80, 3), (66, 9), (50, 14), (36, 8), (20, 2), (4, 8), (6, 22), (22, 25), (34, 32), (28, 42), (12, 42), (2, 50), (10, 58)],
    &[(20, 58), (75, 56), (95, 50), (99, 32), (90, 12), (74, 3), (62, 10), (62, 26), (52, 37), (40, 30), (40, 14), (26, 4), (10, 8), (3, 24), (15, 34), (18, 44), (4, 50), (8, 58)],
    &[(12, 58), (58, 58), (74, 50), (88, 57), (99, 46), (92, 33), (77, 30), (75, 15), (62, 11), (52, 24), (41, 17), (44, 5), (30, 1), (10, 5), (3, 19), (13, 29), (28, 28), (40, 37), (28, 45), (8, 43), (2, 52)],
    &[(40, 58), (84, 58), (98, 50), (90, 39), (74, 36), (72, 24), (86, 18), (98, 8), (82, 2), (60, 3), (54, 16), (52, 32), (40, 39), (30, 28), (34, 14), (24, 3), (8, 6), (4, 20), (14, 32), (15, 42), (3, 46), (4, 57), (18, 59)],
];

/// One circuit, with the way around it.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    points: Vec<Point>,
    /// The road in small steps, and how far each is from the start.
    way: Vec<(Point, f32)>,
    all: f32,
}

/// The four parts of the curve from `p[i]` to the next point.
fn curve(p: &[Point], i: usize) -> [Vector; 4] {
    let n = p.len();
    let at = |j: usize| p[(i + n + j - 1) % n] - Point::ORIGIN;
    let (a, b, c, d) = (at(0), at(1), at(2), at(3));
    let sum = |w: [f32; 4]| a * w[0] + b * w[1] + c * w[2] + d * w[3];
    let both = |through: [f32; 4], cut: [f32; 4]| {
        sum(std::array::from_fn(|i| through[i] * (1.0 - SOFT) + cut[i] * SOFT))
    };
    let sixth = 1.0 / 6.0;
    [
        both([0.0, 1.0, 0.0, 0.0], [sixth, 4.0 * sixth, sixth, 0.0]),
        both([-0.5, 0.0, 0.5, 0.0], [-0.5, 0.0, 0.5, 0.0]),
        both([1.0, -2.5, 2.0, -0.5], [0.5, -1.0, 0.5, 0.0]),
        both([-0.5, 1.5, -1.5, 0.5], [-sixth, 0.5, -0.5, sixth]),
    ]
}

impl Track {
    pub fn of(song: &str) -> Track {
        // FNV, since the circuit of a song must never change.
        let mut h = song
            .bytes()
            .fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
        let mut dice = || {
            h = h.wrapping_add(0x9e3779b97f4a7c15);
            let z = (h ^ (h >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            let z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
            ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
        };
        let shape = SHAPES[(dice() * SHAPES.len() as f32) as usize % SHAPES.len()];
        let (mirror, over) = (dice() < 0.5, dice() < 0.35);
        let mut side = || dice() * 2.0 - 1.0;
        let (a, b, p, q) = (side(), side(), side() * 3.0, side() * 3.0);
        let bent = shape.iter().map(|(x, y)| {
            let (x, y) = (*x as f32, *y as f32);
            let (u, v) = (x / 100.0 * TAU + p, y / 60.0 * TAU + q);
            let x = x + 2.6 * a * v.sin() + 1.6 * b * (2.0 * v + u).sin();
            let y = y + 2.4 * b * u.sin() + 1.6 * a * (2.0 * u + v).sin();
            Point::new(if mirror { 100.0 - x } else { x }, if over { 58.0 - y } else { y })
        });
        Track::through(bent.collect())
    }
    fn through(points: Vec<Point>) -> Track {
        let (mut way, mut all) = (Vec::with_capacity(points.len() * STEPS + 1), 0.0);
        for i in 0..points.len() {
            let [a, b, c, d] = curve(&points, i);
            for k in 0..STEPS {
                let t = k as f32 / STEPS as f32;
                let p = Point::ORIGIN + a + (b + (c + d * t) * t) * t;
                if let Some((q, _)) = way.last() {
                    all += p.distance(*q);
                }
                way.push((p, all));
            }
        }
        let (first, last) = (way[0].0, way[way.len() - 1].0);
        all += first.distance(last);
        way.push((first, all));
        Track { points, way, all }
    }
    /// The place after this part of the lap, and which way it goes there.
    pub fn at(&self, part: f32) -> (Point, f32) {
        let far = part.rem_euclid(1.0) * self.all;
        let i = self.way.partition_point(|w| w.1 <= far).clamp(1, self.way.len() - 1);
        let ((a, from), (b, to)) = (self.way[i - 1], self.way[i]);
        let k = ((far - from) / (to - from).max(1e-4)).clamp(0.0, 1.0);
        // Turned from step to step, or the car would jerk in every corner.
        let n = self.way.len() - 1;
        let way = |i: usize| {
            let v = self.way[(i + 1) % n].0 - self.way[(i + n - 1) % n].0;
            v.y.atan2(v.x)
        };
        let (p, q) = (way(i - 1), way(i % n));
        let off = (q - p + TAU * 1.5).rem_euclid(TAU) - TAU * 0.5;
        (a + (b - a) * k, p + off * k)
    }
    /// The nearest place on the road: which part of the lap, and how far away it is.
    pub fn near(&self, p: Point) -> (f32, f32) {
        let mut best = (0.0, f32::MAX);
        for w in self.way.windows(2) {
            let ((a, from), (b, to)) = (w[0], w[1]);
            let e = b - a;
            let v = p - a;
            let k = ((v.x * e.x + v.y * e.y) / (e.x * e.x + e.y * e.y).max(1e-6)).clamp(0.0, 1.0);
            let far = p.distance(a + e * k);
            if far < best.1 {
                best = ((from + (to - from) * k) / self.all, far);
            }
        }
        best
    }
    /// Its points for the shader, two numbers in one.
    fn packed(&self) -> [f32; 32] {
        let whole = |v: f32| ((v + 4.0) / 108.0 * 4095.0).round().clamp(0.0, 4095.0);
        let mut all = [0.0; 32];
        for (slot, p) in all.iter_mut().zip(&self.points) {
            *slot = whole(p.x) * 4096.0 + whole(p.y);
        }
        all
    }
    /// How far the start of every part is from the start of the lap, then the length of all.
    fn lengths(&self) -> [f32; 32] {
        let mut all = [0.0; 32];
        for (slot, w) in all.iter_mut().zip(self.way.iter().step_by(STEPS)) {
            *slot = w.1;
        }
        all
    }
}

/// How a circuit lies in a room: how large one unit is, and where its corner lies.
#[derive(Debug, Clone, Copy)]
struct Laid {
    unit: f32,
    from: Vector,
}
fn laid(room: Size, spare: f32) -> Laid {
    let (w, h) = (BOX.width + 2.0 * spare, BOX.height + 2.0 * spare);
    let unit = (room.width / w).min(room.height / h);
    let from =
        Vector::new((room.width - BOX.width * unit) / 2.0, (room.height - BOX.height * unit) / 2.0);
    Laid { unit, from }
}

/// Only the line of a circuit, as small as in a list. `at`: how much of it is lit.
pub fn outline(track: &Track, size: Size, thick: f32, at: f32, inks: [Color; 2]) -> Scene {
    let l = laid(size, 2.0 + thick * 60.0 / size.width.max(1.0));
    let p = [track.points.len() as f32, at, thick, -1.0, l.unit, l.from.x, l.from.y, 1.0];
    scene(Kind::Circuit, &p, &[inks[0], inks[1]])
        .more(track.packed())
        .lengths(track.lengths())
        .size(size.width, size.height)
}

#[derive(Debug, Clone, Copy)]
pub struct Inks {
    pub road: Color,
    /// What the song has driven.
    pub driven: Color,
    pub line: Color,
    pub kerb: Color,
    pub sector: Color,
    pub car: Color,
    pub trim: Color,
    pub dark: Color,
    pub helmet: Color,
    /// The plate with the time, and what is written on it.
    pub plate: [Color; 2],
}

pub struct Circuit {
    pub track: Track,
    pub width: Length,
    pub height: Length,
    /// 0 if there is no song. The car waits on the line then.
    pub max: f64,
    pub value: f64,
    pub run: f64,
    pub live: bool,
    pub inks: Inks,
    pub font: Font,
}

#[derive(Default)]
struct State {
    glide: Glide,
    held: bool,
    over: bool,
    near: Fade,
    /// Where the pointer is on the lap.
    at: f32,
}

impl Circuit {
    fn laid(&self, b: Rectangle) -> Laid {
        laid(b.size(), ROOM)
    }
    fn part(&self, b: Rectangle, p: Point) -> (f32, f32) {
        let l = self.laid(b);
        let v = (p - b.position() - l.from) * (1.0 / l.unit);
        let (part, far) = self.track.near(Point::ORIGIN + v);
        (part, far * l.unit)
    }
    /// How near the pointer has to be.
    fn reach(&self, b: Rectangle) -> f32 {
        (self.laid(b).unit * ROAD).max(16.0)
    }
}

impl Widget<Message, Theme, Renderer> for Circuit {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, self.width, self.height)
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let b = layout.bounds();
        let s = tree.state.downcast_mut::<State>();
        let here = cursor.position_over(b).filter(|p| viewport.contains(*p));
        let over = here
            .filter(|_| self.max > 0.0)
            .map(|p| self.part(b, p))
            .filter(|(_, far)| *far < self.reach(b))
            .map(|(part, _)| part);
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(part) = over {
                    s.held = true;
                    shell.publish(Message::Seek(part as f64 * self.max));
                    shell.request_redraw();
                    return shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if s.held => {
                s.held = false;
                shell.publish(Message::SeekDone);
                shell.request_redraw();
                return shell.capture_event();
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if s.held => {
                if let Some(p) = cursor.land().position() {
                    let was = (s.glide.at / self.max.max(0.001)) as f32;
                    let to = match self.part(b, p).0 {
                        // The car stays on its road and does not jump over the line.
                        to if to - was > 0.5 => 0.0,
                        to if was - to > 0.5 => 1.0,
                        to => to,
                    };
                    shell.publish(Message::Seek(to as f64 * self.max));
                }
                return shell.capture_event();
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                s.over = over.is_some() || s.held;
                if let Some(part) = over {
                    s.at = part;
                }
                let moves = s.near.step(s.over, *now, QUICK);
                s.glide.step(self.value, self.run, self.max.max(0.001), s.held, *now);
                if b.intersects(viewport) {
                    let round = self.track.all * self.laid(b).unit;
                    let px = self.max / round.max(1.0) as f64;
                    if moves || waits(Kind::Circuit) || s.glide.off(self.run) > px * 0.4 {
                        shell.request_redraw();
                    } else if let Some(a) = crate::ui::viz::beat(self.live, event) {
                        shell.request_redraw_at(a.into_inner().1);
                    } else if self.run > 0.0 {
                        let next = Duration::from_secs_f64((px * 0.4 / self.run).clamp(0.02, 1.0));
                        shell.request_redraw_at(*now + next);
                    }
                }
            }
            _ => {}
        }
        let moved = matches!(event, Event::Mouse(mouse::Event::CursorMoved { .. }));
        if (over.is_some() || s.held) != s.over || moved && over.is_some() {
            shell.request_redraw();
        }
    }
    fn draw(
        &self,
        tree: &Tree,
        r: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let s = tree.state.downcast_ref::<State>();
        let b = layout.bounds();
        let Some(clip) = b.intersection(viewport) else { return };
        let (c, l) = (&self.inks, self.laid(b));
        let n = self.track.points.len() as f32;
        let known = self.max > 0.0;
        let at = if known { (s.glide.at / self.max).clamp(0.0, 1.0) as f32 } else { 0.0 };
        let wide = l.unit * ROAD;
        let (more, far) = (self.track.packed(), self.track.lengths());
        // The large picture is only worked out again for every new piece of road. What the car has
        // driven since then is in its own small picture.
        const PIECES: f32 = 240.0;
        let from = (at * PIECES).floor() / PIECES;
        let near = if s.near.at > 0.3 && !s.held { s.at } else { -1.0 };
        let p = [n, from, wide, near, l.unit, l.from.x, l.from.y, 0.0];
        let inks = [c.road, c.driven, c.line, c.kerb, c.sector, c.dark];
        scene(Kind::Circuit, &p, &inks).more(more).lengths(far).paint(r, b);
        let place = |part: f32| {
            let (p, way) = self.track.at(part);
            (b.position() + l.from + (p - Point::ORIGIN) * l.unit, way)
        };
        let (car, way) = place(at);
        // The road that was driven since, and the car on it.
        let half = (wide * 1.7 + self.track.all * l.unit / PIECES).ceil() + 2.0;
        let area = Rectangle::new(car - Vector::new(half, half), Size::new(half, half) * 2.0);
        let off = b.position() + l.from - area.position();
        let p = [n, at, wide, from, l.unit, off.x, off.y, way];
        // The points take the place of the sound, so how loud it is goes where a colour would.
        let live = self.live && !still();
        let levels = if live { crate::ui::viz::levels() } else { Default::default() };
        let low = levels.iter().take(levels.len() / 8).copied().fold(0.0, f32::max);
        let loud = Color { r: low.min(1.0), ..Color::TRANSPARENT };
        let inks = [c.car, c.trim, c.dark, c.helmet, c.driven, c.line, loud];
        r.with_layer(clip, |r| {
            scene(Kind::Racer, &p, &inks).more(more).lengths(far).paint(r, area);
        });
        let k = s.near.at;
        if k > 0.02 && known {
            r.with_layer(clip, |r| {
                let part = if s.held { at } else { s.at };
                let (to, _) = place(part);
                let size = (wide * 0.5).clamp(15.0, 23.0);
                let plate = Size::new(size * 3.3, size * 1.5);
                let up = wide * 0.9 + plate.height * 0.5 + 8.0 * k;
                let low = to.y - up - plate.height * 0.5 < b.y;
                let mid = Point::new(
                    to.x.clamp(b.x + plate.width / 2.0, b.x + b.width - plate.width / 2.0),
                    if low { to.y + up } else { to.y - up },
                );
                let area =
                    Rectangle::new(mid - Vector::new(plate.width / 2.0, plate.height / 2.0), plate);
                scene(Kind::Slant, &[plate.height * 0.2], &[alpha(c.plate[0], k)]).paint(r, area);
                let words = text::Text {
                    content: crate::playback::fmt_time(part as f64 * self.max),
                    bounds: plate * 2.0,
                    size: Pixels(size),
                    line_height: text::LineHeight::Relative(1.2),
                    font: self.font,
                    align_x: text::Alignment::Center,
                    align_y: Vertical::Center,
                    shaping: text::Shaping::Auto,
                    wrapping: text::Wrapping::None,
                };
                r.fill_text(words, mid, alpha(c.plate[1], k), clip);
            });
        }
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        let s = tree.state.downcast_ref::<State>();
        let b = layout.bounds();
        let over = cursor.position_over(b).filter(|p| viewport.contains(*p));
        let on = |p: Point| self.max > 0.0 && self.part(b, p).1 < self.reach(b);
        if s.held || over.is_some_and(on) {
            return mouse::Interaction::Pointer;
        }
        mouse::Interaction::default()
    }
}

impl<'a> From<Circuit> for Element<'a, Message> {
    fn from(c: Circuit) -> Self {
        Element::new(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Many songs, so that every shape comes with many bends.
    fn many() -> impl Iterator<Item = Track> {
        (0..600).map(|i| Track::of(&format!("song {i}")))
    }

    #[test]
    fn a_song_always_has_the_same_circuit() {
        assert_eq!(Track::of("7wtfhZwyrcc"), Track::of("7wtfhZwyrcc"));
        assert_ne!(Track::of("7wtfhZwyrcc"), Track::of("dQw4w9WgXcQ"));
    }

    #[test]
    fn no_road_touches_itself_or_leaves_its_room() {
        for (i, t) in many().enumerate() {
            // The last length is that of the whole lap.
            assert!(t.points.len() < 32 && t.lengths()[t.points.len()] == t.all);
            for (n, (p, from)) in t.way.iter().enumerate() {
                let room = ROOM - ROAD * 0.5;
                assert!(p.x > -room && p.x < BOX.width + room, "{i}: {p:?}");
                assert!(p.y > -room && p.y < BOX.height + room, "{i}: {p:?}");
                for (q, to) in &t.way[n + 1..] {
                    let along = (to - from).min(t.all - to + from);
                    let gap = p.distance(*q);
                    assert!(along < ROAD * 3.5 || gap > ROAD * 1.45, "{i}: {gap} at {p:?}");
                }
            }
        }
    }

    #[test]
    fn a_place_on_the_lap_is_found_again() {
        for t in many().take(40) {
            for part in [0.02, 0.25, 0.5, 0.77, 0.98] {
                let (p, _) = t.at(part);
                let (again, far) = t.near(p);
                assert!((again - part).abs() < 0.002 && far < 0.01, "{part}: {again}, {far}");
            }
        }
    }

    #[test]
    fn the_car_never_jerks() {
        for t in many().take(60) {
            let mut was = t.at(0.0).1;
            for i in 1..=2000 {
                let now = t.at(i as f32 / 2000.0).1;
                let turn = (now - was + TAU * 1.5).rem_euclid(TAU) - TAU * 0.5;
                assert!(turn.abs() < 0.14, "{turn}");
                was = now;
            }
        }
    }
}
