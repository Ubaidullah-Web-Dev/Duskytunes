//! The moving lyrics of the whole screen. Every word comes in when it is sung, as large as it fits,
//! and each interface has its own way to bring it in and take it away. The words are drawn as
//! pictures by a thread of their own ahead of time, because letters cannot be turned or grown
//! smoothly.

mod tricks;

use self::tricks::{Beat, Piece, Plan, Trick, Word};
use super::kit::Look;
use super::print::{self, Side};
use super::verse::{Song, Verse};
use crate::app::Message;
use crate::face::{self, Face};
use crate::theme::{self, alpha, mix};
use crate::widgets::fade;
use crate::widgets::scene::{figure, scene, Kind};
use iced::advanced::image::{FilterMethod, Handle, Image, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{
    window, Border, Color, Element, Event, Fill, Font, Length, Point, Rectangle, Renderer, Size,
    Theme, Vector,
};
use iced_wgpu::pictures::Pixels;
use iced_wgpu::slicing::Cut;
use iced_wgpu::tilting::tilted;
use image::RgbaImage;
use std::collections::HashMap;
use std::f32::consts::PI;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How long a line takes to leave (ms), and how long it stays when nobody sings after it.
const OUT: f64 = 420.0;
const STAYS: f64 = 2600.0;
/// How long the way in of the slowest word takes (ms).
const COMES: f64 = 1300.0;
/// How long before that the pictures of a line are made (ms).
const EARLY: f64 = 900.0;
/// The time between two frames while nothing moves quickly.
const CALM: Duration = Duration::from_millis(32);
/// After this many ms a camera with a quickness of 1 is there, but for the last few pixels.
const ARRIVES: f64 = 5200.0;
/// How long the camera likes to take from one line to the next (ms).
fn flight() -> f64 {
    ARRIVES / f64::from(lens().quick)
}
/// The camera makes room for a word this long before it comes (ms).
fn ahead() -> f64 {
    (2600.0 / f64::from(lens().quick)).max(400.0) + way().lead
}
/// More words than this are shown in several parts.
const MOST: usize = 9;
/// The largest letters that are drawn (real pixels). Above that they are enlarged.
const SHARP: f32 = 330.0;
/// Empty room around the letters of a picture, in letter sizes.
const ROOM: f32 = 0.34;

#[derive(Debug, Clone, PartialEq)]
struct Token {
    text: String,
    from: f64,
    to: f64,
    /// Below 1 where the words come quickly. It comes in that much faster.
    haste: f64,
}

impl Token {
    fn new(text: &str, from: f64, to: f64) -> Token {
        Token { text: text.into(), from, to, haste: 1.0 }
    }
}

/// What is on the screen at one time.
#[derive(Debug, Clone, PartialEq)]
struct Shot {
    words: Vec<Token>,
    /// When it begins to leave.
    leave: f64,
    /// The word that is held longest.
    strong: Option<usize>,
    rtl: bool,
    plan: Plan,
    /// How long before it is sung a word sets off, and how long the line takes to leave (ms).
    lead: f64,
    out: f64,
    /// When the camera sets off to it, and how quickly it has to go to be there in time.
    fly: f64,
    quick: f32,
}

impl Shot {
    fn from(&self) -> f64 {
        self.words[0].from
    }
    /// When something moves for the first time.
    fn begins(&self) -> f64 {
        self.fly.max(self.from() - 2500.0).min(self.sets_off())
    }
    fn gone(&self) -> f64 {
        self.leave + self.out
    }
    /// When its first word sets off.
    fn sets_off(&self) -> f64 {
        self.from() - self.lead
    }
    /// How far along a word is, in ms. It is there when this reaches `lead`, which is exactly when
    /// it is sung.
    fn since(&self, i: usize, ms: f64) -> f64 {
        let w = &self.words[i];
        (ms - w.from) / w.haste + self.lead
    }
    fn way(&self) -> Way {
        Way { stairs: self.plan.stairs, ..way() }
    }
}

/// Where a long line is best cut: near even parts, but rather after a comma.
fn parts(words: &[Token]) -> Vec<&[Token]> {
    let n = words.len();
    if n <= MOST {
        return vec![words];
    }
    let want = n.div_ceil(MOST - 1);
    let (mut out, mut at) = (Vec::new(), 0);
    for left in (2..=want).rev() {
        let even = at + (n - at).div_ceil(left);
        let ends = |i: usize| words[i - 1].text.ends_with([',', ';', '.', '!', '?', ')']);
        let near = [even, even.saturating_sub(1), even + 1, even.saturating_sub(2)];
        let cut = near.into_iter().find(|i| *i > at + 1 && *i < n && ends(*i)).unwrap_or(even);
        out.push(&words[at..cut]);
        at = cut;
    }
    out.push(&words[at..]);
    out
}

fn shots(song: &Song, lead: f64) -> Vec<Shot> {
    let mut all = Vec::new();
    for l in song.lines.iter().filter(|l| l.at.is_some() && !l.words.is_empty()) {
        // Some sources time every syllable, but a word comes in one piece.
        let mut words: Vec<Token> = Vec::new();
        let mut open = false;
        for w in &l.words {
            match words.last_mut().filter(|_| open) {
                Some(t) => {
                    t.text.push_str(w.text.trim());
                    t.to = w.to;
                }
                None => {
                    words.push(Token::new(w.text.trim(), w.from, w.to));
                }
            }
            open = !w.gap;
        }
        words.retain(|w| !w.text.is_empty());
        if words.is_empty() {
            continue;
        }
        for i in 1..words.len() {
            words[i].haste = ((words[i].from - words[i - 1].from) / 340.0).clamp(0.45, 1.0);
        }
        let rtl = l.rtl;
        all.extend(parts(&words).into_iter().map(|p| Shot {
            strong: strongest(p),
            leave: p[p.len() - 1].to + STAYS,
            words: p.to_vec(),
            rtl,
            plan: Plan::plain(),
            lead,
            out: OUT,
            fly: f64::MIN,
            quick: lens().quick,
        }));
    }
    // The same song always looks the same, and every other song different.
    let song = all.iter().take(3).flat_map(|s: &Shot| &s.words).flat_map(|w| w.text.bytes());
    let song = song.fold(7usize, |a, b| (a * 31 + usize::from(b)) % 9973);
    for i in 0..all.len() {
        let mut plan = tricks::plan(song, i);
        let want = tricks::lead(plan.comes, lead).max(lead);
        let last = i.checked_sub(1).and_then(|k| all[k].words.last()).map_or(-1e6, |w| w.from);
        // When there is no time between two lines, the quick way in has to do.
        if all[i].from() - last < want + 260.0 {
            plan.comes = Trick::Own;
        }
        all[i].lead = if plan.comes == Trick::Own { lead } else { want };
        all[i].plan = plan;
    }
    for i in 1..all.len() {
        let next: f64 = all[i].sets_off();
        let words = &all[i - 1].words;
        let (last, end) = words.last().map_or((0.0, 0.0), |w| (w.from, w.to));
        // Early enough to be seen before the camera has flown on, and for that to arrive.
        let sung = all[i].from();
        let calm = (sung - flight()).max(end + 150.0);
        let soon = (next - 60.0 - OUT * 0.8).min(calm).max(last + 200.0);
        let leave = soon.min(next - 60.0).max(last + 140.0);
        let old = &mut all[i - 1];
        if leave < old.leave {
            old.leave = leave;
            // When it is late, it is quicker, so that it does not stand behind the next words.
            old.out = (next + 0.3 * (sung - next) - leave).clamp(200.0, OUT);
        }
        let fly = (sung - flight()).max(old.leave + 30.0).min(next);
        all[i].fly = fly;
        all[i].quick = ((ARRIVES / (sung - fly).max(1.0)) as f32).clamp(lens().quick, 14.0);
    }
    all
}

fn strongest(words: &[Token]) -> Option<usize> {
    let long = |w: &Token| w.to - w.from;
    let mean = words.iter().map(long).sum::<f64>() / words.len() as f64;
    let letters = |w: &Token| w.text.chars().filter(|c| c.is_alphanumeric()).count();
    let far = (0..words.len()).filter(|i| letters(&words[*i]) >= 3);
    far.filter(|i| long(&words[*i]) >= mean * 1.2 || words.len() < 3)
        .max_by(|a, b| long(&words[*a]).total_cmp(&long(&words[*b])))
}

/// How the words of an interface stand.
#[derive(Debug, Clone, Copy)]
struct Way {
    leading: f32,
    /// Between two words.
    gap: f32,
    /// The largest letters, as a part of the height.
    most: f32,
    side: Side,
    /// Every row is made as wide as the others.
    poster: bool,
    /// How far words stand off their row.
    loose: f32,
    /// How long a word needs until it is really there: it hits the ground, or can be read (ms). It
    /// sets off this long before it is sung.
    lead: f64,
    capitals: bool,
    /// Every row begins further in than the one above it.
    stairs: bool,
}

fn way() -> Way {
    let base = Way {
        leading: 1.04,
        gap: 0.26,
        most: 0.34,
        side: Side::Middle,
        poster: false,
        loose: 0.0,
        lead: 90.0,
        capitals: false,
        stairs: false,
    };
    match face::now() {
        Face::Lithic => Way { side: Side::Left, most: 0.26, lead: 215.0, ..base },
        Face::Minimal => Way { side: Side::Left, leading: 0.98, lead: 265.0, ..base },
        Face::Material => Way { leading: 1.16, gap: 0.3, lead: 110.0, ..base },
        Face::Glass => Way { leading: 1.12, lead: 290.0, ..base },
        Face::Magazine => Way { side: Side::Left, poster: true, lead: 270.0, ..base },
        Face::Arcade => Way { leading: 1.2, gap: 0.6, most: 0.26, lead: 253.0, ..base },
        Face::Comic => Way {
            poster: true,
            capitals: true,
            loose: 0.05,
            leading: 1.1,
            gap: 0.34,
            lead: 150.0,
            ..base
        },
        Face::Ink => Way { leading: 1.14, gap: 0.3, lead: 270.0, ..base },
        Face::Metro => Way { side: Side::Left, leading: 1.42, most: 0.24, lead: 350.0, ..base },
        Face::Cosmos => Way { leading: 1.34, gap: 0.42, loose: 0.14, lead: 320.0, ..base },
        Face::Scrapbook => Way { leading: 1.32, gap: 0.36, loose: 0.08, lead: 140.0, ..base },
        Face::Deco => Way { leading: 1.16, gap: 0.32, most: 0.3, lead: 270.0, ..base },
        Face::Dither => Way { leading: 0.94, gap: 0.22, most: 0.46, lead: 300.0, ..base },
        Face::Blueprint => {
            Way { side: Side::Left, leading: 1.3, gap: 0.32, most: 0.28, lead: 270.0, ..base }
        }
        Face::Cards => Way { leading: 1.32, gap: 0.36, most: 0.32, lead: 300.0, ..base },
        Face::Prix => Way { leading: 1.02, gap: 0.24, most: 0.4, lead: 230.0, ..base },
        Face::Chrono => Way { leading: 1.18, gap: 0.3, most: 0.32, lead: 230.0, ..base },
        Face::Cinema => {
            Way { capitals: true, leading: 0.98, gap: 0.2, most: 0.48, lead: 240.0, ..base }
        }
        Face::Desktop => {
            Way { side: Side::Left, leading: 1.42, gap: 0.42, most: 0.25, lead: 200.0, ..base }
        }
    }
}

/// How the camera of an interface behaves.
#[derive(Debug, Clone, Copy)]
struct Lens {
    /// How quickly it follows.
    quick: f32,
    /// How close it goes while there are few words.
    near: f32,
    /// How far it may roll, in degrees.
    roll: f32,
    /// The strong word again, huge and faint behind the others.
    echo: f32,
    /// How strongly words smear when it moves fast.
    trail: f32,
}

fn lens() -> Lens {
    let l = |quick, near, roll, echo, trail| Lens { quick, near, roll, echo, trail };
    match face::now() {
        Face::Lithic => l(4.6, 1.22, 0.0, 0.0, 0.0),
        Face::Minimal => l(5.6, 1.7, 0.0, 0.05, 0.0),
        Face::Material => l(6.4, 1.5, 2.4, 0.0, 0.5),
        Face::Glass => l(4.2, 1.5, 1.4, 0.08, 0.0),
        Face::Magazine => l(5.4, 1.55, 0.0, 0.06, 0.0),
        Face::Arcade => l(7.0, 1.0, 0.0, 0.0, 0.0),
        Face::Comic => l(9.5, 1.6, 4.0, 0.0, 1.0),
        Face::Ink => l(3.4, 1.4, 0.0, 0.07, 0.0),
        Face::Metro => l(5.0, 1.4, 0.0, 0.0, 1.0),
        Face::Cosmos => l(2.9, 1.6, 3.0, 0.0, 0.0),
        Face::Scrapbook => l(5.8, 1.45, 5.0, 0.0, 0.0),
        Face::Deco => l(4.4, 1.35, 0.0, 0.05, 0.0),
        Face::Desktop => l(7.2, 1.45, 0.0, 0.0, 0.0),
        Face::Cinema => l(4.4, 1.4, 0.0, 0.05, 0.0),
        Face::Dither => l(3.6, 1.55, 0.0, 0.07, 0.0),
        Face::Blueprint => l(5.0, 1.5, 0.0, 0.0, 0.0),
        Face::Cards => l(5.6, 1.45, 4.0, 0.0, 0.0),
        Face::Prix => l(8.2, 1.5, 3.2, 0.0, 1.0),
        Face::Chrono => l(5.2, 1.45, 5.0, 0.0, 0.0),
    }
}

/// Where the next line lies from this one, in rooms. The camera travels there.
fn onward(i: usize) -> Vector {
    let v = Vector::new;
    match face::now() {
        Face::Lithic | Face::Minimal => v(0.0, 1.1),
        Face::Material => [v(1.05, 0.5), v(0.95, -0.7), v(0.2, 1.1)][i % 3],
        Face::Magazine => [v(1.1, 0.0), v(1.1, 0.0), v(0.0, 1.1)][i % 3],
        Face::Arcade | Face::Metro => v(1.2, 0.0),
        // From panel to panel, as a page is read.
        Face::Comic => [v(1.15, 0.0), v(-0.9, 1.1), v(1.15, 0.1), v(0.0, 1.15)][i % 4],
        Face::Ink => v(0.95, 0.16 * chance(i)),
        // These two go into the depth.
        Face::Glass => v(0.0, 0.0),
        Face::Cosmos => v(0.5 * chance(i), 0.4 * chance(i + 9)),
        Face::Scrapbook => [v(0.9, 0.75), v(-1.05, 0.5), v(0.85, -0.9), v(0.2, 1.1)][i % 4],
        // The lift goes up.
        Face::Deco => v(0.0, -1.1),
        // Like windows that were opened one after the other.
        Face::Desktop => v(0.72, 0.86),
        // Slowly along the wall of a gallery, now and then to the row above or below.
        Face::Dither => [v(1.05, 0.0), v(0.35, 1.05), v(1.05, 0.0), v(0.35, -1.05)][i % 4],
        // From sheet to sheet, always along a ruler.
        Face::Blueprint => [v(1.15, 0.0), v(0.0, 1.1), v(1.15, 0.0), v(0.0, -1.1)][i % 4],
        // Around the table, from one player to the next.
        Face::Cards => {
            [v(1.0, 0.35), v(0.3, 1.1), v(-0.8, 0.8), v(-1.0, -0.35), v(-0.3, -1.1), v(0.8, -0.8)]
                [i % 6]
        }
        // Once around a circuit: down the straight, through the corners and back.
        Face::Prix => {
            [v(1.25, 0.0), v(1.1, 0.35), v(0.35, 1.05), v(-1.15, 0.3), v(-1.2, -0.2), v(-0.3, 1.1)]
                [i % 6]
        }
        // From hour to hour around a dial.
        Face::Chrono => {
            [v(1.0, 0.6), v(0.0, 1.15), v(-1.0, 0.6), v(-1.0, -0.6), v(0.0, -1.15), v(1.0, -0.6)]
                [i % 6]
        }
        // On rails to the side, then the crane goes down.
        Face::Cinema => [v(1.15, 0.0), v(0.0, 1.1), v(-1.15, 0.0), v(0.0, 1.1)][i % 4],
    }
}

/// What the camera looks at. `at` is a place in the world, where the lines lie next to each other.
#[derive(Debug, Clone, Copy, PartialEq)]
struct View {
    at: Point,
    zoom: f32,
    roll: f32,
}

/// How much of the way of the camera a line that leaves goes by itself.
const DRAG: f32 = 0.3;

impl View {
    fn towards(self, o: View, k: f32) -> View {
        View {
            at: self.at + (o.at - self.at) * k,
            zoom: self.zoom * (o.zoom / self.zoom).powf(k),
            roll: self.roll + (o.roll - self.roll) * k,
        }
    }
}

/// A camera that is always on its way somewhere and never jerks: every value has its speed.
#[derive(Debug, Clone, Copy, Default)]
struct Camera {
    now: [f32; 4],
    speed: [f32; 4],
    placed: bool,
}

impl Camera {
    fn view(&self) -> View {
        let [x, y, zoom, roll] = self.now;
        View { at: Point::new(x, y), zoom: zoom.exp(), roll }
    }
    /// True while it still moves.
    fn follow(&mut self, to: View, quick: f32, dt: f32) -> bool {
        let to = [to.at.x, to.at.y, to.zoom.max(0.01).ln(), to.roll];
        if !self.placed {
            *self = Camera { now: to, speed: [0.0; 4], placed: true };
            return false;
        }
        let fall = (-quick * dt).exp();
        for ((at, speed), to) in self.now.iter_mut().zip(&mut self.speed).zip(to) {
            let far = *at - to;
            let push = (*speed + quick * far) * dt;
            *speed = (*speed - quick * push) * fall;
            *at = to + (far + push) * fall;
        }
        let near = |i: usize, far: f32| (self.now[i] - to[i]).abs() < far;
        !(near(0, 0.3) && near(1, 0.3) && near(2, 0.0006) && near(3, 0.0004))
    }
}

/// Looks at the world through the camera.
#[derive(Debug, Clone, Copy)]
struct Eye {
    /// The middle of the screen.
    mid: Point,
    view: View,
    /// How far the line lags behind while the camera flies.
    line: Vector,
    /// How much room a line has.
    room: Size,
    screen: Rectangle,
}

impl Eye {
    fn sees(&self, p: Point) -> Point {
        let v = (p + self.line - self.view.at) * self.view.zoom;
        let (sin, cos) = self.view.roll.sin_cos();
        self.mid + Vector::new(v.x * cos - v.y * sin, v.x * sin + v.y * cos)
    }
    /// Below the room are the name of the song and the keys, so nothing may stay there.
    fn foot(&self) -> f32 {
        self.mid.y + self.room.height / 2.0
    }
    /// How visible something is that reaches down to `y`.
    fn clears(&self, y: f32) -> f32 {
        1.0 - soft((y - self.foot() - 8.0) / 60.0)
    }
    /// Boxes cannot be turned, so they are gone while the line stands askew.
    fn straight(&self) -> f32 {
        1.0 - soft((self.view.roll.abs() - 0.13) / 0.2)
    }
    /// The same box where it is seen. It is not turned.
    fn frame(&self, b: Rectangle) -> Rectangle {
        let (mid, k) = (self.sees(b.center()), self.view.zoom);
        let size = Size::new(b.width * k, b.height * k);
        Rectangle::new(Point::new(mid.x - size.width / 2.0, mid.y - size.height / 2.0), size)
    }
}

fn font(i: usize, strong: bool) -> Font {
    match face::now() {
        Face::Lithic => theme::display(),
        Face::Minimal => face::TIGHT,
        Face::Material => face::FLEX_BOLD,
        Face::Glass => face::ROUND_BOLD,
        Face::Magazine if strong => face::DIDONE_LARGE_IT,
        Face::Magazine => face::DIDONE_LARGE,
        Face::Arcade => face::PIXEL,
        Face::Comic => face::BANG,
        Face::Ink => face::MINCHO_BOLD,
        Face::Metro => face::SIGNS_BOLD,
        Face::Cosmos => face::STARS,
        // Cut out of different papers.
        Face::Scrapbook => {
            [face::PEN, face::TYPED, face::DIDONE_LARGE, face::PEN, face::SIGNS_BOLD][i % 5]
        }
        Face::Deco => face::MARQUEE,
        Face::Desktop => face::SYSTEM_BOLD,
        Face::Cinema => face::TITLE,
        Face::Dither => face::GRAIN,
        Face::Blueprint => face::PLAN_BOLD,
        Face::Cards => face::CARD,
        Face::Prix => face::RACE_LOUD,
        Face::Chrono => face::DIAL,
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Place {
    at: Point,
    wide: f32,
    size: f32,
    row: usize,
}

/// Puts words into rows so that they become as large as possible. `wide`: how wide each word is at
/// size 1.
fn compose(wide: &[f32], w: Way, room: Size, rtl: bool, seed: usize) -> Vec<Place> {
    let n = wide.len();
    let row = |a: usize, b: usize| wide[a..b].iter().sum::<f32>() + w.gap * (b - a - 1) as f32;
    let mut best: (f32, Vec<usize>) = (0.0, vec![0, n]);
    for k in 1..=n.min(6) {
        // The cut into `k` rows whose widest row is the narrowest.
        let mut far = vec![vec![(f32::MAX, 0usize); n + 1]; k + 1];
        far[0][0].0 = 0.0;
        for r in 1..=k {
            for b in r..=n {
                for a in r - 1..b {
                    let worst = far[r - 1][a].0.max(row(a, b));
                    if worst < far[r][b].0 {
                        far[r][b] = (worst, a);
                    }
                }
            }
        }
        let size = (room.width / far[k][n].0)
            .min(room.height / (k as f32 * w.leading))
            .min(room.height * w.most);
        if size > best.0 * 1.06 {
            let mut cuts = vec![n];
            for r in (1..=k).rev() {
                cuts.push(far[r][cuts[cuts.len() - 1]].1);
            }
            cuts.reverse();
            best = (size, cuts);
        }
    }
    let (size, cuts) = best;
    let rows: Vec<(usize, usize)> = cuts.windows(2).map(|c| (c[0], c[1])).collect();
    let mut sizes: Vec<f32> = rows
        .iter()
        .map(|(a, b)| if w.poster { (room.width / row(*a, *b)).min(size * 1.7) } else { size })
        .collect();
    let tall = sizes.iter().sum::<f32>() * w.leading;
    if tall > room.height {
        sizes.iter_mut().for_each(|s| *s *= room.height / tall);
    }
    let tall = sizes.iter().sum::<f32>() * w.leading;
    let mut y = (room.height - tall) / 2.0;
    let mut out = vec![Place::default(); n];
    for (r, ((a, b), s)) in rows.iter().zip(&sizes).enumerate() {
        let full = row(*a, *b) * s;
        let mut x = match w.side {
            Side::Left if !rtl => 0.0,
            Side::Middle => (room.width - full) / 2.0,
            _ => room.width - full,
        };
        if w.stairs && !w.poster && rows.len() > 1 {
            x = (room.width - full) * r as f32 / (rows.len() - 1) as f32;
        }
        for i in *a..*b {
            let own = wide[i] * s;
            let left = if rtl { room.width - x - own } else { x };
            let off = chance(seed * 31 + i) * w.loose * s;
            out[i] = Place { at: Point::new(left, y + off), wide: own, size: *s, row: r };
            x += own + w.gap * s;
        }
        y += s * w.leading;
    }
    out
}

/// Between -1 and 1, always the same for the same number.
fn chance(n: usize) -> f32 {
    let v = ((n as f32 + 1.0) * 12.9898).sin() * 43_758.547;
    (v - v.floor()) * 2.0 - 1.0
}

/// What a word lies on.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Ground {
    None,
    /// Letters cut into stone, with a dark and a light edge.
    Carved,
    /// A thick line around them and a hard shadow.
    Outlined,
    /// A hard shadow in steps.
    Stepped,
    Pill,
    /// A cut piece of paper, and which one.
    Paper(u8),
    /// In a window of its own.
    Window,
}

#[derive(Debug, Clone)]
struct Job {
    text: String,
    font: Font,
    /// In real pixels.
    size: f32,
    /// Letters, what is around them, and the shadow.
    inks: [Color; 3],
    /// The letters go from the first ink to this one.
    down: Option<Color>,
    ground: Ground,
    ghost: bool,
}

struct Pic {
    sharp: Print,
    /// The same, out of focus.
    ghost: Option<Print>,
}
struct Print {
    handle: Handle,
    key: PathBuf,
    /// The part of the word's place that it covers. What is empty around the letters is cut off.
    part: Rectangle,
}
impl Print {
    fn within(&self, all: Rectangle) -> Rectangle {
        Rectangle {
            x: all.x + self.part.x * all.width,
            y: all.y + self.part.y * all.height,
            width: self.part.width * all.width,
            height: self.part.height * all.height,
        }
    }
}
impl Drop for Print {
    fn drop(&mut self) {
        known().remove(&self.key);
    }
}

/// Every word there is a picture of. The renderer takes the pixels once and nobody else keeps
/// them. Should it need them again, the word is drawn again.
struct Known {
    job: Arc<Job>,
    soft: bool,
    px: Option<Pixels>,
}
fn known() -> MutexGuard<'static, HashMap<PathBuf, Known>> {
    static ALL: LazyLock<Mutex<HashMap<PathBuf, Known>>> = LazyLock::new(Mutex::default);
    ALL.lock().unwrap_or_else(|e| e.into_inner())
}
pub fn fresh(key: &Path) -> Option<Pixels> {
    known().get_mut(key)?.px.take()
}
pub fn again(key: &Path) -> Option<Pixels> {
    let (job, soft) = known().get(key).map(|k| (k.job.clone(), k.soft))?;
    let (sharp, ghost) = bake(&job)?;
    Some(cropped(if soft { ghost? } else { sharp }).0)
}

/// Without the empty edges, and which part of the whole that is.
fn cropped((w, h, px): Pixels) -> (Pixels, Rectangle) {
    let (wide, tall) = (w as usize, h as usize);
    let row = |y: usize| &px[y * wide * 4..(y + 1) * wide * 4];
    let full = |y: &usize| row(*y).chunks(4).any(|p| p[3] > 0);
    let (Some(top), Some(foot)) = ((0..tall).find(full), (0..tall).rev().find(full)) else {
        return ((w, h, px), Rectangle::with_size(Size::new(1.0, 1.0)));
    };
    let inside = |x: &usize| (top..=foot).any(|y| px[(y * wide + x) * 4 + 3] > 0);
    let left = (0..wide).find(inside).unwrap_or(0).saturating_sub(1);
    let right = ((0..wide).rev().find(inside).unwrap_or(wide - 1) + 2).min(wide);
    let (top, foot) = (top.saturating_sub(1), (foot + 2).min(tall));
    let small: Vec<u8> = (top..foot).flat_map(|y| &row(y)[left * 4..right * 4]).copied().collect();
    let part = Rectangle {
        x: left as f32 / w as f32,
        y: top as f32 / h as f32,
        width: (right - left) as f32 / w as f32,
        height: (foot - top) as f32 / h as f32,
    };
    (((right - left) as u32, (foot - top) as u32, small), part)
}

fn printed(job: Job) -> Option<Pic> {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let (sharp, ghost) = bake(&job)?;
    let job = Arc::new(job);
    let name = COUNT.fetch_add(1, Ordering::Relaxed);
    let print = |px: Pixels, soft: bool| {
        let (px, part) = cropped(px);
        let key =
            PathBuf::from(format!("duskytunes word {name}{}", if soft { " soft" } else { "" }));
        known().insert(key.clone(), Known { job: job.clone(), soft, px: Some(px) });
        Print { handle: Handle::from_path(&key), key, part }
    };
    Some(Pic { sharp: print(sharp, false), ghost: ghost.map(|g| print(g, true)) })
}

/// How wide a word is at size 1.
fn wide_of(text: &str, font: Font) -> f32 {
    measured(text, font).0
}
/// The same, and where its letters begin and end.
fn measured(text: &str, font: Font) -> (f32, Vec<f32>) {
    use iced::advanced::text::{self, Paragraph as _};
    const AT: f32 = 100.0;
    let p = <Renderer as text::Renderer>::Paragraph::with_text(text::Text {
        content: text,
        bounds: Size::INFINITE,
        size: AT.into(),
        line_height: text::LineHeight::Relative(1.0),
        font,
        align_x: text::Alignment::Left,
        align_y: iced::alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    });
    let wide = p.min_bounds().width / AT;
    // Letters that hold hands are not pulled apart.
    let joined = |c: char| matches!(u32::from(c), 0x0590..=0x10ff | 0x1780..=0x18af);
    if text.chars().any(joined) {
        return (wide, vec![0.0, wide]);
    }
    let mut edges: Vec<f32> = Vec::new();
    for run in p.buffer().layout_runs() {
        let mut was = usize::MAX;
        for g in run.glyphs.iter().filter(|g| g.w > 0.0) {
            if g.start != was {
                edges.push(g.x / AT);
            }
            was = g.start;
        }
    }
    edges.push(wide);
    (wide, edges)
}
/// How far the letters lean to the right.
fn slant(font: Font) -> f32 {
    match font {
        face::DIDONE_LARGE_IT => 0.227,
        face::RACE_LOUD => 0.122,
        _ => 0.0,
    }
}

const RED: Color = Color::from_rgb(1.0, 0.0, 0.0);
const GREEN: Color = Color::from_rgb(0.0, 1.0, 0.0);
const BLUE: Color = Color::from_rgb(0.0, 0.0, 1.0);

/// First every ink gets a colour channel of its own, then the channels become the real colours.
fn bake(job: &Job) -> Option<(Pixels, Option<Pixels>)> {
    let s = job.size;
    let m = (s * ROOM).ceil();
    let wide = (wide_of(&job.text, job.font) * s + 2.0 * m).ceil().max(2.0);
    let tall = (s + 2.0 * m).ceil();
    let black = RgbaImage::from_pixel(wide as u32, tall as u32, image::Rgba([0, 0, 0, 255]));
    let mut mask = print::draw(black, |p| {
        let (b, _) = p.set(&job.text, job.font, s, 1.0, f32::MAX, Side::Left);
        // Low enough for the tails of letters.
        let area = (m * 0.5, m - s * 0.06, wide - m, s * 1.24);
        match job.ground {
            Ground::Pill if face::now() == Face::Cards => p.plate(area, area.3 * 0.11, GREEN),
            Ground::Pill => p.plate(area, area.3 / 2.0, GREEN),
            Ground::Paper(n) => {
                let k = f32::from(n);
                let shade = (area.0 + s * 0.02, area.1 + s * 0.05, area.2, area.3);
                let soft = s * 0.07;
                let d = print::boxed(shade, 0.0);
                p.all(|x, y| (BLUE, (0.5 - d(x, y) / soft).clamp(0.0, 1.0) * 0.7));
                // Scissors never cut quite straight.
                let slant = [0.03, -0.024, 0.018, -0.034][usize::from(n) % 4];
                let edge = move |x: f32, y: f32| {
                    let (u, v) = (x - area.0 - area.2 / 2.0, y - area.1 - area.3 / 2.0);
                    let top = -area.3 / 2.0 + u * slant + (u * 0.013 + k).sin() * s * 0.008;
                    let foot = area.3 / 2.0 - u * slant * 0.7;
                    let side = area.2 / 2.0 - v * slant * 1.5;
                    (top - v).max(v - foot).max(u.abs() - side)
                };
                p.fill((0.0, 0.0, wide, tall), edge, GREEN);
            }
            Ground::Window => {
                let (x, w) = (m * 0.35, wide - m * 0.7);
                let line = (s * 0.02).round().max(1.0);
                let bar = (s * 0.17).round();
                let (top, foot) = (m - s * 0.3, m + s * 1.24);
                p.rect((x, top, w, foot - top), BLUE);
                p.rect((x + line, top + bar, w - 2.0 * line, foot - top - bar - line), GREEN);
                let d = (bar * 0.56).round();
                for i in 0..3 {
                    let x = x + w - (i + 1) as f32 * (d + line * 2.0) - line;
                    p.rect((x, top + ((bar - d) / 2.0).round(), d, d), GREEN);
                }
            }
            Ground::Stepped => {
                let by = (s * 0.0625).round().max(1.0);
                p.put(&b, m + by, m + by, BLUE);
            }
            Ground::Carved => {
                let by = (s * 0.014).max(1.0);
                p.put(&b, m - by, m - by, BLUE);
                p.put(&b, m + by, m + by, GREEN);
            }
            Ground::Outlined | Ground::None => {}
        }
        p.put(&b, m, m, RED);
    })?;
    if job.ground == Ground::Outlined {
        outline(&mut mask, s * 0.05, (s * 0.045, s * 0.07));
    }
    let sharp = in_colour(&mask, job, m);
    let ghost = job.ghost.then(|| {
        use image::imageops::{blur, resize, FilterType::Triangle};
        // Out of focus nobody sees that it is small.
        let (w, h) = ((mask.width() / 5).max(2), (mask.height() / 5).max(2));
        in_colour(&blur(&resize(&mask, w, h, Triangle), s * 0.012), job, m / 5.0)
    });
    Some((sharp, ghost))
}

fn in_colour(mask: &RgbaImage, job: &Job, m: f32) -> Pixels {
    let (w, h) = mask.dimensions();
    let tall = (h as f32 - 2.0 * m).max(1.0);
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for (_, y, p) in mask.enumerate_pixels() {
        let main = match job.down {
            Some(to) => mix(job.inks[0], to, ((y as f32 - m) / tall).clamp(0.0, 1.0)),
            None => job.inks[0],
        };
        let inks = [main, job.inks[1], job.inks[2]];
        let (mut c, mut a) = ([0.0f32; 3], 0.0f32);
        for (ink, k) in inks.iter().zip(p.0) {
            let k = f32::from(k) / 255.0 * ink.a;
            for (to, v) in c.iter_mut().zip([ink.r, ink.g, ink.b]) {
                *to += v * k;
            }
            a += k;
        }
        let one = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
        let c = if a > 0.001 { c.map(|v| v / a) } else { [main.r, main.g, main.b] };
        px.extend([one(c[0]), one(c[1]), one(c[2]), one(a)]);
    }
    (w, h, px)
}

/// Draws a line this thick around the red letters, and the same shape again as a shadow.
fn outline(mask: &mut RgbaImage, thick: f32, by: (f32, f32)) {
    let (w, h) = (mask.width() as usize, mask.height() as usize);
    let far = distance(&mask.pixels().map(|p| p.0[0] > 127).collect::<Vec<_>>(), w, h);
    let line = |x: f32, y: f32| {
        if x < 0.0 || y < 0.0 || x >= w as f32 || y >= h as f32 {
            return 0.0;
        }
        (thick + 0.5 - far[y as usize * w + x as usize]).clamp(0.0, 1.0)
    };
    for (x, y, p) in mask.enumerate_pixels_mut() {
        let (x, y) = (x as f32, y as f32);
        let red = f32::from(p.0[0]) / 255.0;
        let green = line(x, y) * (1.0 - red);
        let blue = line(x - by.0.round(), y - by.1.round()) * (1.0 - red - green).max(0.0);
        p.0 = [p.0[0], (green * 255.0) as u8, (blue * 255.0) as u8, 255];
    }
}

/// How far every pixel is from the next one that is set.
fn distance(on: &[bool], w: usize, h: usize) -> Vec<f32> {
    const FAR: f32 = 1e9;
    let mut d: Vec<f32> = on.iter().map(|o| if *o { 0.0 } else { FAR }).collect();
    let line = |f: &[f32]| -> Vec<f32> {
        let n = f.len();
        let (mut v, mut z) = (vec![0usize; n], vec![0.0f32; n + 1]);
        let mut k = 0;
        (z[0], z[1]) = (-FAR, FAR);
        for q in 1..n {
            loop {
                let p = v[k];
                let s = ((f[q] + (q * q) as f32) - (f[p] + (p * p) as f32)) / (2 * (q - p)) as f32;
                if s <= z[k] && k > 0 {
                    k -= 1;
                    continue;
                }
                if s > z[k] {
                    k += 1;
                }
                (v[k], z[k], z[k + 1]) = (q, if k == 0 { -FAR } else { s }, FAR);
                break;
            }
        }
        k = 0;
        (0..n)
            .map(|q| {
                while z[k + 1] < q as f32 {
                    k += 1;
                }
                (q as f32 - v[k] as f32).powi(2) + f[v[k]]
            })
            .collect()
    };
    for x in 0..w {
        let col: Vec<f32> = (0..h).map(|y| d[y * w + x]).collect();
        for (y, v) in line(&col).into_iter().enumerate() {
            d[y * w + x] = v;
        }
    }
    for y in 0..h {
        let row = line(&d[y * w..(y + 1) * w]);
        d[y * w..(y + 1) * w].copy_from_slice(&row);
    }
    d.iter().map(|v| v.sqrt()).collect()
}

/// How a word is shown right now.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pose {
    /// In letter sizes.
    by: Vector,
    turn: f32,
    grow: f32,
    /// How much wider and taller it is, 0 when it is seen from its side.
    wide: f32,
    tall: f32,
    see: f32,
    /// How much is out of focus.
    ghost: f32,
    /// The part that shows: left, top, right, bottom.
    part: [f32; 4],
    /// The part stays where it is while the word moves behind it.
    still: bool,
}

const REST: Pose = Pose {
    by: Vector::ZERO,
    turn: 0.0,
    grow: 1.0,
    wide: 1.0,
    tall: 1.0,
    see: 1.0,
    ghost: 0.0,
    part: [0.0, 0.0, 1.0, 1.0],
    still: false,
};

fn soft(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Fast at first, then slower and slower.
fn lands(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4)
}
/// Goes a little too far and comes back.
fn springs(t: f32) -> f32 {
    if t >= 1.0 {
        return 1.0;
    }
    let t = t.max(0.0);
    1.0 - (-6.5 * t).exp() * (t * 10.5).cos() * (1.0 - t)
}

/// `ms`: since the word began to come in. `n`: a number of its own.
fn comes(ms: f64, n: usize, strong: bool) -> Pose {
    let ms = ms as f32;
    let t = |over: f32| (ms / over).clamp(0.0, 1.0);
    let seen = |over: f32| soft(ms / over);
    let lean = |deg: f32| (chance(n) * deg).to_radians();
    match face::now() {
        // Cut into the stone from left to right.
        Face::Lithic => Pose {
            part: [0.0, 0.0, soft(t(430.0)), 1.0],
            by: Vector::new(0.0, 0.03 * (1.0 - lands(t(600.0)))),
            ..REST
        },
        // Rises from behind its line.
        Face::Minimal => {
            Pose { by: Vector::new(0.0, 1.1 * (1.0 - lands(t(620.0)))), still: true, ..REST }
        }
        Face::Material => Pose {
            grow: 0.4 + 0.6 * springs(t(720.0)),
            turn: lean(9.0) * (1.0 - springs(t(720.0))),
            see: seen(120.0),
            ..REST
        },
        // Comes into focus.
        Face::Glass => Pose {
            grow: 1.0 + 0.26 * (1.0 - lands(t(640.0))),
            see: seen(260.0),
            ghost: 1.0 - soft(t(390.0)),
            by: Vector::new(0.0, 0.12 * (1.0 - lands(t(640.0)))),
            ..REST
        },
        // Set like type: every second word from below, the others from the side.
        Face::Magazine => {
            let far = 1.0 - lands(t(640.0));
            let by = if strong { Vector::new(-0.6 * far, 0.0) } else { Vector::new(0.0, far) };
            let part = if strong { [0.0, 0.0, 1.0 - far, 1.0] } else { REST.part };
            Pose { by, part, still: true, ..REST }
        }
        // Falls in steps and bounces, as in an old game.
        Face::Arcade => {
            let u = t(460.0);
            let drop = if u < 0.55 {
                1.0 - (u / 0.55).powi(2)
            } else {
                0.16 * ((u - 0.55) / 0.45 * PI).sin()
            };
            let step = |v: f32| (v * 8.0).round() / 8.0;
            Pose { by: Vector::new(0.0, -step(drop * 1.5)), see: f32::from(ms > 0.0), ..REST }
        }
        // Thrown onto the page.
        Face::Comic => {
            let u = t(150.0);
            let shake = (-(ms - 150.0).max(0.0) / 110.0).exp() * f32::from(u >= 1.0);
            let k = if strong { 1.9 } else { 1.1 };
            Pose {
                grow: 1.0 + k * (1.0 - u).powi(2) - 0.12 * shake * (ms * 0.04).cos(),
                turn: lean(4.2) + lean(16.0) * (1.0 - u),
                see: seen(70.0),
                ..REST
            }
        }
        // Wet ink that dries.
        Face::Ink => Pose {
            part: [0.0, 0.0, lands(t(420.0)), 1.0],
            ghost: 1.0 - soft((ms - 50.0) / 340.0),
            grow: 1.0 + 0.05 * (1.0 - lands(t(700.0))),
            ..REST
        },
        // Pulls in like a train.
        Face::Metro => {
            let far = (1.0 - t(620.0)).powi(3);
            Pose { by: Vector::new(2.6 * far, 0.0), see: seen(260.0), ..REST }
        }
        Face::Cosmos => Pose {
            see: seen(360.0),
            ghost: 1.0 - soft(t(520.0)),
            grow: 0.9 + 0.1 * lands(t(1200.0)),
            by: Vector::new(chance(n) * 0.18, 0.3) * (1.0 - lands(t(1200.0))),
            ..REST
        },
        // Put down on the page, a little crooked.
        Face::Scrapbook => Pose {
            grow: 1.0 + 0.45 * (1.0 - lands(t(300.0))),
            turn: lean(3.4) + lean(-14.0) * (1.0 - springs(t(560.0))),
            see: seen(110.0),
            by: Vector::new(0.0, -0.3 * (1.0 - lands(t(300.0)))),
            ..REST
        },
        // A window opens in a few steps, the other words are typed.
        Face::Desktop if strong => {
            let k = (t(180.0) * 5.0).ceil() / 5.0;
            Pose { grow: 0.35 + 0.65 * k, see: f32::from(ms > 0.0), ..REST }
        }
        Face::Desktop => Pose { part: [0.0, 0.0, (t(190.0) * 6.0).ceil() / 6.0, 1.0], ..REST },
        // Comes into focus.
        Face::Dither => Pose {
            see: seen(420.0),
            ghost: 1.0 - soft(t(440.0)),
            grow: 1.0 + if strong { 0.12 } else { 0.05 } * (1.0 - lands(t(900.0))),
            ..REST
        },
        // Pushed into its place along one ruler, then along the other.
        Face::Blueprint => {
            let far = 1.0 - lands(t(330.0));
            let low = 1.0 - lands(((ms - 190.0) / 330.0).clamp(0.0, 1.0));
            let by = Vector::new(if strong { 1.5 } else { -1.1 } * far, 0.42 * low);
            Pose { by, see: seen(130.0), ..REST }
        }
        // Dealt from the corner of the table, spinning until it lies still.
        Face::Cards => {
            let far = 1.0 - lands(t(if strong { 560.0 } else { 480.0 }));
            let by = Vector::new(2.8, -1.7) * far;
            Pose {
                by,
                turn: lean(2.2) - 1.9 * far,
                see: seen(110.0),
                grow: 1.0 + 0.2 * far,
                ..REST
            }
        }
        // Down the straight, and hard on the brakes.
        Face::Prix => {
            let far = 1.0 - lands(t(430.0));
            let dive = (-(ms - 210.0).max(0.0) / 90.0).exp() * f32::from(ms > 210.0);
            let far = if strong { 3.4 } else { 2.2 } * far - 0.05 * dive;
            Pose { by: Vector::new(-far, 0.0), see: seen(110.0), ..REST }
        }
        // Swings in on a hand whose middle lies far below.
        Face::Chrono => {
            let a = -0.4 * (1.0 - springs(t(680.0)));
            let far = if strong { 4.2 } else { 3.0 };
            let by = Vector::new(far * a.sin(), far * (1.0 - a.cos()));
            Pose { by, turn: a, see: seen(130.0), ..REST }
        }
        // The strong word opens like a screen, the others fade in while the camera moves back.
        Face::Cinema if strong => {
            let half = lands(t(560.0)) / 2.0;
            Pose { part: [0.0, 0.5 - half, 1.0, 0.5 + half], see: seen(120.0), ..REST }
        }
        Face::Cinema => {
            Pose { grow: 1.0 + 0.12 * (1.0 - lands(t(1100.0))), see: seen(300.0), ..REST }
        }
        // The doors of the lift open.
        Face::Deco => {
            let half = lands(t(620.0)) / 2.0;
            Pose {
                part: [0.5 - half, 0.0, 0.5 + half, 1.0],
                see: seen(160.0),
                by: Vector::new(0.0, 0.1 * (1.0 - lands(t(620.0)))),
                ..REST
            }
        }
    }
}

/// `t`: 0 to 1 over the whole line. `i` of `n`: which word it is.
fn goes(t: f32, i: usize, n: usize, seed: usize) -> Pose {
    // One word a little after the other.
    let late = i as f32 / n.max(1) as f32 * 0.35;
    let u = ((t - late) / 0.65).clamp(0.0, 1.0);
    let heavy = u * u;
    match face::now() {
        Face::Lithic => Pose {
            by: Vector::new(0.0, 0.7 * heavy),
            turn: (chance(seed) * 7.0).to_radians() * heavy,
            see: 1.0 - soft(u * 1.15),
            ..REST
        },
        Face::Minimal | Face::Magazine => {
            Pose { by: Vector::new(0.0, -1.1 * u.powi(3)), still: true, ..REST }
        }
        Face::Material => Pose { grow: 1.0 - 0.6 * heavy, see: 1.0 - soft(u), ..REST },
        Face::Glass => {
            // Past the camera.
            Pose { grow: 1.0 + 0.7 * heavy, see: 1.0 - soft(u), ghost: soft(u * 1.6), ..REST }
        }
        // Blinks away.
        Face::Arcade => Pose { see: f32::from(t < 0.85 && (t * 7.0) as i32 % 2 == 0), ..REST },
        Face::Comic => Pose {
            by: Vector::new(chance(seed) * 3.2, -1.4 + chance(seed + 7)) * heavy,
            turn: (chance(seed) * 70.0).to_radians() * heavy,
            see: 1.0 - soft((u - 0.35) / 0.65),
            ..REST
        },
        Face::Ink => Pose { see: 1.0 - soft((t - 0.45) / 0.55), ghost: soft(t * 0.7), ..REST },
        Face::Metro => Pose { by: Vector::new(-3.0 * u.powi(3), 0.0), see: 1.0 - soft(u), ..REST },
        Face::Cosmos => {
            Pose { grow: 1.0 + 0.5 * heavy, see: 1.0 - soft(u), ghost: soft(u * 1.5), ..REST }
        }
        Face::Scrapbook => Pose {
            by: Vector::new(chance(seed) * 0.5, 2.0) * heavy,
            turn: (chance(seed) * 34.0).to_radians() * heavy,
            see: 1.0 - soft((u - 0.4) / 0.6),
            ..REST
        },
        Face::Dither => Pose { grow: 1.0 - 0.05 * u, see: 1.0 - soft(u), ghost: soft(u), ..REST },
        // Rubbed out from its beginning.
        Face::Blueprint => {
            Pose { part: [soft(u), 0.0, 1.0, 1.0], see: 1.0 - soft((u - 0.8) / 0.2), ..REST }
        }
        // Swept off the table.
        Face::Cards => {
            let by = Vector::new(-3.4 * u.powi(3), 0.5 * heavy);
            Pose { by, turn: -0.5 * heavy, see: 1.0 - soft((u - 0.35) / 0.65), ..REST }
        }
        // Foot down.
        Face::Prix => {
            let by = Vector::new(4.4 * u.powi(3), 0.0);
            Pose { by, see: 1.0 - soft((u - 0.3) / 0.7), ..REST }
        }
        Face::Chrono => {
            let a = 0.5 * heavy;
            let by = Vector::new(3.0 * a.sin(), 3.0 * (1.0 - a.cos()));
            Pose { by, turn: a, see: 1.0 - soft(u), ..REST }
        }
        Face::Cinema => Pose { grow: 1.0 + 0.06 * u, see: 1.0 - soft(u), ..REST },
        // Deleted again from its end.
        Face::Desktop => {
            let left = ((1.0 - u) * 6.0).ceil() / 6.0;
            Pose { part: [0.0, 0.0, left, 1.0], see: f32::from(u < 1.0), ..REST }
        }
        Face::Deco => {
            let half = 0.5 * soft(1.0 - u);
            Pose { part: [0.5 - half, 0.0, 0.5 + half, 1.0], see: 1.0 - soft(u * 0.8), ..REST }
        }
    }
}

impl Pose {
    fn and(self, o: Pose) -> Pose {
        Pose {
            by: self.by + o.by,
            turn: self.turn + o.turn,
            grow: self.grow * o.grow,
            wide: self.wide * o.wide,
            tall: self.tall * o.tall,
            see: self.see * o.see,
            ghost: self.ghost.max(o.ghost),
            part: [
                self.part[0].max(o.part[0]),
                self.part[1].max(o.part[1]),
                self.part[2].min(o.part[2]),
                self.part[3].min(o.part[3]),
            ],
            still: self.still || o.still,
        }
    }
}

/// The colours of the words, and of what is drawn around them.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Inks {
    plain: Color,
    hot: Color,
    page: Color,
    dark: Color,
    more: [Color; 6],
}

pub struct Kinetic {
    verse: Verse,
    inks: Inks,
    /// Over a video.
    film: bool,
    scale: f32,
}

impl Kinetic {
    /// `scale`: how many real pixels one has.
    pub fn new(l: &Look, verse: Verse, film: bool, scale: f32) -> Kinetic {
        let more = face::chord(&l.t, l.accent);
        // Comic draws it as a star, which is loud enough on any picture.
        let dim = film && face::now() != Face::Comic;
        let light = |c: Color| if dim { mix(c, Color::WHITE, 0.35) } else { c };
        let hot = match face::now() {
            Face::Deco => theme::metal(l.accent)[1],
            _ => l.accent,
        };
        let old = face::now() == Face::Desktop;
        let plain = if film || old { Color::WHITE } else { l.p.ink };
        let page = match film {
            true => Color::BLACK,
            false if old => super::faces::desktop::wall(l),
            false => l.p.paper,
        };
        let dark = if l.paper_dark() || film { Color::BLACK } else { l.p.ink };
        let inks = Inks { plain, hot: light(hot), page, dark, more };
        Kinetic { verse, inks, film, scale }
    }

    fn job(&self, shot: &Shot, i: usize, place: Place, seed: usize) -> Job {
        let c = &self.inks;
        let strong = shot.strong == Some(i);
        let ink = if strong { c.hot } else { c.plain };
        let none = Color::TRANSPARENT;
        let job = Job {
            text: spelled(&shot.words[i].text),
            font: font(i + seed, strong),
            size: (place.size * self.scale * lens().near.min(1.15)).min(SHARP),
            inks: [ink, none, none],
            down: None,
            ground: Ground::None,
            ghost: matches!(face::now(), Face::Glass | Face::Ink | Face::Cosmos),
        };
        match face::now() {
            Face::Lithic => {
                let light = alpha(Color::WHITE, if theme::luma(c.page) > 0.4 { 0.9 } else { 0.2 });
                Job { ground: Ground::Carved, inks: [ink, light, alpha(Color::BLACK, 0.55)], ..job }
            }
            Face::Material if strong => {
                Job { ground: Ground::Pill, inks: [face::on(c.hot), c.hot, none], ..job }
            }
            // On a card of its own.
            Face::Cards if strong => {
                let light = mix(Color::WHITE, Color::from_rgb8(246, 238, 220), 0.5);
                Job {
                    ground: Ground::Pill,
                    inks: [crate::ui::faces::cards::rich(c.hot, 5.4), light, none],
                    ..job
                }
            }
            Face::Glass => Job { down: Some(mix(ink, c.more[0], 0.3)), ..job },
            Face::Arcade => {
                Job { ground: Ground::Stepped, inks: [ink, none, alpha(c.dark, 0.6)], ..job }
            }
            Face::Comic => {
                // The loud word stands on a star of the main colour.
                let loud = [c.more[2], c.more[1], Color::from_rgb8(255, 224, 74)];
                let clear = |k: &Color| theme::contrast(*k, c.hot) >= 2.6;
                let loud = loud.into_iter().find(clear).unwrap_or(Color::WHITE);
                let fill = if strong { loud } else { Color::WHITE };
                let line = Color::from_rgb8(18, 16, 20);
                Job { ground: Ground::Outlined, inks: [fill, line, line], ..job }
            }
            Face::Scrapbook => {
                let n = (i * 2 + seed) % 5;
                let sheet = Color::from_rgb8(250, 246, 236);
                let kraft = Color::from_rgb8(222, 198, 160);
                let grey = Color::from_rgb8(232, 230, 224);
                let sheet = match n {
                    _ if strong => c.more[2],
                    1 => kraft,
                    3 => grey,
                    _ => sheet,
                };
                let ink = Color::from_rgb8(38, 34, 40);
                let shade = alpha(Color::BLACK, 0.5);
                Job { ground: Ground::Paper(n as u8), inks: [ink, sheet, shade], ..job }
            }
            Face::Desktop if strong => {
                let bar = theme::deep(c.hot, 6.5);
                let sheet = Color::from_rgb8(250, 250, 248);
                Job {
                    ground: Ground::Window,
                    inks: [Color::from_rgb8(18, 20, 28), sheet, bar],
                    ..job
                }
            }
            Face::Desktop => {
                Job { ground: Ground::Stepped, inks: [ink, none, alpha(Color::BLACK, 0.5)], ..job }
            }
            Face::Deco => {
                let [light, plain, dark] = theme::metal(c.hot);
                if strong {
                    Job { inks: [light, none, none], down: Some(mix(plain, dark, 0.4)), ..job }
                } else {
                    Job { down: Some(mix(ink, plain, 0.35)), ..job }
                }
            }
            _ => job,
        }
    }
}

fn spelled(s: &str) -> String {
    if way().capitals {
        s.to_uppercase()
    } else {
        s.to_string()
    }
}

/// A line whose places are known and whose pictures are being made.
struct Set {
    shot: usize,
    places: Vec<Place>,
    /// Where the letters of each word are, at size 1.
    edges: Vec<Vec<f32>>,
    pics: Vec<Option<Pic>>,
    from: Option<mpsc::Receiver<(usize, Pic)>>,
    /// What the camera saw when the line began to leave.
    held: Option<View>,
}

impl Set {
    /// Takes the pictures that are ready. True while some are missing.
    fn take(&mut self) -> bool {
        let Some(rx) = &self.from else { return false };
        loop {
            match rx.try_recv() {
                Ok((i, pic)) => self.pics[i] = Some(pic),
                Err(mpsc::TryRecvError::Empty) => return true,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.from = None;
                    return false;
                }
            }
        }
    }
}

type Key = (usize, [u32; 3], Inks, bool);

#[derive(Default)]
struct State {
    song: Option<Arc<Song>>,
    shots: Vec<Shot>,
    key: Option<Key>,
    /// New colours come in many small steps. The pictures are made again when they are done.
    turned: Option<(Key, Instant)>,
    sets: Vec<Set>,
    ms: f64,
    camera: Camera,
    last: Option<Instant>,
    /// Where every line lies in the world, for a room of this size.
    ways: Vec<Vector>,
    room: Size,
}

impl State {
    fn begin(&mut self, song: &Song, lead: f64) {
        self.shots = shots(song, lead);
        self.camera.placed = false;
        self.settle(self.room);
    }
    /// Finds a place for every line.
    fn settle(&mut self, room: Size) {
        self.room = room;
        let (mut at, mut turned) = (Vector::ZERO, 0.0f32);
        self.ways.clear();
        for i in 0..self.shots.len() {
            self.ways.push(at);
            let Some(next) = self.shots.get(i + 1) else { break };
            let v = onward(i);
            let k = next.plan.size.max(self.shots[i].plan.size);
            let (sin, cos) = turned.sin_cos();
            let (x, y) = (v.x * room.width * k, v.y * room.height * k);
            at += Vector::new(x * cos - y * sin, x * sin + y * cos);
            turned += next.plan.turn;
        }
    }
    /// How a line stands in the world: where, how far it is turned, and how large it is.
    fn stand(&self, i: usize) -> (Vector, f32, f32) {
        let turn = self.shots[..=i].iter().map(|s| s.plan.turn).sum();
        (self.ways[i], turn, self.shots[i].plan.size)
    }
    /// What the camera sees, as if this line stood upright at the beginning of the world.
    fn beside(&self, i: usize, v: View) -> View {
        let (line, turn, size) = self.stand(i);
        let mid = Rectangle::with_size(self.room).center();
        let (sin, cos) = turn.sin_cos();
        let far = v.at - (mid + line);
        let at = Vector::new(far.x * cos + far.y * sin, far.y * cos - far.x * sin);
        View { at: mid + at * (1.0 / size), zoom: v.zoom * size, roll: v.roll + turn }
    }
    /// What the camera should look at: the words that are there, and the one that comes next.
    fn aim(&self, room: Size, ahead: f64) -> Option<(View, f32)> {
        let l = lens();
        let i = self.shots.partition_point(|s| s.fly <= self.ms).saturating_sub(1);
        let shot = self.shots.get(i)?;
        let whole = Rectangle::new(Point::ORIGIN, room);
        let set = self.sets.iter().find(|x| x.shot == i);
        let box_of = |p: &Place| {
            let size = Size::new(p.wide, p.size * way().leading);
            Rectangle::new(p.at, size)
        };
        let there = set.and_then(|x| {
            let words = x.places.iter().zip(&shot.words).enumerate();
            words
                .filter(|(k, (_, w))| *k == 0 || w.from - ahead <= self.ms)
                .map(|(_, (p, _))| box_of(p))
                .reduce(|a, b| a.union(&b))
        });
        let there = there.unwrap_or(whole);
        let fits = (room.width / there.width.max(1.0)).min(room.height / there.height.max(1.0));
        // Never so close that a word would leave the screen.
        let zoom = (fits * 0.84).clamp(1.0, l.near);
        // The closer it is, the more it looks at the words and not at the middle.
        let k = ((zoom - 1.0) / 0.25).clamp(0.0, 1.0);
        let (a, b) = (whole.center(), there.center());
        let at = Point::new(a.x + (b.x - a.x) * k, a.y + (b.y - a.y) * k);
        let span = (shot.leave - shot.from()).max(2400.0);
        let slow = ((self.ms - shot.from()) / span).clamp(0.0, 1.0) as f32;
        let drift = if l.near > 1.0 { 1.0 + 0.035 * slow } else { 1.0 };
        let roll = (chance(i * 3 + 1) * l.roll).to_radians();
        let (line, turn, size) = self.stand(i);
        let (sin, cos) = turn.sin_cos();
        let v = at - a;
        let at = a + line + Vector::new(v.x * cos - v.y * sin, v.x * sin + v.y * cos) * size;
        let roll = roll * (1.0 - 0.4 * slow) - turn;
        // Once it is there it may be as slow as it likes.
        let quick = if self.ms < shot.from() { shot.quick } else { l.quick };
        Some((View { at, zoom: zoom * drift / size, roll }, quick))
    }
}

impl State {
    /// The last line that has begun.
    fn now(&self) -> Option<usize> {
        self.shots.partition_point(|s| s.sets_off() <= self.ms).checked_sub(1)
    }
}

impl Widget<Message, Theme, Renderer> for Kinetic {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn size(&self) -> Size<Length> {
        Size::new(Fill, Fill)
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Fill, Fill)
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _: &Rectangle,
    ) {
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return };
        let s = tree.state.downcast_mut::<State>();
        let (b, w) = (layout.bounds(), way());
        let song = &self.verse.song;
        let face = face::now() as usize;
        if !s.song.as_ref().is_some_and(|o| Arc::ptr_eq(o, song)) {
            *s = State { song: Some(song.clone()), ..State::default() };
            s.begin(song, w.lead);
        }
        let ms = self.verse.clock(*now);
        let was = s.ms;
        s.ms = if ms < s.ms && s.ms - ms < 400.0 && self.verse.live { s.ms } else { ms };
        if (s.ms - was).abs() > 1500.0 {
            // Somebody jumped. Do not fly over the whole song.
            s.camera.placed = false;
        }

        let sizes = [b.width, b.height, self.scale].map(f32::to_bits);
        let key: Key = (face, sizes, self.inks, self.film);
        if s.key != Some(key) {
            let was = s.key.filter(|k| (k.0, k.1) == (key.0, key.1));
            let since = match s.turned {
                Some((k, t)) if k == key => t,
                _ => *now,
            };
            s.turned = Some((key, since));
            if was.is_none() || now.saturating_duration_since(since) > Duration::from_millis(180) {
                if was.is_none_or(|k| k.0 != key.0) {
                    s.begin(song, w.lead);
                }
                if was.is_none() {
                    s.camera.placed = false;
                }
                (s.key, s.turned) = (Some(key), None);
                s.sets.clear();
            } else {
                shell.request_redraw();
            }
        }

        if s.room != b.size() {
            s.settle(b.size());
        }
        let at = s.now();
        // The line before, this one and the next.
        let first = at.map_or(0, |i| i.saturating_sub(1));
        let keep = first..(at.map_or(0, |i| i + 1) + 1).min(s.shots.len());
        let gone = |x: &Set| s.ms > s.shots[x.shot].gone() && Some(x.shot) != at;
        s.sets.retain(|x| keep.contains(&x.shot) && !gone(x));
        let mut waits = false;
        for i in keep {
            let gone = s.ms > s.shots[i].gone();
            // All that is there early takes up memory.
            let early = Some(i) != at && s.shots[i].begins() - EARLY > s.ms;
            if gone || early || s.sets.iter().any(|x| x.shot == i) {
                continue;
            }
            let shot = &s.shots[i];
            let (wide, edges): (Vec<f32>, Vec<Vec<f32>>) = (0..shot.words.len())
                .map(|k| {
                    measured(&spelled(&shot.words[k].text), font(k + i, shot.strong == Some(k)))
                })
                .unzip();
            let places = compose(&wide, shot.way(), b.size(), shot.rtl, i);
            let jobs: Vec<Job> =
                (0..places.len()).map(|k| self.job(shot, k, places[k], i)).collect();
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                for (k, job) in jobs.into_iter().enumerate() {
                    let sent = printed(job).map(|p| tx.send((k, p)));
                    // Nobody wants them any more.
                    if matches!(sent, Some(Err(_))) {
                        return;
                    }
                }
            });
            let pics = places.iter().map(|_| None).collect();
            s.sets.push(Set { shot: i, places, edges, pics, from: Some(rx), held: None });
        }
        for x in &mut s.sets {
            waits |= x.take();
        }
        if waits {
            shell.request_redraw_at(*now + Duration::from_millis(8));
        }
        let dt = s.last.map_or(0.016, |t| now.saturating_duration_since(t).as_secs_f32()).min(0.05);
        s.last = Some(*now);
        let (seen, placed) = (s.camera.view(), s.camera.placed);
        for x in &mut s.sets {
            let leaves = placed && s.ms > s.shots[x.shot].leave;
            x.held = x.held.filter(|_| leaves).or(leaves.then_some(seen));
        }
        let aim = s.aim(b.size(), ahead());
        let quick = aim.map_or(1.0, |a| a.1);
        let aim = aim.map(|a| a.0);
        let moves = aim.is_some_and(|to| {
            let still = View { at: to.at, zoom: 1.0, roll: 0.0 };
            if fade::still() {
                s.camera.placed = false;
            }
            s.camera.follow(if fade::still() { still } else { to }, quick, dt)
        });
        // Every frame counts while a word flies or the camera does. When it only drifts, half of
        // them are enough.
        let [x, y, zoom, roll] = s.camera.speed;
        let quick = x.hypot(y) > 24.0 || zoom.abs() > 0.05 || roll.abs() > 0.03;
        if moves {
            if quick || !self.verse.live {
                shell.request_redraw();
            } else {
                shell.request_redraw_at(*now + CALM);
            }
        }
        if !self.verse.live {
            return;
        }
        if let Some(i) = at.filter(|i| s.ms < s.shots[*i].gone()) {
            let shot = &s.shots[i];
            let fresh =
                (0..shot.words.len()).any(|k| (-40.0..COMES).contains(&shot.since(k, s.ms)));
            if fresh || s.ms > shot.leave - 40.0 {
                shell.request_redraw();
            } else {
                shell.request_redraw_at(*now + CALM);
            }
        } else if let Some(next) = s.shots.get(at.map_or(0, |i| i + 1)) {
            // First its pictures are made, later it comes.
            let comes = next.begins() - s.ms;
            let wait = if comes > EARLY + 8.0 { comes - EARLY } else { comes };
            let wait = wait.clamp(8.0, 1000.0);
            shell.request_redraw_at(*now + Duration::from_millis(wait as u64));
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
        for set in &s.sets {
            let shot = &s.shots[set.shot];
            let t = (s.ms - shot.leave) / shot.out;
            // Without animations an old line makes room at once.
            if t < if fade::still() { 0.0 } else { 1.0 } {
                // What goes away hangs on to the camera, or nobody would see how it goes.
                let seen = s.camera.view();
                let seen = set.held.map_or(seen, |h| h.towards(seen, DRAG));
                let mut view = s.beside(set.shot, seen);
                if fade::still() {
                    // Every line stands in the middle, there is nothing to fly to.
                    let at = Rectangle::with_size(b.size()).center();
                    view = View { at, zoom: 1.0, roll: 0.0 };
                } else {
                    let bass =
                        crate::ui::viz::levels().iter().take(4).fold(0.0f32, |a, v| a.max(*v));
                    view.zoom *= 1.0 + 0.012 * if self.verse.live { bass } else { 0.0 };
                    view.at += self.shake(shot, s.ms);
                }
                let line = Vector::ZERO;
                let eye = Eye { mid: b.center(), view, line, room: b.size(), screen: *viewport };
                let [vx, vy, ..] = s.camera.speed;
                let (_, turn, size) = s.stand(set.shot);
                let (sin, cos) = turn.sin_cos();
                let fly = Vector::new(vx * cos + vy * sin, vy * cos - vx * sin);
                let drag = if set.held.is_some() { DRAG } else { 1.0 };
                let fly = fly * drag * (0.012 * lens().trail * view.zoom / size);
                self.draw_shot(r, set, shot, (s.ms, t.max(0.0) as f32), (eye, fly), *viewport);
            }
        }
    }
}

/// Draws a word so faintly that nobody sees it, which keeps it on the graphics card.
fn unseen(r: &mut Renderer, pic: &Pic, view: Rectangle) {
    for h in [Some(&pic.sharp), pic.ghost.as_ref()].into_iter().flatten() {
        let at = Rectangle::new(view.position(), PIXEL);
        r.draw_image(Image::new(h.handle.clone()).opacity(0.004_f32), at, at);
    }
}

/// A box of colour.
fn slab(r: &mut Renderer, bounds: Rectangle, round: f32, c: Color, line: Option<(f32, Color)>) {
    let (width, color) = line.unwrap_or((0.0, Color::TRANSPARENT));
    let border = Border { width, color, radius: round.into() };
    r.fill_quad(renderer::Quad { bounds, border, snap: false, ..renderer::Quad::default() }, c);
}

impl Kinetic {
    /// The ground trembles when a loud word lands.
    fn shake(&self, shot: &Shot, ms: f64) -> Vector {
        let far = match face::now() {
            Face::Comic => 15.0,
            Face::Lithic => 3.5,
            _ => return Vector::ZERO,
        };
        let Some(i) = shot.strong else { return Vector::ZERO };
        let t = (ms - shot.words[i].from) as f32;
        if !(0.0..420.0).contains(&t) {
            return Vector::ZERO;
        }
        let k = far * (-t / 95.0).exp();
        Vector::new((t * 0.075).sin() * k, (t * 0.098).cos() * k)
    }

    fn draw_shot(
        &self,
        r: &mut Renderer,
        set: &Set,
        shot: &Shot,
        (ms, out): (f64, f32),
        (eye, fly): (Eye, Vector),
        view: Rectangle,
    ) {
        let calm = fade::still();
        let since = |i: usize| shot.since(i, ms);
        if since(0) < 0.0 {
            // Drawn unseen, so the pictures are on the graphics card when they are needed.
            set.pics.iter().flatten().for_each(|pic| unseen(r, pic, view));
            return;
        }
        if let (Some(i), false) = (shot.strong, calm) {
            self.draw_echo(r, set, shot, i, since(i) as f32, out, eye, view);
        }
        r.with_layer(view, |r| self.under(r, set, shot, ms, out, eye));
        r.with_layer(view, |r| {
            if let Some(i) = shot.strong.filter(|_| shot.plan.beat == Beat::Echoes && !calm) {
                // Behind all the words, not only behind its own.
                let (w, ms) = (set.word(shot, i, false), (ms - shot.words[i].from) as f32);
                let mut copies = tricks::beaten(Beat::Echoes, ms, &w);
                copies.pop();
                for (mut p, pic) in copies.into_iter().zip(std::iter::repeat(set.pics[i].as_ref()))
                {
                    p.pose.see *= 1.0 - soft(out * 2.0);
                    if let Some(pic) = pic {
                        self.draw_word(r, pic, set.places[i], p, eye);
                    }
                }
            }
            for i in 0..set.places.len() {
                let Some(pic) = &set.pics[i] else { continue };
                // What is not drawn at all would have to be loaded again.
                unseen(r, pic, view);
                if since(i) < 0.0 {
                    continue;
                }
                let n = set.shot * 17 + i;
                let strong = shot.strong == Some(i);
                let pieces = if calm {
                    vec![tricks::whole(Pose { see: 1.0 - soft(out), ..REST })]
                } else {
                    let w = set.word(shot, i, out > 0.0);
                    let pose = match shot.plan.comes {
                        Trick::Own => comes(since(i), n, strong),
                        _ => REST,
                    };
                    let mut pieces = if out > 0.0 {
                        match shot.plan.goes {
                            Trick::Own => vec![tricks::whole(goes(out, i, set.places.len(), n))],
                            t => tricks::pieces(t, set.turn_of(i, t, out), true, &w),
                        }
                    } else if since(i) < shot.lead {
                        let x = (since(i) / shot.lead) as f32;
                        tricks::pieces(shot.plan.comes, x, false, &w)
                    } else if strong && shot.plan.beat != Beat::Echoes {
                        tricks::beaten(shot.plan.beat, (ms - shot.words[i].from) as f32, &w)
                    } else {
                        vec![tricks::whole(REST)]
                    };
                    pieces.iter_mut().for_each(|p| p.pose = pose.and(p.pose));
                    pieces
                };
                if fly.x.hypot(fly.y) > 5.0 {
                    for (k, a) in [(2.0, 0.12), (1.0, 0.24)] {
                        let line = eye.line + fly * (k / eye.view.zoom);
                        for p in &pieces {
                            let pose = Pose { see: p.pose.see * a, ..p.pose };
                            let late = Piece { pose, ..*p };
                            self.draw_word(r, pic, set.places[i], late, Eye { line, ..eye });
                        }
                    }
                }
                for p in pieces {
                    self.draw_word(r, pic, set.places[i], p, eye);
                }
            }
        });
        r.with_layer(view, |r| self.over(r, set, shot, ms, out, eye));
    }

    /// Huge, faint and far behind, so it moves less than the words in front.
    #[allow(clippy::too_many_arguments)]
    fn draw_echo(
        &self,
        r: &mut Renderer,
        set: &Set,
        shot: &Shot,
        i: usize,
        since: f32,
        out: f32,
        eye: Eye,
        view: Rectangle,
    ) {
        let a = lens().echo * soft(since / 700.0) * (1.0 - soft(out));
        let (Some(pic), true) = (&set.pics[i], a > 0.004) else { return };
        let p = set.places[i];
        let at = eye.sees(Point::new(p.at.x + p.wide / 2.0, p.at.y + p.size / 2.0));
        let at = eye.mid + (at - eye.mid) * 0.35;
        let k = 2.6 + 0.00012 * since.min(6000.0);
        let half = Size::new((p.wide + 2.0 * ROOM * p.size) * k, p.size * (1.0 + 2.0 * ROOM) * k);
        let area = Rectangle::new(
            Point::new(
                at.x - half.width / 2.0 + chance(shot.words.len()) * 40.0,
                at.y - half.height / 2.0,
            ),
            half,
        );
        let h = pic.ghost.as_ref().unwrap_or(&pic.sharp);
        let area = h.within(area);
        r.with_layer(view, |r| {
            tilted(eye.view.roll, at, || {
                r.draw_image(Image::new(h.handle.clone()).opacity(a), area, area);
            });
        });
    }

    fn draw_word(&self, r: &mut Renderer, pic: &Pic, p: Place, piece: Piece, eye: Eye) {
        let Piece { pose, mut cut, pivot } = piece;
        let (kx, ky) = (pose.grow * pose.wide, pose.grow * pose.tall);
        if pose.see <= 0.004 || pose.part[2] <= pose.part[0] || kx.min(ky) < 0.01 {
            return;
        }
        let m = p.size * ROOM;
        let flat = Rectangle {
            x: p.at.x - m,
            y: p.at.y + (way().leading - 1.0) * p.size / 2.0 - m,
            width: p.wide + 2.0 * m,
            height: p.size + 2.0 * m,
        };
        let rest = eye.frame(flat);
        // It turns and grows around its own middle, not around the one of the word.
        let (sin, cos) = pose.turn.sin_cos();
        let v = Vector::new(pivot.x * kx, pivot.y * ky);
        let around = pivot - Vector::new(v.x * cos - v.y * sin, v.x * sin + v.y * cos);
        let mid = eye.sees(flat.center() + (pose.by + around) * p.size);
        let size = Size::new(rest.width * kx, rest.height * ky);
        let boxed = |mid: Point, size: Size| {
            Rectangle::new(Point::new(mid.x - size.width / 2.0, mid.y - size.height / 2.0), size)
        };
        let at = boxed(mid, size);
        // How far the letters themselves reach below the room.
        let unit = p.size * eye.view.zoom;
        let (sin, cos) = (pose.turn + eye.view.roll).sin_cos();
        let part = if cut.is_some() { 0.4 } else { 1.0 };
        // A little askew is nothing to hide.
        let across = (sin.abs() - 0.12).max(0.0);
        let deep = mid.y + (p.wide * kx * part * across / p.size + ky * cos.abs()) * unit / 2.0;
        let see = pose.see * eye.clears(deep);
        // Behind its line the word is hidden closer to the letters than its picture goes.
        let window = if pose.still {
            let mid = mid - pose.by * unit;
            boxed(mid, rest.size()).shrink([m * 0.45 * eye.view.zoom, 0.0])
        } else {
            at
        };
        let [x0, y0, mut x1, y1] = pose.part;
        if x1 < 1.0 && face::now() == Face::Ink {
            // A brush does not end in a straight line: the ink gets thinner to its front.
            let half = p.wide / p.size / 2.0 + ROOM;
            cut = Some(Cut::Wipe { angle: 0.0, to: half * (2.0 * x1 - 1.0), soft: 0.8 });
            x1 = 1.0;
        }
        let mut shown = Rectangle {
            x: window.x + window.width * x0,
            y: window.y + window.height * y0,
            width: window.width * (x1 - x0),
            height: window.height * (y1 - y0),
        };
        let corners = cut.map(|c| {
            let (c, k) = match c {
                // What stands upright gets narrower with the word, all else lower.
                Cut::Band { angle, from, to } if angle.cos() > 0.7 => {
                    let off = if pose.still { pose.by.y * angle.sin() } else { 0.0 };
                    (Cut::Band { angle, from: from + off, to: to + off }, kx)
                }
                c => (c, ky),
            };
            if let Cut::Strips { amount, .. } = c {
                shown = shown.expand([0.0, amount * unit]);
            }
            c.corners(unit * k, shown.height / 2.0)
        });
        let mut put = |h: &Print, a: f32| {
            if a > 0.004 {
                let near = matches!(face::now(), Face::Arcade);
                let how = if near { FilterMethod::Nearest } else { FilterMethod::Linear };
                let mut pic = Image::new(h.handle.clone()).opacity(a).filter_method(how);
                if let Some(c) = corners {
                    pic.border_radius = c;
                }
                let at = h.within(at);
                tilted(pose.turn + eye.view.roll, mid, || r.draw_image(pic, at, shown));
            }
        };
        match &pic.ghost {
            Some(g) => {
                put(g, see * soft(pose.ghost * 1.4));
                put(&pic.sharp, see * soft((1.0 - pose.ghost) * 1.4));
            }
            None => put(&pic.sharp, see),
        }
    }

    /// Where the letters of a word stand.
    fn spot(&self, p: Place, eye: Eye) -> Rectangle {
        let y = p.at.y + (way().leading - 1.0) * p.size / 2.0;
        eye.frame(Rectangle { x: p.at.x, y, width: p.wide, height: p.size })
    }

    /// What is behind the words.
    fn under(&self, r: &mut Renderer, set: &Set, shot: &Shot, ms: f64, out: f32, eye: Eye) {
        let (c, calm) = (&self.inks, fade::still());
        let see = (1.0 - soft(out * 1.3)) * eye.straight();
        if see < 0.01 {
            return;
        }
        let strong = shot.strong.map(|i| {
            let since = shot.since(i, ms) as f32;
            (self.spot(set.places[i], eye), since, set.places[i].size * eye.view.zoom)
        });
        let strong =
            strong.filter(|s| s.1 >= 0.0).map(|s| (s.0, if calm { 1e6 } else { s.1 }, s.2));
        if let (Some(s), false) = (strong, calm) {
            self.draw_beat(r, shot, s.0, s.1 - shot.lead as f32, see, eye);
        }
        match (face::now(), strong) {
            (Face::Comic, Some((at, since, size))) => {
                let k = springs((since - 60.0) / 520.0) * (1.0 - 0.5 * soft(out));
                let deep = eye.foot() + 30.0 - at.center_y();
                let k = k * (deep / (size * 1.02)).clamp(0.6, 1.0);
                let wide = (at.width * 0.78 + size * 0.5) * k;
                let area = Rectangle::new(at.center(), Size::ZERO)
                    .expand(iced::Padding::from([size * 1.02 * k, wide]));
                let ink = alpha(Color::from_rgb8(18, 16, 20), see);
                let fill = alpha(c.hot, see);
                scene(Kind::Burst, &[15.0, 0.7, size * 0.06], &[fill, ink]).paint(r, area);
            }
            (Face::Ink, Some((at, since, size))) => {
                let area = Rectangle {
                    x: at.x - size * 0.12,
                    y: at.y + size * 0.72,
                    width: at.width + size * 0.24,
                    height: size * 0.42,
                };
                let see = see * eye.clears(area.y + area.height);
                let done = soft((since - 180.0) / 620.0);
                if done > 0.02 {
                    let p = [done, size * 0.15, set.shot as f32 % 23.0];
                    scene(Kind::Stroke, &p, &[alpha(c.hot, 0.8 * see)]).paint(r, area);
                }
            }
            (Face::Glass, Some((at, since, size))) => {
                let k = lands(since / 800.0);
                let area = at.expand([size * 0.1, size * 0.3 * k]);
                let a = k * see * eye.clears(area.y + area.height);
                let line = Some((1.2, alpha(Color::WHITE, 0.34 * a)));
                slab(r, area, size * 0.42, alpha(Color::WHITE, 0.12 * a), line);
            }
            (Face::Material, _) => {
                let since = (ms - shot.from() + shot.lead) as f32;
                let k = if calm { 1.0 } else { springs(since / 1100.0) } * (1.0 - 0.2 * soft(out));
                let d = eye.room.height * 1.08 * k * eye.view.zoom;
                let mid = eye.sees(Rectangle::with_size(eye.room).center());
                let area = Rectangle::new(mid, Size::ZERO).expand(d / 2.0);
                let ink = alpha(c.hot, 0.13 * see);
                let live = self.verse.live && !calm;
                scene(Kind::Cookie, &[12.0, 0.03], &[ink]).live(live).paint(r, area);
            }
            (Face::Metro, _) => self.draw_lines(r, set, shot, ms, see, eye),
            (Face::Magazine, _) => {
                // A rule below every row but the last.
                let last = set.places.last().map_or(0, |p| p.row);
                for (row, from, to) in rows_of(set, shot).into_iter().filter(|q| q.0 < last) {
                    let Some(p) = set.places.iter().find(|p| p.row == row) else { continue };
                    let done = ((ms - from) / (to - from).max(400.0)) as f32;
                    let done = if calm { f32::from(done >= 0.0) } else { done };
                    let at = self.spot(*p, eye);
                    let from = eye.sees(Point::ORIGIN).x;
                    let wide = eye.room.width * eye.view.zoom * soft(done);
                    let y = at.y + at.height * (1.0 + way().leading) / 2.0;
                    let area = Rectangle { x: from, y, width: wide, height: 1.5 };
                    slab(r, area, 0.0, alpha(c.plain, 0.45 * see), None);
                }
            }
            (Face::Cosmos, _) if set.places.len() > 1 => {
                let spots = set.places.iter().map(|p| self.spot(*p, eye));
                let mut stars: Vec<Point> =
                    spots.map(|b| Point::new(b.center_x(), b.y - b.height * 0.1)).collect();
                // Only as large as it has to be, this is one of the expensive ones.
                let all = stars.iter().map(|p| Rectangle::new(*p, Size::ZERO));
                let all = all.reduce(|a, b| a.union(&b)).unwrap_or(eye.screen).expand(70.0);
                let Some(area) = all.intersection(&eye.screen) else { return };
                stars.iter_mut().for_each(|p| *p -= Vector::new(area.x, area.y));
                let n = shot.words.iter().rposition(|w| w.from <= ms);
                let done = n.map_or(-1.0, |i| {
                    let w = &shot.words[i];
                    let next = shot.words.get(i + 1).map_or(w.to, |n| n.from);
                    i as f32 + ((ms - w.from) / (next - w.from).max(1.0)).min(1.0) as f32
                });
                let done = if calm { n.map_or(-1.0, |i| i as f32) } else { done };
                let size = set.places[0].size;
                let p = [done, (size * 0.1).clamp(5.0, 15.0), 1.2, 1.0, 1.0, 0.0, 0.0];
                let inks = [alpha(c.hot, 0.5 * see), alpha(c.plain, 0.9 * see)];
                figure(&stars, p, inks).paint(r, area);
            }
            (Face::Dither, _) => {
                // Light falls on the wall behind the strong word, in dots.
                let Some((at, since, _)) = strong else { return };
                let k = if calm { 1.0 } else { lands((since - shot.lead as f32 * 0.4) / 900.0) };
                let glow = if self.verse.live && !calm {
                    0.12 * crate::ui::viz::flowing().iter().take(6).sum::<f32>() / 6.0
                } else {
                    0.0
                };
                let area = at.expand([at.height * 0.75, at.height * 1.5]);
                let p = [5.0, (0.5 + glow) * k, -0.02, 4.0, 0.8];
                scene(Kind::Shade, &p, &[alpha(c.hot, 0.3 * see)]).paint(r, area);
            }
            (Face::Blueprint, _) => {
                // The lines that letters are written between, and the length of the strong word.
                let since = (ms - shot.from() + shot.lead) as f32;
                for row in 0..=set.places.last().map_or(0, |p| p.row) {
                    let Some(p) = set.places.iter().find(|p| p.row == row) else { continue };
                    let k = if calm { 1.0 } else { lands((since - 90.0 * row as f32) / 700.0) };
                    let (at, room) = (self.spot(*p, eye), eye.room.width * eye.view.zoom);
                    let x = eye.sees(Point::ORIGIN).x;
                    for (y, a) in [(0.145, 0.3), (0.855, 0.5)] {
                        let y = at.y + at.height * y;
                        let line = Rectangle { x, y, width: room * k, height: 1.0 };
                        slab(r, line, 0.0, alpha(c.plain, a * see * eye.clears(y)), None);
                    }
                }
                let Some((at, since, _)) = strong else { return };
                let k = lands((since - shot.lead as f32 * 0.6) / 520.0);
                let area = Rectangle { y: at.y + at.height * 0.93, height: 24.0, ..at };
                let a = see * eye.clears(area.y + area.height);
                let long = shot.strong.map_or(0.0, |i| shot.words[i].to - shot.words[i].from);
                let said = format!("{:.2} s", long / 1000.0);
                let gap = said.chars().count() as f32 * 4.6 + 8.0;
                if k <= 0.0 || area.width < 2.0 * gap + 26.0 {
                    return;
                }
                scene(Kind::Dim, &[gap, k], &[alpha(c.hot, a)]).paint(r, area);
                let word = crate::widgets::flourish::words(&said, 15.5, face::PLAN);
                let ink = alpha(c.hot, a * soft((k - 0.6) / 0.4));
                iced::advanced::text::Renderer::fill_text(
                    r,
                    word,
                    area.center(),
                    ink,
                    area.expand(9.0),
                );
            }
            (Face::Cards, _) => {
                // A large suit lies behind the line, and is turned over when the next one comes.
                let since = (ms - shot.from() + shot.lead) as f32;
                let turned = if calm { 1.0 } else { lands(since / 760.0) } * (1.0 - soft(out));
                let d = eye.room.height * 0.92 * eye.view.zoom;
                let mid = eye.sees(Rectangle::with_size(eye.room).center());
                let area = Rectangle::new(mid, Size::ZERO).expand(d / 2.0);
                let n = set.shot % 4;
                let ink = if n % 2 == 1 { c.hot } else { c.plain };
                let p = [n as f32, 0.0, 1.0 - turned];
                scene(Kind::Suit, &p, &[alpha(ink, 0.1 * see)]).paint(r, area);
            }
            (Face::Prix, _) => {
                // The road runs below the words, and the car is where the voice is.
                let (from, to) = (shot.from(), shot.words.last().map_or(ms, |w| w.to));
                let done = ((ms - from) / (to - from).max(400.0)).clamp(0.0, 1.0) as f32;
                let foot = set.places.iter().map(|p| p.at.y + p.size * way().leading);
                let foot = foot.fold(0.0f32, f32::max);
                let room = eye.room;
                let tall = (room.height * 0.075).clamp(20.0, 60.0);
                let y = (foot + tall * 0.7).min(room.height - tall * 0.4);
                let k = if calm { 1.0 } else { lands((ms - from + shot.lead) as f32 / 700.0) };
                let area = Rectangle { x: 0.0, y, width: room.width * k, height: tall };
                let area = eye.frame(area);
                let a = see * eye.clears(area.y + area.height);
                if a < 0.01 || area.width < 60.0 {
                    return;
                }
                let h = area.height * 0.4;
                let p = [done, 0.0, -1.0, 0.0, h, h * 1.6, h, 1.0];
                let road = alpha(mix(c.page, c.plain, 0.24), 0.8 * a);
                let line = alpha(c.plain, 0.5 * a);
                let kerb = alpha(mix(c.hot, Color::from_rgb8(214, 32, 47), 0.5), 0.8 * a);
                let car = [alpha(Color::WHITE, a), alpha(c.hot, a), alpha(c.dark, a)];
                let helmet = alpha(Color::from_rgb8(255, 210, 63), a);
                let inks =
                    [car[0], car[1], car[2], helmet, alpha(c.hot, 0.85 * a), road, line, kerb];
                scene(Kind::Straight, &p, &inks).paint(r, area);
            }
            (Face::Chrono, _) => {
                // The ring of a watch. Its marks light up as the line is sung.
                let (from, to) = (shot.from(), shot.words.last().map_or(ms, |w| w.to));
                let done = ((ms - from) / (to - from).max(400.0)).clamp(-0.01, 1.0) as f32;
                let since = (ms - from + shot.lead) as f32;
                let k = if calm { 1.0 } else { 0.9 + 0.1 * lands(since / 900.0) };
                let d = eye.room.height * 1.5 * k * eye.view.zoom;
                let mid = eye.sees(Rectangle::with_size(eye.room).center());
                let area = Rectangle::new(mid, Size::ZERO).expand(d / 2.0);
                let p = [(done * 60.0).floor() / 60.0, 60.0, 5.0, 1.0 - k, 1.0];
                let inks = [alpha(c.plain, 0.26 * see), alpha(c.hot, 0.8 * see)];
                scene(Kind::Tally, &p, &inks).paint(r, area);
            }
            (Face::Desktop, Some((at, since, size))) => {
                // The trail a window leaves when the computer is too slow for it.
                let k = soft(since / 420.0) * (1.0 - soft((since - 900.0) / 900.0));
                let k = if calm { 0.0 } else { k };
                let area = Rectangle {
                    x: at.x - size * 0.22,
                    y: at.y - size * 0.3,
                    width: at.width + size * 0.44,
                    height: size * 1.54,
                };
                for i in (1..5).rev().filter(|_| k > 0.02) {
                    let far = size * 0.13 * i as f32 * k;
                    let area = area + Vector::new(-far, -far);
                    let a = see * eye.clears(area.y + area.height) * (0.62 - 0.12 * i as f32);
                    let line = Some((2.0, alpha(Color::WHITE, a)));
                    slab(r, area, 0.0, alpha(c.page, 0.7 * a), line);
                }
            }
            (Face::Deco, _) => {
                let (top, foot) = set.places.iter().fold((f32::MAX, 0.0f32), |a, p| {
                    let at = self.spot(*p, eye);
                    (a.0.min(at.y), a.1.max(at.y + at.height))
                });
                let since = (ms - shot.from() + shot.lead) as f32;
                let k = if calm { 1.0 } else { lands(since / 1100.0) };
                let wide = (eye.room.width * 0.62).min(900.0) * eye.view.zoom;
                let mid = eye.mid.x;
                let ink = alpha(c.hot, 0.9 * see);
                for y in [top - 34.0, foot + 6.0] {
                    let area = Rectangle { x: mid - wide / 2.0, y, width: wide, height: 28.0 };
                    scene(Kind::Ornament, &[k, 1.0], &[ink]).paint(r, area);
                }
            }
            _ => {}
        }
    }

    /// A ring that spreads from the strong word, or a line below it.
    fn draw_beat(&self, r: &mut Renderer, shot: &Shot, at: Rectangle, ms: f32, see: f32, eye: Eye) {
        let c = self.inks.hot;
        match shot.plan.beat {
            Beat::Ring if (0.0..tricks::BEAT).contains(&ms) => {
                for late in [0.0, 130.0] {
                    let t = ((ms - late) / (tricks::BEAT - 130.0)).clamp(0.0, 1.0);
                    let half = at.width.max(at.height) * (0.42 + 0.5 * lands(t));
                    let area = Rectangle::new(at.center(), Size::ZERO).expand(half);
                    let line = at.height * 0.055 * (1.0 - t) + 0.6;
                    let ink = alpha(c, 0.55 * see * soft(t / 0.06) * (1.0 - soft(t)));
                    slab(r, area, half, Color::TRANSPARENT, Some((line, ink)));
                }
            }
            Beat::Line => {
                let k = lands(ms / 460.0);
                let (thick, y) = (at.height * 0.06, at.y + at.height * 1.02);
                let area = Rectangle { x: at.x, y, width: at.width * k, height: thick };
                let see = see * eye.clears(y + thick) * f32::from(k > 0.0);
                slab(r, area, 0.0, alpha(c, 0.9 * see), None);
            }
            _ => {}
        }
    }

    /// Below every row runs the line of its train, with a station for each word.
    fn draw_lines(&self, r: &mut Renderer, set: &Set, shot: &Shot, ms: f64, see: f32, eye: Eye) {
        let c = &self.inks;
        for (row, _, _) in rows_of(set, shot) {
            let ink = alpha(c.more[(set.shot + row) % 3], see);
            let all: Vec<(Place, &Token)> =
                set.places.iter().copied().zip(&shot.words).filter(|p| p.0.row == row).collect();
            let Some(first) = all.first() else { continue };
            let start = self.spot(first.0, eye);
            let (thick, y) = ((start.height * 0.075).max(5.0), start.y + start.height * 1.1);
            let see = see * eye.clears(y + thick);
            let ink = alpha(ink, see);
            let mut head = None;
            for (i, (p, w)) in all.iter().enumerate().filter(|(_, q)| q.1.from <= ms) {
                let done = ((ms - w.from) / (w.to - w.from).max(1.0)).min(1.0) as f32;
                let at = self.spot(*p, eye);
                let next = all.get(i + 1).map_or(at.x + at.width, |n| self.spot(n.0, eye).x);
                let to = at.x + (next - at.x) * done;
                head = Some(head.map_or(to, |h: f32| h.max(to)));
            }
            let Some(head) = head else { continue };
            let line = Rectangle { x: start.x, y, width: head - start.x, height: thick };
            slab(r, line, thick / 2.0, ink, None);
            let d = thick * 2.3;
            let page = alpha(c.page, see);
            for (p, _) in all.iter().filter(|q| q.1.from <= ms) {
                let bounds = Rectangle {
                    x: self.spot(*p, eye).x - if p.at.x == first.0.at.x { 0.0 } else { d / 2.0 },
                    y: y + (thick - d) / 2.0,
                    width: d,
                    height: d,
                };
                slab(r, bounds, d / 2.0, page, Some((d * 0.2, alpha(c.plain, see))));
            }
        }
    }

    /// What is in front of the words.
    fn over(&self, r: &mut Renderer, set: &Set, shot: &Shot, ms: f64, out: f32, eye: Eye) {
        if fade::still() || eye.straight() < 0.5 {
            return;
        }
        let c = &self.inks;
        if shot.plan.goes == Trick::Slash && out > 0.0 {
            // What cuts the line in two.
            let spots = set.places.iter().map(|p| self.spot(*p, eye));
            let area = spots.reduce(|a, q| a.union(&q)).unwrap_or(eye.screen);
            let long = area.expand([area.width * 0.12, area.width * 0.12]);
            let tilt = set.line(shot.plan.seed).0.tan() * long.width / long.height;
            crate::widgets::flourish::blade(r, long, out, tilt, [c.plain, c.hot]);
        }
        match face::now() {
            // Chips of stone fall where a word is cut.
            Face::Lithic => {
                for (i, p) in set.places.iter().enumerate() {
                    let since = shot.since(i, ms) as f32;
                    let at = self.spot(*p, eye);
                    for k in 0..9 {
                        let n = set.shot * 97 + i * 11 + k;
                        let t = (since - k as f32 * 46.0) / 640.0;
                        if !(0.0..1.0).contains(&t) {
                            continue;
                        }
                        let x = at.x + at.width * soft(k as f32 * 46.0 / 430.0);
                        let x = x + chance(n) * at.height * 0.5 * t;
                        let y = at.y
                            + at.height * (0.55 + chance(n + 50) * 0.2 - 0.25 * t + 1.1 * t * t);
                        let d = (at.height * (0.03 + 0.018 * chance(n + 9))).max(2.0);
                        let ink = alpha(mix(c.plain, c.hot, 0.35), 0.8 * (1.0 - t));
                        slab(r, Rectangle { x, y, width: d, height: d }, 0.0, ink, None);
                    }
                }
            }
            Face::Arcade => {
                for (i, p) in set.places.iter().enumerate() {
                    let t = ((ms - shot.words[i].from) / 640.0) as f32;
                    let at = self.spot(*p, eye);
                    let up = Point::new(at.center_x(), at.y - at.height * 0.02);
                    let strong = shot.strong == Some(i);
                    let (word, size) = if strong { ("+50", 0.34) } else { ("+10", 0.24) };
                    crate::widgets::flourish::rises(
                        r,
                        word,
                        up,
                        at.height * size,
                        face::PIXEL,
                        c.hot,
                        t,
                    );
                }
            }
            Face::Scrapbook => {
                let Some(i) = shot.strong else { return };
                let p = set.places[i];
                let since = (ms - shot.words[i].from) as f32 - 160.0;
                if since < 0.0 || out > 0.0 {
                    return;
                }
                let at = self.spot(p, eye);
                let mid = Point::new(at.center_x(), at.y - at.height * 0.08);
                let k = 1.0 + 0.5 * (1.0 - lands(since / 220.0));
                let (wide, tall) = ((at.height * 0.8).min(at.width * 0.6), at.height * 0.2);
                let area = Rectangle::new(mid, Size::ZERO).expand(wide);
                let inks = [alpha(c.more[3], soft(since / 90.0)), alpha(Color::BLACK, 0.25)];
                let turn = chance(set.shot) * 0.08;
                let size = [turn, set.shot as f32 % 13.0, wide * k, tall * k];
                scene(Kind::Tape, &size, &inks).paint(r, area);
            }
            _ => {}
        }
    }
}

const PIXEL: Size = Size::new(1.0, 1.0);

impl Set {
    /// The letters of a word without the room around them, in the line.
    fn letters(&self, i: usize) -> Rectangle {
        let p = self.places[i];
        let y = p.at.y + (way().leading - 1.0) * p.size / 2.0;
        Rectangle { x: p.at.x, y, width: p.wide, height: p.size }
    }
    fn all(&self) -> Rectangle {
        let all = (0..self.places.len()).map(|i| self.letters(i));
        all.reduce(|a, b| a.union(&b)).unwrap_or_default()
    }
    /// The cut through the whole line: its angle, and a point on it. The more rows there are, the
    /// steeper it is, so that it goes through all of them.
    fn line(&self, seed: usize) -> (f32, Point) {
        let all = self.all();
        let steep = (all.height / all.width.max(1.0) * 0.7).clamp(0.05, 0.75);
        let side = if chance(seed + 11) > 0.0 { 1.0 } else { -1.0 };
        ((steep * side).atan(), all.center())
    }
    /// How far a word has gone away. A blade takes a while from one side to the other.
    fn turn_of(&self, i: usize, t: Trick, out: f32) -> f32 {
        let late = if t == Trick::Slash {
            let all = self.all();
            0.3 * (self.letters(i).center_x() - all.x) / all.width.max(1.0)
        } else {
            0.3 * i as f32 / self.places.len().max(1) as f32
        };
        ((out - late) / 0.7).clamp(0.0, 1.0)
    }
    /// `whole`: the cut goes through the whole line, and not just through this word.
    fn word(&self, shot: &Shot, i: usize, whole: bool) -> Word<'_> {
        let (p, seed) = (self.places[i], shot.plan.seed);
        let (angle, on) = self.line(seed);
        // How far the cut is from the middle of this word.
        let far = on - self.letters(i).center();
        let at = (far.y * angle.cos() - far.x * angle.sin()) / p.size;
        let own = ((0.7 * p.size / p.wide.max(1.0)).clamp(0.08, 0.4) * angle.signum(), 0.04);
        Word {
            wide: p.wide / p.size,
            edges: &self.edges[i],
            slant: slant(font(i + self.shot, shot.strong == Some(i))),
            n: self.shot * 17 + i,
            rtl: shot.rtl,
            seed,
            cut: if whole { (angle, at) } else { own },
        }
    }
}

/// When each row begins and ends.
fn rows_of(set: &Set, shot: &Shot) -> Vec<(usize, f64, f64)> {
    let mut all: Vec<(usize, f64, f64)> = Vec::new();
    for (p, w) in set.places.iter().zip(&shot.words) {
        match all.last_mut().filter(|r| r.0 == p.row) {
            Some(r) => r.2 = w.to,
            None => all.push((p.row, w.from, w.to)),
        }
    }
    all
}

impl<'a> From<Kinetic> for Element<'a, Message> {
    fn from(k: Kinetic) -> Self {
        Element::new(k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn token(s: &str, from: f64, to: f64) -> Token {
        Token::new(s, from, to)
    }

    #[test]
    fn syllables_become_words_and_long_lines_become_parts() {
        let word = |t: &str, a: f64| json!({"text": t, "start_ms": a, "end_ms": a + 200.0});
        let long = "one two three four, five six seven eight nine ten eleven twelve";
        let song = Song::new(&json!({"synced": true, "lines": [
            {"time_ms": 1000, "end_time_ms": 2000, "text": "Summertime now",
             "words": [word("Sum", 1000.0), word("mer", 1200.0), word("time ", 1400.0), word("now", 1600.0)]},
            {"time_ms": 9000, "end_time_ms": 14000, "text": long},
        ]}));
        let all = shots(&song, 100.0);
        assert_eq!(all[0].words.len(), 2);
        assert_eq!(all[0].words[0].text, "Summertime");
        assert_eq!(all[0].words[0].to, 1600.0);
        assert!(all.len() > 2, "twelve words need more than one part");
        assert_eq!(all[1].words.last().unwrap().text, "four,");
        let n: usize = all[1..].iter().map(|s| s.words.len()).sum();
        assert_eq!(n, 12, "no word is lost");
        for two in all.windows(2) {
            assert!(two[0].leave < two[1].from(), "a line leaves before the next one comes");
        }
    }

    #[test]
    fn words_never_leave_their_room() {
        for face in Face::ALL {
            face::put_on(face);
            for wide in [vec![9.0], vec![1.0, 2.0], vec![2.2; 9], vec![0.4, 3.0, 5.5, 0.3, 1.0]] {
                for room in [Size::new(1500.0, 600.0), Size::new(500.0, 300.0)] {
                    for rtl in [false, true] {
                        let w = way();
                        for p in compose(&wide, w, room, rtl, 3) {
                            assert!(p.at.x >= -0.5 && p.at.x + p.wide <= room.width + 0.5, "{p:?}");
                            let off = w.loose * p.size + 0.5;
                            assert!(p.at.y >= -off, "{p:?}");
                            assert!(p.at.y + p.size * w.leading <= room.height + off, "{p:?}");
                        }
                    }
                }
            }
        }
    }

    /// What the user reads and what is heard have to be the same.
    #[test]
    fn a_word_is_there_when_it_is_sung() {
        for face in Face::ALL {
            face::put_on(face);
            let p = comes(way().lead, 4, false);
            assert!(p.see > 0.7 && p.ghost < 0.35, "{face:?} {p:?}");
            assert!(p.by.x.abs() + p.by.y.abs() < 0.26, "{face:?} {p:?}");
            assert!((p.grow - 1.0).abs() < 0.13 && p.part[2] - p.part[0] >= 0.5, "{face:?} {p:?}");
        }
        let quick = json!({"synced": true, "lines": [{"time_ms": 1000, "text": "go go go",
            "words": [{"text": "go", "start_ms": 1000.0, "end_ms": 1100.0},
                {"text": "go", "start_ms": 1110.0, "end_ms": 1200.0},
                {"text": "go", "start_ms": 2000.0, "end_ms": 2200.0}]}]});
        let shot = &shots(&Song::new(&quick), 100.0)[0];
        for i in 0..3 {
            assert_eq!(shot.since(i, shot.words[i].from), shot.lead);
        }
        assert!(shot.words[1].haste < 0.5 && shot.words[2].haste == 1.0);
    }

    #[test]
    fn every_word_comes_to_rest_and_leaves() {
        for face in Face::ALL {
            face::put_on(face);
            let p = comes(5000.0, 4, false);
            assert!((p.grow - 1.0).abs() < 0.01 && p.see == 1.0 && p.ghost == 0.0, "{face:?}");
            assert_eq!(p.part, REST.part, "{face:?}");
            assert!(p.by.x.abs() + p.by.y.abs() < 0.01, "{face:?}");
            let p = goes(1.0, 8, 9, 5);
            let gone = p.see < 0.01 || p.part[2] - p.part[0] < 0.01 || (p.still && p.by.y < -1.0);
            assert!(gone, "{face:?} {p:?}");
        }
    }

    /// However quickly the lines follow each other, the camera has to be there when one is sung.
    #[test]
    fn the_camera_is_there_when_a_line_is_sung() {
        let mut lines = Vec::new();
        let mut at = 1000.0;
        for i in 0..60 {
            let words: Vec<_> = (0..3)
                .map(|k| {
                    json!({"text": "word", "start_ms": at + k as f64 * 200.0,
                    "end_ms": at + k as f64 * 200.0 + 180.0})
                })
                .collect();
            lines.push(json!({"time_ms": at, "text": "word word word", "words": words}));
            at += 640.0 + [330.0, 500.0, 900.0, 2600.0][i % 4];
        }
        let song = Song::new(&json!({"synced": true, "lines": lines}));
        for face in Face::ALL {
            face::put_on(face);
            let all = shots(&song, way().lead);
            for two in all.windows(2) {
                let (old, new) = (&two[0], &two[1]);
                assert!(new.fly >= old.leave, "{face:?}: not before the old line begins to go");
                assert!(old.gone() <= new.from() + 1.0, "{face:?}: gone when the next is sung");
                assert!(old.leave >= old.words[2].from + 139.0, "{face:?}: time to read it");
                let mut c = Camera::default();
                let view = |x: f32| View { at: Point::new(x, 0.0), zoom: 1.0, roll: 0.0 };
                c.follow(view(0.0), new.quick, 0.016);
                (0..((new.from() - new.fly) / 8.0) as usize).for_each(|_| {
                    c.follow(view(1000.0), new.quick, 0.008);
                });
                let left = 1000.0 - c.view().at.x;
                assert!(left < 130.0, "{face:?}: {left} of 1000 are left, {new:?}");
            }
        }
    }

    #[test]
    fn the_camera_arrives_without_going_too_far() {
        let mut c = Camera::default();
        let view = |x: f32, zoom: f32| View { at: Point::new(x, 0.0), zoom, roll: 0.0 };
        assert!(!c.follow(view(0.0, 1.0), 6.0, 0.016), "the first look needs no way");
        let to = view(900.0, 1.5);
        let mut was = 0.0;
        for _ in 0..60 {
            c.follow(to, 6.0, 0.016);
            let x = c.view().at.x;
            assert!(x >= was && x <= 900.5, "{x}");
            was = x;
        }
        assert!(was > 850.0, "it is there after a second: {was}");
        (0..200).for_each(|_| {
            c.follow(to, 6.0, 0.016);
        });
        assert!(!c.follow(to, 6.0, 0.016), "and then it rests");
    }

    #[test]
    fn the_longest_held_word_is_the_strong_one() {
        let words =
            [token("I", 0.0, 900.0), token("love", 900.0, 1000.0), token("you", 1000.0, 2500.0)];
        assert_eq!(strongest(&words), Some(2));
    }

    #[test]
    fn distances_are_right() {
        let mut on = vec![false; 25];
        on[12] = true;
        let d = distance(&on, 5, 5);
        assert_eq!((d[12], d[13], d[2]), (0.0, 1.0, 2.0));
        assert!((d[0] - 8f32.sqrt()).abs() < 0.01);
    }

    #[test]
    fn a_word_becomes_a_picture() {
        let job = Job {
            text: "Hello".into(),
            font: Font::DEFAULT,
            size: 60.0,
            inks: [Color::WHITE, Color::BLACK, Color::BLACK],
            down: None,
            ground: Ground::Outlined,
            ghost: true,
        };
        let (whole, ghost) = bake(&job).unwrap();
        assert!(ghost.is_some());
        let pic = printed(job).unwrap();
        let key = pic.sharp.key.clone();
        let (w, h, pixels) = fresh(&key).unwrap();
        assert!(w < whole.0 && h < whole.1, "nothing empty is kept");
        assert!(fresh(&key).is_none(), "the pixels are given away");
        assert_eq!(again(&key).unwrap(), (w, h, pixels.clone()), "and can be made again");
        drop(pic);
        assert!(again(&key).is_none());
        assert!(pixels.chunks(4).any(|p| p[3] == 255), "something is drawn");
        assert!(pixels.chunks(4).any(|p| p[3] == 0), "and the rest is clear");
    }
}
