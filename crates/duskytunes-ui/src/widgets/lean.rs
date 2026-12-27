//! Things that lie on a page a little crooked: polaroids, notes, cassettes. The sheet is drawn by a
//! scene, and what is on it turns with it. Under the pointer it is straightened and lifted, and
//! with a new song it is put down again and swings until it lies still.

use super::fade::{still, Fade};
use super::scene::{scene, Kind};
use crate::app::Message;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::{
    window, Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector,
};
use iced_wgpu::tilting;
use std::time::{Duration, Instant};

/// Room around the sheet for its shadow. The shader has the same number.
const ROOM: f32 = 32.0;
const LIFT: Duration = Duration::from_millis(240);
const DEVELOPS: f32 = 1.9;

#[derive(Debug, Clone, Copy)]
pub enum Sheet {
    /// `pic`: how large the picture is. `rim`: the white around it, above and at the sides.
    Snap { pic: Size, rim: f32, tape: Option<Color>, film: Color },
    /// `torn`: 0 not, 1 below, 2 also above, 3 out of a spiral pad. `lines`: how far apart, and
    /// where they begin.
    Note { torn: u8, tapes: u8, tape: [Color; 2], lines: Option<(f32, f32, Color)>, margin: f32 },
    /// How far the tape is wound, whether it turns, label and window.
    Cassette { wound: f32, turns: bool, label: Color, window: Color },
    /// Only what is on it, held by a strip of tape above.
    Taped(Color),
}

pub struct Lean<'a> {
    content: Element<'a, Message>,
    sheet: Sheet,
    angle: f32,
    ground: Color,
    seed: f32,
    key: u64,
    rises: bool,
}

/// `angle` in degrees.
pub fn lean<'a>(
    angle: f32,
    ground: Color,
    sheet: Sheet,
    content: impl Into<Element<'a, Message>>,
) -> Lean<'a> {
    let angle = angle.to_radians();
    Lean { content: content.into(), sheet, angle, ground, seed: 3.0, key: 0, rises: true }
}

impl Lean<'_> {
    /// No two sheets are torn alike.
    pub fn seed(mut self, n: f32) -> Self {
        self.seed = n;
        self
    }
    /// A new key puts it down once more.
    pub fn key(mut self, k: u64) -> Self {
        self.key = k;
        self
    }
    /// It stays where it is under the pointer.
    pub fn firm(mut self) -> Self {
        self.rises = false;
        self
    }
}

struct State {
    key: u64,
    hot: Fade,
    over: bool,
    /// How much more it is turned than it will be, and how fast that changes.
    swing: f32,
    speed: f32,
    /// How far the picture has come out, from 0 to 1.
    film: f32,
    last: Option<Instant>,
}

impl State {
    fn rests(&self) -> bool {
        self.swing == 0.0 && self.film >= 1.0
    }
    fn step(&mut self, dt: f32) {
        let n = (dt / 0.004).ceil().max(1.0);
        for _ in 0..n as usize {
            self.speed += (-self.swing * 120.0 - self.speed * 7.5) * dt / n;
            self.swing += self.speed * dt / n;
        }
        if self.swing.abs() < 0.0006 && self.speed.abs() < 0.006 {
            (self.swing, self.speed) = (0.0, 0.0);
        }
        self.film = (self.film + dt / DEVELOPS).min(1.0);
    }
}

impl Widget<Message, Theme, Renderer> for Lean<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State {
            key: self.key,
            hot: Fade::default(),
            over: false,
            swing: 0.0,
            speed: 0.0,
            film: 1.0,
            last: None,
        })
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        if s.key != self.key {
            s.key = self.key;
            if !still() {
                (s.swing, s.speed, s.film, s.last) = (0.13, 0.9, 0.0, None);
            }
        }
        tree.diff_children(std::slice::from_ref(&self.content));
    }
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], r, limits)
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], l, r, op);
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        r: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let s = tree.state.downcast_mut::<State>();
        let b = layout.bounds();
        let seen = b.expand(ROOM).intersects(viewport);
        let over =
            self.rises && seen && cursor.position_over(b).is_some_and(|p| viewport.contains(p));
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            s.over = over;
            let mut more = s.hot.step(over, *now, LIFT);
            if still() {
                (s.swing, s.film) = (0.0, 1.0);
            }
            if !s.rests() {
                let dt = s.last.map_or(0.0, |l| now.saturating_duration_since(l).as_secs_f32());
                s.step(dt.min(0.1));
                s.last = Some(*now);
                more = true;
            }
            if more && seen {
                shell.request_redraw();
            }
            if let Sheet::Cassette { turns: true, .. } = self.sheet {
                if let Some(a) = crate::ui::viz::beat(seen, event) {
                    shell.request_redraw_at(a.into_inner().1);
                }
            }
        } else if over != s.over {
            shell.request_redraw();
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            r,
            clipboard,
            shell,
            viewport,
        );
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
        let s = tree.state.downcast_ref::<State>();
        let b = layout.bounds();
        if !b.expand(ROOM).intersects(viewport) {
            return;
        }
        let (k, mid) = (s.hot.at, b.center());
        let angle = self.angle * (1.0 - 0.8 * k) + s.swing;
        // In a small sheet the shadow must not go as far as in a large one.
        let area = b.expand(ROOM);
        let shadow = Color { a: 0.5, ..Color::from_rgb8(30, 20, 10) };
        match self.sheet {
            Sheet::Taped(_) => {}
            Sheet::Snap { pic, rim, tape, film } => {
                // Turned corners reach further than the sheet itself.
                let far = (b.width + b.height) * 0.5 * angle.sin().abs();
                let area = area.expand(far);
                let wide = tape.map_or(0.0, |_| (rim * 5.4).clamp(26.0, 128.0));
                let p = [angle, b.width, b.height, k, wide, rim, pic.width, pic.height];
                let tape = tape.unwrap_or(Color::TRANSPARENT);
                scene(Kind::Snap, &p, &[self.ground, shadow, tape, film]).paint(r, area);
            }
            Sheet::Note { torn, tapes, tape, lines, margin } => {
                let (far, from, line) = lines.unwrap_or((0.0, 0.0, Color::TRANSPARENT));
                let p = [angle, self.seed, tapes as f32, torn as f32, far, from, k, margin];
                let inks = [self.ground, shadow, tape[0], tape[1], line];
                scene(Kind::Note, &p, &inks).paint(r, area);
            }
            Sheet::Cassette { wound, turns, label, window } => {
                let p = [angle, wound, k];
                let inks = [self.ground, label, window, shadow];
                scene(Kind::Mixtape, &p, &inks).live(turns && !still()).paint(r, area);
            }
        }
        let content = |r: &mut Renderer| {
            tilting::tilted(angle, mid, || {
                let c = self.content.as_widget();
                c.draw(&tree.children[0], r, theme, style, layout, cursor, viewport);
            });
        };
        if let Sheet::Note { .. } = self.sheet {
            // In one layer the sheet would cover the backgrounds of what lies on it.
            r.with_layer(*viewport, content);
        } else {
            content(r);
        }
        if let Sheet::Taped(c) = self.sheet {
            let area = Rectangle::new(Point::new(mid.x, b.y - 2.0), Size::ZERO).expand(60.0);
            r.with_layer(area, |r| {
                scene(Kind::Tape, &[-0.04, self.seed, 92.0, 25.0], &[c, shadow]).paint(r, area);
            });
        }
        if let (Sheet::Snap { pic, rim, film, .. }, true) = (self.sheet, s.film < 1.0) {
            // The picture comes out of the milky film slowly.
            let up = Vector::new(0.0, rim + pic.height / 2.0 - b.height / 2.0);
            let (sin, cos) = angle.sin_cos();
            let c = Point::new(mid.x - up.y * sin, mid.y + up.y * cos);
            let half = (pic.width.max(pic.height)) * 0.5 + pic.width * angle.sin().abs() + 2.0;
            let area = Rectangle::new(c, Size::ZERO).expand(half);
            if let Some(clip) = area.intersection(viewport) {
                r.with_layer(clip, |r| {
                    let p = [angle, s.film, pic.width, pic.height];
                    scene(Kind::Film, &p, &[film]).paint(r, area);
                });
            }
        }
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        r: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, r)
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        r: &Renderer,
        viewport: &Rectangle,
        t: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, r, viewport, t)
    }
}

impl<'a> From<Lean<'a>> for Element<'a, Message> {
    fn from(l: Lean<'a>) -> Self {
        Element::new(l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_swings_and_then_lies_still() {
        let mut s = State {
            key: 0,
            hot: Fade::default(),
            over: false,
            swing: 0.13,
            speed: 0.9,
            film: 0.0,
            last: None,
        };
        let mut lowest = 0.0f32;
        for _ in 0..240 {
            s.step(1.0 / 60.0);
            lowest = lowest.min(s.swing);
            assert!(s.swing.abs() < 0.2, "it does not turn over");
        }
        assert!(lowest < -0.01, "it goes past its place once");
        assert!(s.rests());
    }
}
