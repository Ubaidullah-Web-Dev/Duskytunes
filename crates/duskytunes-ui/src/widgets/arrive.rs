//! Something new coming in: a page, a panel, the next song's title. When its key changes the content
//! slides the last few pixels into place while a veil in the colour behind it clears.

use super::fade::{along, EASY};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Color, Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Instant;

pub struct Arrive<'a, M> {
    content: Element<'a, M>,
    key: u64,
    from: Vector,
    veil: Option<Color>,
}

pub fn arrive<'a, M>(
    key: impl Hash,
    from: (f32, f32),
    veil: Option<Color>,
    content: impl Into<Element<'a, M>>,
) -> Arrive<'a, M> {
    let mut h = DefaultHasher::new();
    key.hash(&mut h);
    Arrive { content: content.into(), key: h.finish(), from: Vector::new(from.0, from.1), veil }
}

struct State {
    key: u64,
    /// Set by the first frame that shows it.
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
            if s.at < 1.0 {
                s.at = along(*s.since.get_or_insert(*now), *now, EASY);
                if s.at < 1.0 {
                    shell.request_redraw();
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
