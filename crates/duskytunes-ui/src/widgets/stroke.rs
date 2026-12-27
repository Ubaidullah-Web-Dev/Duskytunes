//! Something drawn by hand: a line under a title, a circle around a word, a highlighter. It is
//! drawn when it first appears, and again when its key changes.

use super::fade::still;
use super::scene::{waits, Kind, Scene};
use crate::app::Message;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Shell};
use iced::{window, Element, Event, Length, Rectangle, Renderer, Size, Theme};
use std::time::Instant;

pub struct Stroke {
    scene: Scene,
    kind: Kind,
    slot: usize,
    key: u64,
    late: f32,
    over: f32,
}

/// `slot`: which number of the scene says how much of it is drawn.
pub fn stroke(kind: Kind, slot: usize, scene: Scene) -> Stroke {
    Stroke { scene, kind, slot, key: 0, late: 0.0, over: 0.55 }
}

impl Stroke {
    pub fn key(mut self, k: u64) -> Self {
        self.key = k;
        self
    }
    /// Begins this many seconds later and takes this long.
    pub fn time(mut self, late: f32, over: f32) -> Self {
        (self.late, self.over) = (late, over);
        self
    }
}

struct State {
    key: u64,
    since: Option<Instant>,
    at: f32,
}
impl State {
    fn new(key: u64) -> Self {
        State { key, since: None, at: if still() { 1.0 } else { 0.0 } }
    }
}

impl Widget<Message, Theme, Renderer> for Stroke {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::new(self.key))
    }
    fn diff(&self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        if s.key != self.key {
            *s = State::new(self.key);
        }
    }
    fn size(&self) -> Size<Length> {
        Widget::size(&self.scene)
    }
    fn layout(&mut self, t: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.scene.layout(t, r, limits)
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
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let s = tree.state.downcast_mut::<State>();
            // What is further down the page is drawn when one gets there.
            if s.at < 1.0 && layout.bounds().intersects(viewport) && !waits(self.kind) {
                let gone = now.saturating_duration_since(*s.since.get_or_insert(*now));
                let t = ((gone.as_secs_f32() - self.late) / self.over).clamp(0.0, 1.0);
                // The hand is slow at both ends.
                s.at = t * t * (3.0 - 2.0 * t);
                shell.request_redraw();
            }
        }
        self.scene.update(tree, event, layout, cursor, r, clipboard, shell, viewport);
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
        let at = tree.state.downcast_ref::<State>().at;
        if at > 0.0 && layout.bounds().intersects(viewport) {
            self.scene.clone().with(self.slot, at).paint(r, layout.bounds());
        }
    }
}

impl<'a> From<Stroke> for Element<'a, Message> {
    fn from(s: Stroke) -> Self {
        Element::new(s)
    }
}
