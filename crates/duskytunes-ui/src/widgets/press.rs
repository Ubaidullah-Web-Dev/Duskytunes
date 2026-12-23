//! Remembers where the pointer last pressed, so a menu can open there. Writing to a cell instead
//! of sending a message keeps mouse movement from waking the application.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Shell};
use iced::{Element, Event, Length, Point, Rectangle, Size, Vector};
use std::cell::Cell;
use std::rc::Rc;

pub struct Press<'a, M, T, R> {
    content: Element<'a, M, T, R>,
    at: Rc<Cell<Point>>,
}

pub fn press<'a, M, T, R>(
    at: Rc<Cell<Point>>,
    content: impl Into<Element<'a, M, T, R>>,
) -> Press<'a, M, T, R> {
    Press { content: content.into(), at }
}

impl<M, T, R: renderer::Renderer> Widget<M, T, R> for Press<'_, M, T, R> {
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
    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, r: &R, op: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, r, op);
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
        if let (Event::Mouse(mouse::Event::ButtonPressed(_)), Some(p)) = (event, cursor.position())
        {
            self.at.set(p);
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
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        r: &R,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, r)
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
        self.content.as_widget().draw(&tree.children[0], r, theme, style, layout, cursor, viewport);
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        r: &R,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, T, R>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            r,
            viewport,
            translation,
        )
    }
}

impl<'a, M: 'a, T: 'a, R: renderer::Renderer + 'a> From<Press<'a, M, T, R>>
    for Element<'a, M, T, R>
{
    fn from(p: Press<'a, M, T, R>) -> Self {
        Element::new(p)
    }
}
