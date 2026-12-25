//! What an interface does with a change, in its own manner. `opened` lies over a page and uncovers
//! it: Ink cuts it open, Comic lets printed dots shrink away, Magazine turns a leaf. `moment` calls
//! out a new song: a burst with a loud word, the next stage, two strokes of a blade. Both draw only
//! while they last and take no part in anything else.

use super::fade::still;
use super::scene::{scene, Kind};
use crate::face::{self, Face};
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self, Renderer as _};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::alignment::Vertical;
use iced::{
    window, Color, Element, Event, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Theme,
    Transformation, Vector,
};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::{Duration, Instant};

fn key_of(k: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    k.hash(&mut h);
    h.finish()
}

#[derive(Debug, Clone)]
enum Act {
    Page,
    /// A loud word on a star; where in the area its middle is, and how large it is set.
    Boom {
        word: String,
        at: (f32, f32),
        size: f32,
        font: Font,
    },
    Stage {
        word: String,
        font: Font,
    },
    Cuts,
}

pub struct Flourish {
    key: u64,
    act: Act,
    /// What it covers the page with, the loud colour, the ink.
    inks: [Color; 3],
}

/// Over a page that `key` names.
pub fn opened(key: impl Hash, inks: [Color; 3]) -> Flourish {
    Flourish { key: key_of(key), act: Act::Page, inks }
}
/// A word on a star, whenever `key` becomes another.
pub fn boom(
    key: impl Hash,
    word: impl Into<String>,
    at: (f32, f32),
    size: f32,
    font: Font,
    inks: [Color; 3],
) -> Flourish {
    Flourish { key: key_of(key), act: Act::Boom { word: word.into(), at, size, font }, inks }
}
pub fn stage(key: impl Hash, word: impl Into<String>, font: Font, inks: [Color; 3]) -> Flourish {
    Flourish { key: key_of(key), act: Act::Stage { word: word.into(), font }, inks }
}
pub fn cuts(key: impl Hash, inks: [Color; 3]) -> Flourish {
    Flourish { key: key_of(key), act: Act::Cuts, inks }
}

/// The word a song is greeted with: always the same one for the same song.
pub fn bang_word(key: impl Hash) -> &'static str {
    const WORDS: [&str; 9] =
        ["KABOOM!", "POW!", "WHAM!", "BAM!", "ZAP!", "BOOM!", "KRAK!", "THWACK!", "SMASH!"];
    WORDS[(key_of(key) % WORDS.len() as u64) as usize]
}

impl Flourish {
    fn lasts(&self) -> Duration {
        Duration::from_millis(match &self.act {
            Act::Page => match face::now() {
                Face::Ink => 620,
                Face::Magazine | Face::Glass => 560,
                Face::Arcade => 420,
                _ => 460,
            },
            Act::Boom { .. } => 900,
            Act::Stage { .. } => 1500,
            Act::Cuts => 640,
        })
    }
}

struct State {
    key: u64,
    since: Option<Instant>,
    /// 0 to 1; 1 at rest.
    t: f32,
}

impl<M> Widget<M, Theme, Renderer> for Flourish {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        // What is there from the start is no change.
        tree::State::new(State { key: self.key, since: None, t: 1.0 })
    }
    fn diff(&self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        if s.key != self.key {
            *s = State { key: self.key, since: None, t: if still() { 1.0 } else { 0.0 } };
        }
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Length::Fill, Length::Fill)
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
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return };
        let s = tree.state.downcast_mut::<State>();
        if s.t < 1.0 {
            let since = *s.since.get_or_insert(*now);
            let gone = now.saturating_duration_since(since).as_secs_f32();
            s.t = (gone / self.lasts().as_secs_f32()).min(1.0);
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
        let b = layout.bounds();
        let Some(clip) = b.intersection(viewport).filter(|_| s.t < 1.0) else { return };
        let seed = (s.key % 97) as f32;
        r.with_layer(clip, |r| match &self.act {
            Act::Page => {
                let p = [s.t, face::now() as u8 as f32, seed];
                scene(Kind::Open, &p, &self.inks).paint(r, b);
            }
            Act::Boom { word, at, size, font } => {
                let k = pop(s.t);
                let mid = Point::new(b.x + b.width * at.0, b.y + b.height * at.1);
                let (w, h) = (size * (1.9 + 0.66 * word.len() as f32), size * 3.3);
                let to = Transformation::translate(mid.x, mid.y) * Transformation::scale(k);
                let a = 1.0 - ((s.t - 0.82) / 0.18).clamp(0.0, 1.0);
                let area = Rectangle { x: -w / 2.0, y: -h / 2.0, width: w, height: h };
                r.with_transformation(to, |r| {
                    let c = [fade(self.inks[1], a), fade(self.inks[2], a)];
                    scene(Kind::Burst, &[15.0, 0.68, size * 0.1], &c).paint(r, area);
                });
                r.with_layer(clip, |r| {
                    r.with_transformation(to, |r| {
                        let room = area.expand(size * 2.0);
                        let edge = size * 0.075;
                        for i in 0..10 {
                            let t = i as f32 / 10.0 * std::f32::consts::TAU;
                            let by = Point::new(t.cos() * edge, t.sin() * edge + edge * 0.5);
                            r.fill_text(words(word, *size, *font), by, fade(self.inks[2], a), room);
                        }
                        let at = Point::ORIGIN;
                        r.fill_text(words(word, *size, *font), at, fade(self.inks[0], a), room);
                    });
                });
            }
            Act::Stage { word, font } => {
                // The band opens in steps, waits, and closes.
                let open = ((s.t * 9.0).min((1.0 - s.t) * 9.0).min(1.0) * 6.0).floor() / 6.0;
                let tall = 150.0 * open;
                let y = b.y + b.height * 0.42;
                let band = |r: &mut Renderer, tall: f32, c: Color| {
                    let bounds =
                        Rectangle { x: b.x, y: y - tall / 2.0, width: b.width, height: tall };
                    r.fill_quad(renderer::Quad { bounds, ..renderer::Quad::default() }, c);
                };
                band(r, tall + 12.0 * open, self.inks[1]);
                band(r, tall, self.inks[0]);
                if open < 1.0 {
                    return;
                }
                r.with_layer(clip, |r| {
                    let x = b.center_x();
                    let size = (b.width * 0.032).clamp(20.0, 40.0);
                    let at = Point::new(x, y - 22.0);
                    r.fill_text(words(word, size, *font), at, self.inks[2], clip);
                    if (s.t * 14.0) as i32 % 2 == 0 {
                        let at = Point::new(x, y + 36.0);
                        r.fill_text(words("READY!", size * 0.6, *font), at, self.inks[1], clip);
                    }
                });
            }
            Act::Cuts => {
                // Down one way, back the other.
                for (from, tilt) in [(0.0, 0.62), (0.3, -0.5)] {
                    let t = (s.t - from) / 0.7;
                    if (0.0..1.0).contains(&t) {
                        blade(r, b, t, tilt, [self.inks[2], self.inks[1]]);
                    }
                }
            }
        });
    }
}

/// The trace of a blade through `b`: its light, then what it leaves. `tilt` is how far it falls
/// from side to side, as a part of the height.
pub fn blade(r: &mut Renderer, b: Rectangle, t: f32, tilt: f32, [core, glow]: [Color; 2]) {
    scene(Kind::Blade, &[t, tilt], &[core, glow]).paint(r, b);
}

fn fade(c: Color, a: f32) -> Color {
    Color { a: c.a * a, ..c }
}
/// How large the star is: it jumps out, a little too far, trembles, and is gone at once. In steps,
/// so that its letters are cut at a few sizes only.
fn pop(t: f32) -> f32 {
    let k = if t < 0.16 {
        1.22 * (t / 0.16).powf(0.6)
    } else {
        let u = (t - 0.16) / 0.84;
        1.0 + 0.22 * (1.0 - u).powi(6) * (u * 26.0).cos() + 0.05 * u
    };
    ((k * 16.0).round() / 16.0).max(0.06)
}

fn words(s: &str, size: f32, font: Font) -> text::Text<String, Font> {
    text::Text {
        content: s.to_string(),
        bounds: Size::new(4000.0, 600.0),
        size: Pixels(size),
        line_height: text::LineHeight::Relative(1.0),
        font,
        align_x: text::Alignment::Center,
        align_y: Vertical::Center,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    }
}
/// A small word that rises from `at` and goes out, `t` from 0 to 1.
pub fn rises(r: &mut Renderer, s: &str, at: Point, size: f32, font: Font, c: Color, t: f32) {
    if (0.0..1.0).contains(&t) {
        let at = at - Vector::new(0.0, size * 1.6 * (1.0 - (1.0 - t).powi(2)));
        let room = Rectangle::new(at, Size::ZERO).expand(size * 6.0);
        r.fill_text(words(s, size, font), at, fade(c, 1.0 - t * t), room);
    }
}

impl<'a, M: 'a> From<Flourish> for Element<'a, M> {
    fn from(f: Flourish) -> Self {
        Element::new(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_star_jumps_out_and_stays_in_bounds() {
        assert!(pop(0.0) < 0.1);
        let all: Vec<f32> = (0..=100).map(|t| pop(t as f32 / 100.0)).collect();
        assert!(all.iter().all(|k| (0.06..1.3).contains(k)), "{all:?}");
        let mut sizes: Vec<u32> = all.iter().map(|k| k.to_bits()).collect();
        sizes.sort_unstable();
        sizes.dedup();
        assert!(sizes.len() <= 22, "its letters are cut at {} sizes", sizes.len());
        assert_eq!(bang_word("a song"), bang_word("a song"));
    }
}
