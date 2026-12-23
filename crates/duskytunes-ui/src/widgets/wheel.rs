//! WheelScroller.qml for everything inside it: the user's scroll factor, and a short glide per
//! notch instead of a jump. A touchpad already moves smoothly and is only scaled.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Shell};
use iced::mouse::ScrollDelta;
use iced::{window, Element, Event, Length, Rectangle, Size, Vector};
use std::time::Instant;

/// Pixels a notch moves at factor 1.
const NOTCH: f32 = 75.0;
/// The glide's time constant, in seconds: most of the way within 120 ms.
const EASE: f32 = 0.035;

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
    last: Option<Instant>,
}

impl Glide {
    fn push(&mut self, by: Vector) {
        // Turning the wheel back stops the glide instead of fighting it.
        if self.left.y * by.y < 0.0 || self.left.x * by.x < 0.0 {
            self.left = Vector::ZERO;
        }
        self.left = self.left + by;
    }
    /// How far to move this frame.
    fn step(&mut self, now: Instant) -> Vector {
        let dt = self
            .last
            .map_or(0.016, |l| now.saturating_duration_since(l).as_secs_f32().clamp(0.001, 0.1));
        self.last = Some(now);
        let mut by = self.left * (1.0 - (-dt / EASE).exp());
        if (self.left.x - by.x).abs() + (self.left.y - by.y).abs() < 1.0 {
            by = self.left;
        }
        self.left = self.left - by;
        if self.left == Vector::ZERO {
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
        let mut send = None;
        match event {
            Event::Mouse(mouse::Event::WheelScrolled { delta: ScrollDelta::Lines { x, y } }) => {
                if cursor.is_over(layout.bounds()) {
                    glide.push(Vector::new(*x, *y) * (NOTCH * self.factor));
                    shell.request_redraw();
                    shell.capture_event();
                }
                return;
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta: ScrollDelta::Pixels { x, y } }) => {
                glide.left = Vector::ZERO;
                send = Some(Vector::new(*x, *y) * self.factor);
            }
            Event::Window(window::Event::RedrawRequested(now)) if glide.left != Vector::ZERO => {
                let by = glide.step(*now);
                if glide.left != Vector::ZERO {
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
        let scaled = send.map(wheel_event);
        let event = scaled.as_ref().unwrap_or(event);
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
    #[test]
    fn a_notch_travels_its_whole_distance_quickly() {
        let mut g = Glide::default();
        g.push(Vector::new(0.0, -187.5));
        let (mut at, mut now, mut frames) = (0.0, Instant::now(), 0);
        while g.left != Vector::ZERO {
            at += g.step(now).y;
            now += Duration::from_millis(16);
            frames += 1;
        }
        assert!((at + 187.5).abs() < 0.01, "{at}");
        assert!((5..=16).contains(&frames), "{frames}");
        g.push(Vector::new(0.0, -100.0));
        g.push(Vector::new(0.0, 40.0));
        assert_eq!(g.left.y, 40.0, "turning back wins at once");
    }
}
