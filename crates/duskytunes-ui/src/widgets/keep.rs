//! A text field that leaves shortcuts with Ctrl or Alt alone. By itself it types the "2" of Ctrl+2.

use crate::keys::{even_typing, for_the_field};
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::Paragraph as _;
use iced::advanced::widget::{tree::Tag, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, text, Clipboard, Shell};
use iced::widget::TextInput;
use iced::{Element, Event, Font, Length, Pixels, Rectangle, Renderer, Size, Theme, Vector};

type Paragraph = <Renderer as text::Renderer>::Paragraph;
type Field = iced::widget::text_input::State<Paragraph>;

/// The smallest a long text may get, of the size it should have.
const LEAST: f32 = 0.36;

struct Keep<'a, M> {
    field: TextInput<'a, M, Theme, Renderer>,
    /// The longer of what is typed and what is asked, to see whether it has room.
    words: String,
    font: Font,
    size: f32,
}

/// `size`: how large the text is when it has room. A long one gets smaller.
pub fn keep<'a, M: Clone + 'a>(
    field: TextInput<'a, M, Theme, Renderer>,
    words: &str,
    font: Font,
    size: f32,
) -> Element<'a, M> {
    // The line stays as high as it is, so nothing below moves.
    let field = field.font(font).size(size).line_height(Pixels((size * 1.3).round()));
    Element::new(Keep { field, words: words.to_string(), font, size })
}

/// How large words may be to have room.
fn fitting(words: &str, font: Font, size: f32, room: f32) -> f32 {
    if words.is_empty() || !room.is_finite() {
        return size;
    }
    let p = Paragraph::with_text(text::Text {
        content: words,
        bounds: Size::INFINITE,
        size: Pixels(size),
        line_height: text::LineHeight::default(),
        font,
        align_x: text::Alignment::Default,
        align_y: iced::alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    });
    // The cursor stands behind the last letter.
    let need = p.min_width() + 4.0;
    if need <= room {
        size
    } else {
        (size * room / need).max(size * LEAST).min(size)
    }
}

impl<M: Clone> Widget<M, Theme, Renderer> for Keep<'_, M> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.field as &dyn Widget<M, Theme, Renderer>)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.field as &dyn Widget<M, Theme, Renderer>]);
    }
    fn size(&self) -> Size<Length> {
        Widget::<M, Theme, Renderer>::size(&self.field)
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        let size = fitting(&self.words, self.font, self.size, limits.max().width);
        if size < self.size {
            let field = std::mem::replace(&mut self.field, iced::widget::text_input("", ""));
            self.field = field.size(size);
        }
        Widget::<M, Theme, Renderer>::layout(&mut self.field, &mut tree.children[0], r, limits)
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        r: &Renderer,
        op: &mut dyn Operation,
    ) {
        Widget::<M, Theme, Renderer>::operate(
            &mut self.field,
            &mut tree.children[0],
            layout,
            r,
            op,
        );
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
        Widget::<M, Theme, Renderer>::update(
            &mut self.field,
            tree,
            event,
            layout,
            cursor,
            r,
            clipboard,
            shell,
            viewport,
        );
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
        Widget::<M, Theme, Renderer>::mouse_interaction(
            &self.field,
            &tree.children[0],
            layout,
            cursor,
            viewport,
            r,
        )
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
        Widget::<M, Theme, Renderer>::draw(
            &self.field,
            &tree.children[0],
            r,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        r: &Renderer,
        viewport: &Rectangle,
        by: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        Widget::<M, Theme, Renderer>::overlay(
            &mut self.field,
            &mut tree.children[0],
            layout,
            r,
            viewport,
            by,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_words_get_smaller_until_they_fit() {
        let f = Font::DEFAULT;
        assert_eq!(fitting("", f, 80.0, 100.0), 80.0);
        assert_eq!(fitting("abc", f, 80.0, 2000.0), 80.0);
        let long = "summertime sadness and then some";
        let some = fitting(long, f, 80.0, 1000.0);
        assert!(some < 80.0 && some > 80.0 * LEAST);
        assert_eq!(fitting(&long.repeat(9), f, 80.0, 1000.0), 80.0 * LEAST);
    }
}
