//! On or off. The knob slides over, stretching on its way, while the ground takes the colour.

use super::fade::Fade;
use crate::theme::mix;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Border, Color, Element, Event, Length, Rectangle, Renderer, Size, Theme};
use std::time::Duration;

const SLIDE: Duration = Duration::from_millis(230);
const W: f32 = 46.0;
const H: f32 = 26.0;
const KNOB: f32 = 18.0;

/// The ground, its line and the knob.
#[derive(Clone, Copy)]
pub struct Look {
    pub ground: Color,
    pub line: Color,
    pub knob: Color,
}

pub struct Switch<M> {
    pub on: bool,
    pub off_look: Look,
    pub on_look: Look,
    pub radius: f32,
    pub msg: M,
}

struct State {
    slide: Fade,
    hot: Fade,
    over: bool,
    pressed: bool,
}

impl<M: Clone> Widget<M, Theme, Renderer> for Switch<M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        // As it is when the page opens; only a change moves.
        tree::State::new(State {
            slide: Fade::resting(self.on),
            hot: Fade::default(),
            over: false,
            pressed: false,
        })
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(W), Length::Fixed(H))
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::new(W, H))
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        let s = tree.state.downcast_mut::<State>();
        let over = cursor.is_over(layout.bounds());
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                s.pressed = true;
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if s.pressed => {
                s.pressed = false;
                if over {
                    shell.publish(self.msg.clone());
                    shell.capture_event();
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                s.over = over;
                let moving = s.slide.step(self.on, *now, SLIDE);
                if s.hot.step(over, *now, super::fade::QUICK) || moving {
                    shell.request_redraw();
                }
            }
            _ => {}
        }
        if over != s.over {
            shell.request_redraw();
        }
    }
    fn draw(
        &self,
        tree: &Tree,
        r: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let (b, s) = (layout.bounds(), tree.state.downcast_ref::<State>());
        let k = s.slide.at;
        let (a, z) = (self.off_look, self.on_look);
        let line = mix(mix(a.line, z.line, k), z.line, s.hot.at * 0.5);
        let border = Border { color: line, width: 1.0, radius: self.radius.into() };
        let q = renderer::Quad { bounds: b, border, ..renderer::Quad::default() };
        r.fill_quad(q, mix(a.ground, z.ground, k));
        // Halfway it is longest and lowest.
        let mid = 1.0 - (2.0 * k - 1.0).powi(2);
        let (w, h) = (KNOB + 9.0 * mid, KNOB - 4.0 * mid);
        let room = W - 8.0 - w;
        let bounds =
            Rectangle { x: b.x + 4.0 + room * k, y: b.y + (H - h) / 2.0, width: w, height: h };
        let border = Border { radius: (-6.0).into(), ..Border::default() };
        let q = renderer::Quad { bounds, border, ..renderer::Quad::default() };
        r.fill_quad(q, mix(a.knob, z.knob, k));
    }
    fn mouse_interaction(
        &self,
        _: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}

impl<'a, M: Clone + 'a> From<Switch<M>> for Element<'a, M> {
    fn from(s: Switch<M>) -> Self {
        Element::new(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_only_moves_when_it_changes() {
        let t = std::time::Instant::now();
        let mut f = Fade::resting(true);
        assert!(!f.step(true, t, SLIDE) && f.at == 1.0);
        assert!(f.step(false, t, SLIDE));
        assert!(!f.step(false, t + SLIDE, SLIDE) && f.at == 0.0);
    }
}
