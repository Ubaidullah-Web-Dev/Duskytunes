//! A split-flap board as in an old airport. Every letter is printed on two flaps, and the upper one
//! falls over its hinge until the right letter is there. Words that cannot be taken apart, as in
//! Urdu or Hindi, get a long flap of their own.

use super::print::{self, Side};
use super::verse::Verse;
use crate::app::Message;
use crate::face;
use crate::theme::mix;
use crate::widgets::fade::still;
use crate::widgets::scene::{scene, Kind};
use iced::advanced::image::{Handle, Image, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self, paragraph::Plain};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Shell};
use iced::{window, Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme};
use iced_wgpu::pictures::Pixels;
use iced_wgpu::posing::{posed, Posed};
use iced_wgpu::slicing::{Cut, FAR};
use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How wide a flap is for its height.
const SLIM: f32 = 0.63;
/// The size of the letters on it, and where the middle of a capital is.
const LETTER: f32 = 0.86;
const MIDDLE: f32 = 0.4725;
/// How long one flap falls, and how long the last one takes to lie still.
const FALL: f32 = 0.088;
const REST: f32 = 0.17;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Skin {
    pub upper: Color,
    pub lower: Color,
    /// What is seen between them.
    pub gap: Color,
    pub ink: Color,
    /// What is sung, or stands out.
    pub hot: Color,
}

enum Says {
    Text(String),
    /// The line of the song that is this far from the one that is sung.
    Song(Verse, i32),
}
#[derive(Clone, Copy)]
enum Grid {
    /// This high, and so many of them.
    Cells(f32, usize),
    /// This high, as many as there is room for.
    Row(f32),
    /// As large as possible: at most so many rows, how high all of them may be, and the highest flap.
    Fits(usize, f32, f32),
}

pub struct Flaps {
    says: Says,
    grid: Grid,
    skin: Skin,
    density: f32,
    late: f32,
    plays: bool,
    loud: bool,
    right: bool,
}

pub fn flaps(text: impl Into<String>, skin: Skin, density: f32) -> Flaps {
    Flaps {
        says: Says::Text(text.into()),
        grid: Grid::Row(40.0),
        skin,
        density,
        late: 0.0,
        plays: false,
        loud: false,
        right: false,
    }
}
/// The line that is sung. Every word turns when its time has come.
pub fn sung(verse: Verse, step: i32, skin: Skin, density: f32) -> Flaps {
    Flaps { says: Says::Song(verse, step), ..flaps("", skin, density) }
}
impl Flaps {
    pub fn cells(mut self, tall: f32, n: usize) -> Self {
        self.grid = Grid::Cells(tall, n.max(1));
        self
    }
    pub fn row(mut self, tall: f32) -> Self {
        self.grid = Grid::Row(tall);
        self
    }
    pub fn fits(mut self, rows: usize, tall: f32, most: f32) -> Self {
        self.grid = Grid::Fits(rows.max(1), tall, most);
        self
    }
    pub fn late(mut self, seconds: f32) -> Self {
        self.late = seconds;
        self
    }
    /// A flap that is touched turns over once.
    pub fn plays(mut self) -> Self {
        self.plays = true;
        self
    }
    /// All in the loud colour.
    pub fn loud(mut self, on: bool) -> Self {
        self.loud = on;
        self
    }
    /// Ends at the right edge, as numbers do.
    pub fn right(mut self) -> Self {
        self.right = true;
        self
    }
}

/// How wide a row of so many flaps is.
pub fn wide(tall: f32, n: usize) -> f32 {
    let (w, gap) = sizes(tall);
    n as f32 * (w + gap) - gap
}
/// How many fit next to each other.
pub fn room(tall: f32, w: f32) -> usize {
    let (one, gap) = sizes(tall);
    (((w + gap + 0.5) / (one + gap)) as usize).max(1)
}
fn sizes(tall: f32) -> (f32, f32) {
    ((tall * SLIM).round(), (tall * 0.052).round().max(1.0))
}

/// Can be printed letter by letter.
fn apart(s: &str) -> bool {
    !s.chars().any(|c| matches!(u32::from(c), 0x0590..=0x10ff | 0x1780..=0x18af | 0xfb1d..=0xfeff))
}
fn from_right(s: &str) -> bool {
    s.chars().any(|c| matches!(u32::from(c), 0x0590..=0x08ff | 0xfb1d..=0xfeff))
}
/// Written wide, as Chinese and Japanese are.
fn full(c: char) -> bool {
    matches!(u32::from(c), 0x2e80..=0x9fff | 0xac00..=0xd7af | 0xf900..=0xfaff | 0xff01..=0xff60)
}

/// Words in rows of `n` letters. Gives for every letter its row, its place there, and its word.
/// Its row, its place there, and which word it belongs to.
type Letter = (usize, usize, char, usize);
fn set(words: &[String], n: usize) -> (Vec<Letter>, usize) {
    let (mut all, mut row, mut at) = (Vec::new(), 0, 0);
    for (i, w) in words.iter().enumerate() {
        let long = w.chars().count();
        if at > 0 && at + long > n && (long <= n || at + 3 > n) {
            (row, at) = (row + 1, 0);
        }
        for c in w.chars() {
            if at >= n {
                (row, at) = (row + 1, 0);
            }
            all.push((row, at, c, i));
            at += 1;
        }
        // The empty flap after it.
        at += 1;
    }
    let rows = all.last().map_or(1, |l| l.0 + 1);
    (all, rows)
}
/// More words than there is room for: the last row is filled to its end, and says that it goes on.
fn cut(words: &[String], mut all: Vec<Letter>, (n, rows): (usize, usize)) -> Vec<Letter> {
    all.retain(|l| l.0 < rows);
    let last = rows - 1;
    let (mut at, next) = match all.last() {
        Some(l) if l.0 == last => (l.1 + 1, l.3 + 1),
        l => (0, l.map_or(0, |l| l.3 + 1)),
    };
    // One letter alone says nothing, so at least two of the next word.
    if let Some(w) = words.get(next).filter(|_| at + 4 <= n) {
        for c in w.chars().take(n - at - 2) {
            at += 1;
            all.push((last, at, c, next));
        }
        at += 1;
    }
    let at = at.min(n - 1);
    all.retain(|l| l.0 < last || l.1 < at);
    all.push((last, at, '\u{2026}', words.len()));
    all
}
fn words(s: &str) -> Vec<String> {
    let s: String = s.chars().flat_map(char::to_uppercase).collect();
    s.split_whitespace().map(str::to_string).collect()
}

/// What stands on a flap.
#[derive(Debug, Clone, Default, PartialEq)]
struct Sign {
    text: String,
    hot: bool,
}
#[derive(Debug, Clone, PartialEq)]
struct Spot {
    at: Rectangle,
    sign: Sign,
    /// Which word of the line it belongs to.
    word: Option<usize>,
    /// So many empty ones in a row.
    many: usize,
}
#[derive(Default)]
struct One {
    /// Everything that falls past, from what was there to what comes.
    run: Vec<Sign>,
    since: Option<Instant>,
    late: f32,
}
impl One {
    /// Which flap falls, and how far it is. After the last one, how long that lies there.
    fn at(&self, now: Instant) -> (usize, f32) {
        let gone = self.since.map_or(0.0, |s| now.saturating_duration_since(s).as_secs_f32());
        let t = (gone - self.late).max(0.0) / FALL;
        let last = self.run.len().saturating_sub(1);
        if t >= last as f32 {
            return (last, (t - last as f32) * FALL / REST);
        }
        (t as usize, t.fract())
    }
    fn shows(&self, now: Instant) -> Sign {
        let (i, _) = self.at(now);
        self.run.get(i).cloned().unwrap_or_default()
    }
}

#[derive(Default)]
struct State {
    /// What it was laid out for.
    key: Option<(String, [u32; 4], usize)>,
    line: Option<usize>,
    grid: (usize, usize, f32, f32, f32),
    spots: Vec<Spot>,
    all: Vec<One>,
    ms: f64,
    now: Option<Instant>,
    touched: Option<usize>,
    /// How many flaps the lines of this song need: the song, the room, and the answer.
    fit: Option<((usize, u32, u32), usize)>,
}

fn chance(n: usize) -> usize {
    let mut x = (n as u32).wrapping_mul(0x9e37_79b9) ^ 0x51c3_a2b7;
    x ^= x >> 15;
    x = x.wrapping_mul(0x85eb_ca6b);
    (x ^ (x >> 13)) as usize
}
const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

impl Flaps {
    /// The words, and which line of the song they are.
    fn text(&self, ms: f64) -> (Vec<String>, Option<usize>) {
        match &self.says {
            Says::Text(s) => (words(s), None),
            Says::Song(v, step) => {
                let i = v.song.facing(ms).map_or(-1, |i| i as i32) + step;
                let line = usize::try_from(i).ok().and_then(|i| Some((i, v.song.lines.get(i)?)));
                let Some((i, line)) = line else { return (Vec::new(), None) };
                (said(line), Some(i))
            }
        }
    }
    /// Letters next to each other and rows, so that every line of the song fits.
    fn columns(&self, s: &mut State, w: f32, rows: usize, tall: f32, most: f32) -> usize {
        let holds = |lines: &[Vec<String>]| {
            for n in 6..90 {
                let one = (w / n as f32 / SLIM / 1.08).min(most);
                let fit = (((tall + one * 0.06) / (one * 1.06)) as usize).min(rows);
                if fit > 0
                    && one * SLIM * 1.08 * n as f32 >= w * 0.999
                    && lines.iter().all(|l| set(l, n).1 <= fit)
                {
                    return n;
                }
            }
            90
        };
        match &self.says {
            Says::Text(t) => holds(&[words(t)]),
            Says::Song(v, _) => {
                let key = (Arc::as_ptr(&v.song) as usize, w.to_bits(), tall.to_bits());
                if let Some((k, n)) = s.fit {
                    if k == key {
                        return n;
                    }
                }
                let all: Vec<_> = v.song.lines.iter().map(said).collect();
                let n = holds(&all);
                s.fit = Some((key, n));
                n
            }
        }
    }
    /// Which words have been sung.
    fn hot(&self, line: Option<usize>, ms: f64, word: Option<usize>) -> bool {
        let Says::Song(v, step) = &self.says else { return self.loud };
        let (Some(line), Some(word)) = (line.and_then(|i| v.song.lines.get(i)), word) else {
            return false;
        };
        if *step != 0 {
            return *step < 0;
        }
        starts(line, word).is_some_and(|t| t <= ms)
    }
}
/// The words of a line, or three dots for a pause.
fn said(line: &super::verse::Line) -> Vec<String> {
    if line.words.is_empty() {
        // On the line, where the hinge does not cut them.
        return vec![".".to_string(); 3];
    }
    line.words
        .iter()
        .fold((Vec::<String>::new(), false), |(mut all, joined), w| {
            let text: String = w.text.trim().chars().flat_map(char::to_uppercase).collect();
            match all.last_mut().filter(|_| joined) {
                Some(last) => last.push_str(&text),
                None => all.push(text),
            }
            (all, !w.gap)
        })
        .0
}
/// When a word of a line is sung.
fn starts(line: &super::verse::Line, word: usize) -> Option<f64> {
    if line.words.is_empty() {
        let from = line.starts()?;
        return Some(from + (line.until - from).max(0.0) * (word as f64 + 0.6) / 3.0);
    }
    // Parts of one word are on their own in some lyrics.
    let mut n = 0;
    let mut joined = false;
    for (i, w) in line.words.iter().enumerate() {
        if i > 0 && !joined {
            n += 1;
        }
        if n == word {
            return Some(w.from);
        }
        joined = !w.gap;
    }
    None
}

impl Widget<Message, Theme, Renderer> for Flaps {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        let ms = match &self.says {
            Says::Song(v, _) => v.clock(Instant::now()),
            Says::Text(_) => 0.0,
        };
        tree::State::new(State { ms, ..State::default() })
    }
    fn size(&self) -> Size<Length> {
        match self.grid {
            Grid::Cells(..) => Size::new(Length::Shrink, Length::Shrink),
            _ => Size::new(Length::Fill, Length::Shrink),
        }
    }
    fn layout(&mut self, tree: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let s = tree.state.downcast_mut::<State>();
        let w = limits.max().width;
        let (text, line) = self.text(s.ms);
        let joined = text.iter().any(|w| !apart(w));
        let (n, rows, one, tall) = match self.grid {
            Grid::Cells(tall, n) => (n, 1, sizes(tall).0, tall),
            Grid::Row(tall) => {
                let n = room(tall, w);
                let gap = sizes(tall).1;
                // They fill the row to its end.
                (n, 1, ((w + gap) / n as f32 - gap).max(4.0), tall)
            }
            Grid::Fits(rows, all, most) => {
                let n = if joined { 14 } else { self.columns(s, w, rows, all, most) };
                let one = w / n as f32;
                let tall = (one / SLIM / 1.08).min(most).floor();
                let gap = sizes(tall).1;
                let fit = (((all + gap) / (tall + gap)) as usize).clamp(1, rows);
                (n, fit, (w + gap) / n as f32 - gap, tall)
            }
        };
        let (gap, down) = (sizes(tall).1, (tall * 0.06).round().max(1.0));
        let whole = Size::new(n as f32 * (one + gap) - gap, rows as f32 * (tall + down) - down);
        let key = (text.join(" "), [w, one, tall, 0.0].map(f32::to_bits), rows * 1000 + n);
        let new = s.key.as_ref() != Some(&key);
        if new {
            let same = s.key.as_ref().is_some_and(|k| k.1 == key.1 && k.2 == key.2) && !joined;
            let spots = if joined {
                long(&text, whole, (rows, tall, down, gap))
            } else {
                self.cells_of(&text, (n, rows), (one, tall), (gap, down))
            };
            s.key = Some(key);
            s.line = line;
            s.grid = (n, rows, one, gap, tall);
            if !same || s.all.len() != spots.len() {
                s.all = spots
                    .iter()
                    .map(|_| One { run: vec![Sign::default()], ..One::default() })
                    .collect();
            }
            s.spots = spots;
            self.turn(s, Instant::now(), true);
        }
        layout::Node::new(limits.resolve(self.size().width, Length::Shrink, whole))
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
        let s = tree.state.downcast_mut::<State>();
        let b = layout.bounds();
        if self.plays && !still() && matches!(event, Event::Mouse(mouse::Event::CursorMoved { .. }))
        {
            let over = cursor.position_in(b);
            let on =
                over.and_then(|p| s.spots.iter().position(|x| x.many == 1 && x.at.contains(p)));
            if on != s.touched {
                s.touched = on;
                let now = Instant::now();
                if let Some(one) = on.and_then(|i| s.all.get_mut(i)).filter(|o| o.since.is_none()) {
                    let sign = one.shows(now);
                    *one = One { run: vec![sign.clone(), sign], since: Some(now), late: 0.0 };
                    shell.request_redraw();
                }
            }
        }
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return };
        s.now = Some(*now);
        if let Says::Song(v, _) = &self.says {
            let ms = v.clock(*now);
            s.ms = if ms < s.ms && s.ms - ms < 400.0 && v.live { s.ms } else { ms };
            if self.text(s.ms).1 != s.line {
                shell.invalidate_layout();
                shell.request_redraw();
                return;
            }
            self.turn(s, *now, false);
        }
        if !b.intersects(viewport) {
            // Nobody sees it, so it is there when somebody does.
            return;
        }
        let mut moves = false;
        for one in s.all.iter_mut().filter(|o| o.since.is_some()) {
            let (i, u) = one.at(*now);
            if i + 1 >= one.run.len() && (u >= 1.0 || one.run.len() < 2) {
                let last = one.run.pop().unwrap_or_default();
                *one = One { run: vec![last], ..One::default() };
            } else {
                moves = true;
            }
        }
        if moves {
            shell.request_redraw();
        } else if let Says::Song(v, _) = &self.says {
            if v.live {
                let song = &v.song;
                let soon = |t: Option<f64>| t.filter(|t| *t > s.ms);
                let word = s
                    .line
                    .and_then(|i| song.lines.get(i))
                    .and_then(|l| (0..l.words.len().max(3)).find_map(|n| soon(starts(l, n))));
                let next = song.singing(s.ms).map_or(0, |i| i + 1);
                let turn = soon(song.lines.get(next).and_then(|l| l.starts()));
                // It turns a moment before the line is sung.
                let turn = turn.map(|t| if t - 270.0 > s.ms { t - 270.0 } else { t });
                let next = [turn, word].into_iter().flatten().fold(f64::MAX, f64::min);
                let wait = (next - s.ms).clamp(12.0, 1500.0) as u64;
                shell.request_redraw_at(*now + Duration::from_millis(wait));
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
        if !b.intersects(viewport) {
            return;
        }
        let k = &self.skin;
        let (n, rows, one, gap, tall) = s.grid;
        let round = (tall * 0.055).clamp(1.5, 6.0);
        let down = (tall * 0.06).round().max(1.0);
        let inks = [k.upper, k.lower, k.gap];
        let own = s.spots.iter().any(|x| x.sign.text.chars().count() > 1);
        if own {
            for x in &s.spots {
                let n = x.many as f32;
                let one = (x.at.width + gap) / n - gap;
                let p = [n, 1.0, one, tall, gap, down, round];
                scene(Kind::Rack, &p, &inks).paint(r, x.at + (b.position() - Point::ORIGIN));
            }
        } else {
            let p = [n as f32, rows as f32, one, tall, gap, down, round];
            scene(Kind::Rack, &p, &inks).paint(r, b);
        }
        let now = s.now.unwrap_or_else(Instant::now);
        for (x, one) in s.spots.iter().zip(&s.all) {
            let at = x.at + (b.position() - Point::ORIGIN);
            if at.y > viewport.y + viewport.height || at.y + at.height < viewport.y {
                continue;
            }
            self.flap(r, at, one, now, round);
        }
    }
}

impl Flaps {
    fn cells_of(
        &self,
        text: &[String],
        (n, rows): (usize, usize),
        (one, tall): (f32, f32),
        (gap, down): (f32, f32),
    ) -> Vec<Spot> {
        let (mut all, need) = set(text, n);
        if need > rows {
            all = cut(text, all, (n, rows));
        }
        let shift = if self.right { n - all.len().min(n) } else { 0 };
        let mut spots: Vec<Spot> = (0..rows * n)
            .map(|i| Spot {
                at: Rectangle {
                    x: (i % n) as f32 * (one + gap),
                    y: (i / n) as f32 * (tall + down),
                    width: one,
                    height: tall,
                },
                sign: Sign::default(),
                word: None,
                many: 1,
            })
            .collect();
        for (row, at, c, word) in all {
            if let Some(x) = spots.get_mut(row * n + at + shift) {
                x.sign.text = c.to_string();
                x.word = Some(word);
            }
        }
        spots
    }
    /// Every flap that shows something else than it should begins to turn.
    fn turn(&self, s: &mut State, now: Instant, fresh: bool) {
        let n = s.grid.0.max(1);
        let (line, ms) = (s.line, s.ms);
        let song = matches!(self.says, Says::Song(..));
        for (i, (x, one)) in s.spots.iter_mut().zip(&mut s.all).enumerate() {
            x.sign.hot = !x.sign.text.is_empty() && self.hot(line, ms, x.word);
            if one.run.last() == Some(&x.sign) {
                continue;
            }
            if still() {
                *one = One { run: vec![x.sign.clone()], ..One::default() };
                continue;
            }
            let was = one.shows(now);
            let mut run = vec![was.clone()];
            // Letters fall past until the right one comes. In a song there is no time for that.
            let one_letter = x.sign.text.chars().count() < 2 && was.text.chars().count() < 2;
            let more = match (song, one_letter) {
                (true, _) | (_, false) => 0,
                // Only a number that counts on.
                _ if !fresh || x.sign.text.is_empty() => 1,
                _ if was.text.chars().all(|c| c.is_ascii_digit()) && !was.text.is_empty() => 0,
                _ => 2 + chance(i + x.sign.text.bytes().map(usize::from).sum::<usize>()) % 5,
            };
            for j in 0..more {
                let c = LETTERS[chance(i * 7 + j * 31 + x.sign.text.len()) % LETTERS.len()];
                run.push(Sign { text: (c as char).to_string(), hot: self.loud });
            }
            run.push(x.sign.clone());
            let late = if song {
                // A word turns as one.
                if fresh {
                    0.012 * (i % n) as f32
                } else {
                    0.0
                }
            } else {
                0.024 * (i % n) as f32 + 0.07 * (i / n) as f32
            };
            let first = one.run.len() == 1 && one.since.is_none();
            let late = late + if first && fresh { self.late } else { 0.0 };
            *one = One { run, since: Some(now), late };
        }
    }
    fn flap(&self, r: &mut Renderer, at: Rectangle, one: &One, now: Instant, round: f32) {
        let k = &self.skin;
        let blank = Sign::default();
        let (i, u) = one.at(now);
        let sign = |i: usize| one.run.get(i).unwrap_or(&blank);
        let ink = |s: &Sign| if s.hot { k.hot } else { k.ink };
        let letter = |r: &mut Renderer, s: &Sign, part: Part, a: f32, dark: f32| {
            if !s.text.is_empty() {
                let pic = printed(&s.text, at.size(), self.density);
                lay(r, pic, at, part, a, mix(ink(s), Color::BLACK, dark));
            }
        };
        let last = i + 1 >= one.run.len();
        if last && (one.since.is_none() || u >= 1.0 || one.run.len() < 2) {
            // Most of them, in every frame: one picture is enough.
            letter(r, sign(i), Part::Whole, 0.0, 0.0);
            return;
        }
        let plate = |r: &mut Renderer, part: Part, a: f32, c: Color| {
            lay(r, plate(at.size(), round, self.density), at, part, a, c);
        };
        let (was, next, a) = if last {
            // It bounces once before it lies still.
            let v = (1.0 - u).max(0.0);
            (sign(i.saturating_sub(1)), sign(i), PI - 0.42 * (u * PI).sin() * v)
        } else {
            (sign(i), sign(i + 1), PI * u.powf(1.45))
        };
        letter(r, next, Part::Upper, 0.0, 0.0);
        letter(r, was, Part::Lower, 0.0, 0.0);
        // Its shadow runs over the lower one ahead of it.
        let near = a.sin();
        let shade = Color { a: 0.42 * near.max(0.0) * (a / PI), ..Color::BLACK };
        plate(r, Part::Lower, 0.0, shade);
        if a < FRAC_PI_2 {
            let dark = 0.45 * near;
            plate(r, Part::Upper, a, mix(k.upper, Color::BLACK, dark));
            letter(r, was, Part::Upper, a, dark);
        } else {
            // The light comes from above, so its other side is bright at first.
            let c = mix(k.lower, k.upper, 0.9 * near);
            plate(r, Part::Lower, a - PI, mix(c, Color::WHITE, 0.07 * near));
            letter(r, next, Part::Lower, a - PI, 0.12 * near);
        }
    }
}

/// Words in one piece, each on a flap as long as it is.
fn long(text: &[String], all: Size, (rows, tall, down, gap): (usize, f32, f32, f32)) -> Vec<Spot> {
    let size = tall * 0.56;
    let wide: Vec<f32> = text.iter().map(|w| (measured(w) * size + tall * 0.5).ceil()).collect();
    let back = text.iter().any(|w| from_right(w));
    let (mut spots, mut row, mut x) = (Vec::new(), 0, 0.0f32);
    let mut ends = vec![0.0; rows];
    for (i, (w, long)) in text.iter().zip(wide).enumerate() {
        let long = long.min(all.width);
        if x > 0.0 && x + long > all.width {
            (row, x) = (row + 1, 0.0);
        }
        if row >= rows {
            break;
        }
        let left = if back { all.width - x - long } else { x };
        spots.push(Spot {
            at: Rectangle { x: left, y: row as f32 * (tall + down), width: long, height: tall },
            sign: Sign { text: w.clone(), hot: false },
            word: Some(i),
            many: 1,
        });
        ends[row] = x + long + gap;
        x += long + gap;
    }
    // The rest of every row is empty flaps.
    for (row, from) in ends.into_iter().enumerate() {
        let left = all.width - from;
        let many = ((left + gap) / (sizes(tall).0 + gap)).round() as usize;
        if many == 0 || left < tall * 0.3 {
            continue;
        }
        let x = if back { 0.0 } else { from };
        spots.push(Spot {
            at: Rectangle { x, y: row as f32 * (tall + down), width: left, height: tall },
            sign: Sign::default(),
            word: None,
            many,
        });
    }
    spots
}
/// How wide a word is at size 1.
fn measured(s: &str) -> f32 {
    let para = Plain::<<Renderer as text::Renderer>::Paragraph>::new(text::Text {
        content: s.to_string(),
        bounds: Size::INFINITE,
        size: 100.0.into(),
        line_height: text::LineHeight::Relative(1.0),
        font: face::FLAP,
        align_x: text::Alignment::Default,
        align_y: iced::alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    });
    para.min_bounds().width / 100.0
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Whole,
    Upper,
    Lower,
}
/// Half of a picture, turned by this around the hinge in its middle.
fn lay(r: &mut Renderer, pic: Handle, at: Rectangle, part: Part, a: f32, ink: Color) {
    if ink.a <= 0.003 {
        return;
    }
    let (cx, cy, half) = (at.center_x(), at.center_y(), at.height / 2.0);
    let mut p = Posed::flat(Point::new(cx, cy));
    let (sin, cos) = a.sin_cos();
    // How much nearer it is further from the hinge.
    let k = sin / (at.height * 3.4);
    p.rows = [[1.0, cx * k, cx], [0.0, cos + cy * k, cy], [0.0, k, 1.0]];
    p.tint = [ink.r, ink.g, ink.b, 1.0];
    let line = (at.height * 0.011).clamp(0.5, 1.2);
    let half_of = |from, to| Cut::Band { angle: FRAC_PI_2, from, to }.corners(1.0, half);
    let mut pic = Image::new(pic).opacity(ink.a);
    match part {
        Part::Whole => {}
        Part::Upper => pic.border_radius = half_of(-FAR, -line),
        Part::Lower => pic.border_radius = half_of(line, FAR),
    }
    let flat = Rectangle { x: -at.width / 2.0, y: -half, ..at };
    posed(p, || r.draw_image(pic, flat, flat));
}

const FLAP: &str = "duskytunes flap ";
const PLATE: &str = "duskytunes plate ";
/// Its size, and a letter or how round it is.
type Key = (u32, u32, Result<char, u32>);
fn kept(key: Key, name: impl Fn() -> String) -> Handle {
    thread_local! {
        static ALL: RefCell<HashMap<Key, Handle>> = RefCell::default();
    }
    ALL.with_borrow_mut(|all| {
        if let Some(h) = all.get(&key) {
            return h.clone();
        }
        // Sizes that are no longer on the screen.
        if all.len() > 500 {
            for (_, h) in all.drain() {
                iced_wgpu::pictures::forget(&h);
            }
        }
        let h = Handle::from_path(name());
        all.insert(key, h.clone());
        h
    })
}
fn printed(s: &str, size: Size, density: f32) -> Handle {
    let [w, h] = [size.width, size.height].map(|v| (v * density).round() as u32);
    let name = || format!("{FLAP}{w} {h} {s}");
    let mut all = s.chars();
    match (all.next(), all.next()) {
        (Some(c), None) => kept((w, h, Ok(c)), name),
        _ => Handle::from_path(name()),
    }
}
fn plate(size: Size, round: f32, density: f32) -> Handle {
    let [w, h, r] = [size.width, size.height, round].map(|v| (v * density).round() as u32);
    kept((w, h, Err(r)), || format!("{PLATE}{w} {h} {r}"))
}
/// The white picture that belongs to a name. The renderer asks for it, and nobody else keeps it.
pub fn drawn(key: &Path) -> Option<Pixels> {
    let key = key.to_str()?;
    if let Some(rest) = key.strip_prefix(PLATE) {
        let mut n = rest.split(' ').filter_map(|v| v.parse::<u32>().ok());
        let (w, h, r) = (n.next()?.max(1), n.next()?.max(1), n.next()?);
        let d = print::boxed((0.0, 0.0, w as f32, h as f32), r as f32);
        let px = (0..w * h).flat_map(|i| {
            let a = 0.5 - d((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
            [255, 255, 255, (a.clamp(0.0, 1.0) * 255.0) as u8]
        });
        return Some((w, h, px.collect()));
    }
    let mut n = key.strip_prefix(FLAP)?.splitn(3, ' ');
    let (w, h) = (n.next()?.parse::<u32>().ok()?.max(1), n.next()?.parse::<u32>().ok()?.max(1));
    let s = n.next()?;
    let tall = h as f32;
    let whole = s.chars().count() > 1;
    let mut size = match s.chars().next() {
        _ if whole => tall * 0.56,
        Some(c) if full(c) => tall * 0.6,
        _ => tall * LETTER,
    };
    // Wide letters are printed narrower and not smaller, so that all stand on one line.
    let most = if whole { w as f32 } else { w as f32 * 0.9 };
    let long = measured(s) * size;
    let mut wide = w;
    if long > most {
        let k = (long / most).min(if whole { 1.0 } else { 1.7 });
        wide = (w as f32 * k).ceil() as u32;
        size *= (most * k / long).min(1.0);
    }
    let black = image::RgbaImage::from_pixel(wide, h, image::Rgba([0, 0, 0, 255]));
    let all = print::draw(black, |p| {
        let (b, long) = p.set(s, face::FLAP, size, 1.0, f32::MAX, Side::Left);
        let mid = if whole || s.chars().any(full) { 0.5 } else { MIDDLE };
        let x = ((wide as f32 - long) / 2.0).round();
        p.put(&b, x, (tall / 2.0 - size * mid).round(), Color::WHITE);
    })?;
    let all = match wide == w {
        true => all,
        false => image::imageops::resize(&all, w, h, image::imageops::FilterType::Triangle),
    };
    // The gap between the two halves goes through the letter as well.
    let gap = (tall * 0.011).clamp(0.5, 2.4);
    let px = all.enumerate_pixels().flat_map(|(_, y, p)| {
        let off = (y as f32 + 0.5 - tall / 2.0).abs();
        let k = (off - gap + 0.5).clamp(0.0, 1.0);
        [255, 255, 255, (f32::from(p.0[0]) * k) as u8]
    });
    Some((w, h, px.collect()))
}

impl<'a> From<Flaps> for Element<'a, Message> {
    fn from(f: Flaps) -> Self {
        Element::new(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_stay_whole_where_they_can() {
        let (all, rows) = set(&words("Let It Happen"), 13);
        assert_eq!((rows, all.len()), (1, 11));
        let (all, rows) = set(&words("Let It Happen"), 9);
        assert_eq!(rows, 2);
        assert_eq!(all[5], (1, 0, 'H', 2));
        // Longer than a row, so it goes on in the next one.
        let (all, rows) = set(&words("Supercalifragilistic"), 8);
        assert_eq!((rows, all.len()), (3, 20));
        assert!(all.iter().all(|l| l.1 < 8));
    }

    #[test]
    fn a_long_title_fills_its_row() {
        let shown = |s: &str, n: usize, rows: usize| {
            let w = words(s);
            let mut grid = vec![' '; n * rows];
            for (row, at, c, _) in cut(&w, set(&w, n).0, (n, rows)) {
                assert!(row < rows && at < n);
                grid[row * n + at] = c;
            }
            grid.into_iter().collect::<String>()
        };
        assert_eq!(shown("On Melancholy Hill", 10, 1), "ON MELANC\u{2026}");
        assert_eq!(shown("Aruarian Dance", 10, 1), "ARUARIAN\u{2026} ");
        assert_eq!(shown("Let It Happen Again", 6, 2), "LET ITHAPPE\u{2026}");
        for n in 1..24 {
            for rows in 1..4 {
                shown("Supercalifragilistic is a long word", n, rows);
            }
        }
    }

    #[test]
    fn a_flap_ends_with_the_right_letter() {
        let sign = |s: &str| Sign { text: s.into(), hot: false };
        let from = Instant::now();
        let one = One { run: vec![sign("A"), sign("K"), sign("B")], since: Some(from), late: 0.1 };
        let at = |t: f32| one.at(from + Duration::from_secs_f32(t));
        assert_eq!(at(0.05), (0, 0.0));
        assert_eq!(at(0.1 + FALL * 1.5).0, 1);
        assert_eq!(at(0.1 + FALL * 2.1).0, 2);
        assert_eq!(one.shows(from + Duration::from_secs(2)), sign("B"));
    }

    #[test]
    fn urdu_is_not_taken_apart() {
        let text = words("کبھی کبھی");
        assert!(!apart(&text[0]) && apart("Café") && apart("東京"));
        let all = long(&text, Size::new(400.0, 60.0), (1, 60.0, 3.0, 3.0));
        let (said, blank): (Vec<Spot>, Vec<Spot>) = all.into_iter().partition(|x| x.word.is_some());
        assert_eq!(said.len(), 2);
        assert!(said[0].at.x > said[1].at.x, "it begins on the right");
        // Empty flaps fill the rest of the row, up to the last word and not under it.
        assert_eq!((blank.len(), blank[0].at.x), (1, 0.0));
        assert!(blank[0].many > 1 && blank[0].sign.text.is_empty());
        assert!((blank[0].at.width + 3.0 - said[1].at.x).abs() < 0.01);
    }

    #[test]
    fn letters_are_printed_in_white() {
        let name = |s: String| drawn(Path::new(&s)).unwrap();
        let (w, h, px) = name(format!("{FLAP}40 64 A"));
        assert_eq!((w, h, px.len()), (40, 64, 40 * 64 * 4));
        assert!(px.chunks(4).any(|p| p[3] > 200) && px[3] == 0);
        let (_, _, px) = name(format!("{PLATE}40 64 4"));
        assert!(px[3] < 40 && px[4 * (64 * 20 + 20) + 3] == 255);
        assert!(drawn(Path::new("https://example.com/a.jpg")).is_none());
    }
}
