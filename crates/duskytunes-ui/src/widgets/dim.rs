//! Something that cannot be used right now is shown paler.

use super::fade::{Fade, EASY};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Color, Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};

const PALE: f32 = 0.36;

pub struct Dim<'a, M> {
    content: Element<'a, M>,
    pale: bool,
    veil: Option<Color>,
}
pub fn dim<'a, M>(pale: bool, content: impl Into<Element<'a, M>>) -> Dim<'a, M> {
    Dim { content: content.into(), pale, veil: None }
}
impl<M> Dim<'_, M> {
    /// Covered with the colour of the ground. For what is drawn in several parts, which would show
    /// through each other.
    pub fn veil(mut self, ground: Color) -> Self {
        self.veil = Some(ground);
        self
    }
}

impl<M> Widget<M, Theme, Renderer> for Dim<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Fade>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Fade::resting(self.pale))
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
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
            if tree.state.downcast_mut::<Fade>().step(self.pale, *now, EASY) {
                shell.request_redraw();
            }
        }
        let (c, t) = (self.content.as_widget_mut(), &mut tree.children[0]);
        c.update(t, event, layout, cursor, r, clipboard, shell, viewport);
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
        let k = 1.0 - (1.0 - PALE) * tree.state.downcast_ref::<Fade>().at;
        let mut draw = || {
            let c = self.content.as_widget();
            c.draw(&tree.children[0], r, theme, style, layout, cursor, viewport);
        };
        if k >= 1.0 {
            draw();
        } else if let Some(c) = self.veil {
            draw();
            let b = layout.bounds();
            let ground = Color { a: 1.0 - k, ..c };
            r.with_layer(b, |r| {
                r.fill_quad(renderer::Quad { bounds: b, ..renderer::Quad::default() }, ground);
            });
        } else {
            iced_wgpu::fading::faded(k, draw);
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

impl<'a, M: 'a> From<Dim<'a, M>> for Element<'a, M> {
    fn from(d: Dim<'a, M>) -> Self {
        Element::new(d)
    }
}
