//! Plates that turn into each other. When a screen changes, every plate of the new one starts as a
//! plate of the old one, wherever and however big that was, and flows to its own place. Two may
//! melt into one, and one may split into several.

use super::fade::{still, Fade, QUICK};
use crate::theme::mix;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::{
    window, Border, Color, Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector,
};
use std::cell::RefCell;
use std::time::{Duration, Instant};

const FLOW: f32 = 0.86;
const SPRING: f32 = 7.5;
const GO: Duration = Duration::from_millis(170);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plate {
    pub back: Color,
    pub line: Color,
    pub round: f32,
}

#[derive(Debug, Clone, Copy)]
struct Shape {
    rect: Rectangle,
    plate: Plate,
}

#[derive(Default)]
struct Stage {
    turn: u64,
    was: Vec<Shape>,
    now: Vec<Option<Shape>>,
}
thread_local! {
    static STAGE: RefCell<Stage> = RefCell::default();
}

/// The next plates grow out of the ones that are there now.
pub fn turn() {
    STAGE.with_borrow_mut(|s| {
        s.was = std::mem::take(&mut s.now).into_iter().flatten().collect();
        s.turn += 1;
    });
}
/// The next plates grow out of nothing.
pub fn clear() {
    turn();
    STAGE.with_borrow_mut(|s| s.was.clear());
}

pub struct Morph<'a, M> {
    content: Element<'a, M>,
    slot: (usize, usize),
    plate: Plate,
    hot: Option<Color>,
    out: bool,
    gone: bool,
}

/// `slot`: which plate this is, and of how many.
pub fn morph<'a, M>(
    slot: (usize, usize),
    plate: Plate,
    content: impl Into<Element<'a, M>>,
) -> Morph<'a, M> {
    Morph { content: content.into(), slot, plate, hot: None, out: false, gone: false }
}

impl<M> Morph<'_, M> {
    /// Its colour under the pointer.
    pub fn hot(mut self, c: Color) -> Self {
        self.hot = Some(c);
        self
    }
    /// What is on it goes, the plate waits for the next screen.
    pub fn out(mut self, on: bool) -> Self {
        self.out = on;
        self
    }
    /// The plate goes too.
    pub fn gone(mut self, on: bool) -> Self {
        self.gone = on;
        self
    }
}

struct State {
    turn: u64,
    from: Vec<Shape>,
    since: Option<Instant>,
    t: f32,
    words: Fade,
    whole: Fade,
    hover: Fade,
    plate: Plate,
    last: Option<Instant>,
}

pub fn flow(k: f32) -> f32 {
    // A spring that never swings back. It starts from rest, but at once.
    let k = k.clamp(0.0, 1.0);
    let spring = |k: f32| 1.0 - (1.0 + SPRING * k) * (-SPRING * k).exp();
    spring(k) / spring(1.0)
}

/// Which old plates become plate `slot.0` of `slot.1`.
fn parents(old: usize, slot: (usize, usize)) -> std::ops::Range<usize> {
    if old == 0 {
        return 0..0;
    }
    let (i, n) = slot;
    // Two buttons side by side become the left and the right half of a grid.
    if (old, n) == (2, 8) {
        let side = i % 4 / 2;
        return side..side + 1;
    }
    let from = i * old / n;
    from..((i + 1) * old / n).max(from + 1).min(old)
}

/// The edge in front leaves first and the one behind follows, so it stretches on the way.
fn between(a: Rectangle, b: Rectangle, k: f32) -> Rectangle {
    let (ahead, behind) = (flow(k * 1.1), flow((k - 0.07) / 0.93));
    let side = |a0: f32, a1: f32, b0: f32, b1: f32| {
        let on = b0 + b1 > a0 + a1;
        let (k0, k1) = if on { (behind, ahead) } else { (ahead, behind) };
        (a0 + (b0 - a0) * k0, a1 + (b1 - a1) * k1)
    };
    let (x0, x1) = side(a.x, a.x + a.width, b.x, b.x + b.width);
    let (y0, y1) = side(a.y, a.y + a.height, b.y, b.y + b.height);
    Rectangle { x: x0, y: y0, width: (x1 - x0).max(1.0), height: (y1 - y0).max(1.0) }
}

impl State {
    fn new(turn: u64, plate: Plate, slot: (usize, usize)) -> State {
        let from = STAGE.with_borrow(|s| {
            let mut was = s.was.clone();
            if slot.1 == 2 {
                was.sort_by(|a, b| a.rect.center_x().total_cmp(&b.rect.center_x()));
            }
            was[parents(was.len(), slot)].to_vec()
        });
        let whole = Fade::resting(!from.is_empty());
        State {
            turn,
            from,
            since: None,
            t: 0.0,
            words: Fade::resting(false),
            whole,
            hover: Fade::resting(false),
            plate,
            last: None,
        }
    }
    fn shape(&self, home: Rectangle, from: Option<&Shape>) -> Shape {
        let seed = Rectangle {
            x: home.center_x() - home.width * 0.42,
            y: home.center_y() - home.height * 0.42 + 26.0,
            width: home.width * 0.84,
            height: home.height * 0.84,
        };
        let clear = Plate {
            back: Color { a: 0.0, ..self.plate.back },
            line: Color { a: 0.0, ..self.plate.line },
            ..self.plate
        };
        let fresh = from.is_none();
        let from = from.copied().unwrap_or(Shape { rect: seed, plate: clear });
        let k = flow(self.t);
        // Not see-through on the way, or they would look like a heap of outlines.
        let thick = if fresh { 0.0 } else { (self.t * 8.0).min((1.0 - self.t) * 4.0).min(1.0) };
        let solid = |c: Color| Color { a: c.a + (1.0 - c.a) * thick, ..c };
        let plate = Plate {
            back: solid(mix(from.plate.back, self.plate.back, k)),
            line: mix(from.plate.line, self.plate.line, k),
            round: from.plate.round + (self.plate.round - from.plate.round) * k,
        };
        Shape { rect: between(from.rect, home, self.t), plate }
    }
}

fn paint(r: &mut Renderer, s: Shape, a: f32) {
    let faint = |c: Color| Color { a: c.a * a, ..c };
    let border = Border { color: faint(s.plate.line), width: 1.0, radius: s.plate.round.into() };
    let q = renderer::Quad { bounds: s.rect, border, ..renderer::Quad::default() };
    r.fill_quad(q, faint(s.plate.back));
}

impl<M> Widget<M, Theme, Renderer> for Morph<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        let turn = STAGE.with_borrow(|s| s.turn);
        tree::State::new(State::new(turn, self.plate, self.slot))
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
        let turn = STAGE.with_borrow(|s| s.turn);
        let s = tree.state.downcast_mut::<State>();
        if s.turn != turn {
            *s = State::new(turn, self.plate, self.slot);
        }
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
        let home = layout.bounds();
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let s = tree.state.downcast_mut::<State>();
            let past = now.saturating_duration_since(*s.since.get_or_insert(*now)).as_secs_f32();
            let wait = self.slot.0 as f32 * 0.022;
            s.t = if still() { 1.0 } else { ((past - wait) / FLOW).clamp(0.0, 1.0) };
            let mut moves = s.t < 1.0;
            let words = !self.out && !self.gone && s.t > 0.3;
            let over = if words { Duration::from_millis(300) } else { GO };
            moves |= s.words.step(words, *now, over);
            moves |= s.whole.step(!self.gone, *now, Duration::from_millis(260));
            let hot = self.hot.is_some() && !self.out && cursor.is_over(home);
            moves |= s.hover.step(hot, *now, QUICK);

            // Colours glide after what they should be.
            let mut goal = self.plate;
            if let Some(c) = self.hot {
                goal.back = mix(goal.back, c, s.hover.at);
            }
            let dt = s.last.replace(*now).map_or(0.0, |l| (*now - l).as_secs_f32().min(0.05));
            let near = |a: Color, b: Color| {
                let off = |a: f32, b: f32| (a - b).abs() < 0.004;
                off(a.r, b.r) && off(a.g, b.g) && off(a.b, b.b) && off(a.a, b.a)
            };
            if still() || (near(s.plate.back, goal.back) && near(s.plate.line, goal.line)) {
                s.plate = goal;
            } else {
                let k = 1.0 - (-dt * 13.0).exp();
                s.plate.back = mix(s.plate.back, goal.back, k);
                s.plate.line = mix(s.plate.line, goal.line, k);
                s.plate.round = goal.round;
                moves = true;
            }
            let here = s.shape(home, s.from.first());
            STAGE.with_borrow_mut(|g| {
                if g.turn == s.turn {
                    if g.now.len() <= self.slot.0 {
                        g.now.resize(self.slot.0 + 1, None);
                    }
                    g.now[self.slot.0] = Some(here);
                }
            });
            if moves {
                shell.request_redraw();
            }
        }
        if let (Event::Mouse(mouse::Event::CursorMoved { .. }), Some(_)) = (event, self.hot) {
            shell.request_redraw();
        }
        if self.out || self.gone {
            return;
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
        let home = layout.bounds();
        let (c, t) = (self.content.as_widget(), &tree.children[0]);
        let here = s.shape(home, s.from.first());
        if s.t < 1.0 {
            r.with_layer(*viewport, |r| {
                // The others melt into the first one.
                for old in s.from.iter().skip(1) {
                    paint(r, s.shape(home, Some(old)), (1.0 - s.t * s.t) * s.whole.at);
                }
                paint(r, here, s.whole.at);
            });
        } else if s.whole.at > 0.0 {
            paint(r, here, s.whole.at);
        }
        let seen = s.words.at * s.whole.at;
        if seen <= 0.0 {
            return;
        }
        if seen >= 1.0 && s.t >= 1.0 {
            return c.draw(t, r, theme, style, layout, cursor, viewport);
        }
        let Some(clip) = here.rect.intersection(viewport) else { return };
        let to = Vector::new(
            here.rect.center_x() - home.center_x(),
            here.rect.center_y() - home.center_y(),
        );
        iced_wgpu::fading::faded(seen, || {
            r.with_layer(clip, |r| {
                r.with_translation(to, |r| c.draw(t, r, theme, style, layout, cursor, viewport));
            });
        });
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        r: &Renderer,
    ) -> mouse::Interaction {
        if self.out || self.gone {
            return mouse::Interaction::default();
        }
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

impl<'a, M: 'a> From<Morph<'a, M>> for Element<'a, M> {
    fn from(m: Morph<'a, M>) -> Self {
        Element::new(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_old_plate_goes_somewhere_and_every_new_one_comes_from_somewhere() {
        for (old, new) in [(1, 8), (8, 4), (4, 8), (8, 2), (2, 8), (8, 1), (8, 8)] {
            let mut used = vec![false; old];
            for i in 0..new {
                let from = parents(old, (i, new));
                assert!(!from.is_empty(), "{i} of {new} comes from nothing");
                from.for_each(|p| used[p] = true);
            }
            assert!(used.iter().all(|u| *u), "{old} to {new} loses one");
        }
        assert!(parents(0, (3, 8)).is_empty());
    }
    #[test]
    fn it_starts_and_ends_exactly_and_stretches_between() {
        let a = Rectangle { x: 100.0, y: 500.0, width: 90.0, height: 36.0 };
        let b = Rectangle { x: 900.0, y: 200.0, width: 250.0, height: 190.0 };
        let same = |a: Rectangle, b: Rectangle| {
            (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01 && (a.width - b.width).abs() < 0.01
        };
        assert!(same(between(a, b, 0.0), a) && same(between(a, b, 1.0), b));
        assert!(between(a, b, 0.5).width > b.width, "the front runs ahead");
        let mut was = a;
        for i in 1..=100 {
            let now = between(a, b, i as f32 / 100.0);
            assert!(now.x >= was.x - 0.01 && (now.x - was.x) < 45.0, "a jump at {i}");
            was = now;
        }
    }
}
