//! The timelines of the other interfaces: line, wave, blocks, tube and brush stroke. Dragging works
//! the same for all.

use super::fade::{Fade, QUICK};
use super::glide::Glide;
use super::scene::{scene, Kind};
use crate::app::Message;
use crate::theme::{alpha, mix};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::widget::image::Handle;
use iced::{window, Border, Color, Element, Event, Length, Rectangle, Renderer, Size, Theme};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rail {
    Line(f32),
    Wave,
    Pixels,
    Stripes,
    Brush,
    Round(f32),
    Rule,
    /// The scale of an instrument, with a star on it.
    Ruler,
    /// A small planet on a thin line.
    Planet,
    /// Scribbled up and down as far as the song is, with a star at its end.
    Squiggle,
    /// The minutes of a watch, laid out straight, with its hand on them.
    Scale,
    /// A ruler with the minutes on it, and a pointer that stands on its tip. `ground`: what is behind.
    Minutes {
        ground: Color,
    },
    /// The hills of a song in dots, and the music pushes them up where it is.
    Ridge {
        seed: f32,
    },
    /// The way up a mountain. `slope`: where its ridge is. `k`: how large somebody is who walks there.
    /// `snow`: the colour of what is below, if it is drawn too.
    Way {
        alp: crate::face::Alp,
        slope: super::slope::Slope,
        k: f32,
        snow: Option<Color>,
    },
    /// A line of brass above the keys of a piano, which go down with the music. `over`: how far the keys
    /// run on over both ends. `keyed`: with keys below it.
    Keys {
        grand: crate::face::Grand,
        over: f32,
        keyed: bool,
    },
    /// A runway with a plane on it. `plane`: how long it is for the height. `strip`: with asphalt of its
    /// own.
    Runway {
        port: crate::face::Airport,
        plane: f32,
        strip: bool,
    },
    /// A lane with its rope, and somebody who swims in it. `over`: how far the rope runs on over both
    /// ends. `strip`: with water of its own.
    Lane {
        pool: crate::face::Basin,
        over: f32,
        swims: bool,
        strip: bool,
    },
    /// The way along a wall, and somebody walks it. `hangs`: with little pictures on the wall.
    Visit {
        coat: Color,
        mat: Color,
        shade: Color,
        hangs: bool,
    },
    /// Metal that flows, and takes up the drops that lie before it.
    Stream,
    /// A whole deck in one row, open as far as the song is.
    Ribbon {
        back: Color,
        lines: Color,
    },
    /// A straight with kerbs, and a car on it.
    Straight {
        road: Color,
        line: Color,
        kerb: Color,
        helmet: Color,
    },
    /// A groove with marks below it, and a key that is pushed along.
    Groove,
    /// A strip of film with pictures of the cover, in colour as far as the song is.
    Strip,
    /// A bar of gold with a diamond at every eighth. `ground`: what is behind it.
    Gems {
        ground: Color,
    },
    /// A train on its line. How thick the line is, how far its first and last stations are from the
    /// edges, whether the line runs on after the last one, and what is behind it.
    Train {
        thick: f32,
        first: f32,
        last: f32,
        on: bool,
        single: bool,
        ground: Color,
    },
}

/// The room a drop needs at both ends of a line of metal, less on a short one.
fn flow_end(wide: f32) -> f32 {
    (wide * 0.12).clamp(8.0, 22.0)
}

impl Rail {
    /// Where the song begins and ends, from the edges.
    fn ends(self, b: Rectangle) -> (f32, f32) {
        match self {
            Rail::Ribbon { .. } => {
                let [from, step, _, wide] = laid(b.size());
                (from, wide - step + from)
            }
            Rail::Train { first, last, .. } => (first, last),
            Rail::Ruler => (14.0, 14.0),
            Rail::Squiggle => (8.0, 8.0),
            Rail::Gems { .. } => (14.0, 14.0),
            Rail::Groove | Rail::Scale => (7.0, 7.0),
            Rail::Minutes { .. } => (ENDS, ENDS),
            Rail::Ridge { .. } => (4.0, 4.0),
            Rail::Way { slope, k, .. } => (0.0, b.width * (1.0 - slope.clear(k, b.width).peak)),
            Rail::Keys { over, .. } if over > 0.0 => (0.0, 0.0),
            Rail::Keys { .. } => (8.0, 8.0),
            Rail::Runway { plane, .. } => {
                let long = taxiing(b, plane);
                (long * 0.52, long * 0.52)
            }
            Rail::Lane { over, .. } if over > 0.0 => (0.0, 0.0),
            Rail::Lane { swims, .. } => {
                let long = if swims { swimmer(b).1 } else { 14.0 };
                (long * 0.7, long * 0.28)
            }
            Rail::Visit { .. } => (steps_in(b), steps_in(b)),
            Rail::Stream => (flow_end(b.width), flow_end(b.width)),
            Rail::Straight { .. } => (26.0, 14.0),
            _ => (0.0, 0.0),
        }
    }
}

/// So that whoever walks there is never cut off.
fn steps_in(b: Rectangle) -> f32 {
    (b.height * 0.26).clamp(8.0, 44.0)
}

/// How long the plane is. It is nearly as wide as it is long.
fn taxiing(b: Rectangle, k: f32) -> f32 {
    (b.height * 0.94 * k).clamp(14.0, 190.0)
}
/// How thick the balls of a lane are, and how long whoever swims there.
fn swimmer(b: Rectangle) -> (f32, f32) {
    let one = (b.height * 0.17).clamp(8.0, 15.0);
    (one, ((b.height - one * 2.5) / 0.5).clamp(18.0, 210.0))
}

pub struct Seek<'a> {
    pub rail: Rail,
    pub max: f64,
    pub value: f64,
    pub run: f64,
    pub height: f32,
    pub inks: [Color; 3],
    /// What is on the film.
    pub reel: Option<Handle>,
    pub moved: Box<dyn Fn(f64) -> Message + 'a>,
    pub done: Message,
}

#[derive(Default)]
struct State {
    held: bool,
    hot: Fade,
    over: bool,
    glide: Glide,
    /// Where the pointer is, for rails that show it.
    at: f32,
}

/// The room at both ends of a ruler, so that its pointer is never cut off.
const ENDS: f32 = 10.0;
/// Where the line of a ruler lies, how long its longest marks are, and whether numbers fit below.
fn ruled(h: f32) -> (f32, f32, bool) {
    let long = (h * 0.26).clamp(3.5, 17.0);
    let up = (long / 18.0).clamp(0.42, 1.15) * 25.0;
    let numbers = h >= 60.0;
    let low = long * 1.25 + if numbers { 17.0 } else { 0.0 };
    ((up + (h - up - low) / 2.0).max(up).min(h - long - 1.0).round() + 0.5, long, numbers)
}
/// How the deck lies in this much room: where it begins, how far one card is from the next, how many
/// there are, and how wide each is.
fn laid(b: Size) -> [f32; 4] {
    let tall = b.height * 0.8 - 3.0;
    let wide = (tall / super::deck::TALL).max(6.0);
    let room = b.width - 4.0 - wide;
    // Without room for their ranks they may lie closer.
    let least = if tall < 16.0 { wide * 1.12 } else { (tall * 0.33).max(15.0) };
    let n = [52.0, 39.0, 26.0, 13.0].into_iter().find(|n| room / (n - 1.0) >= least);
    let n = n.unwrap_or(9.0);
    [2.0, room / (n - 1.0), n, wide]
}
/// How long a card takes to be turned over, in seconds.
const TURNS: f64 = 0.6;

fn part(x: f32, b: Rectangle, (first, last): (f32, f32)) -> f64 {
    ((x - b.x - first) / (b.width - first - last).max(1.0)).clamp(0.0, 1.0) as f64
}
/// Whether the pointer is on the part that belongs to the song.
fn on_it(cursor: mouse::Cursor, b: Rectangle, rail: Rail) -> bool {
    let end = b.x + b.width - (rail.ends(b).1 - 24.0).max(0.0);
    let Some(p) = cursor.position_over(b).filter(|p| p.x <= end) else { return false };
    match rail {
        // Only near the ridge, or the whole window would belong to it.
        Rail::Way { slope, k, .. } if b.height > 120.0 => {
            let slope = slope.clear(k, b.width);
            let x = p.x - b.x;
            let near = |by: f32| (p.y - b.y - slope.at((x + by).max(0.0), b.width)).abs() < 24.0;
            near(0.0) || near(-10.0) || near(10.0)
        }
        _ => true,
    }
}

impl Widget<Message, Theme, Renderer> for Seek<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(self.height))
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Length::Fill, self.height)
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
        let (s, b) = (tree.state.downcast_mut::<State>(), layout.bounds());
        let over = on_it(cursor, b, self.rail);
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                s.held = true;
                if let Some(p) = cursor.position() {
                    shell.publish((self.moved)(part(p.x, b, self.rail.ends(b)) * self.max));
                }
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if s.held => {
                s.held = false;
                shell.publish(self.done.clone());
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if s.held => {
                if let Some(p) = cursor.land().position() {
                    shell.publish((self.moved)(part(p.x, b, self.rail.ends(b)) * self.max));
                }
                shell.capture_event();
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                s.over = over || s.held;
                if let Some(p) = cursor.position().filter(|_| s.over) {
                    s.at = part(p.x, b, self.rail.ends(b)) as f32;
                }
                if s.hot.step(s.over, *now, QUICK) {
                    shell.request_redraw();
                }
                s.glide.step(self.value, self.run, self.max, s.held, *now);
                if !b.intersects(viewport) {
                    return;
                }
                let px = self.max / b.width.max(1.0) as f64;
                let waves = matches!(self.rail, Rail::Wave | Rail::Squiggle) && s.glide.alive > 0.0;
                // The doors open and close.
                let train = matches!(self.rail, Rail::Train { .. });
                let waves = waves || train && (0.001..0.999).contains(&s.glide.alive);
                let waits = super::scene::waits;
                if train && waits(Kind::Track)
                    || self.rail == Rail::Ruler && waits(Kind::Ruler)
                    || self.rail == Rail::Squiggle && waits(Kind::Squiggle)
                    || matches!(self.rail, Rail::Gems { .. }) && waits(Kind::Gems)
                    || self.rail == Rail::Strip && waits(Kind::Holes)
                    || self.rail == Rail::Scale && waits(Kind::Scale)
                    || matches!(self.rail, Rail::Straight { .. }) && waits(Kind::Straight)
                    || matches!(self.rail, Rail::Ribbon { .. }) && waits(Kind::Spread)
                    || matches!(self.rail, Rail::Minutes { .. }) && waits(Kind::Rule)
                    || matches!(self.rail, Rail::Ridge { .. }) && waits(Kind::Ridge)
                    || self.rail == Rail::Stream && waits(Kind::Stream)
                    || matches!(self.rail, Rail::Visit { .. }) && waits(Kind::Visit)
                    || matches!(self.rail, Rail::Lane { .. }) && waits(Kind::Lane)
                    || matches!(self.rail, Rail::Runway { .. }) && waits(Kind::Runway)
                    || matches!(self.rail, Rail::Keys { .. }) && waits(Kind::Keys)
                    || matches!(self.rail, Rail::Way { .. }) && waits(Kind::Route)
                {
                    shell.request_redraw();
                }
                if matches!(
                    self.rail,
                    Rail::Ridge { .. }
                        | Rail::Stream
                        | Rail::Visit { .. }
                        | Rail::Lane { .. }
                        | Rail::Runway { .. }
                        | Rail::Keys { keyed: true, .. }
                        | Rail::Way { .. }
                ) && self.run > 0.0
                {
                    if let Some(a) = crate::ui::viz::beat(true, event) {
                        shell.request_redraw_at(a.into_inner().1);
                    }
                }
                // Nothing moves on it between two cards.
                let deck = matches!(self.rail, Rail::Ribbon { .. }).then(|| {
                    let one = self.max / laid(b.size())[2] as f64;
                    let gone = s.glide.at % one;
                    (gone < TURNS * self.run.max(0.1), one - gone)
                });
                if let Some((false, left)) = deck.filter(|_| s.glide.off(self.run) <= px) {
                    if self.run > 0.0 {
                        let next = Duration::from_secs_f64((left / self.run).clamp(0.012, 1.0));
                        shell.request_redraw_at(*now + next);
                    }
                } else if waves
                    || self.run > 0.0 && deck.is_some()
                    || s.glide.off(self.run) > px * 0.3
                {
                    match s.glide.next() {
                        Some(wait) => shell.request_redraw_at(*now + wait),
                        None => shell.request_redraw(),
                    }
                } else if self.run > 0.0 {
                    let next = Duration::from_secs_f64((px * 0.4 / self.run).clamp(0.012, 1.0));
                    shell.request_redraw_at(*now + next);
                }
            }
            _ => {}
        }
        let moved = matches!(event, Event::Mouse(mouse::Event::CursorMoved { .. }));
        let shows = matches!(
            self.rail,
            Rail::Scale
                | Rail::Minutes { .. }
                | Rail::Straight { .. }
                | Rail::Ribbon { .. }
                | Rail::Ridge { .. }
                | Rail::Stream
                | Rail::Visit { .. }
                | Rail::Lane { .. }
                | Rail::Runway { .. }
                | Rail::Keys { .. }
                | Rail::Way { .. }
        );
        if (over || s.held) != s.over || moved && over && shows {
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
        let (b, k) = (layout.bounds(), s.hot.at);
        if !b.intersects(viewport) {
            return;
        }
        let at = (s.glide.at / self.max.max(0.001)).clamp(0.0, 1.0) as f32;
        let [on, off, third] = self.inks;
        let bar = |r: &mut Renderer,
                   x: f32,
                   w: f32,
                   h: f32,
                   round: f32,
                   c: Color,
                   line: Option<(Color, f32)>| {
            let bounds =
                Rectangle { x: b.x + x, y: b.y + (b.height - h) / 2.0, width: w, height: h };
            let (color, width) = line.unwrap_or((Color::TRANSPARENT, 0.0));
            let border = Border { color, width, radius: round.into() };
            r.fill_quad(renderer::Quad { bounds, border, ..renderer::Quad::default() }, c);
        };
        let w = b.width * at;
        match self.rail {
            Rail::Line(thick) => {
                let h = thick + 2.0 * k;
                bar(r, 0.0, b.width, h, 0.0, off, None);
                bar(r, 0.0, w, h, 0.0, on, None);
            }
            Rail::Round(thick) => {
                let h = thick + 2.0 * k;
                bar(r, 0.0, b.width, h, h / 2.0, off, None);
                bar(r, 0.0, w.max(h), h, h / 2.0, on, None);
                if k > 0.0 {
                    let d = h + 6.0 * k;
                    bar(r, (w - d / 2.0).clamp(0.0, b.width - d), d, d, d / 2.0, on, None);
                }
            }
            Rail::Rule => {
                bar(r, 0.0, b.width, 1.0, 0.0, off, None);
                bar(r, 0.0, w, 5.0 + 2.0 * k, 0.0, on, None);
            }
            Rail::Pixels => {
                let edge = 4.0;
                let h = b.height.min(20.0);
                bar(r, 0.0, b.width, h, 0.0, alpha(third, 0.0), Some((third, edge)));
                let inside = b.width - 2.0 * edge;
                let full = (inside * at / 8.0).round() * 8.0;
                bar(r, edge, full.min(inside), h - 2.0 * edge, 0.0, on, None);
                if k > 0.0 {
                    bar(r, edge + full.min(inside - 4.0), 4.0, h + 8.0, 0.0, alpha(third, k), None);
                }
            }
            Rail::Wave => {
                let p = [at, 5.0, (3.4 + k) * s.glide.alive, 0.0, s.glide.turn];
                scene(Kind::Wave, &p, &[on, off]).paint(r, b);
            }
            Rail::Stripes => {
                let h = b.height.min(28.0 + 4.0 * k);
                let area = Rectangle { y: b.y + (b.height - h) / 2.0, height: h, ..b };
                let line = (h * 0.15).max(3.0);
                let clear = Color::TRANSPARENT;
                scene(Kind::Stripes, &[at, line, 24.0], &[on, off, third, clear]).paint(r, area);
            }
            Rail::Train { thick, first, last, on: runs, single, ground } => {
                let thick = thick + k;
                let tall = (b.height - thick * 1.65) / 1.12;
                let front = first + (b.width - first - last) * at;
                let minutes = (self.max / 60.0) as f32;
                let doors = 1.0 - s.glide.alive;
                let runs = if runs { 1.0 } else { 0.0 } + if single { 0.1 } else { 0.0 };
                let p = [front, thick, tall, first, b.width - last, minutes, doors, runs];
                let light = mix(Color::WHITE, Color::from_rgb8(255, 196, 70), 0.42);
                let body = mix(Color::WHITE, on, 0.03);
                scene(Kind::Track, &p, &[on, off, third, ground, body, light]).paint(r, b);
            }
            Rail::Ruler => {
                let edges = (b.height * 0.5).min(14.0);
                let x = edges + (b.width - 2.0 * edges) * at;
                let p = [x, k, self.max as f32, s.glide.alive];
                scene(Kind::Ruler, &p, &[on, off, third]).paint(r, b);
            }
            Rail::Squiggle => {
                let x = 8.0 + (b.width - 16.0) * at;
                let p = [x, k, s.glide.alive, (b.height * 0.27).clamp(4.5, 12.0)];
                let inks = [on, alpha(off, 0.34), off, third];
                let live = s.glide.alive > 0.0 && !super::fade::still();
                scene(Kind::Squiggle, &p, &inks).live(live).paint(r, b);
            }
            Rail::Gems { ground } => {
                let x = 14.0 + (b.width - 28.0) * at;
                let parts = if b.width < 150.0 { 2.0 } else { 8.0 };
                let [light, _, dark] = crate::theme::metal(on);
                let p = [x, k, s.glide.alive, parts];
                let live = s.glide.alive > 0.0 && self.run > 0.0 && !super::fade::still();
                let inks = [light, on, dark, off, third, ground];
                scene(Kind::Gems, &p, &inks).live(live).paint(r, b);
            }
            Rail::Scale => {
                let y = (b.height * 0.66).round();
                let marks = (b.height * 0.34).clamp(6.0, 15.0);
                let near = if k > 0.0 { s.at } else { -1.0 };
                let minutes = (self.max / 60.0) as f32;
                let p = [at, minutes, k, near, y, marks, (b.height * 0.1).min(5.0)];
                scene(Kind::Scale, &p, &[off, on, third, Color::BLACK]).paint(r, b);
            }
            Rail::Ridge { seed } => {
                let near = if k > 0.0 && !s.held { 4.0 + (b.width - 8.0) * s.at } else { -1.0 };
                let cell = if b.height >= 60.0 { 3.0 } else { 2.0 };
                let live = if super::fade::still() { 0.0 } else { s.glide.alive };
                let p = [at, k, near, cell, seed, live, 4.0];
                scene(Kind::Ridge, &p, &[on, off, third]).live(live > 0.0).paint(r, b);
            }
            Rail::Way { alp: g, slope: m, k: large, snow } => {
                let m = m.clear(large, b.width);
                let live = if super::fade::still() { 0.0 } else { s.glide.alive };
                let near = if k > 0.0 && !s.held { b.width * m.peak * s.at } else { -1.0 };
                let p = [at, k, near, live, m.peak, m.high, m.foot, large];
                let below = snow.unwrap_or(Color::TRANSPARENT);
                let lamp = alpha(mix(g.warm, Color::WHITE, 0.5), if g.night { 0.8 } else { 0.0 });
                let rim = mix(below, g.shade, if g.night { 0.55 } else { 0.4 });
                let inks = [g.red, off, g.cloth, g.warm, alpha(g.halo, 0.85), lamp, below, rim];
                scene(Kind::Route, &p, &inks).live(live > 0.0).paint(r, b);
            }
            Rail::Keys { grand: g, over, keyed } => {
                let (from, to) = self.rail.ends(b);
                let long = b.width - from - to;
                let live = if super::fade::still() { 0.0 } else { s.glide.alive };
                let near = if k > 0.0 && !s.held { over + from + long * s.at } else { -1.0 };
                // The keys reach to both edges of the window. The knob stands over the edge by itself.
                let area = Rectangle { x: b.x - over, width: b.width + 2.0 * over, ..b };
                let felt = if keyed {
                    b.height * if b.height > 120.0 { 0.13 } else { 0.2 }
                } else {
                    // So that the line runs through its middle.
                    (b.height / 2.0 / 0.78).max(b.height / 2.0 + 3.0)
                };
                let felt = if keyed { felt.max(12.0) } else { felt };
                let tall = b.height - felt;
                let n = (area.width / (tall * 0.4).clamp(11.0, 34.0)).round().max(7.0);
                let x = over + from + long * at;
                let p = [x, k, near, live, over + from, over + from + long, felt, area.width / n];
                let mut inks = [
                    g.ivory,
                    g.ebony,
                    g.felt,
                    g.brass,
                    g.track,
                    alpha(g.wood, 0.0),
                    alpha(g.brass, 0.92),
                ];
                if !keyed {
                    inks[0].a = 0.0;
                    inks[2].a = 0.0;
                }
                scene(Kind::Keys, &p, &inks).live(live > 0.0).paint(r, area);
            }
            Rail::Runway { port, plane, strip } => {
                let (from, to) = self.rail.ends(b);
                let wide = b.width - from - to;
                let x = from + wide * at;
                let near = if k > 0.0 && !s.held { from + wide * s.at } else { -1.0 };
                let live = if super::fade::still() { 0.0 } else { s.glide.alive };
                let long = taxiing(b, plane);
                let lamps = [Color::from_rgb8(255, 74, 58), Color::from_rgb8(74, 224, 128)];
                let shade = alpha(Color::BLACK, if port.night { 0.6 } else { 0.42 });
                // Its wings may be wider than the line has room for.
                let room = 6.0;
                let area = b.expand(room);
                let ends = [if strip { room + 8.0 } else { room }, area.width - room];
                let ends = [ends[0], if strip { ends[1] - 8.0 } else { ends[1] }];
                let p = [x + room, k, if near < 0.0 { near } else { near + room }, live];
                let q = [ends[0], ends[1], long, area.height / 2.0];
                let p = [p[0], p[1], p[2], p[3], q[0], q[1], q[2], q[3]];
                let dashes = alpha(port.line, 0.66);
                let inks = [port.sign, dashes, port.plane, shade, lamps[0], lamps[1]];
                let draw = |r: &mut Renderer| {
                    scene(Kind::Runway, &p, &inks).live(live > 0.0).paint(r, area);
                };
                if strip {
                    let ground = [port.asphalt, port.line, port.sign, alpha(Color::BLACK, 0.3)];
                    let p = [-1.0, 0.0, 0.0, 0.0, b.height / 2.0];
                    scene(Kind::Tarmac, &p, &ground).round((b.height * 0.2).min(9.0)).paint(r, b);
                    r.with_layer(area, draw);
                } else {
                    draw(r);
                }
            }
            Rail::Lane { pool, over, swims, strip } => {
                let (from, to) = self.rail.ends(b);
                let wide = b.width - from - to;
                let (one, long) = swimmer(b);
                let near = if k > 0.0 && !s.held { over + from + wide * s.at } else { -1.0 };
                let live = if super::fade::still() { 0.0 } else { s.glide.alive };
                if strip {
                    let round = (b.height / 2.0).min(16.0);
                    let edge = Border { radius: (round + 3.0).into(), ..Border::default() };
                    let q = renderer::Quad {
                        bounds: b.expand(3.0),
                        border: edge,
                        ..renderer::Quad::default()
                    };
                    r.fill_quad(q, pool.edge);
                    let p = [15.0, -400.0, -400.0, 0.34, 0.0, 0.0, 0.0, 3.0];
                    let inks = [pool.water, pool.deep, pool.line, pool.light];
                    scene(Kind::Water, &p, &inks).round(round).live(live > 0.0).paint(r, b);
                }
                let area = Rectangle { x: b.x - over, width: b.width + 2.0 * over, ..b };
                let rope = if swims { b.height - one * 2.0 } else { b.height * 0.46 };
                let swim = if swims { (rope - one * 0.5) / 2.0 } else { -1.0 };
                let x = over + from + wide * at;
                let p = [x, k, near, live, over, rope, swim, long];
                let inks = [
                    pool.red,
                    pool.white,
                    pool.line,
                    alpha(pool.white, 0.8),
                    pool.skin,
                    pool.suit,
                    pool.white,
                    pool.shade,
                ];
                let draw =
                    |r: &mut Renderer| scene(Kind::Lane, &p, &inks).live(live > 0.0).paint(r, area);
                // Above its own water.
                if strip {
                    r.with_layer(area, draw);
                } else {
                    draw(r);
                }
                if !swims {
                    // The large ball that is pushed.
                    let d = one * 1.25 + 3.0 * k;
                    let at = Rectangle {
                        x: area.x + x - d / 2.0,
                        y: b.y + rope - d / 2.0,
                        width: d,
                        height: d,
                    };
                    let border = Border { radius: (d / 2.0).into(), color: pool.red, width: 2.5 };
                    r.with_layer(at.expand(4.0), |r| {
                        let q = renderer::Quad { bounds: at, border, ..renderer::Quad::default() };
                        r.fill_quad(q, pool.white);
                    });
                }
            }
            Rail::Visit { coat, mat, shade, hangs } => {
                let end = steps_in(b);
                let wide = b.width - 2.0 * end;
                let near = if k > 0.0 && !s.held { end + wide * s.at } else { -1.0 };
                let live = if super::fade::still() { 0.0 } else { s.glide.alive };
                let tall = b.height * 0.88;
                let p = [end + wide * at, k, near, tall, end, live, tall * 0.2, f32::from(hangs)];
                let inks = [on, off, coat, third, shade, mat];
                scene(Kind::Visit, &p, &inks).live(live > 0.0).paint(r, b);
            }
            Rail::Stream => {
                let end = flow_end(b.width);
                let wide = b.width - 2.0 * end;
                let near = if k > 0.0 && !s.held { end + wide * s.at } else { -1.0 };
                let live = if super::fade::still() { 0.0 } else { s.glide.alive };
                let big = (b.height * 0.27).clamp(5.5, 14.0).min(end * 0.64);
                let head = end + wide * at;
                let p = [head, k, near, big, end, live, 1.0, big * 0.3];
                scene(Kind::Stream, &p, &[on, off, third]).live(live > 0.0).paint(r, b);
            }
            Rail::Minutes { ground } => {
                let (y, long, numbers) = ruled(b.height);
                let wide = b.width - 2.0 * ENDS;
                let near = if k > 0.0 && !s.held { ENDS + wide * s.at } else { -99.0 };
                let minutes = (self.max / 60.0) as f32;
                let thick = (long * 0.24).clamp(2.0, 4.0);
                let p = [at, minutes, k, near, y, long, thick, ENDS];
                scene(Kind::Rule, &p, &[off, on, third, ground]).paint(r, b);
                if !numbers || self.max < 1.0 {
                    return;
                }
                let one = wide / minutes;
                let step = [1, 2, 5, 10, 30, 60].into_iter().find(|n| one * *n as f32 >= 34.0);
                let step = step.unwrap_or(120);
                for i in (step..=minutes as usize).step_by(step) {
                    let x = one * i as f32;
                    // The last one may be too close to the end.
                    if x > wide - 2.0 {
                        break;
                    }
                    let word = super::flourish::words(&i.to_string(), 13.5, crate::face::PLAN);
                    let spot = iced::Point::new(b.x + ENDS + x, b.y + y + long * 1.25 + 9.0);
                    let ink = if x <= wide * at { on } else { alpha(off, 0.8 * off.a) };
                    iced::advanced::text::Renderer::fill_text(r, word, spot, ink, b);
                }
            }
            Rail::Ribbon { back, lines } => {
                let [from, step, n, wide] = laid(b.size());
                let (first, last) = self.rail.ends(b);
                let near = first + (b.width - first - last) * s.at;
                let share = (TURNS * n as f64 / self.max).clamp(0.02, 1.0) as f32;
                let share = if s.held || super::fade::still() { 0.02 } else { share };
                let p = [at, k, near, share, from, step, n, wide];
                scene(Kind::Spread, &p, &[on, off, third, back, lines]).paint(r, b);
            }
            Rail::Straight { road, line, kerb, helmet } => {
                let near = if k > 0.0 && !s.held { s.at } else { -1.0 };
                let (first, last) = self.rail.ends(b);
                let wide = (b.height * 0.44).clamp(9.0, 21.0);
                let runs = f32::from(s.glide.alive > 0.0);
                let p = [at, k, near, (self.max / 60.0) as f32, wide, first, last, runs];
                let live = runs > 0.0 && self.run > 0.0 && !super::fade::still();
                let trim = mix(on, Color::BLACK, 0.12);
                scene(Kind::Straight, &p, &[off, trim, third, helmet, on, road, line, kerb])
                    .live(live)
                    .paint(r, b);
            }
            Rail::Strip => strip(r, b, self.reel.as_ref(), (at, k, s.held), self.inks),
            Rail::Groove => {
                use crate::face::{RAISED, SUNK};
                let tall = b.height >= 30.0;
                let y = b.y + (b.height / 2.0 - if tall { 5.0 } else { 0.0 }).round();
                let x = 7.0 + (b.width - 14.0) * at;
                let mut part = |x: f32, y: f32, w: f32, h: f32, c: Color, border: Border| {
                    let bounds = Rectangle { x: b.x + x, y, width: w, height: h };
                    r.fill_quad(renderer::Quad { bounds, border, ..renderer::Quad::default() }, c);
                };
                let edge = |radius: f32| Border { color: off, width: 1.0, radius: radius.into() };
                let none = Border::default();
                part(0.0, y - 4.0, b.width, 8.0, mix(third, off, 0.2), edge(SUNK));
                if x > 3.0 {
                    part(1.0, y - 3.0, x - 1.0, 6.0, on, none);
                }
                if tall {
                    // A mark for every ten seconds, a longer one for every minute.
                    let n = (self.max / 10.0).floor().clamp(0.0, 400.0) as usize;
                    let wide = (b.width - 14.0) / (self.max as f32 / 10.0).max(1.0);
                    for i in 0..=n {
                        let long = i % 6 == 0;
                        if !long && wide < 5.0 {
                            continue;
                        }
                        let (h, a) = if long { (6.0, 0.7) } else { (3.0, 0.38) };
                        let x = (7.0 + wide * i as f32).round();
                        part(x, y + 12.0, 1.0, h, alpha(off, a), none);
                    }
                }
                let down = s.held;
                let key = mix(third, Color::WHITE, 0.16 * k);
                let h = if tall { 22.0 } else { b.height.min(20.0) };
                part(
                    (x - 6.0).round(),
                    y - h / 2.0,
                    13.0,
                    h,
                    key,
                    edge(if down { SUNK } else { RAISED }),
                );
                part(
                    (x - 6.0).round() + 6.0,
                    y - h / 2.0 + 5.0,
                    1.0,
                    h - 10.0,
                    alpha(off, 0.55),
                    none,
                );
            }
            Rail::Planet => {
                bar(r, 0.0, b.width, 1.0, 0.0, off, None);
                bar(r, 0.0, w, 2.0, 0.0, on, None);
                let d = 9.0 + 3.0 * k;
                bar(r, (w - d / 2.0).clamp(0.0, b.width - d), d, d, d / 2.0, on, None);
            }
            Rail::Brush => {
                bar(r, 0.0, b.width, 1.0, 0.0, alpha(off, 0.45), None);
                if w > 6.0 {
                    let area = Rectangle { width: w, ..b };
                    let thick = (b.height * 0.42).min(13.0);
                    scene(Kind::Stroke, &[1.0, thick, 2.0], &[off]).paint(r, area);
                }
                let d = 15.0 + 4.0 * k;
                bar(r, (w - d / 2.0).clamp(0.0, b.width - d), d, d, d / 2.0, on, None);
            }
        }
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        let held = tree.state.downcast_ref::<State>().held;
        if held || on_it(cursor, layout.bounds(), self.rail) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}

/// `inks`: what is lit, the film, its holes and the line that shows where the song is.
fn strip(
    r: &mut Renderer,
    b: Rectangle,
    reel: Option<&Handle>,
    (at, k, held): (f32, f32, bool),
    [lit, film, bright]: [Color; 3],
) {
    use iced::advanced::image::{Image, Renderer as _};
    use iced::{Point, Vector};
    // Room for the line that stands out above and below.
    let out = (b.height * 0.1).clamp(1.0, 9.0).round();
    let b = Rectangle { y: b.y + out, height: b.height - 2.0 * out, ..b };
    let rim = (b.height * 0.17).clamp(3.0, 14.0).round();
    let tall = b.height - 2.0 * rim;
    let n = (b.width / (tall * 1.36).max(12.0)).round().max(2.0);
    let wide = b.width / n;
    let gap = (rim * 0.2).clamp(1.0, 3.0);
    let front = b.width * at;
    let p = [rim, wide, 0.0, gap * 0.8];
    scene(Kind::Holes, &p, &[film, alpha(bright, 0.86)]).paint(r, b);
    let big = reel.and_then(|h| r.measure_image(h)).is_some();
    let side = wide.max(tall) * 1.9;
    let grey = iced_wgpu::toning::toned(
        mix(film, Color::BLACK, 0.4),
        mix(film, bright, 0.8),
        1.0,
        gap * 0.8,
    );
    for i in 0..n as usize {
        let x = i as f32 * wide;
        let area =
            Rectangle { x: b.x + x + gap, y: b.y + rim, width: wide - 2.0 * gap, height: tall };
        let heard = Rectangle { width: (front - x - gap).clamp(0.0, area.width), ..area };
        if let (Some(h), true) = (reel, big) {
            // Each picture is another part of the cover, as if the camera moved over it.
            let turn = i as f32 * 0.37;
            let free = Vector::new(side - area.width, side - area.height);
            let to = Vector::new(
                free.x * (0.5 + 0.5 * (turn * 2.1).sin()),
                free.y * (0.42 + 0.36 * (turn * 1.3 + 0.6).cos()),
            );
            let all = Rectangle::new(Point::new(area.x, area.y) - to, Size::new(side, side));
            let mut put = |cut: Rectangle, border_radius| {
                if cut.width >= 1.0 {
                    r.draw_image(Image { border_radius, ..Image::new(h.clone()) }, all, cut);
                }
            };
            if heard.width < area.width {
                put(area, grey);
            }
            put(heard, (gap * 0.8).into());
        } else {
            let round = Border { radius: (gap * 0.8).into(), ..Border::default() };
            let mut put = |bounds: Rectangle, c: Color| {
                r.fill_quad(renderer::Quad { bounds, border: round, ..Default::default() }, c);
            };
            put(area, mix(film, bright, 0.13));
            if heard.width >= 1.0 {
                put(heard, lit);
            }
        }
    }
    let line = if held { 3.0 } else { 2.0 + 0.6 * k };
    let x = b.x + front.clamp(line / 2.0, b.width - line / 2.0);
    let room = Rectangle {
        x: x - 12.0,
        y: b.y - out - 4.0,
        width: 24.0,
        height: b.height + 2.0 * out + 8.0,
    };
    r.with_layer(room, |r| {
        let mut put = |bounds: Rectangle, c: Color, radius: f32| {
            let border = Border { radius: radius.into(), ..Border::default() };
            r.fill_quad(renderer::Quad { bounds, border, snap: false, ..Default::default() }, c);
        };
        let tall = b.height + 2.0 * out;
        // Its head, with a corner downwards. A dark line around both keeps them apart from bright
        // pictures and a light page.
        let w = (b.height * 0.16).clamp(5.0, 13.0) + 2.0 * k;
        let parts = [
            Rectangle { x: x - line / 2.0, y: b.y - out, width: line, height: tall },
            Rectangle { x: x - w / 2.0, y: b.y - out, width: w, height: w * 0.5 },
        ];
        parts.iter().for_each(|p| put(p.expand(1.0), alpha(film, 0.85), 1.0));
        parts.into_iter().for_each(|p| put(p, bright, 0.5));
    });
}

impl<'a> From<Seek<'a>> for Element<'a, Message> {
    fn from(s: Seek<'a>) -> Self {
        Element::new(s)
    }
}
