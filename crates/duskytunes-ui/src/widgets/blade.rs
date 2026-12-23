//! The seek and volume bar: a flat strip whose filled part ends in a slant, like a chisel. It
//! thickens under the pointer and shows where it would be caught.

use super::fade::{Fade, QUICK};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::border::Radius;
use iced::{window, Border, Color, Element, Event, Length, Rectangle, Renderer, Size, Theme};

pub struct Blade<'a, M> {
    max: f64,
    value: f64,
    moved: Box<dyn Fn(f64) -> M + 'a>,
    done: M,
    /// Where the filled part begins: at the start, or for a value that goes both ways at its rest.
    rest: f64,
    thick: f32,
    height: f32,
    fill: Color,
    rail: Color,
    grip: Color,
}

pub fn blade<'a, M>(
    max: f64,
    value: f64,
    moved: impl Fn(f64) -> M + 'a,
    done: M,
    (fill, rail, grip): (Color, Color, Color),
) -> Blade<'a, M> {
    let max = max.max(0.001);
    let (value, moved) = (value.clamp(0.0, max), Box::new(moved));
    Blade { max, value, moved, done, rest: 0.0, thick: 4.0, height: 20.0, fill, rail, grip }
}

impl<M> Blade<'_, M> {
    pub fn rest(mut self, at: f64) -> Self {
        self.rest = at.clamp(0.0, self.max);
        self
    }
}

#[derive(Default)]
struct State {
    held: bool,
    hot: Fade,
    over: bool,
}

/// The value under `x`.
fn value_at(x: f32, b: Rectangle, max: f64) -> f64 {
    ((x - b.x) / b.width.max(1.0)).clamp(0.0, 1.0) as f64 * max
}

impl<M: Clone> Widget<M, Theme, Renderer> for Blade<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(self.height))
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Length::Fill, self.height)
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
        let (s, b) = (tree.state.downcast_mut::<State>(), layout.bounds());
        let over = cursor.is_over(b);
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                s.held = true;
                if let Some(p) = cursor.position() {
                    shell.publish((self.moved)(value_at(p.x, b, self.max)));
                }
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if s.held => {
                s.held = false;
                shell.publish(self.done.clone());
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if s.held => {
                if let Some(p) = cursor.land().position() {
                    shell.publish((self.moved)(value_at(p.x, b, self.max)));
                }
                shell.capture_event();
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                s.over = over || s.held;
                if s.hot.step(s.over, *now, QUICK) {
                    shell.request_redraw();
                }
            }
            _ => {}
        }
        if (over || s.held) != s.over {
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
        let (b, k) = (layout.bounds(), tree.state.downcast_ref::<State>().hot.at);
        let h = self.thick + 3.0 * k;
        let y = b.y + (b.height - h) / 2.0;
        let mut strip = |x: f32, y: f32, w: f32, h: f32, radius: Radius, c: Color| {
            let bounds = Rectangle { x, y, width: w, height: h };
            let border = Border { radius, ..Border::default() };
            r.fill_quad(renderer::Quad { bounds, border, ..renderer::Quad::default() }, c);
        };
        strip(b.x, y, b.width, h, 0.0.into(), self.rail);
        let w = b.width * (self.value / self.max) as f32;
        let from = b.width * (self.rest / self.max) as f32;
        if from > 0.0 {
            // A notch where it rests, and the blade from there to either side.
            strip(b.x + from - 1.0, y - 2.0, 2.0, h + 4.0, 0.0.into(), self.fill);
            let (x, wide) = (from.min(w), (w - from).abs());
            if wide >= 1.0 {
                let tip = -h.min(wide);
                let slant = if w > from {
                    Radius { bottom_right: tip, ..Radius::default() }
                } else {
                    Radius { bottom_left: tip, ..Radius::default() }
                };
                strip(b.x + x, y, wide, h, slant, self.fill);
            }
        } else if w >= 1.0 {
            let slant = Radius { bottom_right: -h.min(w), ..Radius::default() };
            strip(b.x, y, w, h, slant, self.fill);
        }
        if k > 0.0 {
            let tall = h + 9.0 * k;
            let x = (b.x + w - 1.5).min(b.x + b.width - 3.0).max(b.x);
            let c = Color { a: self.grip.a * k, ..self.grip };
            strip(x, b.y + (b.height - tall) / 2.0, 3.0, tall, 0.0.into(), c);
        }
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        if tree.state.downcast_ref::<State>().held || cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}

impl<'a, M: Clone + 'a> From<Blade<'a, M>> for Element<'a, M> {
    fn from(b: Blade<'a, M>) -> Self {
        Element::new(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_point_on_the_bar_is_a_moment_in_the_song() {
        let b = Rectangle { x: 100.0, y: 0.0, width: 200.0, height: 20.0 };
        assert_eq!(value_at(200.0, b, 60.0), 30.0);
        assert_eq!((value_at(0.0, b, 60.0), value_at(900.0, b, 60.0)), (0.0, 60.0));
    }
}
