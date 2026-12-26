//! Slides new content into place and fades it in when its key changes.

use super::fade::{along, EASY};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Color, Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::{Duration, Instant};

pub struct Arrive<'a, M> {
    content: Element<'a, M>,
    key: u64,
    from: Vector,
    veil: Option<Color>,
    leaves: Option<Duration>,
}

pub fn arrive<'a, M>(
    key: impl Hash,
    from: (f32, f32),
    veil: Option<Color>,
    content: impl Into<Element<'a, M>>,
) -> Arrive<'a, M> {
    let mut h = DefaultHasher::new();
    key.hash(&mut h);
    Arrive {
        content: content.into(),
        key: h.finish(),
        from: Vector::new(from.0, from.1),
        veil,
        leaves: None,
    }
}

impl<M> Arrive<'_, M> {
    /// After this long it goes back to where it came from.
    pub fn leaves(mut self, after: Duration) -> Self {
        self.leaves = Some(after);
        self
    }
}

struct State {
    key: u64,
    since: Option<Instant>,
    at: f32,
}

impl<M> Widget<M, Theme, Renderer> for Arrive<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State { key: self.key, since: None, at: 0.0 })
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        if s.key != self.key {
            *s = State { key: self.key, since: None, at: 0.0 };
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
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            super::cover::tick(*now);
            let s = tree.state.downcast_mut::<State>();
            let leaving = self.leaves.zip(s.since).is_some_and(|(after, t)| *now >= t + after);
            if s.at < 1.0 && !leaving {
                s.at = along(*s.since.get_or_insert(*now), *now, EASY);
                if s.at < 1.0 {
                    shell.request_redraw();
                }
            }
            if let (Some(after), Some(since)) = (self.leaves, s.since) {
                let from = since + after;
                if *now >= from {
                    s.at = 1.0 - along(from, *now, EASY).min(0.999);
                    shell.request_redraw();
                } else {
                    shell.request_redraw_at(from);
                }
            }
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
        let k = tree.state.downcast_ref::<State>().at;
        let (c, t) = (self.content.as_widget(), &tree.children[0]);
        if k >= 1.0 {
            return c.draw(t, r, theme, style, layout, cursor, viewport);
        }
        let Some(clip) = layout.bounds().intersection(viewport) else { return };
        r.with_layer(clip, |r| {
            r.with_translation(self.from * (1.0 - k), |r| {
                c.draw(t, r, theme, style, layout, cursor, viewport);
            });
        });
        if let Some(v) = self.veil {
            r.with_layer(clip, |r| {
                let q = renderer::Quad { bounds: clip, ..renderer::Quad::default() };
                r.fill_quad(q, Color { a: v.a * (1.0 - k), ..v });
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

impl<'a, M: 'a> From<Arrive<'a, M>> for Element<'a, M> {
    fn from(a: Arrive<'a, M>) -> Self {
        Element::new(a)
    }
}
