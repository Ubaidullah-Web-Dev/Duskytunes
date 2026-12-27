//! What is dragged from side to side to set something. How it looks is in `slider`.

use super::fade::{Fade, QUICK};
use super::slider::{self, At, Inks};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Shell};
use iced::{window, Element, Event, Length, Rectangle, Renderer, Size, Theme};

pub struct Blade<'a, M> {
    max: f64,
    value: f64,
    moved: Box<dyn Fn(f64) -> M + 'a>,
    done: M,
    rest: f64,
    inks: Inks,
}

pub fn blade<'a, M>(
    max: f64,
    value: f64,
    moved: impl Fn(f64) -> M + 'a,
    done: M,
    inks: Inks,
) -> Blade<'a, M> {
    let max = max.max(0.001);
    let (value, moved) = (value.clamp(0.0, max), Box::new(moved));
    Blade { max, value, moved, done, rest: 0.0, inks }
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

fn value_at(x: f32, b: Rectangle, max: f64) -> f64 {
    let ends = slider::inset();
    ((x - b.x - ends) / (b.width - 2.0 * ends).max(1.0)).clamp(0.0, 1.0) as f64 * max
}

impl<M: Clone> Widget<M, Theme, Renderer> for Blade<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(slider::height()))
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Length::Fill, slider::height())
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
                if s.hot.step(s.over, *now, QUICK) || slider::waits() {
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
        let s = tree.state.downcast_ref::<State>();
        let of = |v: f64| (v / self.max) as f32;
        let rest = (self.rest > 0.0).then(|| of(self.rest));
        let at = At { at: of(self.value), rest, hot: s.hot.at, held: s.held };
        slider::paint(r, layout.bounds(), self.inks, at, false);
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
