//! The marks behind the welcome. They are the same ones on every step and flow from one shape into
//! the next: a wave of sound, a thread, a ring, a keyboard, a sun.

use super::fade::still;
use crate::face::{self, Face};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Border, Color, Element, Event, Length, Rectangle, Renderer, Size, Theme};
use std::f32::consts::{PI, TAU};
use std::time::{Duration, Instant};

const N: usize = 90;
const FLOW: f32 = 0.85;
const LAG: f32 = 0.42;
const RIPPLE: Duration = Duration::from_millis(900);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Wave,
    /// The wave in a low, wide box.
    Strip,
    Thread,
    Ring,
    Board,
    Sun,
    /// Gone out of the window.
    Away,
}

/// Its middle, size and how visible it is.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Dot {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    a: f32,
}
impl Dot {
    fn toward(self, to: Dot, k: f32) -> Dot {
        let m = |a: f32, b: f32| a + (b - a) * k;
        Dot {
            x: m(self.x, to.x),
            y: m(self.y, to.y),
            w: m(self.w, to.w).max(0.0),
            h: m(self.h, to.h).max(0.0),
            a: m(self.a, to.a),
        }
    }
}

pub struct Swarm {
    form: Form,
    inks: [Color; 3],
    /// Counts key presses, and where on the board the last one was.
    tap: (u32, f32),
}

pub fn swarm(form: Form, inks: [Color; 3], tap: (u32, f32)) -> Swarm {
    Swarm { form, inks, tap }
}

/// Where mark `i` belongs at time `t`, in a window of this size.
fn place(form: Form, i: usize, size: Size, t: f32) -> Dot {
    let (w, h) = (size.width, size.height);
    let u = (i as f32 + 0.5) / N as f32;
    let small = w.min(h);
    match form {
        Form::Wave | Form::Strip => {
            let hill = (PI * u).sin().powf(1.4);
            let sway = (u * 21.0 + t * 1.7).sin() * 0.5
                + (u * 9.0 - t * 1.1).sin() * 0.34
                + (u * 47.0 + t * 2.6).sin() * 0.16;
            let (y, most) = if form == Form::Wave { (0.79, 0.2) } else { (0.5, 0.8) };
            let tall = (h * 0.06).min(8.0) + h * most * hill * (0.35 + 0.65 * sway.abs());
            Dot { x: u * w, y: h * y, w: (w / N as f32 * 0.42).max(3.0), h: tall, a: 0.85 }
        }
        Form::Thread => {
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let turn = u * TAU * 2.5 + t * 0.9;
            let near = 0.5 + 0.5 * side * turn.cos();
            let d = 4.0 + 4.0 * near;
            let y = h * 0.95 + side * turn.sin() * h * 0.028;
            Dot { x: u * w, y, w: d, h: d, a: 0.25 + 0.6 * near }
        }
        Form::Ring => {
            let turn = u * TAU + t * 0.12;
            let breathe = 1.0 + 0.012 * (turn * 6.0 + t * 1.6).sin();
            let d = 5.0 + 3.0 * (turn * 3.0 - t).sin().abs();
            Dot {
                x: w * (0.5 + 0.465 * breathe * turn.cos()),
                y: h * (0.5 + 0.455 * breathe * turn.sin()),
                w: d,
                h: d,
                a: 0.7,
            }
        }
        Form::Board => {
            const ROWS: usize = 3;
            let across = N / ROWS;
            let (row, col) = (i / across, i % across);
            let step = w / across as f32;
            let d = (step * 0.62).min(h * 0.05);
            let shift = [0.0, 0.25, 0.5][row] * step - step * 0.1;
            // Ends above the buttons at the foot of the window.
            let y = h * 0.835 - (ROWS - 1 - row) as f32 * d * 1.42;
            Dot { x: (col as f32 + 0.35) * step + shift, y, w: d, h: d, a: 0.2 }
        }
        Form::Sun => {
            const RINGS: usize = 3;
            let (ring, on) = (i % RINGS, i / RINGS);
            let way = if ring % 2 == 0 { 1.0 } else { -1.0 };
            let turn = (on as f32 + ring as f32 / 3.0) / (N / RINGS) as f32 * TAU + way * t * 0.1;
            let beat = (t * 1.9 - ring as f32 * 0.8 + turn * 3.0).sin();
            let r = small * (0.335 + 0.05 * ring as f32 + 0.009 * beat);
            let d = 9.0 - 2.0 * ring as f32 + 1.6 * beat;
            let at = (w * 0.5 + r * turn.cos(), h * 0.47 + r * turn.sin());
            Dot { x: at.0, y: at.1, w: d, h: d, a: 0.9 - 0.24 * ring as f32 }
        }
        Form::Away => {
            let turn = u * TAU * 7.0;
            let r = w.max(h);
            Dot { x: w * 0.5 + r * turn.cos(), y: h * 0.5 + r * turn.sin(), w: 6.0, h: 6.0, a: 0.0 }
        }
    }
}

fn flow(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    if k < 0.5 {
        4.0 * k * k * k
    } else {
        1.0 - (-2.0 * k + 2.0).powi(3) / 2.0
    }
}

struct State {
    form: Form,
    began: Option<Instant>,
    turned: Option<Instant>,
    from: Vec<Dot>,
    now: Vec<Dot>,
    tap: (u32, f32),
    tapped: Option<Instant>,
}

impl State {
    fn step(&mut self, me: &Swarm, size: Size, now: Instant) {
        let first = self.began.is_none();
        let began = *self.began.get_or_insert(now);
        let t = if still() { 0.6 } else { now.saturating_duration_since(began).as_secs_f32() };
        if first {
            // They start as a flat line in the middle and swell from there.
            let line = |i: usize| Dot {
                h: 0.0,
                a: 0.0,
                ..place(if me.form == Form::Strip { me.form } else { Form::Wave }, i, size, 0.0)
            };
            self.from = (0..N).map(line).collect();
            (self.form, self.turned) = (me.form, Some(now));
        } else if self.form != me.form {
            self.from = self.now.clone();
            (self.form, self.turned) = (me.form, Some(now));
        }
        if me.tap.0 != self.tap.0 {
            self.tapped = (!first).then_some(now);
            self.tap = me.tap;
        }
        let since = self.turned.map_or(9.0, |s| now.saturating_duration_since(s).as_secs_f32());
        let since = if still() { 9.0 } else { since };
        let wave = self.tapped.and_then(|s| {
            let past = now.saturating_duration_since(s);
            (past < RIPPLE && !still()).then(|| past.as_secs_f32() / RIPPLE.as_secs_f32())
        });
        self.now = (0..N)
            .map(|i| {
                let to = place(self.form, i, size, t);
                let from = self.from[i];
                // Which one leaves first is mixed, but the same every time.
                let lag = (i * 37 % N) as f32 / N as f32 * LAG;
                let k = flow((since - lag) / FLOW);
                let mut d = from.toward(to, k);
                if k < 1.0 {
                    // Not in a straight line: they swing out to one side on the way.
                    let bend = (PI * k).sin() * 0.16;
                    d.x += (to.y - from.y) * bend;
                    d.y -= (to.x - from.x) * bend;
                }
                if let Some(k) = wave.filter(|_| self.form == Form::Board) {
                    let far = (d.x / size.width - self.tap.1).abs();
                    let hit = (1.0 - (far - k * 1.1).abs() / 0.09).max(0.0) * (1.0 - k);
                    d.y -= hit * 16.0;
                    d.a += hit * 0.8;
                }
                d
            })
            .collect();
    }
}

impl<M> Widget<M, Theme, Renderer> for Swarm {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State {
            form: self.form,
            began: None,
            turned: None,
            from: Vec::new(),
            now: Vec::new(),
            tap: self.tap,
            tapped: None,
        })
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Length::Fill, Length::Fill)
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
        _: &Rectangle,
    ) {
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            tree.state.downcast_mut::<State>().step(self, layout.bounds().size(), *now);
            if !still() {
                shell.request_redraw();
            }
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
        let f = face::now();
        r.with_layer(*viewport, |r| {
            for (i, d) in s.now.iter().enumerate() {
                if d.a <= 0.01 || d.w < 0.5 || d.h < 0.5 {
                    continue;
                }
                let (mut w, mut h) = (d.w, d.h);
                let (mut x, mut y) = (b.x + d.x - w / 2.0, b.y + d.y - h / 2.0);
                if f == Face::Arcade {
                    // On a grid, like everything else in there.
                    const PX: f32 = 4.0;
                    let snap = |v: f32| (v / PX).round() * PX;
                    (x, y, w, h) = (snap(x), snap(y), snap(w).max(PX), snap(h).max(PX));
                }
                if f == Face::Magazine {
                    (x, w) = (x + w * 0.3, (w * 0.4).max(1.5));
                }
                let short = w.min(h);
                let radius = match f {
                    Face::Lithic => -(short * 0.3).min(5.0),
                    Face::Cinema | Face::Chrono | Face::Cards | Face::Blueprint => 1.5,
                    Face::Arcade | Face::Magazine | Face::Comic | Face::Desktop | Face::Prix => 0.0,
                    Face::Dither => 0.0,
                    _ => short / 2.0,
                };
                let line = f == Face::Comic && short > 9.0;
                let border = Border {
                    color: Color { a: d.a.min(1.0), ..Color::BLACK },
                    width: if line { 1.5 } else { 0.0 },
                    radius: radius.into(),
                };
                let ink = self.inks[[0, 0, 1, 0, 2][i % 5]];
                let bounds = Rectangle { x, y, width: w, height: h };
                let q = renderer::Quad { bounds, border, ..renderer::Quad::default() };
                r.fill_quad(q, Color { a: ink.a * d.a.min(1.0), ..ink });
            }
        });
    }
}

impl<'a, M: 'a> From<Swarm> for Element<'a, M> {
    fn from(s: Swarm) -> Self {
        Element::new(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const FORMS: [Form; 5] = [Form::Wave, Form::Thread, Form::Ring, Form::Board, Form::Sun];

    #[test]
    fn every_shape_stays_in_the_window() {
        for size in [Size::new(1920.0, 1080.0), Size::new(700.0, 560.0)] {
            for form in FORMS {
                for i in 0..N {
                    for t in [0.0, 1.3, 40.0] {
                        let d = place(form, i, size, t);
                        assert!(
                            d.x > -20.0 && d.x < size.width + 20.0,
                            "{form:?} {i} at {} of {}",
                            d.x,
                            size.width
                        );
                        assert!(d.y > 0.0 && d.y < size.height + 10.0, "{form:?} {i} {}", d.y);
                        assert!(d.a > 0.0 && d.w > 0.0 && d.h > 0.0);
                    }
                }
            }
        }
    }
    #[test]
    fn they_flow_without_a_jump_and_arrive() {
        let size = Size::new(1600.0, 900.0);
        let mut s = State {
            form: Form::Wave,
            began: None,
            turned: None,
            from: Vec::new(),
            now: Vec::new(),
            tap: (0, 0.0),
            tapped: None,
        };
        let start = Instant::now();
        let inks = [Color::BLACK; 3];
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut was: Option<Vec<Dot>> = None;
        for frame in 0..400u64 {
            let form = if frame < 150 { Form::Wave } else { Form::Sun };
            s.step(&swarm(form, inks, (0, 0.0)), size, at(frame * 16));
            if let Some(was) = &was {
                let jump = |(a, b): (&Dot, &Dot)| (a.x - b.x).hypot(a.y - b.y);
                let most = was.iter().zip(&s.now).map(jump).fold(0.0, f32::max);
                // The longest way is across the window, at its fastest in the middle.
                assert!(most < 100.0, "jumped {most} in frame {frame}");
            }
            was = Some(s.now.clone());
        }
        let there = place(Form::Sun, 7, size, 399.0 * 0.016);
        assert!((s.now[7].x - there.x).abs() < 0.5);
    }
}
