//! A sideways-scrolling shelf that is asleep while it is far off the page. A scrollable does not tell
//! what is inside it that it is itself scrolled away, so every cover on every shelf would load, and
//! load again when let go.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Shell};
use iced::{window, Element, Event, Length, Rectangle, Size, Vector};

/// How far off the page a shelf wakes, so its covers are there when it scrolls in.
const AHEAD: f32 = 200.0;

pub struct Near<'a, M, T, R> {
    content: Element<'a, M, T, R>,
}

pub fn near<'a, M, T, R>(content: impl Into<Element<'a, M, T, R>>) -> Near<'a, M, T, R> {
    Near { content: content.into() }
}

fn close(bounds: &Rectangle, page: &Rectangle) -> bool {
    bounds.y <= page.y + page.height + AHEAD && bounds.y + bounds.height >= page.y - AHEAD
}

impl<M, T, R: iced::advanced::Renderer> Widget<M, T, R> for Near<'_, M, T, R> {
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
        let frame = matches!(event, Event::Window(window::Event::RedrawRequested(_)));
        if frame && !close(&layout.bounds(), viewport) {
            return;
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

impl<'a, M: 'a, T: 'a, R: iced::advanced::Renderer + 'a> From<Near<'a, M, T, R>>
    for Element<'a, M, T, R>
{
    fn from(p: Near<'a, M, T, R>) -> Self {
        Element::new(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_shelf_wakes_just_before_it_scrolls_in() {
        let page = Rectangle { x: 0.0, y: 1000.0, width: 800.0, height: 600.0 };
        let shelf = |y| Rectangle { x: 0.0, y, width: 800.0, height: 240.0 };
        assert!(close(&shelf(1100.0), &page) && close(&shelf(1790.0), &page));
        assert!(!close(&shelf(1810.0), &page) && !close(&shelf(500.0), &page));
        assert!(close(&shelf(600.0), &page));
    }
}
