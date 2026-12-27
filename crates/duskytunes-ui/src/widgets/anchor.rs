//! Remembers which button was pressed, so a menu can hang from its edge.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Shell};
use iced::{Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector};
use std::cell::Cell;

thread_local! {
    static LAST: Cell<Option<(Vector, Size)>> = const { Cell::new(None) };
}

/// How far inside the button it was pressed, and the button's size. Scrolled lists tell their
/// widgets another position than the window's, but this distance is the same in both.
pub fn last() -> Option<(Vector, Size)> {
    LAST.get()
}

/// Called for every press before a button gets it, so a press beside all buttons counts as none.
pub fn forget() {
    LAST.set(None);
}
/// Called by a pressed button.
pub fn note(at: Option<Point>, b: Rectangle) {
    if let Some(p) = at {
        LAST.set(Some((p - b.position(), b.size())));
    }
}

/// For things that can be pressed but are no `button`.
pub struct Anchor<'a, M>(Element<'a, M>);
pub fn anchor<'a, M>(content: impl Into<Element<'a, M>>) -> Anchor<'a, M> {
    Anchor(content.into())
}

impl<M> Widget<M, Theme, Renderer> for Anchor<'_, M> {
    fn tag(&self) -> tree::Tag {
        self.0.as_widget().tag()
    }
    fn state(&self) -> tree::State {
        self.0.as_widget().state()
    }
    fn children(&self) -> Vec<Tree> {
        self.0.as_widget().children()
    }
    fn diff(&self, tree: &mut Tree) {
        self.0.as_widget().diff(tree);
    }
    fn size(&self) -> Size<Length> {
        self.0.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.0.as_widget().size_hint()
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.0.as_widget_mut().layout(tree, r, limits)
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        self.0.as_widget_mut().operate(tree, l, r, op);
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
        if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event {
            note(cursor.position_over(layout.bounds()), layout.bounds());
        }
        self.0.as_widget_mut().update(tree, event, layout, cursor, r, clipboard, shell, viewport);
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
        self.0.as_widget().draw(tree, r, theme, style, layout, cursor, viewport);
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        r: &Renderer,
    ) -> mouse::Interaction {
        self.0.as_widget().mouse_interaction(tree, layout, cursor, viewport, r)
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        r: &Renderer,
        viewport: &Rectangle,
        t: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.0.as_widget_mut().overlay(tree, layout, r, viewport, t)
    }
}

impl<'a, M: 'a> From<Anchor<'a, M>> for Element<'a, M> {
    fn from(a: Anchor<'a, M>) -> Self {
        Element::new(a)
    }
}
