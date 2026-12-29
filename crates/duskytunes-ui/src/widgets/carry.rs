//! Things that come in on a moving belt and stand still when they are there.

use super::fade::still;
use super::scene::Scene;
use crate::app::Message;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::{
    window, Element, Event, Length, Rectangle, Renderer, Size, Theme, Transformation, Vector,
};
use std::time::Instant;

const LASTS: f32 = 1.5;

pub struct Carried<'a> {
    content: Element<'a, Message>,
    /// Gets how far the belt has run.
    belt: Box<dyn Fn(f32) -> Scene + 'a>,
    /// Where it is below the upper edge, and how high.
    at: (f32, f32),
    late: f32,
}

pub fn carried<'a>(
    content: impl Into<Element<'a, Message>>,
    belt: impl Fn(f32) -> Scene + 'a,
    at: (f32, f32),
) -> Carried<'a> {
    Carried { content: content.into(), belt: Box::new(belt), at, late: 0.0 }
}
impl Carried<'_> {
    pub fn late(mut self, seconds: f32) -> Self {
        self.late = seconds;
        self
    }
}

#[derive(Default)]
struct State {
    since: Option<Instant>,
    /// How much of the way is left.
    left: f32,
}

impl Widget<Message, Theme, Renderer> for Carried<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State { since: None, left: if still() { 0.0 } else { 1.0 } })
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.content]);
    }
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        let node = self.content.as_widget_mut().layout(&mut tree.children[0], r, limits);
        layout::Node::with_children(node.size(), vec![node])
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        if let Some(l) = l.children().next() {
            self.content.as_widget_mut().operate(&mut tree.children[0], l, r, op);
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
        let s = tree.state.downcast_mut::<State>();
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            if s.left > 0.0 && layout.bounds().intersects(viewport) {
                let since = *s.since.get_or_insert(*now);
                let gone = now.saturating_duration_since(since).as_secs_f32() - self.late;
                let t = if still() { 1.0 } else { (gone / LASTS).clamp(0.0, 1.0) };
                s.left = (1.0 - t).powi(3);
                shell.request_redraw();
            }
        }
        if let Some(l) = layout.children().next() {
            let c = self.content.as_widget_mut();
            c.update(&mut tree.children[0], event, l, cursor, r, clipboard, shell, viewport);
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
        let Some(l) = layout.children().next() else { return mouse::Interaction::None };
        self.content.as_widget().mouse_interaction(&tree.children[0], l, cursor, viewport, r)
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
        let Some(clip) = b.expand(40.0).intersection(viewport) else { return };
        let far = s.left * b.width;
        let belt = Rectangle { y: b.y + self.at.0, height: self.at.1, ..b };
        (self.belt)(far).paint(r, belt);
        let Some(l) = layout.children().next() else { return };
        let c = self.content.as_widget();
        if s.left <= 0.0 {
            r.with_layer(clip, |r| {
                c.draw(&tree.children[0], r, theme, style, l, cursor, viewport);
            });
            return;
        }
        r.with_layer(clip, |r| {
            r.with_translation(Vector::new(far, 0.0), |r| {
                let seen = *viewport * Transformation::translate(-far, 0.0);
                let away = mouse::Cursor::Unavailable;
                c.draw(&tree.children[0], r, theme, style, l, away, &seen);
            });
        });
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
        self.content.as_widget_mut().overlay(&mut tree.children[0], l, r, viewport, by)
    }
}

impl<'a> From<Carried<'a>> for Element<'a, Message> {
    fn from(c: Carried<'a>) -> Self {
        Element::new(c)
    }
}
