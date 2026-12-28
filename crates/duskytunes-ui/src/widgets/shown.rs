//! Notes when a picture was last on screen, so the cover cache knows what it can drop.

use crate::art::Seen;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Shell};
use iced::{Element, Event, Length, Rectangle, Size};

pub struct Shown<'a, M, T, R> {
    content: Element<'a, M, T, R>,
    seen: Seen,
}

pub fn shown<'a, M, T, R>(
    seen: &Seen,
    content: impl Into<Element<'a, M, T, R>>,
) -> Shown<'a, M, T, R> {
    Shown { content: content.into(), seen: seen.clone() }
}

impl<M, T, R: iced::advanced::Renderer> Widget<M, T, R> for Shown<'_, M, T, R> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }
    fn layout(&mut self, tree: &mut Tree, r: &R, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], r, limits)
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        r: &R,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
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
        r: &mut R,
        theme: &T,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if layout.bounds().intersects(viewport) {
            self.seen.touch();
        }
        self.content.as_widget().draw(&tree.children[0], r, theme, style, layout, cursor, viewport);
    }
}

impl<'a, M: 'a, T: 'a, R: iced::advanced::Renderer + 'a> From<Shown<'a, M, T, R>>
    for Element<'a, M, T, R>
{
    fn from(p: Shown<'a, M, T, R>) -> Self {
        Element::new(p)
    }
}
