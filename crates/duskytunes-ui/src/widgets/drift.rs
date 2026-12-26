//! Lets the parts of a screen glide in one after another, and all out together.

use super::fade::still;
use crate::face::{self, Face};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::{Duration, Instant};

const COME: f32 = 0.62;
pub const GO: Duration = Duration::from_millis(170);

pub struct Drift<'a, M> {
    content: Element<'a, M>,
    key: u64,
    from: Vector,
    wait: f32,
    out: bool,
}

/// `nth`: its place in the order they come in.
pub fn drift<'a, M>(
    key: impl Hash,
    nth: usize,
    from: (f32, f32),
    content: impl Into<Element<'a, M>>,
) -> Drift<'a, M> {
    let mut h = DefaultHasher::new();
    key.hash(&mut h);
    Drift {
        content: content.into(),
        key: h.finish(),
        from: Vector::new(from.0, from.1),
        wait: nth as f32 * 0.045,
        out: false,
    }
}

impl<M> Drift<'_, M> {
    pub fn out(mut self, on: bool) -> Self {
        self.out = on;
        self
    }
}

struct State {
    key: u64,
    out: bool,
    since: Option<Instant>,
    /// How visible it was when it turned round.
    was: f32,
    at: f32,
}

/// How far along it is at `k`, the way the interface moves. May pass 1 before it settles.
fn eased(k: f32) -> f32 {
    let soft = 1.0 - (1.0 - k).powi(4);
    match face::now() {
        Face::Comic => {
            let t = k - 1.0;
            1.0 + 2.9 * t.powi(3) + 1.9 * t.powi(2)
        }
        Face::Material => {
            let t = k - 1.0;
            1.0 + 1.9 * t.powi(3) + 0.9 * t.powi(2)
        }
        _ => soft,
    }
}

impl<M> Widget<M, Theme, Renderer> for Drift<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State { key: self.key, out: self.out, since: None, was: 0.0, at: 0.0 })
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        if s.key != self.key {
            *s = State { key: self.key, out: self.out, since: None, was: 0.0, at: 0.0 };
        } else if s.out != self.out {
            (s.out, s.since, s.was) = (self.out, None, s.at);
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
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let s = tree.state.downcast_mut::<State>();
            let goal = if s.out { 0.0 } else { 1.0 };
            if s.at != goal {
                let past = now.saturating_duration_since(*s.since.get_or_insert(*now));
                let past = past.as_secs_f32();
                let k = if still() {
                    1.0
                } else if s.out {
                    past / GO.as_secs_f32()
                } else {
                    (past - self.wait).max(0.0) / COME
                };
                s.at = if k >= 1.0 {
                    goal
                } else if s.out {
                    s.was * (1.0 - k)
                } else {
                    // Never exactly at the goal while it still moves.
                    k.min(0.999)
                };
                if s.at != goal {
                    shell.request_redraw();
                }
            }
        }
        if self.out {
            return;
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
        let (c, t) = (self.content.as_widget(), &tree.children[0]);
        if s.at >= 1.0 {
            return c.draw(t, r, theme, style, layout, cursor, viewport);
        }
        if s.at <= 0.0 {
            return;
        }
        let (seen, to) = if s.out {
            (s.at, self.from * -0.5 * (1.0 - s.at))
        } else {
            ((s.at * 1.8).min(1.0), self.from * (1.0 - eased(s.at)))
        };
        iced_wgpu::fading::faded(seen, || {
            r.with_layer(*viewport, |r| {
                r.with_translation(to, |r| c.draw(t, r, theme, style, layout, cursor, viewport));
            });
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
        if self.out {
            return mouse::Interaction::default();
        }
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, r)
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        r: &Renderer,
        viewport: &Rectangle,
        t: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, r, viewport, t)
    }
}

impl<'a, M: 'a> From<Drift<'a, M>> for Element<'a, M> {
    fn from(d: Drift<'a, M>) -> Self {
        Element::new(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_interface_starts_away_and_ends_in_place() {
        for f in Face::ALL {
            face::put_on(f);
            assert!(eased(0.0).abs() < 0.01, "{f:?}");
            assert!((eased(1.0) - 1.0).abs() < 0.01, "{f:?}");
        }
        face::put_on(Face::Lithic);
    }
}
