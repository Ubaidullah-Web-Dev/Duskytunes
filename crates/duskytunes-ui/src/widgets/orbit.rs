//! The dial of Cosmos: the cover in the middle, the song as a light that travels once around it, and
//! the next songs as planets on their orbits. When a song ends, the next planet takes the middle.

use super::fade::{still, Fade, QUICK};
use super::glide::Glide;
use super::scene::{scene, waits, Kind};
use crate::app::Message;
use crate::theme::alpha;
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self, Renderer as _};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::alignment::Vertical;
use iced::{
    window, Border, Color, Element, Event, Font, Length, Pixels, Point, Rectangle, Renderer, Size,
    Theme, Transformation, Vector,
};
use std::time::Instant;

/// Planets are laid out this large and scaled down from it.
pub const PLANET: f32 = 88.0;
/// For each planet: its orbit, where it starts (degrees), its size (both as parts of the cover's
/// radius) and how fast it goes.
const WAYS: [(f32, f32, f32, f32); 4] = [
    (1.72, -30.0, 0.47, 1.0),
    (1.36, 158.0, 0.33, 1.5),
    (1.72, 52.0, 0.34, 1.0),
    (1.72, 128.0, 0.28, 1.0),
];
/// How far a planet travels in a second, in radians.
const PACE: f32 = 0.022;

pub struct Planet<'a> {
    pub key: String,
    pub cover: Element<'a, Message>,
    pub name: String,
    pub by: String,
    pub index: usize,
}

pub struct Orbit<'a> {
    pub key: String,
    /// The radius of the cover, and how thick the lines are.
    pub radius: f32,
    pub thick: f32,
    pub middle: Element<'a, Message>,
    pub planets: Vec<Planet<'a>>,
    pub max: f64,
    pub value: f64,
    pub run: f64,
    pub live: bool,
    /// Gold, light, ink, paper.
    pub inks: [Color; 4],
    pub font: Font,
}

/// How much room it needs around a cover of this radius.
pub fn room(radius: f32, thick: f32) -> f32 {
    (2.0 * (radius * 2.1 + 44.0 * thick)).ceil()
}

#[derive(Debug, Clone, Copy, Default)]
struct Spring {
    at: f32,
    speed: f32,
}
impl Spring {
    fn at(at: f32) -> Self {
        Self { at, speed: 0.0 }
    }
    fn step(&mut self, to: f32, dt: f32) {
        const STIFF: f32 = 62.0;
        let n = (dt / 0.006).ceil().max(1.0);
        for _ in 0..n as usize {
            self.speed += ((to - self.at) * STIFF - self.speed * 1.72 * STIFF.sqrt()) * dt / n;
            self.at += self.speed * dt / n;
        }
        if (to - self.at).abs() < 0.0015 && self.speed.abs() < 0.01 {
            *self = Self::at(to);
        }
    }
}

/// Where something is: its orbit, its place on it, its size, and how visible it is.
#[derive(Debug, Clone, Copy)]
struct Pose {
    far: Spring,
    turn: Spring,
    size: Spring,
    seen: Spring,
}
impl Pose {
    fn way(i: usize) -> Pose {
        let (far, deg, size, _) = WAYS[i % WAYS.len()];
        let at = Spring::at;
        Pose { far: at(far), turn: at(deg.to_radians()), size: at(size), seen: at(1.0) }
    }
    /// Where a new planet comes from.
    fn outside(i: usize) -> Pose {
        let mut p = Pose::way(i);
        p.far.at = 2.5;
        p.turn.at += 0.7;
        (p.size.at, p.seen.at) = (0.1, 0.0);
        p
    }
    fn step(&mut self, to: Pose, dt: f32) -> bool {
        self.far.step(to.far.at, dt);
        self.turn.step(to.turn.at, dt);
        self.size.step(to.size.at, dt);
        self.seen.step(to.seen.at, dt);
        let off = |a: Spring, b: Spring| a.at != b.at;
        off(self.far, to.far)
            || off(self.turn, to.turn)
            || off(self.size, to.size)
            || off(self.seen, to.seen)
    }
    fn place(self, radius: f32) -> Vector {
        Vector::new(self.turn.at.cos(), self.turn.at.sin()) * (self.far.at * radius)
    }
}

struct State {
    key: String,
    keys: Vec<String>,
    poses: Vec<Pose>,
    hot: Vec<Fade>,
    /// The middle: 0 at rest, 1 where the planet was that became it.
    came: Option<(Pose, Spring)>,
    /// How far everything has travelled around.
    gone: f32,
    glide: Glide,
    held: bool,
    near: Fade,
    over: Option<usize>,
    last: Option<Instant>,
    moves: bool,
}

impl State {
    fn new(w: &Orbit<'_>) -> State {
        State {
            key: w.key.clone(),
            keys: w.planets.iter().map(|p| p.key.clone()).collect(),
            poses: (0..w.planets.len()).map(Pose::way).collect(),
            hot: vec![Fade::default(); w.planets.len()],
            came: None,
            gone: 0.0,
            glide: Glide::default(),
            held: false,
            near: Fade::default(),
            over: None,
            last: None,
            moves: false,
        }
    }
}

/// Turns a new list of planets into where each of them comes from.
fn follow(old: &[String], poses: &[Pose], new: &[String]) -> Vec<Pose> {
    let was = |k: &String| old.iter().position(|o| o == k).and_then(|i| poses.get(i));
    new.iter().enumerate().map(|(i, k)| was(k).copied().unwrap_or(Pose::outside(i))).collect()
}

impl Orbit<'_> {
    fn turned(&self, s: &State, i: usize) -> f32 {
        s.gone * WAYS[i % WAYS.len()].3
    }
    /// Where a planet is now, from the middle, and its radius.
    fn planet(&self, s: &State, i: usize) -> (Vector, f32) {
        let mut p = s.poses[i];
        p.turn.at += self.turned(s, i);
        let hot = 1.0 + 0.14 * s.hot[i].at;
        (p.place(self.radius), p.size.at * self.radius / 2.0 * hot)
    }
    fn dial(&self) -> f32 {
        self.radius * 2.1
    }
    fn on_dial(&self, b: Rectangle, p: Point) -> bool {
        let v = p - b.center();
        self.max > 0.01 && (v.x.hypot(v.y) - self.dial()).abs() < 13.0 + 9.0 * self.thick
    }
    /// How far along the song a place is.
    fn part(&self, b: Rectangle, p: Point) -> f64 {
        let v = p - b.center();
        (v.x.atan2(-v.y) as f64 / std::f64::consts::TAU).rem_euclid(1.0)
    }
}

impl Widget<Message, Theme, Renderer> for Orbit<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::new(self))
    }
    fn children(&self) -> Vec<Tree> {
        std::iter::once(&self.middle)
            .chain(self.planets.iter().map(|p| &p.cover))
            .map(Tree::new)
            .collect()
    }
    fn diff(&self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        let keys: Vec<String> = self.planets.iter().map(|p| p.key.clone()).collect();
        if s.key != self.key {
            let from = s.keys.iter().position(|k| *k == self.key);
            s.came = from.filter(|_| !still()).map(|i| {
                let mut p = s.poses[i];
                p.turn.at += s.gone * WAYS[i % WAYS.len()].3;
                (p, Spring::at(1.0))
            });
            s.key = self.key.clone();
            s.moves = true;
        }
        if s.keys != keys {
            // Every orbit has its own speed, so what was travelled is settled before they change.
            for (i, p) in s.poses.iter_mut().enumerate() {
                let to = keys.iter().position(|k| *k == s.keys[i]).unwrap_or(i);
                p.turn.at += s.gone * (WAYS[i % WAYS.len()].3 - WAYS[to % WAYS.len()].3);
            }
            s.poses = follow(&s.keys, &s.poses, &keys);
            // The short way round.
            for (i, p) in s.poses.iter_mut().enumerate() {
                let to = Pose::way(i).turn.at;
                let half = std::f32::consts::PI;
                p.turn.at = to + (p.turn.at - to + half).rem_euclid(2.0 * half) - half;
            }
            s.hot = vec![Fade::default(); keys.len()];
            (s.over, s.keys, s.moves) = (None, keys, true);
        }
        let all: Vec<&Element<'_, Message>> =
            std::iter::once(&self.middle).chain(self.planets.iter().map(|p| &p.cover)).collect();
        tree.diff_children(&all);
    }
    fn size(&self) -> Size<Length> {
        let d = room(self.radius, self.thick);
        Size::new(Length::Fixed(d), Length::Fixed(d))
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, _: &layout::Limits) -> layout::Node {
        let d = room(self.radius, self.thick);
        let all = Size::new(d, d);
        let put = |e: &mut Element<'_, Message>, t: &mut Tree| {
            let n = e.as_widget_mut().layout(t, r, &layout::Limits::new(Size::ZERO, all));
            let s = n.size();
            n.move_to(Point::new((d - s.width) / 2.0, (d - s.height) / 2.0))
        };
        let mut trees = tree.children.iter_mut();
        let mut nodes = Vec::with_capacity(1 + self.planets.len());
        let covers = self.planets.iter_mut().map(|p| &mut p.cover);
        for e in std::iter::once(&mut self.middle).chain(covers) {
            if let Some(t) = trees.next() {
                nodes.push(put(e, t));
            }
        }
        layout::Node::with_children(all, nodes)
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        if let Some(l) = l.children().next() {
            self.middle.as_widget_mut().operate(&mut tree.children[0], l, r, op);
        }
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        r: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let b = layout.bounds();
        let s = tree.state.downcast_mut::<State>();
        let here = cursor.position().filter(|p| viewport.contains(*p));
        let over = here.filter(|_| !s.held).and_then(|p| {
            (0..self.planets.len()).find(|i| {
                let (at, half) = self.planet(s, *i);
                let v = p - (b.center() + at);
                v.x.hypot(v.y) < half + 5.0
            })
        });
        let near = over.is_none() && here.is_some_and(|p| self.on_dial(b, p));
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(i) = over {
                    let index = self.planets[i].index;
                    shell.publish(Message::Call(
                        "play_index",
                        serde_json::json!({ "index": index }),
                    ));
                    return shell.capture_event();
                }
                if let Some(p) = here.filter(|_| near) {
                    s.held = true;
                    shell.publish(Message::Seek(self.part(b, p) * self.max));
                    return shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if s.held => {
                s.held = false;
                shell.publish(Message::SeekDone);
                return shell.capture_event();
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if s.held => {
                if let Some(p) = cursor.land().position() {
                    let was = s.glide.at / self.max.max(0.001);
                    // It cannot be pulled over the top from the end to the beginning.
                    let to = match self.part(b, p) {
                        to if to - was > 0.5 => 0.0,
                        to if was - to > 0.5 => 1.0,
                        to => to,
                    };
                    shell.publish(Message::Seek(to * self.max));
                }
                return shell.capture_event();
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                let dt = s.last.map_or(0.0, |l| now.saturating_duration_since(l).as_secs_f32());
                s.last = Some(*now);
                let dt = if dt > 0.25 { 0.016 } else { dt };
                let mut moves = s.near.step(near || s.held, *now, QUICK);
                s.over = over;
                for (i, h) in s.hot.iter_mut().enumerate() {
                    moves |= h.step(over == Some(i), *now, QUICK);
                }
                s.glide.step(self.value, self.run, self.max, s.held, *now);
                if still() {
                    s.poses = (0..self.planets.len()).map(Pose::way).collect();
                    s.came = None;
                } else {
                    for (i, p) in s.poses.iter_mut().enumerate() {
                        moves |= p.step(Pose::way(i), dt);
                    }
                    if let Some((_, k)) = &mut s.came {
                        k.step(0.0, dt);
                        moves = true;
                        if k.at == 0.0 {
                            s.came = None;
                        }
                    }
                    // Under the pointer they wait.
                    if over.is_none() {
                        s.gone += dt * PACE * s.glide.alive;
                    }
                }
                s.moves = moves;
                if b.intersects(viewport) {
                    if moves || waits(Kind::Dial) || s.glide.off(self.run) > self.max * 0.001 {
                        shell.request_redraw();
                    } else if let Some(a) = crate::ui::viz::beat(self.live, event) {
                        shell.request_redraw_at(a.into_inner().1);
                    } else if self.run > 0.0 {
                        shell.request_redraw_at(*now + std::time::Duration::from_millis(60));
                    }
                }
            }
            _ => {}
        }
        if over != s.over || (near || s.held) != (s.near.at > 0.5) && !s.moves {
            shell.request_redraw();
        }
        // The planets only pass on what loads their covers.
        let mut all = tree.children.iter_mut().zip(layout.children());
        if let Some((t, l)) = all.next() {
            let m = self.middle.as_widget_mut();
            m.update(t, event, l, cursor, r, clipboard, shell, viewport);
        }
        if matches!(event, Event::Window(_)) {
            for (p, (t, l)) in self.planets.iter_mut().zip(all) {
                let away = mouse::Cursor::Unavailable;
                p.cover.as_widget_mut().update(t, event, l, away, r, clipboard, shell, viewport);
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
        let b = layout.bounds();
        let Some(clip) = b.expand(20.0).intersection(viewport) else { return };
        let [gold, light, ink, paper] = self.inks;
        let at = (s.glide.at / self.max.max(0.001)).clamp(0.0, 1.0) as f32;
        let p = [self.radius, at, s.near.at, self.thick];
        scene(Kind::Dial, &p, &[gold, light]).live(self.live).paint(r, b);
        let mid = b.center();
        let disc = |r: &mut Renderer, at: Point, half: f32, a: f32| {
            let bounds =
                Rectangle::new(at - Vector::new(half, half), Size::new(2.0 * half, 2.0 * half));
            let border = Border { color: alpha(gold, a), width: 1.2, radius: half.into() };
            let q = renderer::Quad { bounds, border, snap: false, ..renderer::Quad::default() };
            r.fill_quad(q, alpha(paper, a));
        };
        let mut kids = tree.children.iter().zip(layout.children());
        let middle = kids.next();
        for ((i, planet), (t, l)) in self.planets.iter().enumerate().zip(kids) {
            let (off, half) = self.planet(s, i);
            let (a, k) = (s.poses[i].seen.at.clamp(0.0, 1.0), 2.0 * half / PLANET);
            if a < 0.02 {
                continue;
            }
            let at = mid + off;
            let to = Transformation::translate(at.x - mid.x * k, at.y - mid.y * k)
                * Transformation::scale(k);
            r.with_layer(clip, |r| {
                disc(r, at, half + 5.0 + 1.5 * s.hot[i].at, a);
                r.with_transformation(to, |r| {
                    let c = planet.cover.as_widget();
                    let clip = clip * to.inverse();
                    c.draw(t, r, theme, style, l, mouse::Cursor::Unavailable, &clip);
                });
            });
        }
        if let Some((t, l)) = middle {
            let m = self.middle.as_widget();
            match s.came {
                Some((from, k)) => {
                    let k = k.at.clamp(0.0, 1.0);
                    let small = from.size.at / 2.0;
                    let size = small + (1.0 - small) * (1.0 - k);
                    let at = mid + from.place(self.radius) * k;
                    let to = Transformation::translate(at.x - mid.x * size, at.y - mid.y * size)
                        * Transformation::scale(size);
                    r.with_layer(clip, |r| {
                        disc(r, at, self.radius * size + 5.0, 1.0);
                        r.with_transformation(to, |r| {
                            let clip = clip * to.inverse();
                            m.draw(t, r, theme, style, l, mouse::Cursor::Unavailable, &clip);
                        });
                    });
                }
                None => m.draw(t, r, theme, style, l, cursor, viewport),
            }
        }
        // The name of the planet under the pointer.
        for (i, planet) in self.planets.iter().enumerate() {
            let k = s.hot[i].at;
            if k < 0.02 {
                continue;
            }
            let (off, half) = self.planet(s, i);
            let wide = planet.name.chars().count().max(planet.by.chars().count()).min(34) as f32;
            let (w, h) = (wide * 8.4 + 26.0, 48.0);
            let x =
                (mid.x + off.x).clamp(b.x + w / 2.0, (b.x + b.width - w / 2.0).max(b.x + w / 2.0));
            let y = mid.y + off.y + half + 14.0 + 4.0 * k;
            let area = Rectangle::new(Point::new(x - w / 2.0, y), Size::new(w, h));
            r.with_layer(*viewport, |r| {
                let border = Border { color: alpha(gold, 0.6 * k), width: 1.0, radius: 4.0.into() };
                let q = renderer::Quad { bounds: area, border, ..renderer::Quad::default() };
                r.fill_quad(q, alpha(paper, 0.94 * k));
                let mut say = |words: &str, y: f32, size: f32, c: Color| {
                    let mut words: String = words.chars().take(34).collect();
                    if words.chars().count() == 34 {
                        words.push('\u{2026}');
                    }
                    let t = text::Text {
                        content: words,
                        bounds: Size::new(w, 24.0),
                        size: Pixels(size),
                        line_height: text::LineHeight::Relative(1.2),
                        font: self.font,
                        align_x: text::Alignment::Center,
                        align_y: Vertical::Top,
                        shaping: text::Shaping::Advanced,
                        wrapping: text::Wrapping::None,
                    };
                    r.fill_text(t, Point::new(x, y), alpha(c, k), area);
                };
                say(&planet.name, y + 6.0, 15.0, ink);
                say(&planet.by, y + 25.0, 13.0, alpha(ink, 0.7));
            });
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
        let s = tree.state.downcast_ref::<State>();
        let dial = cursor.position().is_some_and(|p| self.on_dial(layout.bounds(), p));
        if s.held || s.over.is_some() || dial {
            return mouse::Interaction::Pointer;
        }
        let Some(l) = layout.children().next() else { return mouse::Interaction::default() };
        self.middle.as_widget().mouse_interaction(&tree.children[0], l, cursor, viewport, r)
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        r: &Renderer,
        viewport: &Rectangle,
        by: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let l = layout.children().next()?;
        self.middle.as_widget_mut().overlay(&mut tree.children[0], l, r, viewport, by)
    }
}

impl<'a> From<Orbit<'a>> for Element<'a, Message> {
    fn from(o: Orbit<'a>) -> Self {
        Element::new(o)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn planets_move_up_and_a_new_one_comes_from_outside() {
        let s = |k: &str| k.to_string();
        let old = [s("a"), s("b")];
        let poses = [Pose::way(0), Pose::way(1)];
        let new = follow(&old, &poses, &[s("b"), s("c")]);
        assert_eq!(new[0].far.at, WAYS[1].0, "b starts from its old orbit");
        assert_eq!(new[1].seen.at, 0.0, "c was not there before");
        let mut p = new[1];
        for _ in 0..240 {
            p.step(Pose::way(1), 0.016);
        }
        assert!(!p.step(Pose::way(1), 0.016), "it comes to rest: {p:?}");
    }

    #[test]
    fn planets_never_touch_the_cover_or_the_dial() {
        for (far, _, size, _) in WAYS {
            assert!(far - size / 2.0 > 1.1 && far + size / 2.0 < 2.05);
        }
    }
}
