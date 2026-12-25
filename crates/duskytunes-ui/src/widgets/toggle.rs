//! Play and pause as one shape: the triangle parts into the two bars and closes again.

use super::fade::Fade;
use super::scene::{scene, Kind};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Shell};
use iced::{window, Element, Event, Length, Rectangle, Renderer, Size, Theme};
use std::time::Duration;

const TURN: Duration = Duration::from_millis(260);

pub struct Toggle {
    pause: bool,
    size: f32,
}
/// The bars when `pause`, the triangle otherwise, in the colour of the words around it.
pub fn toggle(pause: bool, size: f32) -> Toggle {
    Toggle { pause, size }
}

impl<M> Widget<M, Theme, Renderer> for Toggle {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Fade>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Fade::resting(self.pause))
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.size), Length::Fixed(self.size))
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::new(self.size, self.size))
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
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            if tree.state.downcast_mut::<Fade>().step(self.pause, *now, TURN) {
                shell.request_redraw();
            }
        }
    }
    fn draw(
        &self,
        tree: &Tree,
        r: &mut Renderer,
        _: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let k = tree.state.downcast_ref::<Fade>().at;
        let b = layout.bounds();
        if b.intersects(viewport) {
            let b = Rectangle { x: b.x.round(), y: b.y.round(), ..b };
            scene(Kind::Toggle, &[k], &[style.text_color]).paint(r, b);
        }
    }
}

impl<'a, M: 'a> From<Toggle> for Element<'a, M> {
    fn from(t: Toggle) -> Self {
        Element::new(t)
    }
}
