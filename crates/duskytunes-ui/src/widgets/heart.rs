//! The like button's heart. Liking a song plays an animation that belongs to the interface; at rest
//! it is the plain icon.

use super::fade::still;
use super::icon::icon;
use super::scene::{scene, Kind};
use super::tap;
use crate::face;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Shell};
use iced::{window, Color, Element, Event, Length, Rectangle, Renderer, Size, Theme};
use std::cell::Cell;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
use std::time::{Duration, Instant};

const UP: f32 = 0.72;
const DOWN: f32 = 0.5;
/// The picture reaches this many icon widths from the middle.
const REACH: f32 = 1.7;

thread_local! {
    static PRESSED: Cell<Option<(u64, Instant)>> = const { Cell::new(None) };
}

pub fn key(id: &str) -> u64 {
    BuildHasherDefault::<DefaultHasher>::default().hash_one(id)
}

/// The user just liked this. A rating that only arrives with the next song plays no animation.
pub fn pressed(id: &str) {
    PRESSED.set(Some((key(id), Instant::now())));
}

pub struct Heart {
    key: u64,
    on: bool,
    size: f32,
    full: Color,
}

/// `full` is its colour once liked, before that it takes the colour of the text around it.
pub fn heart(id: &str, on: bool, size: f32, full: Color) -> Heart {
    Heart { key: key(id), on, size, full }
}

struct State {
    key: u64,
    on: bool,
    since: Option<Instant>,
    t: f32,
}

impl State {
    fn meet(&mut self, key: u64, on: bool, wanted: bool) {
        if self.key != key {
            *self = State { key, on, since: None, t: 1.0 };
        } else if self.on != on {
            *self = State { key, on, since: None, t: if wanted { 0.0 } else { 1.0 } };
        }
    }
}

impl<M> Widget<M, Theme, Renderer> for Heart {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State { key: self.key, on: self.on, since: None, t: 1.0 })
    }
    fn diff(&self, tree: &mut Tree) {
        let new = |(k, at): (u64, Instant)| k == self.key && at.elapsed() < Duration::from_secs(1);
        let wanted = !still() && PRESSED.get().is_some_and(new);
        tree.state.downcast_mut::<State>().meet(self.key, self.on, wanted);
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.size), Length::Fixed(self.size))
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::new(self.size, self.size))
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
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return };
        let s = tree.state.downcast_mut::<State>();
        if s.t < 1.0 {
            let since = *s.since.get_or_insert(*now);
            let lasts = if s.on { UP } else { DOWN };
            s.t = (now.saturating_duration_since(since).as_secs_f32() / lasts).min(1.0);
            if !layout.bounds().intersects(viewport) {
                s.t = 1.0;
            }
            shell.request_redraw();
        }
    }
    fn draw(
        &self,
        tree: &Tree,
        r: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let (s, b) = (tree.state.downcast_ref::<State>(), layout.bounds());
        if s.t >= 1.0 {
            // The filled icon alone would be smaller than the outline.
            let line = if self.on { self.full } else { style.text_color };
            let mut one = |name: &str| {
                let i = icon(name, self.size).color(line);
                let tree = Tree::new(&i as &dyn Widget<M, Theme, Renderer>);
                let i: &dyn Widget<M, Theme, Renderer> = &i;
                i.draw(&tree, r, theme, style, layout, cursor, viewport);
            };
            one("heart");
            if self.on {
                one("heart-filled");
            }
            return;
        }
        let half = (self.size * REACH).ceil();
        let mid = (b.x.round() + self.size / 2.0, b.y.round() + self.size / 2.0);
        let room =
            Rectangle { x: mid.0 - half, y: mid.1 - half, width: half * 2.0, height: half * 2.0 };
        let up = if s.on { 1.0 } else { 0.0 };
        let seed = (s.key % 47) as f32;
        let [a, b, c] = tap::inks();
        let p = [s.t, face::now() as u8 as f32, self.size, up, seed];
        scene(Kind::Heart, &p, &[self.full, style.text_color, a, b, c]).paint(r, room);
    }
}

impl<'a, M: 'a> From<Heart> for Element<'a, M> {
    fn from(h: Heart) -> Self {
        Element::new(h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_press_on_this_song_moves_it() {
        let mut s = State { key: 1, on: false, since: None, t: 1.0 };
        s.meet(1, true, true);
        assert!(s.on && s.t == 0.0, "liked by hand");
        s.meet(1, false, false);
        assert!(!s.on && s.t == 1.0, "changed from elsewhere");
        s.meet(2, true, true);
        assert!(s.on && s.t == 1.0, "another song");
    }
}
