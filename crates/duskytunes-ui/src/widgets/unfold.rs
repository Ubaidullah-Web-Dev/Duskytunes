//! Something that opens sideways to its full width when it is chosen, and folds away again.

use super::fade::{Fade, EASY};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Element, Event, Length, Rectangle, Renderer, Size, Theme};

pub struct Unfold<'a, M> {
    content: Element<'a, M>,
    open: bool,
    down: bool,
}
pub fn unfold<'a, M>(open: bool, content: impl Into<Element<'a, M>>) -> Unfold<'a, M> {
    Unfold { content: content.into(), open, down: false }
}
impl<M> Unfold<'_, M> {
    /// Opens downwards instead.
    pub fn down(mut self) -> Self {
        self.down = true;
        self
    }
}

impl<M> Widget<M, Theme, Renderer> for Unfold<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Fade>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Fade::resting(self.open))
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        let k = tree.state.downcast_ref::<Fade>().at;
        let inner = self.content.as_widget_mut().layout(&mut tree.children[0], r, limits);
        let full = inner.size();
        let now = if self.down {
            Size::new(full.width, full.height * k)
        } else {
            Size::new(full.width * k, full.height)
        };
        layout::Node::with_children(now, vec![inner])
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return };
        let s = tree.state.downcast_mut::<Fade>();
        let was = s.at;
        if s.step(self.open, *now, EASY) {
            shell.request_redraw();
        }
        if s.at != was {
            shell.invalidate_layout();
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
        let (c, t) = (self.content.as_widget(), &tree.children[0]);
        let Some(inner) = layout.children().next() else { return };
        if tree.state.downcast_ref::<Fade>().at >= 1.0 {
            return c.draw(t, r, theme, style, inner, cursor, viewport);
        }
        let Some(clip) = layout.bounds().intersection(viewport) else { return };
        r.with_layer(clip, |r| c.draw(t, r, theme, style, inner, cursor, viewport));
    }
}

impl<'a, M: 'a> From<Unfold<'a, M>> for Element<'a, M> {
    fn from(u: Unfold<'a, M>) -> Self {
        Element::new(u)
    }
}
