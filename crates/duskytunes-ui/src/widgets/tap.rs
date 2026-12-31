//! What a click looks like: chips of stone, a ripple, pixels, a splash of ink. Buttons and rows
//! only note where they were pressed. It is drawn above everything, because the thing that was
//! pressed is often gone a moment later.

use super::fade::still;
use super::scene::{scene, Kind};
use crate::face::{self, Face};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme};
use std::cell::{Cell, RefCell};
use std::time::Instant;

const MOST: usize = 4;
const REACH: f32 = 56.0;

struct Tap {
    at: Point,
    on: Rectangle,
    round: f32,
    since: Option<Instant>,
    t: f32,
}

thread_local! {
    static TAPS: RefCell<Vec<Tap>> = RefCell::default();
    /// Inside something scrolled the pointer is reported elsewhere, so the real place is kept.
    static REAL: Cell<Option<Point>> = const { Cell::new(None) };
    static INKS: Cell<[Color; 3]> = const { Cell::new([Color::WHITE; 3]) };
}

/// `at` is where in the window, `on` the pressed thing itself.
pub fn tapped(at: Point, on: Rectangle, round: f32) {
    let Some(real) = REAL.take().filter(|_| !still()) else { return };
    let (at, on) = (real, on + (real - at));
    // Signs without a plate get a round ripple, larger things soft corners.
    let short = on.width.min(on.height);
    let round = match round {
        r if r > 0.0 => r,
        _ if short <= 48.0 => short / 2.0,
        _ => 18.0,
    };
    TAPS.with_borrow_mut(|all| {
        if all.len() == MOST {
            all.remove(0);
        }
        all.push(Tap { at, on, round, since: None, t: 0.0 });
    });
}

/// For things that answer a click in their own way.
pub fn hush() {
    REAL.set(None);
}

pub fn inks() -> [Color; 3] {
    INKS.get()
}

fn lasts() -> f32 {
    match face::now() {
        Face::Material | Face::Glass => 0.52,
        Face::Ink => 0.56,
        Face::Arcade => 0.36,
        _ => 0.42,
    }
}

pub struct Taps {
    inks: [Color; 3],
}
pub fn taps(inks: [Color; 3]) -> Taps {
    INKS.set(inks);
    Taps { inks }
}

impl<M> Widget<M, Theme, Renderer> for Taps {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Length::Fill, Length::Fill)
    }
    fn update(
        &mut self,
        _: &mut Tree,
        event: &Event,
        _: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event {
            REAL.set(cursor.position());
        }
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return };
        TAPS.with_borrow_mut(|all| {
            for tap in all.iter_mut() {
                let since = *tap.since.get_or_insert(*now);
                tap.t = now.saturating_duration_since(since).as_secs_f32() / lasts();
            }
            all.retain(|tap| tap.t < 1.0);
            if !all.is_empty() {
                shell.request_redraw();
            }
        });
    }
    fn draw(
        &self,
        _: &Tree,
        r: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        TAPS.with_borrow(|all| {
            if all.is_empty() {
                return;
            }
            r.with_layer(layout.bounds(), |r| {
                for tap in all {
                    // Only the ripple stays inside of what was pressed.
                    let inside = face::now() == Face::Material;
                    let reach = Size::new(REACH * 2.0, REACH * 2.0);
                    let corner = Point::new(tap.at.x - REACH, tap.at.y - REACH);
                    let b = if inside { tap.on } else { Rectangle::new(corner, reach) };
                    let seed = (tap.at.x * 0.37 + tap.at.y * 0.61) % 50.0;
                    let mid = (tap.at.x - b.x, tap.at.y - b.y);
                    let p = [tap.t, face::now() as u8 as f32, mid.0, mid.1, seed];
                    let round = if inside { tap.round } else { 0.0 };
                    scene(Kind::Tap, &p, &self.inks).round(round).paint(r, b);
                }
            });
        });
    }
}

impl<'a, M: 'a> From<Taps> for Element<'a, M> {
    fn from(t: Taps) -> Self {
        Element::new(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn many_quick_clicks_do_not_pile_up() {
        for i in 0..20 {
            REAL.set(Some(Point::new(i as f32, 0.0)));
            tapped(Point::new(i as f32, 300.0), Rectangle::default(), 0.0);
        }
        TAPS.with_borrow(|all| {
            assert_eq!(all.len(), MOST);
            assert_eq!(all[MOST - 1].at.x, 19.0, "the newest is kept");
        });
    }
}
