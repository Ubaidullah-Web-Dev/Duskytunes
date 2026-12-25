//! The timeline as the other interfaces draw it: a hair line, a wave, a row of blocks, a striped
//! tube, a stroke of the brush. How it is held and dragged is the same for all of them.

use super::fade::{Fade, QUICK};
use super::glide::Glide;
use super::scene::{scene, Kind};
use crate::app::Message;
use crate::theme::alpha;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Border, Color, Element, Event, Length, Rectangle, Renderer, Size, Theme};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rail {
    /// A line this thick; it grows a little under the pointer.
    Line(f32),
    /// Played, it waves.
    Wave,
    /// Blocks in a frame.
    Pixels,
    /// Slanted stripes in a tube.
    Stripes,
    /// Ink on a hair line, and a seal where it is.
    Brush,
    /// A round bar.
    Round(f32),
    /// A hair line, the played part heavy.
    Rule,
}

pub struct Seek<'a> {
    pub rail: Rail,
    pub max: f64,
    pub value: f64,
    /// How much of it passes in a second; 0 at rest.
    pub run: f64,
    pub height: f32,
    /// What is played, what is not, and the frame or the seal.
    pub inks: [Color; 3],
    pub moved: Box<dyn Fn(f64) -> Message + 'a>,
    pub done: Message,
}

#[derive(Default)]
struct State {
    held: bool,
    hot: Fade,
    over: bool,
    glide: Glide,
}

/// Each frame draws the whole window: as many as the eye follows, on fast displays too.
const FRAME: Duration = Duration::from_millis(12);

fn part(x: f32, b: Rectangle) -> f64 {
    ((x - b.x) / b.width.max(1.0)).clamp(0.0, 1.0) as f64
}

impl Widget<Message, Theme, Renderer> for Seek<'_> {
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
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let (s, b) = (tree.state.downcast_mut::<State>(), layout.bounds());
        let over = cursor.is_over(b);
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                s.held = true;
                if let Some(p) = cursor.position() {
                    shell.publish((self.moved)(part(p.x, b) * self.max));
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
                    shell.publish((self.moved)(part(p.x, b) * self.max));
                }
                shell.capture_event();
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                s.over = over || s.held;
                if s.hot.step(s.over, *now, QUICK) {
                    shell.request_redraw();
                }
                s.glide.step(self.value, self.run, self.max, s.held, *now);
                if !b.intersects(viewport) {
                    return;
                }
                // A wave always moves; a bar needs another frame once it has grown by a bit.
                let px = self.max / b.width.max(1.0) as f64;
                let waves = self.rail == Rail::Wave && s.glide.alive > 0.0;
                if waves || s.glide.off(self.run) > px * 0.3 {
                    shell.request_redraw_at(*now + FRAME);
                } else if self.run > 0.0 {
                    let next = Duration::from_secs_f64((px * 0.4 / self.run).clamp(0.012, 1.0));
                    shell.request_redraw_at(*now + next);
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
        viewport: &Rectangle,
    ) {
        let s = tree.state.downcast_ref::<State>();
        let (b, k) = (layout.bounds(), s.hot.at);
        if !b.intersects(viewport) {
            return;
        }
        let at = (s.glide.at / self.max.max(0.001)).clamp(0.0, 1.0) as f32;
        let [on, off, third] = self.inks;
        let bar = |r: &mut Renderer,
                   x: f32,
                   w: f32,
                   h: f32,
                   round: f32,
                   c: Color,
                   line: Option<(Color, f32)>| {
            let bounds =
                Rectangle { x: b.x + x, y: b.y + (b.height - h) / 2.0, width: w, height: h };
            let (color, width) = line.unwrap_or((Color::TRANSPARENT, 0.0));
            let border = Border { color, width, radius: round.into() };
            r.fill_quad(renderer::Quad { bounds, border, ..renderer::Quad::default() }, c);
        };
        let w = b.width * at;
        match self.rail {
            Rail::Line(thick) => {
                let h = thick + 2.0 * k;
                bar(r, 0.0, b.width, h, 0.0, off, None);
                bar(r, 0.0, w, h, 0.0, on, None);
            }
            Rail::Round(thick) => {
                let h = thick + 2.0 * k;
                bar(r, 0.0, b.width, h, h / 2.0, off, None);
                bar(r, 0.0, w.max(h), h, h / 2.0, on, None);
                if k > 0.0 {
                    let d = h + 6.0 * k;
                    bar(r, (w - d / 2.0).clamp(0.0, b.width - d), d, d, d / 2.0, on, None);
                }
            }
            Rail::Rule => {
                bar(r, 0.0, b.width, 1.0, 0.0, off, None);
                bar(r, 0.0, w, 5.0 + 2.0 * k, 0.0, on, None);
            }
            Rail::Pixels => {
                let edge = 4.0;
                let h = b.height.min(20.0);
                bar(r, 0.0, b.width, h, 0.0, alpha(third, 0.0), Some((third, edge)));
                let inside = b.width - 2.0 * edge;
                // Whole blocks only.
                let full = (inside * at / 8.0).round() * 8.0;
                bar(r, edge, full.min(inside), h - 2.0 * edge, 0.0, on, None);
                if k > 0.0 {
                    bar(r, edge + full.min(inside - 4.0), 4.0, h + 8.0, 0.0, alpha(third, k), None);
                }
            }
            Rail::Wave => {
                // Paused, or held by the pointer, it is a straight line.
                let p = [at, 5.0, (3.4 + k) * s.glide.alive, 0.0, s.glide.turn];
                scene(Kind::Wave, &p, &[on, off]).paint(r, b);
            }
            Rail::Stripes => {
                let h = b.height.min(28.0 + 4.0 * k);
                let area = Rectangle { y: b.y + (b.height - h) / 2.0, height: h, ..b };
                let line = (h * 0.15).max(3.0);
                let clear = Color::TRANSPARENT;
                scene(Kind::Stripes, &[at, line, 24.0], &[on, off, third, clear]).paint(r, area);
            }
            Rail::Brush => {
                bar(r, 0.0, b.width, 1.0, 0.0, alpha(off, 0.45), None);
                if w > 6.0 {
                    let area = Rectangle { width: w, ..b };
                    let thick = (b.height * 0.42).min(13.0);
                    scene(Kind::Stroke, &[1.0, thick, 2.0], &[off]).paint(r, area);
                }
                let d = 15.0 + 4.0 * k;
                bar(r, (w - d / 2.0).clamp(0.0, b.width - d), d, d, d / 2.0, on, None);
            }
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

impl<'a> From<Seek<'a>> for Element<'a, Message> {
    fn from(s: Seek<'a>) -> Self {
        Element::new(s)
    }
}
