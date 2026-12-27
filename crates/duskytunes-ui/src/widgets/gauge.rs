//! The dial over the doors of an old lift. Its hand turns to the word under the pointer, and rests
//! on the one that is chosen.

use super::fade::still;
use super::scene::{scene, waits, Kind};
use crate::app::Message;
use crate::ui::print::{self, Side};
use iced::advanced::image::{Handle, Image, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Color, Element, Event, Font, Length, Point, Rectangle, Renderer, Size, Theme};
use iced_wgpu::tilting::tilted;
use std::f32::consts::PI;
use std::time::Instant;

/// Room below the middle for the foot of the hand. The shader has the same number.
const FOOT: f32 = 22.0;
/// The words are stored this much larger than they are shown.
const FINE: f32 = 2.0;

pub struct Gauge {
    pub names: Vec<String>,
    pub taps: Vec<Message>,
    pub chosen: Option<usize>,
    pub width: f32,
    pub size: f32,
    pub font: Font,
    /// Light, plain and dark gold, the words, and the page.
    pub inks: [Color; 5],
}

impl Gauge {
    fn far(&self) -> f32 {
        self.width / 2.0 - 14.0
    }
    fn near(&self) -> f32 {
        self.far() * 0.34
    }
    fn mid(&self, b: Rectangle) -> Point {
        Point::new(b.center_x(), b.y + b.height - FOOT)
    }
    /// The angle of a word, from the left end.
    fn angle(&self, i: usize) -> f32 {
        (i as f32 + 0.5) * PI / self.names.len().max(1) as f32
    }
    fn hit(&self, b: Rectangle, p: Point) -> Option<usize> {
        let m = self.mid(b);
        let (x, y) = (m.x - p.x, m.y - p.y);
        let r = x.hypot(y);
        if y < 0.0 || r < self.near() || r > self.far() + 4.0 {
            return None;
        }
        let i = (y.atan2(x) / PI * self.names.len() as f32) as usize;
        Some(i.min(self.names.len().saturating_sub(1)))
    }
    fn key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.names.hash(&mut h);
        self.size.to_bits().hash(&mut h);
        for c in [self.inks[0], self.inks[1], self.inks[3]] {
            c.into_rgba8().hash(&mut h);
        }
        h.finish()
    }
    /// Letters cannot be turned this far, so every word is kept as a picture, in two colours.
    fn bake(&self) -> Vec<(Size, [Handle; 2])> {
        let size = self.size * FINE;
        let all = self.names.iter().map(|name| {
            let wide = (size * 0.8 * name.chars().count() as f32 + 8.0).ceil() as u32;
            let tall = (size * 1.5).ceil() as u32;
            let black = image::RgbaImage::from_pixel(wide, tall, image::Rgba([0, 0, 0, 255]));
            let drawn = print::draw(black, |p| {
                let (b, _) = p.set(name, self.font, size, 1.5, wide as f32, Side::Middle);
                p.put(&b, 0.0, 0.0, Color::WHITE);
            });
            let drawn = drawn.unwrap_or_else(|| image::RgbaImage::new(wide, tall));
            let in_ink = |c: Color| {
                let c = c.into_rgba8();
                let px =
                    drawn.pixels().flat_map(|p| [c[0], c[1], c[2], p.0[0]]).collect::<Vec<_>>();
                Handle::from_rgba(wide, tall, px)
            };
            let at = Size::new(wide as f32 / FINE, tall as f32 / FINE);
            (at, [in_ink(self.inks[3]), in_ink(self.inks[0])])
        });
        all.collect()
    }
}

struct State {
    key: u64,
    words: Vec<(Size, [Handle; 2])>,
    over: Option<usize>,
    at: f32,
    speed: f32,
    last: Option<Instant>,
}

impl State {
    /// Moves the hand. True while it still moves.
    fn step(&mut self, to: f32, dt: f32) -> bool {
        let n = (dt / 0.004).ceil().max(1.0);
        for _ in 0..n as usize {
            self.speed += ((to - self.at) * 90.0 - self.speed * 9.0) * dt / n;
            self.at += self.speed * dt / n;
        }
        if (to - self.at).abs() < 0.001 && self.speed.abs() < 0.01 {
            (self.at, self.speed) = (to, 0.0);
            return false;
        }
        true
    }
}

impl Widget<Message, Theme, Renderer> for Gauge {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        // It comes up from its left end when the page opens.
        let at = if still() { PI / 2.0 } else { 0.06 };
        let words = Vec::new();
        tree::State::new(State { key: 0, words, over: None, at, speed: 0.0, last: None })
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.width), Length::Fixed(self.width / 2.0 + FOOT))
    }
    fn layout(&mut self, tree: &mut Tree, _: &Renderer, _: &layout::Limits) -> layout::Node {
        let s = tree.state.downcast_mut::<State>();
        let key = self.key();
        if s.key != key {
            (s.key, s.words) = (key, self.bake());
        }
        layout::Node::new(Size::new(self.width, self.width / 2.0 + FOOT))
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
        let s = tree.state.downcast_mut::<State>();
        let b = layout.bounds();
        if !b.intersects(viewport) {
            s.last = None;
            return;
        }
        let over = cursor.position().filter(|p| viewport.contains(*p));
        let over = over.and_then(|p| self.hit(b, p));
        match event {
            Event::Window(window::Event::RedrawRequested(now)) => {
                s.over = over;
                let to = over.or(self.chosen).map_or(PI / 2.0, |i| self.angle(i));
                let dt = s.last.map_or(0.0, |l| now.saturating_duration_since(l).as_secs_f32());
                if still() {
                    (s.at, s.speed) = (to, 0.0);
                } else if s.step(to, dt.min(0.05)) {
                    s.last = Some(*now);
                    shell.request_redraw();
                } else {
                    s.last = None;
                }
                if waits(Kind::Gauge) {
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(m) = over.and_then(|i| self.taps.get(i)) {
                    shell.publish(m.clone());
                    shell.capture_event();
                }
            }
            _ if over != s.over => shell.request_redraw(),
            _ => {}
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
        let Some(clip) = b.intersection(viewport) else { return };
        let (n, far) = (self.names.len(), self.far());
        let [light, plain, dark, _, page] = self.inks;
        let rays = Color { a: 0.42, ..plain };
        let p = [s.at, far, self.near(), n as f32];
        scene(Kind::Gauge, &p, &[rays, light, plain, dark, page]).paint(r, b);
        let mid = self.mid(b);
        // Many words stand in two rows, or they would touch.
        let rows = if n > 8 { [0.9, 0.735] } else { [0.85, 0.85] };
        r.with_layer(clip, |r| {
            for (i, (size, inks)) in s.words.iter().enumerate() {
                let a = self.angle(i);
                let out = far * rows[i % 2] - 6.0;
                let at = Point::new(mid.x - a.cos() * out, mid.y - a.sin() * out);
                let bounds = Rectangle::new(
                    Point::new(at.x - size.width / 2.0, at.y - size.height / 2.0),
                    *size,
                );
                let loud = s.over.or(self.chosen) == Some(i);
                tilted(a - PI / 2.0, at, || {
                    r.draw_image(Image::new(inks[usize::from(loud)].clone()), bounds, bounds);
                });
            }
        });
    }
    fn mouse_interaction(
        &self,
        _: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        match cursor.position().and_then(|p| self.hit(layout.bounds(), p)) {
            Some(_) => mouse::Interaction::Pointer,
            None => mouse::Interaction::default(),
        }
    }
}

impl<'a> From<Gauge> for Element<'a, Message> {
    fn from(g: Gauge) -> Self {
        Element::new(g)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn gauge(n: usize) -> Gauge {
        Gauge {
            names: (0..n).map(|i| format!("Mood {i}")).collect(),
            taps: vec![Message::Noop; n],
            chosen: None,
            width: 600.0,
            size: 17.0,
            font: Font::DEFAULT,
            inks: [Color::WHITE; 5],
        }
    }
    #[test]
    fn every_word_is_where_it_is_hit() {
        let g = gauge(11);
        let b = Rectangle { x: 40.0, y: 90.0, width: 600.0, height: 300.0 + FOOT };
        for i in 0..11 {
            let (a, m) = (g.angle(i), g.mid(b));
            let at = Point::new(m.x - a.cos() * 220.0, m.y - a.sin() * 220.0);
            assert_eq!(g.hit(b, at), Some(i));
        }
        assert_eq!(g.hit(b, g.mid(b)), None, "the foot of the hand is no word");
    }
    #[test]
    fn the_hand_comes_to_rest() {
        let mut s = State { key: 0, words: vec![], over: None, at: 0.06, speed: 0.0, last: None };
        let moving = (0..400).take_while(|_| s.step(2.0, 1.0 / 60.0)).count();
        assert!((20..300).contains(&moving), "{moving}");
        assert_eq!(s.at, 2.0);
    }
}
