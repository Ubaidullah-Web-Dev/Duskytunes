//! The timeline: the whole song cut into stone as a row of strokes. What has been played is inked
//! in the accent, the strokes at the edge of now move with the sound, and those under the pointer
//! rise and say when they are and what is sung there.
//!
//! It asks for frames only while the pointer brings it up; the sound moves it when a visualizer on
//! the same page has the window redrawn anyway.

use super::fade::{Fade, QUICK};
use crate::theme::{self, alpha, mix};
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self, paragraph::Plain, Renderer as _};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{
    window, Border, Color, Element, Event, Length, Pixels, Point, Rectangle, Renderer, Size, Theme,
};
use std::cell::RefCell;
use std::sync::Arc;

type Para = Plain<<Renderer as text::Renderer>::Paragraph>;

pub struct Inks {
    pub played: Color,
    pub ink: Color,
    pub rest: Color,
    pub paper: Color,
    pub line: Color,
}

pub struct Frieze<'a, M> {
    pub max: f64,
    pub value: f64,
    pub shape: Arc<Vec<f32>>,
    pub height: f32,
    /// From one stroke to the next.
    pub pitch: f32,
    pub inks: Inks,
    /// The strokes are mirrored in the ground they stand on.
    pub mirror: bool,
    pub moved: Box<dyn Fn(f64) -> M + 'a>,
    pub done: M,
    /// What to say about a moment of the song.
    pub tell: Box<dyn Fn(f64) -> (String, Option<String>) + 'a>,
}

#[derive(Default)]
struct State {
    held: bool,
    hot: Fade,
    over: bool,
    at: f32,
    /// What the tag says. The renderer reads a text after it was drawn, so somebody has to keep it.
    tag: RefCell<Option<Tag>>,
}

struct Tag {
    said: (String, Option<String>),
    when: Para,
    sung: Option<Para>,
}

fn value_at(x: f32, b: Rectangle, max: f64) -> f64 {
    ((x - b.x) / b.width.max(1.0)).clamp(0.0, 1.0) as f64 * max
}

/// The shape at `t`, 0 to 1 along the song, with the parts on either side let in.
fn height_at(shape: &[f32], t: f32) -> f32 {
    if shape.is_empty() {
        return 0.3;
    }
    let p = (t * shape.len() as f32 - 0.5).clamp(0.0, (shape.len() - 1) as f32);
    let i = p as usize;
    let next = shape[(i + 1).min(shape.len() - 1)];
    shape[i] + (next - shape[i]) * (p - i as f32)
}

/// As much of `s` as fits, with an ellipsis for the rest.
fn cut(s: &str, size: f32, font: iced::Font, most: f32) -> Para {
    let mut p = words(s, size, font);
    let mut n = s.chars().count();
    while p.min_width() > most && n > 1 {
        // Close to it at once, then letter by letter.
        n = ((n as f32 * most / p.min_width()) as usize).clamp(1, n - 1);
        let some: String = s.chars().take(n).collect();
        p = words(&format!("{}\u{2026}", some.trim_end()), size, font);
    }
    p
}

fn words(s: &str, size: f32, font: iced::Font) -> Para {
    Para::new(text::Text {
        content: s.to_string(),
        bounds: Size::INFINITE,
        size: Pixels(size),
        line_height: text::LineHeight::Relative(1.25),
        font,
        align_x: text::Alignment::Left,
        align_y: iced::alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    })
}

impl<M: Clone> Widget<M, Theme, Renderer> for Frieze<'_, M> {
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
                    s.at = p.x;
                    shell.publish((self.moved)(value_at(p.x, b, self.max)));
                }
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if s.held => {
                s.held = false;
                shell.publish(self.done.clone());
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if s.held || over => {
                if let Some(p) = cursor.land().position() {
                    s.at = p.x;
                    if s.held {
                        shell.publish((self.moved)(value_at(p.x, b, self.max)));
                        shell.capture_event();
                    }
                    shell.request_redraw();
                }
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
        let (b, s) = (layout.bounds(), tree.state.downcast_ref::<State>());
        let k = s.hot.at;
        let n = (b.width / self.pitch) as usize;
        if n < 2 {
            return;
        }
        let pitch = b.width / n as f32;
        let wide = (pitch * 0.58).max(1.5);
        let mut slab = |x: f32, y: f32, w: f32, h: f32, c: Color| {
            let bounds = Rectangle { x, y, width: w, height: h };
            r.fill_quad(renderer::Quad { bounds, ..renderer::Quad::default() }, c);
        };
        let i = &self.inks;
        // Mirrored, the ground lies at two thirds; otherwise the strokes grow both ways.
        let (up, down) = if self.mirror { (0.7, 0.26) } else { (0.5, 0.5) };
        let ground = b.y + b.height * if self.mirror { 0.71 } else { 0.5 };
        let now = (self.value / self.max) as f32 * n as f32;
        let sound = crate::ui::viz::levels();
        for j in 0..n {
            let mid = j as f32 + 0.5;
            let mut v = height_at(&self.shape, mid / n as f32);
            // The strokes just played carry the sound, the lowest notes nearest to now.
            let behind = now - mid;
            if (0.0..14.0).contains(&behind) && !sound.is_empty() {
                let band = (behind as usize * sound.len() / 14).min(sound.len() - 1);
                let near = 1.0 - behind / 14.0;
                v = v.max(v + (sound[band] * 1.25 - v) * near).min(1.0);
            }
            let x = b.x + j as f32 * pitch + (pitch - wide) / 2.0;
            // Under the pointer they rise.
            let far = (x + wide / 2.0 - s.at) / (pitch * 5.0);
            let lens = k * (-far * far).exp();
            v = (v + (1.0 - v) * 0.45 * lens).clamp(0.05, 1.0);
            let lit = (now - j as f32).clamp(0.0, 1.0);
            let age = (behind / n as f32 * 3.0).clamp(0.0, 1.0);
            let done = mix(mix(i.played, i.ink, 0.25), i.played, age);
            let rest = mix(i.rest, alpha(i.ink, 0.6), lens * 0.8);
            let (high, low) = (b.height * up * v, b.height * down * v);
            let mut part = |x: f32, w: f32, c: Color| {
                if w < 0.25 {
                    return;
                }
                if self.mirror {
                    slab(x, ground - high, w, high, c);
                    slab(x, ground + 2.0, w, low, alpha(c, c.a * 0.3));
                } else {
                    slab(x, ground - high, w, high + low, c);
                }
            };
            part(x, wide * lit, done);
            part(x + wide * lit, wide * (1.0 - lit), rest);
        }
        // Now: a chisel's edge through the whole height.
        let edge = |x: f32| (x - 1.0).clamp(b.x, b.x + b.width - 2.0);
        let x = edge(b.x + now * pitch);
        slab(x, b.y, 2.0, b.height, i.ink);
        slab(x - 2.0, b.y, 6.0, 2.0, i.ink);
        if k <= 0.01 {
            return;
        }
        let at = s.at.clamp(b.x, b.x + b.width);
        slab(edge(at), b.y, 1.0, b.height, alpha(i.ink, 0.5 * k));

        let said = (self.tell)(value_at(at, b, self.max));
        let mut tag = s.tag.borrow_mut();
        if tag.as_ref().is_none_or(|t| t.said != said) {
            let when = words(&said.0, theme::fs::SM, theme::MONO_BOLD);
            let sung = said.1.as_deref().map(|t| cut(t, theme::fs::SM, theme::UI, 320.0));
            *tag = Some(Tag { said, when, sung });
        }
        let Some(Tag { when, sung, .. }) = &*tag else { return };
        let (tw, th) = (when.min_width(), when.min_height());
        let sw = sung.as_ref().map_or(0.0, |p| p.min_width() + 10.0);
        let (w, h) = (tw + sw + 20.0, th + 10.0);
        let left = (at - w / 2.0).min(b.x + b.width - w).max(b.x);
        let tag = Rectangle { x: left, y: b.y - h - 8.0 + 4.0 * (1.0 - k), width: w, height: h };
        r.with_layer(tag.expand(1.0), |r| {
            let border =
                Border { radius: (-6.0).into(), width: 1.0, color: alpha(i.line, i.line.a * k) };
            let quad = renderer::Quad { bounds: tag, border, ..renderer::Quad::default() };
            r.fill_quad(quad, alpha(i.paper, k));
            let y = tag.y + 5.0;
            r.fill_paragraph(when.raw(), Point::new(tag.x + 10.0, y), alpha(i.played, k), tag);
            if let Some(p) = sung {
                let clip = Rectangle { width: tag.width - 8.0, ..tag };
                let at = Point::new(tag.x + tw + 20.0, y);
                r.fill_paragraph(p.raw(), at, alpha(i.ink, k), clip);
            }
        });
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

impl<'a, M: Clone + 'a> From<Frieze<'a, M>> for Element<'a, M> {
    fn from(f: Frieze<'a, M>) -> Self {
        Element::new(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_shape_is_read_smoothly_and_never_past_its_ends() {
        let s = [0.0, 1.0];
        assert_eq!((height_at(&s, 0.0), height_at(&s, 0.5), height_at(&s, 1.0)), (0.0, 0.5, 1.0));
        assert_eq!(height_at(&[], 0.5), 0.3);
        let b = Rectangle { x: 100.0, y: 0.0, width: 200.0, height: 20.0 };
        assert_eq!((value_at(200.0, b, 60.0), value_at(900.0, b, 60.0)), (30.0, 60.0));
    }
}
