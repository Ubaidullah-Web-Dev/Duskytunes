//! A text field that leaves shortcuts with Ctrl or Alt alone. By itself it types the "2" of Ctrl+2.

use crate::keys::{even_typing, for_the_field};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree::Tag, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, text, Clipboard, Shell};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};

type Field = iced::widget::text_input::State<<Renderer as text::Renderer>::Paragraph>;

struct Keep<'a, M>(Element<'a, M>);

pub fn keep<'a, M: 'a>(field: impl Into<Element<'a, M>>) -> Element<'a, M> {
    Element::new(Keep(field.into()))
}

impl<M> Widget<M, Theme, Renderer> for Keep<'_, M> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.0)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.0));
    }
    fn size(&self) -> Size<Length> {
        self.0.as_widget().size()
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.0.as_widget_mut().layout(&mut tree.children[0], r, limits)
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        r: &Renderer,
        op: &mut dyn Operation,
    ) {
        self.0.as_widget_mut().operate(&mut tree.children[0], layout, r, op);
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
        if matches!(event, Event::Keyboard(ev) if even_typing(ev)) {
            return;
        }
        let tree = &mut tree.children[0];
        self.0.as_widget_mut().update(tree, event, layout, cursor, r, clipboard, shell, viewport);
        let typing =
            tree.tag == Tag::of::<Field>() && tree.state.downcast_ref::<Field>().is_focused();
        if typing && matches!(event, Event::Keyboard(ev) if for_the_field(ev)) {
            shell.capture_event();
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
        self.0.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, r)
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
        self.0.as_widget().draw(&tree.children[0], r, theme, style, layout, cursor, viewport);
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        r: &Renderer,
        viewport: &Rectangle,
        by: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.0.as_widget_mut().overlay(&mut tree.children[0], layout, r, viewport, by)
    }
}
