//! What marks the chosen one of a few: a pill, a line, a slab. There is one for the whole row, and
//! when another is chosen it slides over, stretching on the way like a drop.

use super::fade::still;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Background, Border, Element, Event, Length, Rectangle, Renderer, Size, Theme};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

thread_local! {
    /// Where each was last seen, and in which frame.
    static WAS: RefCell<HashMap<&'static str, (Rectangle, Instant)>> = RefCell::default();
}

pub struct Pill {
    name: &'static str,
    ground: Background,
    border: Border,
    width: Length,
    height: Length,
}

/// It fills its place; `name` tells one row's mark from another's.
pub fn pill(name: &'static str, ground: impl Into<Background>, border: Border) -> Pill {
    Pill { name, ground: ground.into(), border, width: Length::Fill, height: Length::Fill }
}

impl Pill {
    pub fn height(mut self, h: impl Into<Length>) -> Self {
        self.height = h.into();
        self
    }
}

/// The four edges, each on a spring of its own: the leading ones are stiffer, so it stretches.
#[derive(Default)]
struct State {
    edges: Option<[Spring; 4]>,
    last: Option<Instant>,
}
#[derive(Debug, Clone, Copy, Default)]
struct Spring {
    at: f32,
    speed: f32,
}
impl Spring {
    fn step(&mut self, to: f32, stiff: f32, dt: f32) {
        // Small steps, so that a late frame does not throw it.
        let n = (dt / 0.004).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as usize {
            let pull = (to - self.at) * stiff - self.speed * 1.75 * stiff.sqrt();
            self.speed += pull * h;
            self.at += self.speed * h;
        }
    }
    fn rests(&self, to: f32) -> bool {
        (self.at - to).abs() < 0.2 && self.speed.abs() < 4.0
    }
}

fn edges(b: Rectangle) -> [f32; 4] {
    [b.x, b.y, b.x + b.width, b.y + b.height]
}

impl<M> Widget<M, Theme, Renderer> for Pill {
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
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return };
        let (s, b) = (tree.state.downcast_mut::<State>(), layout.bounds());
        let goal = edges(b);
        let set = |b: Rectangle| edges(b).map(|at| Spring { at, speed: 0.0 });
        let e = s.edges.get_or_insert_with(|| {
            let was = WAS.with_borrow(|w| w.get(self.name).map(|w| w.0));
            // Another size of window has another row.
            let near = was.filter(|w| (w.y - b.y).abs() < 2.0 || (w.x - b.x).abs() < 2.0);
            set(near.filter(|_| !still()).unwrap_or(b))
        });
        let dt = s.last.map_or(0.0, |l| now.saturating_duration_since(l).as_secs_f32());
        s.last = Some(*now);
        if e.iter().zip(goal).all(|(e, g)| e.rests(g)) || still() || dt > 0.5 {
            *e = set(b);
        } else {
            for (i, (edge, to)) in e.iter_mut().zip(goal).enumerate() {
                let ahead = (to > edge.at) == (i >= 2);
                edge.step(to, if ahead { 620.0 } else { 300.0 }, dt);
            }
            shell.request_redraw();
        }
        let shown = shown(e);
        WAS.with_borrow_mut(|w| w.insert(self.name, (shown, *now)));
    }
    fn draw(
        &self,
        tree: &Tree,
        r: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let s = tree.state.downcast_ref::<State>();
        let bounds = s.edges.as_ref().map_or(layout.bounds(), shown);
        let q = renderer::Quad { bounds, border: self.border, ..renderer::Quad::default() };
        r.fill_quad(q, self.ground);
    }
}
fn shown(e: &[Spring; 4]) -> Rectangle {
    let [x, y, r, b] = e.map(|s| s.at);
    Rectangle { x, y, width: (r - x).max(1.0), height: (b - y).max(1.0) }
}

impl<'a, M: 'a> From<Pill> for Element<'a, M> {
    fn from(p: Pill) -> Self {
        Element::new(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_edge_in_front_leads_and_both_arrive() {
        let (mut front, mut back) = (Spring::default(), Spring::default());
        for _ in 0..5 {
            front.step(100.0, 620.0, 0.016);
            back.step(100.0, 300.0, 0.016);
        }
        assert!(front.at > back.at + 5.0, "{front:?} {back:?}");
        for _ in 0..60 {
            front.step(100.0, 620.0, 0.016);
            back.step(100.0, 300.0, 0.016);
            assert!(front.at < 106.0, "it does not fly past: {front:?}");
        }
        assert!(front.rests(100.0) && back.rests(100.0));
    }
}
