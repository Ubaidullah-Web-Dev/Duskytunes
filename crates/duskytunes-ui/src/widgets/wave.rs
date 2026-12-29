//! When a page opens, its songs and cards come in one after the other, starting at the top left.
//! There is one clock for the whole page, so rows that appear later by scrolling are simply there.

use super::fade::still;
use crate::face::{self, Face};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::{
    window, Element, Event, Length, Rectangle, Renderer, Size, Theme, Transformation, Vector,
};
use std::cell::Cell;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Instant;

/// The last ones start this much later than the first.
const LATEST: f32 = 0.42;

#[derive(Clone, Copy)]
struct Clock {
    key: u64,
    since: Option<Instant>,
    gone: f32,
}
thread_local! {
    static CLOCK: Cell<Clock> = const { Cell::new(Clock { key: 0, since: None, gone: 9.0 }) };
}

/// Called while the page is built. A new key starts the clock again.
pub fn begin(key: impl Hash) {
    let mut h = DefaultHasher::new();
    key.hash(&mut h);
    let key = h.finish();
    CLOCK.with(|c| {
        if c.get().key != key {
            c.set(Clock { key, since: None, gone: if still() { 9.0 } else { 0.0 } });
        }
    });
}

fn tick(now: Instant) -> f32 {
    CLOCK.with(|c| {
        let mut k = c.get();
        if k.gone < 9.0 {
            let since = *k.since.get_or_insert(now);
            k.gone = now.saturating_duration_since(since).as_secs_f32();
            if k.gone > LATEST + 1.0 {
                k.gone = 9.0;
            }
            c.set(k);
        }
        k.gone
    })
}

/// How far something at this place has come after `gone` seconds.
fn along(gone: f32, b: Rectangle, view: Rectangle) -> f32 {
    let (x, y) = ((b.x - view.x).max(0.0), (b.y - view.y).max(0.0));
    let late = (y * 0.00052 + x * 0.00016).min(LATEST);
    let lasts = if face::now() == Face::Arcade { 0.2 } else { 0.38 };
    ((gone - late) / lasts).clamp(0.0, 1.0)
}

pub struct Wave<'a, M> {
    content: Element<'a, M>,
}
pub fn wave<'a, M>(content: impl Into<Element<'a, M>>) -> Wave<'a, M> {
    Wave { content: content.into() }
}

fn scaled(b: Rectangle, k: f32) -> Transformation {
    let c = b.center();
    Transformation::translate(c.x, c.y)
        * Transformation::scale(k)
        * Transformation::translate(-c.x, -c.y)
}

/// What is visible of it at `t`, and where its content is meanwhile.
fn pose(b: Rectangle, t: f32) -> (Rectangle, Transformation) {
    let k = 1.0 - (1.0 - t).powi(3);
    // Goes a little too far and comes back.
    let past = 1.0 + 2.2 * (t - 1.0).powi(3) + 1.2 * (t - 1.0).powi(2);
    // Cards have shadows and rings around them.
    let room = b.expand(12.0);
    match face::now() {
        // Like a gate: opens from the middle.
        Face::Lithic => {
            let w = room.width * k;
            let open = Rectangle { x: b.center_x() - w / 2.0, width: w, ..room };
            (open, Transformation::translate(0.0, 10.0 * (1.0 - k)))
        }
        Face::Minimal => {
            let open = Rectangle { width: room.width * k, ..room };
            (open, Transformation::translate(-22.0 * (1.0 - k), 0.0))
        }
        Face::Material | Face::Comic => {
            let from = if face::now() == Face::Comic { 0.55 } else { 0.72 };
            (room.expand(b.width * 0.1), scaled(b, (from + (1.0 - from) * past).max(0.05)))
        }
        Face::Glass => {
            let h = room.height * k;
            let open = Rectangle { y: b.center_y() - h / 2.0, height: h, ..room };
            (open, scaled(b, 0.92 + 0.08 * k))
        }
        // Lines rise out of the line below them.
        Face::Magazine => (b, Transformation::translate(0.0, b.height * (1.0 - k))),
        Face::Arcade => {
            let down = ((1.0 - t) * 4.0).ceil() * 6.0;
            (room.expand(24.0), Transformation::translate(0.0, down))
        }
        // Written from left to right.
        Face::Ink => {
            let open = Rectangle { width: room.width * k, ..room };
            (open, Transformation::IDENTITY)
        }
        // Comes round on its orbit.
        Face::Cosmos => {
            let turn = (1.0 - k) * 1.1;
            let far = 96.0;
            let by = Transformation::translate(far * turn.sin(), far * (1.0 - turn.cos()));
            (room.expand(110.0), by * scaled(b, 0.86 + 0.14 * k))
        }
        // Painted from top to bottom in a few steps, as a slow computer did.
        Face::Desktop => {
            let open = Rectangle { height: room.height * (t * 5.0).ceil() / 5.0, ..room };
            (open, Transformation::IDENTITY)
        }
        // The curtain goes up.
        Face::Deco => {
            let h = room.height * k;
            let open = Rectangle { y: room.y + room.height - h, height: h, ..room };
            (open, Transformation::translate(0.0, 14.0 * (1.0 - k)))
        }
        // Laid down on the page.
        Face::Scrapbook => {
            let large = 1.0 + 0.16f32.min(40.0 / b.width.max(1.0)) * (1.0 - past);
            let down = Transformation::translate(0.0, -16.0 * (1.0 - k));
            (room.expand(40.0), down * scaled(b, large))
        }
        // The camera moves back while the screen gets higher.
        Face::Cinema => {
            let h = room.height * (0.24 + 0.76 * k);
            let open = Rectangle { y: b.center_y() - h / 2.0, height: h, ..room };
            (open, scaled(b, 1.16 - 0.16 * k))
        }
        // Climbs up to its place from the lower left.
        Face::Summit => {
            let from = 1.0 - (1.0 - t).powi(3);
            let step = (t * std::f32::consts::PI * 3.0).sin().abs() * (1.0 - t) * 5.0;
            (
                room.expand(40.0),
                Transformation::translate(-26.0 * (1.0 - from), 24.0 * (1.0 - from) - step),
            )
        }
        // Comes up again like a key that was let go.
        Face::Piano => {
            let from = 1.0 - (1.0 - t).powi(4);
            let after = (t * 9.0).sin() * (1.0 - t).powi(2) * 3.0;
            (room.expand(40.0), Transformation::translate(0.0, 26.0 * (1.0 - from) - after))
        }
        // Turned over like a flap, from its upper edge.
        Face::Departures => {
            let open = Rectangle { height: room.height * k.max(0.01), ..room };
            (open, Transformation::translate(0.0, -14.0 * (1.0 - past)))
        }
        // Comes up from below and bobs until it lies still.
        Face::Pool => {
            let sway = (1.0 - k) * (t * 9.0).sin() * 5.0;
            (room.expand(50.0), Transformation::translate(sway, 52.0 * (1.0 - past)))
        }
        // Hung up, a little too low at first.
        Face::Gallery => (room.expand(40.0), Transformation::translate(0.0, -26.0 * (1.0 - past))),
        // A drop rises, goes a little too far and settles.
        Face::Mercury => {
            let by = Transformation::translate(0.0, 44.0 * (1.0 - past));
            (room.expand(50.0), by * scaled(b, 0.84 + 0.16 * past))
        }
        // It comes out of the dots, see `draw`.
        Face::Dither => (room.expand(8.0), Transformation::IDENTITY),
        // Uncovered along one ruler, then pushed into place along the other.
        Face::Blueprint => {
            let first = 1.0 - (1.0 - (t / 0.62).min(1.0)).powi(3);
            let then = ((t - 0.5) / 0.5).clamp(0.0, 1.0);
            let then = then * then * (3.0 - 2.0 * then);
            let open = Rectangle { width: room.width * first, ..room.expand(14.0) };
            (open, Transformation::translate(0.0, 13.0 * (1.0 - then)))
        }
        // Dealt across the table.
        Face::Cards => {
            let by = Transformation::translate(64.0 * (1.0 - past), -34.0 * (1.0 - k));
            (room.expand(70.0), by * scaled(b, 0.93 + 0.07 * k))
        }
        // Races in from the left and brakes a little late.
        Face::Prix => (room, Transformation::translate(-room.width * 0.7 * (1.0 - past), 0.0)),
        // Rolls down into its window like the date at midnight.
        Face::Chrono => {
            (b.expand(4.0), Transformation::translate(0.0, -(b.height + 4.0) * (1.0 - past)))
        }
        // Runs in from the right and stops in its place.
        Face::Metro => (room, Transformation::translate(room.width * (1.0 - k), 0.0)),
    }
}

impl<M> Widget<M, Theme, Renderer> for Wave<'_, M> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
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
            let b = layout.bounds();
            if tick(*now) < 9.0 && b.intersects(viewport) {
                shell.request_redraw();
            }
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
        let (c, tree) = (self.content.as_widget(), &tree.children[0]);
        let (b, gone) = (layout.bounds(), CLOCK.with(|c| c.get().gone));
        let t = if gone >= 9.0 { 1.0 } else { along(gone, b, *viewport) };
        if t >= 1.0 {
            return c.draw(tree, r, theme, style, layout, cursor, viewport);
        }
        if t <= 0.0 {
            return;
        }
        let (open, to) = pose(b, t);
        let Some(clip) = open.intersection(viewport) else { return };
        let seen = match face::now() {
            Face::Scrapbook => (t * 2.6).min(1.0),
            Face::Summit => (t * 2.4).min(1.0),
            Face::Piano => (t * 2.6).min(1.0),
            Face::Departures => (t * 3.0).min(1.0),
            Face::Pool => (t * 2.4).min(1.0),
            // A lamp goes on, and flickers once.
            Face::Gallery => crate::face::flicker(t),
            Face::Mercury => (t * 2.2).min(1.0),
            Face::Dither => t * t * (3.0 - 2.0 * t),
            _ => 1.0,
        };
        iced_wgpu::fading::faded(seen, || {
            r.with_layer(clip, |r| {
                r.with_transformation(to, |r| {
                    // Covers cut themselves off at the edge they are told, not at the one around
                    // them.
                    c.draw(tree, r, theme, style, layout, cursor, &(clip * to.inverse()));
                });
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

impl<'a, M: 'a> From<Wave<'a, M>> for Element<'a, M> {
    fn from(w: Wave<'a, M>) -> Self {
        Element::new(w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::Point;
    use std::time::Duration;
    #[test]
    fn the_top_comes_first_and_everything_is_there_at_the_end() {
        let view = Rectangle::new(Point::new(0.0, 500.0), Size::new(1000.0, 800.0));
        let row = |y| Rectangle::new(Point::new(0.0, y), Size::new(900.0, 50.0));
        assert!(along(0.2, row(500.0), view) > along(0.2, row(900.0), view));
        assert_eq!(along(LATEST + 0.4, row(9000.0), view), 1.0);
        let t = Instant::now();
        begin("a page");
        assert_eq!(tick(t), 0.0);
        assert!(tick(t + Duration::from_millis(200)) < 1.0);
        begin("a page");
        assert_eq!(tick(t + Duration::from_secs(3)), 9.0, "the same page does not start again");
        begin("another");
        assert_eq!(tick(t + Duration::from_secs(4)), 0.0);
    }
}
