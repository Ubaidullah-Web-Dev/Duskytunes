//! A number that counts up to what it is.

use super::fade::along;
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self, paragraph::Plain, Paragraph as _, Renderer as _};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Shell};
use iced::alignment::Vertical;
use iced::{
    window, Color, Element, Event, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Theme,
};
use std::time::{Duration, Instant};

const RUN: Duration = Duration::from_millis(1100);

pub struct Tally {
    to: i64,
    size: f32,
    font: Font,
    color: Color,
}

pub fn tally(to: i64, size: f32, font: Font, color: Color) -> Tally {
    Tally { to, size, font, color }
}

/// `12,480`
pub fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::from(if n < 0 { "-" } else { "" });
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

struct State {
    from: i64,
    to: i64,
    since: Option<Instant>,
    shown: i64,
    wide: Plain<<Renderer as text::Renderer>::Paragraph>,
}

impl Tally {
    fn words<S>(&self, content: S, bounds: Size) -> text::Text<S, Font> {
        text::Text {
            content,
            bounds,
            size: Pixels(self.size),
            // Digits have nothing above or below them, so the line can be tight.
            line_height: text::LineHeight::Relative(1.0),
            font: self.font,
            align_x: text::Alignment::Default,
            align_y: Vertical::Top,
            shaping: text::Shaping::Advanced,
            wrapping: text::Wrapping::None,
        }
    }
}

impl<M> Widget<M, Theme, Renderer> for Tally {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State {
            from: 0,
            to: self.to,
            since: None,
            shown: 0,
            wide: Plain::default(),
        })
    }
    fn diff(&self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        if s.to != self.to {
            (s.from, s.to, s.since) = (s.shown, self.to, None);
        }
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    fn layout(&mut self, tree: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let s = tree.state.downcast_mut::<State>();
        // As wide as the end of the count, so nothing beside it moves.
        let end = grouped(self.to);
        s.wide.update(self.words(end.as_str(), Size::INFINITE));
        let size = Size::new(s.wide.raw().min_bounds().width + 2.0, self.size);
        layout::Node::new(limits.resolve(Length::Shrink, Length::Shrink, size))
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let s = tree.state.downcast_mut::<State>();
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return };
        if s.shown == s.to || !layout.bounds().intersects(viewport) {
            return;
        }
        let t = along(*s.since.get_or_insert(*now), *now, RUN);
        s.shown = s.from + ((s.to - s.from) as f64 * t as f64).round() as i64;
        if t >= 1.0 {
            s.shown = s.to;
        }
        shell.request_redraw();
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
        let b = layout.bounds();
        let shown = grouped(tree.state.downcast_ref::<State>().shown);
        let room = Size::new(b.width + self.size, b.height);
        r.fill_text(self.words(shown, room), Point::new(b.x, b.y), self.color, *viewport);
    }
}

impl<'a, M: 'a> From<Tally> for Element<'a, M> {
    fn from(t: Tally) -> Self {
        Element::new(t)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn thousands_stand_apart() {
        for (n, s) in [(0, "0"), (999, "999"), (1000, "1,000"), (1234567, "1,234,567")] {
            assert_eq!(super::grouped(n), s);
        }
    }
}
