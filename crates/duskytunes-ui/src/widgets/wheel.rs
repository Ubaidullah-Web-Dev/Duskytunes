//! Smooth scrolling with the user's scroll speed. A wheel starts softly and keeps its speed from
//! notch to notch, a touchpad follows the fingers and rolls out when they leave it.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Shell};
use iced::mouse::ScrollDelta;
use iced::{window, Element, Event, Length, Rectangle, Size, Vector};
use std::time::Instant;

const NOTCH: f32 = 75.0;
/// How quickly the page follows a wheel and fingers.
const WHEEL: f32 = 26.0;
const FINGERS: f32 = 80.0;
/// Fingers that say nothing for so long have left the touchpad.
const GONE: f32 = 0.03;
/// How long it rolls, and from which speed on.
const ROLLS: f32 = 0.27;
const SLOW: f32 = 260.0;
const FAST: f32 = 5000.0;
/// The speed of the fingers is what they did in this time.
const LATELY: f32 = 0.06;

pub struct Wheel<'a, M, T, R> {
    content: Element<'a, M, T, R>,
    factor: f32,
}

pub fn wheel<'a, M, T, R>(
    factor: f32,
    content: impl Into<Element<'a, M, T, R>>,
) -> Wheel<'a, M, T, R> {
    Wheel { content: content.into(), factor }
}

#[derive(Default)]
struct Glide {
    left: Vector,
    /// In pixels per second.
    speed: Vector,
    /// How fast it goes on without anybody.
    rolls: Vector,
    fingers: Vec<(Instant, Vector)>,
    pull: f32,
    last: Option<Instant>,
}

impl Glide {
    fn push(&mut self, by: Vector, pull: f32) {
        // Turning the other way stops the glide at once.
        let along = self.speed + self.rolls;
        let back = |a: f32, b: f32| a * b < 0.0;
        if back(self.left.y, by.y) || back(self.left.x, by.x) || back(along.y, by.y) {
            (self.left, self.speed) = (Vector::ZERO, Vector::ZERO);
        }
        self.rolls = Vector::ZERO;
        self.left = self.left + by;
        self.pull = pull;
    }
    fn wheel(&mut self, by: Vector) {
        self.fingers.clear();
        self.push(by, WHEEL);
    }
    fn touch(&mut self, by: Vector, now: Instant) {
        self.fingers.retain(|f| now.saturating_duration_since(f.0).as_secs_f32() < LATELY);
        self.fingers.push((now, by));
        self.push(by, FINGERS);
    }
    fn moves(&self) -> bool {
        self.left != Vector::ZERO || self.rolls != Vector::ZERO || !self.fingers.is_empty()
    }
    fn stop(&mut self) {
        *self = Glide::default();
    }
    /// How fast the fingers were when they left, once they have.
    fn left_behind(&mut self, now: Instant) -> Option<Vector> {
        let (first, last) = (self.fingers.first()?.0, self.fingers.last()?.0);
        if now.saturating_duration_since(last).as_secs_f32() < GONE {
            return None;
        }
        let all = std::mem::take(&mut self.fingers);
        let long = last.saturating_duration_since(first).as_secs_f32();
        if all.len() < 3 || long < 0.012 {
            return None;
        }
        // The first one tells what happened before the time that is measured.
        let sum = all[1..].iter().fold(Vector::ZERO, |sum, f| sum + f.1);
        let speed = sum * (1.0 / long);
        let much = speed.x.hypot(speed.y);
        (much > SLOW).then(|| speed * (FAST / much).min(1.0))
    }
    fn step(&mut self, now: Instant) -> Vector {
        let dt = self
            .last
            .map_or(0.016, |l| now.saturating_duration_since(l).as_secs_f32().clamp(0.001, 0.05));
        self.last = Some(now);
        if let Some(v) = self.left_behind(now) {
            self.rolls = v;
        }
        // A spring that never swings back, worked out exactly, so that slow frames change nothing.
        let (w, fade) = (self.pull, (-self.pull * dt).exp());
        let one = |left: f32, v: f32| {
            let k = v - w * left;
            ((k * dt - left) * fade + left, (v - w * k * dt) * fade)
        };
        let (x, vx) = one(self.left.x, self.speed.x);
        let (y, vy) = one(self.left.y, self.speed.y);
        let mut by = Vector::new(x, y);
        self.left = self.left - by;
        self.speed = Vector::new(vx, vy);
        if self.left.x.abs() + self.left.y.abs() < 0.5 && vx.abs() + vy.abs() < 30.0 {
            by = by + self.left;
            (self.left, self.speed) = (Vector::ZERO, Vector::ZERO);
        }
        if self.rolls != Vector::ZERO {
            let slower = (-dt / ROLLS).exp();
            by = by + self.rolls * (ROLLS * (1.0 - slower));
            self.rolls = self.rolls * slower;
            if self.rolls.x.hypot(self.rolls.y) < 14.0 {
                self.rolls = Vector::ZERO;
            }
        }
        if !self.moves() {
            self.last = None;
        }
        by
    }
}

impl<M, T, R: renderer::Renderer> Widget<M, T, R> for Wheel<'_, M, T, R> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Glide>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Glide::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }
    fn layout(&mut self, tree: &mut Tree, r: &R, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], r, limits)
    }
    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, r: &R, op: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, r, op);
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        r: &R,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let glide = tree.state.downcast_mut::<Glide>();
        match event {
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if cursor.is_over(layout.bounds()) {
                    match *delta {
                        ScrollDelta::Lines { x, y } => {
                            glide.wheel(Vector::new(x, y) * (NOTCH * self.factor));
                        }
                        ScrollDelta::Pixels { x, y } => {
                            glide.touch(Vector::new(x, y) * self.factor, Instant::now());
                        }
                    }
                    shell.request_redraw();
                    shell.capture_event();
                }
                return;
            }
            // A press holds the page.
            Event::Mouse(mouse::Event::ButtonPressed(_)) => glide.stop(),
            Event::Window(window::Event::RedrawRequested(now)) if glide.moves() => {
                let by = glide.step(*now);
                if glide.moves() {
                    shell.request_redraw();
                }
                let moved = wheel_event(by);
                let child = &mut tree.children[0];
                self.content
                    .as_widget_mut()
                    .update(child, &moved, layout, cursor, r, clipboard, shell, viewport);
            }
            _ => {}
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
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        r: &R,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, r)
    }
    fn draw(
        &self,
        tree: &Tree,
        r: &mut R,
        theme: &T,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(&tree.children[0], r, theme, style, layout, cursor, viewport);
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        r: &R,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, T, R>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            r,
            viewport,
            translation,
        )
    }
}

fn wheel_event(by: Vector) -> Event {
    Event::Mouse(mouse::Event::WheelScrolled { delta: ScrollDelta::Pixels { x: by.x, y: by.y } })
}

impl<'a, M: 'a, T: 'a, R: renderer::Renderer + 'a> From<Wheel<'a, M, T, R>>
    for Element<'a, M, T, R>
{
    fn from(w: Wheel<'a, M, T, R>) -> Self {
        Element::new(w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const FRAME: Duration = Duration::from_millis(16);
    fn down(y: f32) -> Vector {
        Vector::new(0.0, -y)
    }
    /// What each frame moves until it rests.
    fn run(g: &mut Glide, mut now: Instant) -> Vec<f32> {
        let mut all = Vec::new();
        while g.moves() {
            all.push(-g.step(now).y);
            now += FRAME;
            assert!(all.len() < 400, "it never rests");
        }
        all
    }

    #[test]
    fn a_notch_starts_softly_and_travels_its_whole_distance() {
        let mut g = Glide::default();
        g.wheel(down(187.5));
        let all = run(&mut g, Instant::now());
        assert!((all.iter().sum::<f32>() - 187.5).abs() < 0.01);
        assert!((10..=24).contains(&all.len()), "{}", all.len());
        assert!(all[0] < 187.5 * 0.12, "no jump: {}", all[0]);
        assert!(all.iter().all(|v| (0.0..36.0).contains(v)), "{all:?}");
    }

    #[test]
    fn the_next_notch_goes_on_at_the_same_speed() {
        let (mut g, mut now) = (Glide::default(), Instant::now());
        g.wheel(down(187.5));
        let mut before = 0.0;
        for _ in 0..5 {
            before = -g.step(now).y;
            now += FRAME;
        }
        g.wheel(down(187.5));
        assert!(-g.step(now).y >= before * 0.95);
        g.wheel(down(-40.0));
        assert_eq!(g.left.y, 40.0, "turning back wins at once");
        assert!(g.step(now + FRAME).y > 0.0);
    }

    /// Fingers that move this far eight times, 8 ms apart, and then leave.
    fn swipe(px: f32) -> f32 {
        let (mut g, mut now) = (Glide::default(), Instant::now());
        for _ in 0..8 {
            g.touch(down(px), now);
            now += FRAME / 2;
        }
        run(&mut g, now).iter().sum::<f32>() - 8.0 * px
    }

    #[test]
    fn a_swipe_rolls_out_and_a_slow_one_stays_where_it_is() {
        assert!((250.0..700.0).contains(&swipe(12.0)), "{}", swipe(12.0));
        assert!(swipe(1.0).abs() < 0.1, "{}", swipe(1.0));
    }

    #[test]
    fn fingers_that_come_back_catch_the_page() {
        let (mut g, mut now) = (Glide::default(), Instant::now());
        for _ in 0..8 {
            g.touch(down(12.0), now);
            now += FRAME / 2;
        }
        now += FRAME * 4;
        g.step(now);
        assert!(g.rolls.y < 0.0);
        g.touch(down(1.0), now);
        assert_eq!(g.rolls, Vector::ZERO);
    }
}
