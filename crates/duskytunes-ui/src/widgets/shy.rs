//! Something in a row that is only there while the pointer is over the row. It fades in where it
//! stands. `always` keeps it, like the heart of a liked song.

use super::fade::{Fade, EASY};
use super::hover;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};
use std::time::Instant;

pub struct Shy<'a, M> {
    content: Element<'a, M>,
    always: bool,
    way: f32,
    /// Seen while one points at the cover or at itself, and until this moment.
    cover: Option<Option<Instant>>,
}

/// `way`: how far to the right it starts.
pub fn shy<'a, M>(content: impl Into<Element<'a, M>>, always: bool, way: f32) -> Shy<'a, M> {
    Shy { content: content.into(), always, way, cover: None }
}

impl<M> Shy<'_, M> {
    pub fn near_cover(mut self, until: Option<Instant>) -> Self {
        self.cover = Some(until);
        self
    }
    fn wanted(&self, over: bool, now: Instant) -> bool {
        let near = |until: Option<Instant>| {
            over || super::cover::pointed() || until.is_some_and(|u| now < u)
        };
        self.always || self.cover.is_some_and(near)
    }
}

impl<M> Widget<M, Theme, Renderer> for Shy<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Fade>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Fade::resting(self.always))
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
        let kept = tree.state.downcast_mut::<Fade>();
        let over = self.cover.is_some() && cursor.is_over(layout.bounds());
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            if kept.step(self.wanted(over, *now), *now, EASY) {
                shell.request_redraw();
            }
            if let Some(until) = self.cover.flatten().filter(|u| now < u) {
                shell.request_redraw_at(until);
            }
        } else if self.cover.is_some()
            && matches!(event, Event::Mouse(_))
            && self.wanted(over, Instant::now()) != kept.on()
        {
            shell.request_redraw();
        }
        let (c, t) = (self.content.as_widget_mut(), &mut tree.children[0]);
        c.update(t, event, layout, cursor, r, clipboard, shell, viewport);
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
        let k = tree.state.downcast_ref::<Fade>().at.max(hover::hot());
        if k <= 0.0 {
            return;
        }
        let to = Vector::new(self.way * (1.0 - k), 0.0);
        iced_wgpu::fading::faded(k, || {
            r.with_translation(to, |r| {
                let c = self.content.as_widget();
                c.draw(&tree.children[0], r, theme, style, layout, cursor, viewport);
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

impl<'a, M: 'a> From<Shy<'a, M>> for Element<'a, M> {
    fn from(s: Shy<'a, M>) -> Self {
        Element::new(s)
    }
}
