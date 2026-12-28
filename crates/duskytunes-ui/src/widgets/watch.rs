//! The watch of Chrono. Its large hand goes round once in a song and can be pulled along the ring,
//! the small dials are the volume and the queue, and the two keys beside the crown start, stop and
//! begin again. When nothing is there to play it tells the time.

use super::fade::{still, Fade, QUICK};
use super::glide::Glide;
use super::scene::{scene, waits, Kind};
use crate::app::Message;
use crate::theme::alpha;
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self, Renderer as _};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::alignment::Vertical;
use iced::{
    window, Border, Color, Element, Event, Font, Length, Pixels, Point, Rectangle, Renderer, Size,
    Theme, Vector,
};
use std::time::Duration;

/// The case, as a part of half the size. Its shade and the crown need the rest.
const CASE: f32 = 0.9;
/// The seat of the cover, and where the small dials lie, as parts of the case.
const SEAT: f32 = 0.4;
const AWAY: f32 = 0.605;
const LITTLE: f32 = 0.165;
/// From here on outwards is the ring.
const RING: f32 = 0.825;

/// How wide a cover is that fits into a watch of this size.
pub fn seat(size: f32) -> f32 {
    (size * CASE * SEAT).round()
}

#[derive(Debug, Clone, Copy)]
pub struct Inks {
    pub metal: [Color; 2],
    pub dial: [Color; 2],
    /// What is printed on the dial.
    pub print: Color,
    pub ring: Color,
    pub marks: Color,
    /// The marks the song has passed.
    pub lit: Color,
    pub hand: Color,
}

pub struct Watch<'a> {
    pub size: f32,
    pub cover: Element<'a, Message>,
    /// 0 for how long it is if there is no song.
    pub max: f64,
    pub value: f64,
    pub run: f64,
    /// 0 to 100.
    pub volume: f64,
    /// How much of the queue is over.
    pub queue: f32,
    /// Whether the marks move with the music.
    pub live: bool,
    pub inks: Inks,
    pub font: Font,
}

/// What a place on the watch does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum On {
    Ring,
    Volume,
    Queue,
    Start,
    Again,
}

#[derive(Default)]
struct State {
    glide: Glide,
    held: Option<On>,
    over: Option<On>,
    near: Fade,
    press: [Fade; 2],
    volume: f32,
    queue: f32,
    /// Where the pointer is on the ring.
    at: f32,
    placed: bool,
}

/// How the ring is divided: all marks, and how many of them one large one stands for.
fn divided(max: f64) -> (f32, f32) {
    let minutes = (max / 60.0) as f32;
    match minutes {
        m if m <= 0.0 => (60.0, 5.0),
        m if m <= 1.0 => (m * 60.0, 10.0),
        m if m <= 13.0 => (m * 12.0, 12.0),
        m if m <= 26.0 => (m * 6.0, 6.0),
        m if m <= 100.0 => (m, 5.0),
        m => (m / 5.0, 6.0),
    }
}
/// The numbers beside the large marks: how far round they stand, and what they say.
fn numbers(max: f64) -> Vec<(f32, String)> {
    let (all, of) = divided(max);
    let n = (all / of).floor() as usize;
    let each = if max <= 0.0 {
        5
    } else {
        ((of as f64 / all as f64 * max) / if max <= 60.0 { 1.0 } else { 60.0 }).round() as usize
    };
    let every = n.div_ceil(12).max(1);
    let at = |i: usize| i as f32 * of / all;
    (0..=n)
        .step_by(every)
        // The last one must not run into the first.
        .filter(|i| *i == 0 || at(*i) < 0.985)
        .map(|i| (at(i), if i == 0 && max <= 0.0 { 60 } else { i * each }.to_string()))
        .collect()
}
/// 0 to 1 from the top and to the right.
fn turned(v: Vector) -> f32 {
    (v.x.atan2(-v.y) / std::f32::consts::TAU).rem_euclid(1.0)
}
/// The volume for a place on its dial, which is open at the bottom.
fn loud(turn: f32) -> f64 {
    match (turn - 0.625).rem_euclid(1.0) {
        t if t <= 0.75 => (t / 0.75 * 100.0) as f64,
        t if t < 0.875 => 100.0,
        _ => 0.0,
    }
}

impl Watch<'_> {
    fn case(&self) -> f32 {
        self.size / 2.0 * CASE
    }
    fn on(&self, b: Rectangle, p: Point) -> Option<On> {
        let v = (p - b.center()) * (1.0 / self.case());
        let r = v.x.hypot(v.y);
        let dial = |x: f32| (v.x - x).hypot(v.y) < LITTLE;
        if dial(-AWAY) {
            return Some(On::Volume);
        }
        if dial(AWAY) {
            return Some(On::Queue);
        }
        if (RING..1.0).contains(&r) && self.max > 0.0 {
            return Some(On::Ring);
        }
        if (1.0..1.13).contains(&r) && self.max > 0.0 {
            let a = turned(v) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
            if (a.abs() - 0.5).abs() < 0.09 {
                return Some(if a < 0.0 { On::Start } else { On::Again });
            }
        }
        None
    }
    fn part(&self, b: Rectangle, p: Point) -> f64 {
        turned(p - b.center()) as f64
    }
    fn set_volume(&self, b: Rectangle, p: Point) -> Message {
        let mid = b.center() - Vector::new(AWAY * self.case(), 0.0);
        Message::Volume(loud(turned(p - mid)))
    }
}

impl Widget<Message, Theme, Renderer> for Watch<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.cover)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.cover));
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.size), Length::Fixed(self.size))
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, _: &layout::Limits) -> layout::Node {
        let all = Size::new(self.size, self.size);
        let limits = layout::Limits::new(Size::ZERO, all);
        let n = self.cover.as_widget_mut().layout(&mut tree.children[0], r, &limits);
        let s = n.size();
        let to = Point::new((all.width - s.width) / 2.0, (all.height - s.height) / 2.0);
        layout::Node::with_children(all, vec![n.move_to(to)])
    }
    fn operate(&mut self, tree: &mut Tree, l: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        if let Some(l) = l.children().next() {
            self.cover.as_widget_mut().operate(&mut tree.children[0], l, r, op);
        }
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
        let b = layout.bounds();
        let s = tree.state.downcast_mut::<State>();
        let here = cursor.position().filter(|p| viewport.contains(*p));
        let over = s.held.or_else(|| here.and_then(|p| self.on(b, p)));
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let (Some(on), Some(p)) = (over, here) {
                    s.held = Some(on);
                    shell.publish(match on {
                        On::Ring => Message::Seek(self.part(b, p) * self.max),
                        On::Volume => self.set_volume(b, p),
                        On::Queue => Message::Panel(false),
                        On::Start => Message::Call("toggle_pause", serde_json::json!({})),
                        On::Again => Message::Seek(0.0),
                    });
                    shell.request_redraw();
                    return shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let Some(on) = s.held.take() {
                    match on {
                        On::Ring | On::Again => shell.publish(Message::SeekDone),
                        On::Volume => shell.publish(Message::VolumeDone),
                        On::Queue | On::Start => {}
                    }
                    shell.request_redraw();
                    return shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if s.held.is_some() => {
                if let Some(p) = cursor.land().position() {
                    if s.held == Some(On::Volume) {
                        shell.publish(self.set_volume(b, p));
                    } else if s.held == Some(On::Ring) {
                        let was = s.glide.at / self.max.max(0.001);
                        // It cannot be pulled over the top from the end to the beginning.
                        let to = match self.part(b, p) {
                            to if to - was > 0.5 => 0.0,
                            to if was - to > 0.5 => 1.0,
                            to => to,
                        };
                        shell.publish(Message::Seek(to * self.max));
                    }
                }
                return shell.capture_event();
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                s.over = over;
                if let Some(p) = here.filter(|_| over == Some(On::Ring)) {
                    s.at = turned(p - b.center());
                }
                let mut moves = s.near.step(over == Some(On::Ring), *now, QUICK);
                for (f, on) in s.press.iter_mut().zip([On::Start, On::Again]) {
                    moves |= f.step(s.held == Some(on), *now, Duration::from_millis(70));
                }
                let pulled = s.held == Some(On::Ring);
                s.glide.step(self.value, self.run, self.max.max(0.001), pulled, *now);
                // The small hands swing to where they belong.
                let straight = still() || !s.placed || s.held == Some(On::Volume);
                for (at, to) in
                    [(&mut s.volume, self.volume as f32 / 100.0), (&mut s.queue, self.queue)]
                {
                    if straight || (to - *at).abs() < 0.002 {
                        *at = to;
                    } else {
                        *at += (to - *at) * 0.18;
                        moves = true;
                    }
                }
                s.placed = true;
                if b.intersects(viewport) {
                    let round = std::f32::consts::TAU * self.case() * 0.86;
                    let px = self.max / round.max(1.0) as f64;
                    if moves || waits(Kind::Watch) || s.glide.off(self.run) > px * 0.4 {
                        shell.request_redraw();
                    } else if let Some(a) = crate::ui::viz::beat(self.live, event) {
                        shell.request_redraw_at(a.into_inner().1);
                    } else if self.run > 0.0 {
                        let next = Duration::from_secs_f64((px * 0.4 / self.run).clamp(0.02, 1.0));
                        shell.request_redraw_at(*now + next);
                    } else if self.max <= 0.0 {
                        shell.request_redraw_at(*now + Duration::from_secs(10));
                    }
                }
            }
            _ => {}
        }
        let moved = matches!(event, Event::Mouse(mouse::Event::CursorMoved { .. }));
        if over != s.over || moved && over == Some(On::Ring) {
            shell.request_redraw();
        }
        if let Some(l) = layout.children().next() {
            let away = if over.is_some() { mouse::Cursor::Unavailable } else { cursor };
            let c = self.cover.as_widget_mut();
            c.update(&mut tree.children[0], event, l, away, r, clipboard, shell, viewport);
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
        let s = tree.state.downcast_ref::<State>();
        let b = layout.bounds();
        let Some(clip) = b.intersection(viewport) else { return };
        let (c, case) = (&self.inks, self.case());
        let (marks, bold) = divided(self.max);
        let known = self.max > 0.0;
        let at = if known { (s.glide.at / self.max).clamp(0.0, 1.0) as f32 } else { 0.0 };
        let p = [0.0, 0.0, 0.0, 0.0, SEAT, 1.0, s.press[0].at, s.press[1].at];
        let inks = [c.metal[0], c.metal[1], c.dial[0], c.dial[1], c.print, c.ring];
        scene(Kind::Watch, &p, &inks).paint(r, b);
        let passed = if known { (at * marks).floor() / marks } else { -1.0 };
        scene(Kind::Tally, &[passed, marks, bold], &[c.marks, c.lit]).live(self.live).paint(r, b);
        if let Some(l) = layout.children().next() {
            let e = self.cover.as_widget();
            e.draw(&tree.children[0], r, theme, style, l, cursor, viewport);
        }
        let mid = b.center();
        let words = |r: &mut Renderer, s: String, size: f32, at: Point, c: Color| {
            let t = text::Text {
                content: s,
                bounds: Size::new(200.0, size * 2.0),
                size: Pixels(size),
                line_height: text::LineHeight::Relative(1.2),
                font: self.font,
                align_x: text::Alignment::Center,
                align_y: Vertical::Center,
                shaping: text::Shaping::Auto,
                wrapping: text::Wrapping::None,
            };
            r.fill_text(t, at, c, clip);
        };
        if case >= 160.0 {
            let size = (case * 0.046).clamp(11.0, 18.0);
            for (turn, n) in numbers(self.max) {
                let a = turn * std::f32::consts::TAU;
                let far = case * 0.9415;
                let to = Point::new(mid.x + a.sin() * far, mid.y - a.cos() * far);
                let tone = if known && turn <= at { c.lit } else { c.marks };
                // Two digits are as wide as the ring.
                let size = if n.len() > 1 { size * 0.82 } else { size };
                words(r, n, size, to, tone);
            }
        }
        let little = case * LITTLE;
        if little >= 38.0 {
            // Down where the hand of the volume never goes.
            let size = (little * 0.23).clamp(9.5, 15.0);
            for (x, name) in [(-AWAY, "Volume"), (AWAY, "Queue")] {
                let to = Point::new(mid.x + x * case, mid.y + little * 0.63);
                words(r, name.into(), size, to, c.print);
            }
        }
        let (large, hours) = if known {
            (at, -1.0)
        } else {
            let (h, m) = crate::clock::now();
            (m as f32 / 60.0, (h % 12) as f32 / 12.0 + m as f32 / 720.0)
        };
        r.with_layer(clip, |r| {
            let p = [large, hours, s.volume, s.queue, if known { 0.86 } else { 0.76 }];
            scene(Kind::Hands, &p, &[c.hand, c.metal[1], Color::BLACK]).paint(r, b);
        });
        // Above the hands.
        r.with_layer(clip, |r| {
            // The time under the pointer, on a small plate inside of the ring.
            let k = s.near.at;
            if k > 0.02 && known && case >= 110.0 {
                let at = if s.held.is_some() { at } else { s.at };
                let a = at * std::f32::consts::TAU;
                let size = (case * 0.056).clamp(13.0, 19.0);
                let plate = Size::new(size * 3.3, size * 1.7);
                let far = case * RING - plate.width * 0.5 - 6.0 - 6.0 * (1.0 - k);
                let to = Point::new(mid.x + a.sin() * far, mid.y - a.cos() * far);
                let bounds =
                    Rectangle::new(to - Vector::new(plate.width / 2.0, plate.height / 2.0), plate);
                let border = Border { color: alpha(c.metal[0], k), width: 1.5, radius: 3.0.into() };
                let q = renderer::Quad { bounds, border, snap: false, ..Default::default() };
                r.fill_quad(q, alpha(c.ring, k));
                let time = crate::playback::fmt_time(at as f64 * self.max);
                words(r, time, size, to, alpha(c.lit, k));
            }
        });
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        r: &Renderer,
    ) -> mouse::Interaction {
        let s = tree.state.downcast_ref::<State>();
        let b = layout.bounds();
        let over = cursor.position().filter(|p| viewport.contains(*p));
        if s.held.is_some() || over.is_some_and(|p| self.on(b, p).is_some()) {
            return mouse::Interaction::Pointer;
        }
        let Some(l) = layout.children().next() else { return mouse::Interaction::default() };
        self.cover.as_widget().mouse_interaction(&tree.children[0], l, cursor, viewport, r)
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        r: &Renderer,
        viewport: &Rectangle,
        by: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let l = layout.children().next()?;
        self.cover.as_widget_mut().overlay(&mut tree.children[0], l, r, viewport, by)
    }
}

impl<'a> From<Watch<'a>> for Element<'a, Message> {
    fn from(w: Watch<'a>) -> Self {
        Element::new(w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_says_minutes_for_every_length() {
        let said = |max: f64| numbers(max).into_iter().map(|n| n.1).collect::<Vec<_>>();
        assert_eq!(said(468.0), ["0", "1", "2", "3", "4", "5", "6", "7"]);
        assert_eq!(said(0.0)[..3], ["60", "5", "10"]);
        assert_eq!(said(42.0), ["0", "10", "20", "30", "40"]);
        for max in [30.0, 61.0, 200.0, 240.0, 900.0, 3600.0, 9000.0, 36000.0] {
            let all = numbers(max);
            assert!(all.len() <= 13, "{max}: {}", all.len());
            assert!(all.windows(2).all(|w| w[1].0 - w[0].0 > 0.05), "{max}: too close");
            assert!(divided(max).0 <= 160.0, "{max}: too many marks");
            // A number stands where that time is.
            let unit = if max <= 60.0 { 1.0 } else { 60.0 };
            for (at, n) in &all {
                let n: f64 = n.parse().unwrap();
                assert!((n * unit / max - *at as f64).abs() < 0.002, "{max}: {n} at {at}");
            }
        }
    }

    #[test]
    fn the_volume_dial_is_open_at_the_bottom() {
        assert_eq!(loud(0.625), 0.0);
        assert!((loud(0.0) - 50.0).abs() < 0.01);
        assert!((loud(0.375) - 100.0).abs() < 0.01);
        assert_eq!((loud(0.45), loud(0.55)), (100.0, 0.0));
    }
}
