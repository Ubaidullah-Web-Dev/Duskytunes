//! Comic lettering with an outline: the text is drawn many times in a ring, then once on top.

use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self, Paragraph as _, Renderer as _, Span};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer};
use iced::alignment::Vertical;
use iced::{Color, Element, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Theme};

pub struct Shout {
    words: String,
    size: f32,
    font: Font,
    tail: Option<Font>,
    leading: f32,
    fill: Color,
    line: Color,
    thick: f32,
    shadow: f32,
    align: text::Alignment,
    lines: Option<f32>,
    width: Length,
}

pub fn shout(words: impl Into<String>, size: f32, fill: Color, line: Color) -> Shout {
    Shout {
        words: whole(words.into()),
        size,
        font: crate::face::BANG,
        tail: None,
        leading: 0.92,
        fill,
        line,
        thick: (size * 0.045).max(2.0),
        shadow: 0.0,
        align: text::Alignment::Default,
        lines: None,
        width: Length::Shrink,
    }
}

/// Korean words stay in one piece at the end of a line, although a line may end between their letters.
fn whole(s: String) -> String {
    let hangul = |c: char| matches!(c as u32, 0xac00..=0xd7a3);
    if !s.chars().any(hangul) {
        return s;
    }
    let word = |w: &str| {
        // A very long one has to break somewhere.
        if w.chars().count() > 7 {
            return w.to_string();
        }
        let mut all = String::new();
        let mut last = ' ';
        for c in w.chars() {
            if hangul(last) && hangul(c) {
                all.push('\u{2060}');
            }
            all.push(c);
            last = c;
        }
        all
    };
    s.split_inclusive(' ').map(word).collect()
}

impl Shout {
    pub fn thick(mut self, px: f32) -> Self {
        self.thick = px;
        self
    }
    pub fn shadow(mut self, px: f32) -> Self {
        self.shadow = px;
        self
    }
    pub fn font(mut self, f: Font, leading: f32) -> Self {
        (self.font, self.leading) = (f, leading);
        self
    }
    pub fn tail(mut self, f: Font) -> Self {
        self.tail = Some(f);
        self
    }
    pub fn center(mut self) -> Self {
        self.align = text::Alignment::Center;
        self
    }
    pub fn within(mut self, lines: f32) -> Self {
        self.lines = Some(lines);
        self.width = Length::Fill;
        self
    }
    pub fn fill(mut self) -> Self {
        self.width = Length::Fill;
        self
    }
}

/// What else decides how the words are set.
type Look = (Font, Option<Font>, Option<u32>, bool);

#[derive(Default)]
struct State {
    para: <Renderer as text::Renderer>::Paragraph,
    size: f32,
    key: (String, [u32; 3], Look),
}

fn ring(thick: f32) -> impl Iterator<Item = (f32, f32)> {
    let n = if thick <= 0.0 {
        1
    } else if thick > 3.0 {
        16
    } else {
        8
    };
    let inner = (thick > 5.0).then_some(thick * 0.5);
    [Some(thick), inner].into_iter().flatten().flat_map(move |r| {
        (0..n).map(move |i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            (a.cos() * r, a.sin() * r)
        })
    })
}

impl<M> Widget<M, Theme, Renderer> for Shout {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn size(&self) -> Size<Length> {
        Size::new(self.width, Length::Shrink)
    }
    fn layout(&mut self, tree: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let s = tree.state.downcast_mut::<State>();
        let edge = self.thick + self.shadow;
        let room = (limits.max().width - 2.0 * edge).max(20.0);
        let centred = self.align == text::Alignment::Center;
        let look = (self.font, self.tail, self.lines.map(f32::to_bits), centred);
        let sizes = [room, self.size, self.leading].map(f32::to_bits);
        let key = (self.words.clone(), sizes, look);
        if s.key != key || s.size == 0.0 {
            // A single centred line from right to left would be set outside its box.
            let from_right = self
                .words
                .chars()
                .any(|c| matches!(u32::from(c), 0x0590..=0x08ff | 0xfb1d..=0xfefc));
            let mut size = self.size;
            loop {
                let bounds = Size::new(
                    if self.width == Length::Fill { room } else { f32::INFINITY },
                    f32::INFINITY,
                );
                let cut = match self.tail {
                    Some(_) => self.words.trim_end().rfind(' ').map_or(self.words.len(), |i| i + 1),
                    None => self.words.len(),
                };
                let (head, last) = self.words.split_at(cut);
                let spans: [Span<'_, (), Font>; 2] =
                    [Span::new(head), Span::new(last).font_maybe(self.tail)];
                s.para = <Renderer as text::Renderer>::Paragraph::with_spans(text::Text {
                    content: &spans[..if last.is_empty() { 1 } else { 2 }],
                    bounds,
                    size: Pixels(size),
                    line_height: text::LineHeight::Relative(self.leading),
                    font: self.font,
                    align_x: if from_right { text::Alignment::Default } else { self.align },
                    align_y: Vertical::Top,
                    shaping: text::Shaping::Advanced,
                    wrapping: text::Wrapping::Word,
                });
                let b = s.para.min_bounds();
                let most = self.lines.unwrap_or(f32::INFINITY) * size * self.leading + 1.0;
                if (b.height <= most && b.width <= bounds.width + 1.0) || size <= 14.0 {
                    break;
                }
                size *= 0.92;
            }
            (s.size, s.key) = (size, key);
        }
        let b = s.para.min_bounds();
        let size = Size::new(b.width + 2.0 * edge, b.height + 2.0 * edge);
        layout::Node::new(limits.resolve(self.width, Length::Shrink, size))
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
        let b = layout.bounds();
        let Some(clip) = b.expand(self.size * 0.2).intersection(viewport) else { return };
        let edge = self.thick + self.shadow;
        let x = match self.align {
            text::Alignment::Center => b.x + (b.width - s.para.min_bounds().width) / 2.0,
            _ => b.x + self.thick,
        };
        let at = Point::new(x, b.y + edge - self.shadow * 0.5);
        let k = (s.size / self.size).max(0.4);
        let mut put = |dx: f32, dy: f32, c: Color| {
            r.fill_paragraph(&s.para, Point::new(at.x + dx, at.y + dy), c, clip);
        };
        if self.shadow > 0.0 {
            let d = self.shadow * k;
            ring(self.thick * k).for_each(|(x, y)| put(x + d, y + d, self.line));
        }
        if self.thick > 0.0 {
            ring(self.thick * k).for_each(|(x, y)| put(x, y, self.line));
        }
        put(0.0, 0.0, self.fill);
    }
}

impl<'a, M: 'a> From<Shout> for Element<'a, M> {
    fn from(s: Shout) -> Self {
        Element::new(s)
    }
}
