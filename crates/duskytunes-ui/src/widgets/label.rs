//! `Label`: one line of text that ends in "…" when it does not fit (QML's `elide:
//! Text.ElideRight`), with optional letter spacing (QML's `font.letterSpacing`), which iced's own
//! text widget offers neither of.
//!
//! Letter spacing is drawn glyph-cluster by cluster: each character is its own paragraph laid out
//! at its natural advance plus the spacing. It is only used on the short tracked mono labels
//! ("NOW PLAYING", "DISCOVER"), so the cost is a handful of paragraphs.

use iced::advanced::layout::{self, Layout};
use iced::advanced::mouse;
use iced::advanced::renderer;
use iced::advanced::text::{self, paragraph::Plain, Paragraph};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::alignment::Vertical;
use iced::{Color, Element, Font, Length, Pixels, Point, Rectangle, Size};

pub struct Label {
    content: String,
    size: f32,
    font: Font,
    /// `None`: the surrounding text colour (a button's hover state, say).
    color: Option<Color>,
    spacing: f32,
    width: Length,
    align_right: bool,
    center: bool,
    line_height: f32,
}

pub fn label(content: impl Into<String>) -> Label {
    Label {
        content: content.into(),
        size: 13.0,
        font: crate::theme::ui(),
        color: None,
        spacing: 0.0,
        width: Length::Shrink,
        align_right: false,
        center: false,
        line_height: crate::theme::natural_line(crate::theme::ui()),
    }
}

impl Label {
    pub fn size(mut self, s: f32) -> Self {
        self.size = s;
        self
    }
    pub fn font(mut self, f: Font) -> Self {
        self.font = f;
        self.line_height = crate::theme::natural_line(f);
        self
    }
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
    /// Extra px between characters (QML letterSpacing).
    pub fn tracking(mut self, px: f32) -> Self {
        self.spacing = px;
        self
    }
    pub fn width(mut self, w: impl Into<Length>) -> Self {
        self.width = w.into();
        self
    }
    pub fn fill(self) -> Self {
        self.width(Length::Fill)
    }
    pub fn align_right(mut self) -> Self {
        self.align_right = true;
        self
    }
    pub fn center(mut self) -> Self {
        self.center = true;
        self
    }
    pub fn line_height(mut self, lh: f32) -> Self {
        self.line_height = lh;
        self
    }
}

struct State<P: Paragraph> {
    /// The whole line, or one paragraph per character when tracked.
    parts: Vec<Plain<P>>,
    /// x offset of each part.
    xs: Vec<f32>,
    width: f32,
    key: (String, u32, u32, u32),
    font: Option<Font>,
}

impl<P: Paragraph> Default for State<P> {
    fn default() -> Self {
        Self {
            parts: Vec::new(),
            xs: Vec::new(),
            width: 0.0,
            key: (String::new(), 0, 0, 0),
            font: None,
        }
    }
}

fn spec<'a, F: Copy>(content: &'a str, size: f32, font: F, lh: f32) -> text::Text<&'a str, F> {
    text::Text {
        content,
        bounds: Size::INFINITE,
        size: Pixels(size),
        line_height: text::LineHeight::Relative(lh),
        font,
        align_x: text::Alignment::Left,
        align_y: Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    }
}

impl<Message, Theme, R> Widget<Message, Theme, R> for Label
where
    R: text::Renderer<Font = Font>,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State<R::Paragraph>>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::<R::Paragraph>::default())
    }
    fn size(&self) -> Size<Length> {
        Size { width: self.width, height: Length::Shrink }
    }

    fn layout(&mut self, tree: &mut Tree, _renderer: &R, limits: &layout::Limits) -> layout::Node {
        let st = tree.state.downcast_mut::<State<R::Paragraph>>();
        // A fixed width bounds the text too, not only the space around it.
        let max_w = limits.width(self.width).max().width;
        let key =
            (self.content.clone(), self.size.to_bits(), max_w.to_bits(), self.spacing.to_bits());
        if st.key != key || st.font != Some(self.font) || st.parts.is_empty() {
            st.key = key;
            st.font = Some(self.font);
            let one = |s: &str| {
                Plain::<R::Paragraph>::new(
                    spec(s, self.size, self.font, self.line_height).to_owned_text(),
                )
            };
            if self.spacing <= 0.0 {
                let mut p = one(&self.content);
                if p.min_width() > max_w + 0.5 {
                    // Binary search the longest prefix that fits with an ellipsis.
                    let chars: Vec<(usize, char)> = self.content.char_indices().collect();
                    let (mut lo, mut hi) = (0usize, chars.len());
                    while lo < hi {
                        let mid = (lo + hi + 1) / 2;
                        let cut = chars.get(mid).map(|c| c.0).unwrap_or(self.content.len());
                        let probe = format!("{}…", self.content[..cut].trim_end());
                        if one(&probe).min_width() <= max_w {
                            lo = mid;
                        } else {
                            hi = mid - 1;
                        }
                    }
                    let cut = chars.get(lo).map(|c| c.0).unwrap_or(self.content.len());
                    p = one(&format!("{}…", self.content[..cut].trim_end()));
                }
                st.width = p.min_width();
                st.parts = vec![p];
                st.xs = vec![0.0];
            } else {
                st.parts.clear();
                st.xs.clear();
                let mut x = 0.0;
                let mut cut = false;
                for ch in self.content.chars() {
                    let p = one(&ch.to_string());
                    let w = p.min_width();
                    if x + w > max_w + 0.5 {
                        cut = true;
                        break;
                    }
                    st.xs.push(x);
                    x += w + self.spacing;
                    st.parts.push(p);
                }
                if cut {
                    let dots = one("…");
                    while x + dots.min_width() > max_w + 0.5 && !st.parts.is_empty() {
                        st.parts.pop();
                        x = st.xs.pop().unwrap_or(0.0);
                    }
                    st.xs.push(x);
                    x += dots.min_width() + self.spacing;
                    st.parts.push(dots);
                }
                st.width = (x - self.spacing).max(0.0);
            }
        }
        let h = (self.size * self.line_height).ceil();
        let w = match self.width {
            Length::Shrink => st.width.min(max_w),
            _ => max_w,
        };
        layout::Node::new(limits.resolve(self.width, Length::Shrink, Size::new(w, h)))
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut R,
        _theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let st = tree.state.downcast_ref::<State<R::Paragraph>>();
        let b = layout.bounds();
        let dx = if self.center {
            ((b.width - st.width) / 2.0).max(0.0)
        } else if self.align_right {
            (b.width - st.width).max(0.0)
        } else {
            0.0
        };
        for (p, x) in st.parts.iter().zip(&st.xs) {
            let color = self.color.unwrap_or(style.text_color);
            renderer.fill_paragraph(p.raw(), Point::new(b.x + dx + x, b.y), color, *viewport);
        }
    }
}

trait Owned<F> {
    fn to_owned_text(self) -> text::Text<String, F>;
}
impl<F: Copy> Owned<F> for text::Text<&str, F> {
    fn to_owned_text(self) -> text::Text<String, F> {
        text::Text {
            content: self.content.to_string(),
            bounds: self.bounds,
            size: self.size,
            line_height: self.line_height,
            font: self.font,
            align_x: self.align_x,
            align_y: self.align_y,
            shaping: self.shaping,
            wrapping: self.wrapping,
        }
    }
}

impl<'a, Message: 'a, Theme: 'a, R> From<Label> for Element<'a, Message, Theme, R>
where
    R: text::Renderer<Font = Font> + 'a,
{
    fn from(l: Label) -> Self {
        Element::new(l)
    }
}
