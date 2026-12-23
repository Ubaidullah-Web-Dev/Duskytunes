//! The outline of a text box while its field has the keyboard (QML's `activeFocus` border).

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Shell};
use iced::widget::text_input;
use iced::{Border, Color, Element, Event, Length, Rectangle, Size, Vector};

pub struct Ring<'a, M, T, R> {
    content: Element<'a, M, T, R>,
    color: Color,
    radius: f32,
}

pub fn ring<'a, M, T, R>(
    color: Color,
    radius: f32,
    content: impl Into<Element<'a, M, T, R>>,
) -> Ring<'a, M, T, R> {
    Ring { content: content.into(), color, radius }
}

fn focused<P: iced::advanced::text::Paragraph + 'static>(t: &Tree) -> bool {
    use iced::advanced::widget::tree::{State, Tag};
    let here = t.tag == Tag::of::<text_input::State<P>>()
        && matches!(&t.state, State::Some(s) if s.downcast_ref::<text_input::State<P>>().is_some_and(text_input::State::is_focused));
    here || t.children.iter().any(focused::<P>)
}

impl<M, T, R: iced::advanced::text::Renderer> Widget<M, T, R> for Ring<'_, M, T, R> {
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
        if focused::<R::Paragraph>(&tree.children[0]) {
            let border = Border { color: self.color, width: 1.0, radius: self.radius.into() };
            r.with_layer(layout.bounds(), |r| {
                r.fill_quad(
                    renderer::Quad { bounds: layout.bounds(), border, ..renderer::Quad::default() },
                    Color::TRANSPARENT,
                );
            });
        }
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

impl<'a, M: 'a, T: 'a, R: iced::advanced::text::Renderer + 'a> From<Ring<'a, M, T, R>>
    for Element<'a, M, T, R>
{
    fn from(p: Ring<'a, M, T, R>) -> Self {
        Element::new(p)
    }
}
