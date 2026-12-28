//! A title whose letters fly to their places in the next one. The same letter is used again where
//! there is one, the others turn into each other on the way.

use super::fade::{still, Fade};
use super::morph::flow;
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self, Paragraph as _, Renderer as _};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Shell};
use iced::{
    window, Color, Element, Event, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Theme,
};
use std::cell::RefCell;
use std::time::{Duration, Instant};

type Paragraph = <Renderer as text::Renderer>::Paragraph;

const FLIGHT: f32 = 0.82;
const LAG: f32 = 0.13;
/// Letters are cut anew for every size, so a growing one passes through this many only.
const SIZES: f32 = 22.0;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Letter {
    c: char,
    at: Point,
    size: f32,
}

thread_local! {
    /// The letters on the screen right now.
    static SEEN: RefCell<Vec<Letter>> = RefCell::default();
}
pub fn clear() {
    SEEN.with_borrow_mut(Vec::clear);
}

pub struct Letters {
    text: String,
    font: Font,
    size: f32,
    color: Color,
    gone: bool,
}

pub fn letters(text: impl Into<String>, font: Font, size: f32, color: Color) -> Letters {
    // Whole sizes only, for the same reason.
    Letters { text: text.into(), font, size: size.round(), color, gone: false }
}
impl Letters {
    pub fn gone(mut self, on: bool) -> Self {
        self.gone = on;
        self
    }
    fn set<C>(&self, content: C, size: f32) -> text::Text<C, Font> {
        text::Text {
            content,
            bounds: Size::INFINITE,
            size: Pixels(size),
            line_height: text::LineHeight::Relative(LINE),
            font: self.font,
            align_x: text::Alignment::Default,
            align_y: iced::alignment::Vertical::Top,
            shaping: text::Shaping::Advanced,
            wrapping: text::Wrapping::None,
        }
    }
}
const LINE: f32 = 1.2;

struct State {
    text: String,
    font: Font,
    size: f32,
    /// Where each letter stands, from the left edge.
    x: Vec<(char, f32)>,
    wide: f32,
    /// What each letter was, and the old ones that no new one needed.
    from: Vec<Option<Letter>>,
    spare: Vec<Letter>,
    since: Option<Instant>,
    t: f32,
    whole: Fade,
}

/// For each new letter, which old one it comes from.
fn pairs(old: &[char], new: &[char]) -> Vec<Option<usize>> {
    let mut free = vec![true; old.len()];
    let mut out = vec![None; new.len()];
    let place = |i: usize, n: usize| i as f32 / n.max(1) as f32;
    let nearest = |free: &[bool], j: usize, same: bool| {
        (0..old.len())
            .filter(|i| free[*i] && old[*i] != ' ' && (!same || old[*i] == new[j]))
            .min_by(|a, b| {
                let off = |i: usize| (place(i, old.len()) - place(j, new.len())).abs();
                off(*a).total_cmp(&off(*b))
            })
    };
    for same in [true, false] {
        for j in 0..new.len() {
            if out[j].is_none() && new[j] != ' ' {
                if let Some(i) = nearest(&free, j, same) {
                    free[i] = false;
                    out[j] = Some(i);
                }
            }
        }
    }
    out
}

impl State {
    fn begin(&mut self) {
        let old = SEEN.with_borrow(Clone::clone);
        let a: Vec<char> = old.iter().map(|l| l.c).collect();
        let b: Vec<char> = self.x.iter().map(|l| l.0).collect();
        let from = pairs(&a, &b);
        self.spare = (0..old.len()).filter(|i| !from.contains(&Some(*i))).map(|i| old[i]).collect();
        self.from = from.into_iter().map(|p| p.map(|i| old[i])).collect();
        (self.since, self.t) = (None, 0.0);
    }
    fn k(&self, i: usize) -> f32 {
        let n = self.x.len().max(1) as f32;
        ((self.t - i as f32 / n * LAG) / FLIGHT).clamp(0.0, 1.0)
    }
    /// Letter `i` on its way, and how far it is.
    fn on_way(&self, i: usize, at: Point) -> (Letter, f32) {
        let (c, x) = self.x[i];
        let k = self.k(i);
        let home = Letter { c, at: Point::new(at.x + x, at.y), size: self.size };
        let start = self.from.get(i).copied().flatten();
        let start = start.unwrap_or(Letter { at: home.at + iced::Vector::new(0.0, 46.0), ..home });
        if k >= 1.0 {
            return (home, 1.0);
        }
        let e = flow(k);
        let bend = (std::f32::consts::PI * e).sin() * 0.045;
        let (dx, dy) = (home.at.x - start.at.x, home.at.y - start.at.y);
        let at = Point::new(start.at.x + dx * e + dy * bend, start.at.y + dy * e - dx * bend);
        (Letter { c, at, size: start.size + (home.size - start.size) * e }, k)
    }
}

/// The nearest of the few sizes between two.
fn cut(size: f32, a: f32, b: f32) -> f32 {
    let step = (b - a).abs() / SIZES;
    if step < 0.05 {
        return size;
    }
    let low = a.min(b);
    low + ((size - low) / step).round() * step
}

impl<M> Widget<M, Theme, Renderer> for Letters {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State {
            text: String::new(),
            font: self.font,
            size: 0.0,
            x: Vec::new(),
            wide: 0.0,
            from: Vec::new(),
            spare: Vec::new(),
            since: None,
            t: 0.0,
            whole: Fade::resting(true),
        })
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    fn layout(&mut self, tree: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let s = tree.state.downcast_mut::<State>();
        let new = s.text != self.text;
        if new || s.font != self.font || s.size != self.size {
            let p = Paragraph::with_text(self.set(self.text.as_str(), self.size));
            let x = |i: usize| p.grapheme_position(0, i).map_or(0.0, |p| p.x);
            s.x = self.text.chars().enumerate().map(|(i, c)| (c, x(i))).collect();
            s.wide = p.min_width();
            (s.font, s.size) = (self.font, self.size);
            if new {
                s.text.clone_from(&self.text);
                s.begin();
            }
        }
        layout::Node::new(limits.resolve(
            Length::Shrink,
            Length::Shrink,
            Size::new(s.wide.ceil(), (self.size * LINE).ceil()),
        ))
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
        _: &Rectangle,
    ) {
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let s = tree.state.downcast_mut::<State>();
            let past = now.saturating_duration_since(*s.since.get_or_insert(*now));
            s.t = if still() { 9.0 } else { past.as_secs_f32() };
            let fades = s.whole.step(!self.gone, *now, Duration::from_millis(240));
            if s.t < FLIGHT + LAG || fades {
                shell.request_redraw();
            }
            let at = layout.position();
            let all = (0..s.x.len()).map(|i| s.on_way(i, at).0).collect();
            SEEN.set(all);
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
        let at = layout.position();
        let mut put = |c: char, at: Point, size: f32, a: f32| {
            if c != ' ' && a > 0.01 {
                let ink = Color { a: self.color.a * a, ..self.color };
                r.fill_text(self.set(c.to_string(), size), at, ink, *viewport);
            }
        };
        let whole = s.whole.at;
        for old in &s.spare {
            let k = (s.t / 0.36).min(1.0);
            put(old.c, old.at - iced::Vector::new(0.0, 22.0 * k), old.size, (1.0 - k) * whole);
        }
        for i in 0..s.x.len() {
            let (l, k) = s.on_way(i, at);
            let from = s.from.get(i).copied().flatten();
            let size = match from {
                Some(f) if k < 1.0 => cut(l.size, f.size, s.size),
                _ => l.size,
            };
            match from {
                Some(f) if f.c == l.c => put(l.c, l.at, size, whole),
                Some(f) => {
                    // One letter dissolves into the other while they travel together.
                    let mid = ((k - 0.1) / 0.3).clamp(0.0, 1.0);
                    put(f.c, l.at, size, (1.0 - mid) * whole);
                    put(l.c, l.at, size, mid * whole);
                }
                None => put(l.c, l.at, size, (k * 1.7).min(1.0) * whole),
            }
        }
    }
}

impl<'a, M: 'a> From<Letters> for Element<'a, M> {
    fn from(l: Letters) -> Self {
        Element::new(l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn list(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    #[test]
    fn letters_are_used_again() {
        let (a, b) = (list("Duskytunes"), list("Pick your look"));
        let p = pairs(&a, &b);
        let same = p.iter().enumerate().filter(|(j, i)| i.is_some_and(|i| a[i] == b[*j])).count();
        assert_eq!(same, 3, "k, y and u");
        let mut used: Vec<usize> = p.iter().flatten().copied().collect();
        let n = used.len();
        used.sort_unstable();
        used.dedup();
        assert_eq!(used.len(), n, "no letter becomes two");
        assert_eq!(n, a.len(), "all of them go on, the new title is longer");
        assert!(p[4].is_none(), "nothing becomes a space");
        assert!(pairs(&[], &b).iter().all(Option::is_none));
    }
    #[test]
    fn few_sizes_are_cut() {
        let mut all: Vec<u32> =
            (0..=500).map(|i| cut(58.0 + i as f32 * 0.35, 58.0, 233.0).to_bits()).collect();
        all.sort_unstable();
        all.dedup();
        assert!(all.len() <= SIZES as usize + 1, "{}", all.len());
    }
}
