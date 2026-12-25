//! The words of the song, sung along to. One widget lays the lines out, knows the time and scrolls
//! itself, so there is nothing that could lose its place: every frame it asks which line is being
//! sung and moves towards it. It asks for frames only while something moves; a held note or a pause
//! costs nothing.
//!
//! Lines are laid out once, at the size they sing at, and drawn smaller while they wait.

use super::kit::Look;
use crate::app::Message;
use crate::face::{self, Face};
use crate::theme::{self, alpha, mix};
use crate::widgets::fade;
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self, paragraph::Plain, Paragraph as _, Renderer as _};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::alignment::Vertical;
use iced::{
    gradient, window, Border, Color, Element, Event, Fill, Font, Length, Pixels, Point, Radians,
    Rectangle, Renderer, Size, Theme, Transformation,
};
use serde_json::Value;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long scrolling by hand holds the view before it follows again.
const HOLD: Duration = Duration::from_secs(5);
/// A silence this long (ms) gets a line of its own.
const REST: f64 = 4500.0;
/// About how long a syllable is sung (ms), for the songs that only say when a line begins.
const BEAT: f64 = 265.0;
/// How long a word keeps bouncing (ms).
const BOUNCE: f64 = 620.0;
/// The size of a waiting line, as a part of a singing one.
fn waiting() -> f32 {
    match face::now() {
        Face::Minimal | Face::Glass => 0.64,
        _ => 0.78,
    }
}

type Para = Plain<<Renderer as text::Renderer>::Paragraph>;

// --- the song ----------------------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Word {
    text: String,
    /// When it is sung, in ms.
    from: f64,
    to: f64,
    /// A space follows it.
    gap: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Line {
    at: Option<f64>,
    /// When the next one begins.
    until: f64,
    /// None in a silence.
    words: Vec<Word>,
    /// Latin reading and translation.
    under: Vec<String>,
    /// Written from the right, so its words stay in one piece.
    rtl: bool,
}

impl Line {
    pub fn text(&self) -> String {
        let mut s = String::new();
        for w in &self.words {
            s.push_str(&w.text);
            if w.gap {
                s.push(' ');
            }
        }
        s.truncate(s.trim_end().len());
        s
    }
    pub fn starts(&self) -> Option<f64> {
        self.at
    }
}

#[derive(Debug, Default)]
pub struct Song {
    pub lines: Vec<Line>,
    pub synced: bool,
    /// Nobody timed it: the lines are spread over the song by how long they take to sing.
    pub guess: bool,
}

/// How long a word takes to sing, in syllables. The short words between the others are hurried
/// over, a comma is a breath, and the last word of a line is held.
fn weight(word: &str, last: bool) -> f64 {
    let bare: String =
        word.chars().filter(|c| c.is_alphabetic()).flat_map(char::to_lowercase).collect();
    let vowel = |c: char| "aeiouyàáâãäåæèéêëìíîïòóôõöøùúûüýœ".contains(c);
    let latin = bare.chars().all(|c| (c as u32) < 0x250);
    let mut beats = if latin {
        let (mut n, mut was) = (0u32, false);
        for c in bare.chars() {
            let v = vowel(c);
            n += u32::from(v && !was);
            was = v;
        }
        // A closing "e" is mostly silent: "time", "gone".
        if n > 1 && bare.ends_with('e') && !bare.ends_with("le") && !bare.ends_with("ee") {
            n -= 1;
        }
        n.max(1) as f64
    } else if bare.chars().any(|c| c as u32 >= 0x2e80) {
        // Chinese, Japanese and Korean sing about a syllable a letter.
        bare.chars().count().max(1) as f64
    } else {
        (bare.chars().count() as f64 / 2.4).max(1.0)
    };
    const HURRIED: [&str; 22] = [
        "a", "an", "the", "to", "of", "in", "on", "at", "and", "i", "it", "is", "my", "we", "you",
        "for", "but", "or", "so", "as", "was", "with",
    ];
    if HURRIED.contains(&bare.as_str()) {
        beats *= 0.66;
    }
    if word.ends_with([',', ';', '.', '!', '?', '\u{2026}', '\u{2014}']) && !last {
        beats += 0.7;
    }
    if last {
        beats += 0.8;
    }
    beats
}

fn from_right(s: &str) -> bool {
    s.chars().any(|c| matches!(c as u32, 0x0590..=0x08ff | 0xfb1d..=0xfdff | 0xfe70..=0xfeff))
}

impl Song {
    pub fn new(data: &Value) -> Song {
        let synced = data.get("synced").and_then(Value::as_bool).unwrap_or(false);
        let num = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64);
        let get = |v: &Value, k: &str| -> String {
            let s = v.get(k).and_then(Value::as_str).unwrap_or_default().trim();
            // Some sources write "I\u{2032}m", with a sign no face has.
            s.replace(['\u{2032}', '\u{00b4}'], "'")
        };
        let rows = data.get("lines").and_then(Value::as_array).map(Vec::as_slice);
        let rows = rows.unwrap_or_default();
        let mut lines: Vec<Line> = Vec::with_capacity(rows.len() + 4);
        let rest = |from: f64, to: f64| Line { at: Some(from), until: to, ..Line::default() };
        // When the last sung line fell silent, if anybody said.
        let mut quiet = Some(0.0);
        for (i, row) in rows.iter().enumerate() {
            let at = num(row, "time_ms").filter(|_| synced);
            let next = rows[i + 1..].iter().find_map(|r| num(r, "time_ms"));
            let until = next.unwrap_or_else(|| num(row, "end_time_ms").unwrap_or(f64::MAX));
            let mut line = get(row, "text");
            if line.chars().all(|c| "\u{2669}\u{266a}\u{266b}\u{266c} ".contains(c)) {
                // A note is how some sources write that nobody sings.
                line.clear();
            }
            let rtl = from_right(&line);
            let timed =
                row.get("words").and_then(Value::as_array).filter(|w| !w.is_empty() && !rtl);
            let mut words: Vec<Word> = match (timed, at) {
                (Some(ws), Some(at)) => {
                    let raw = |w: &Value| {
                        let s = w.get("text").and_then(Value::as_str).unwrap_or_default();
                        s.replace(['\u{2032}', '\u{00b4}'], "'")
                    };
                    // Some sources give syllables, and say where the spaces are.
                    let spaced = ws.iter().any(|w| raw(w).ends_with(' '));
                    ws.iter()
                        .map(|w| {
                            let t = raw(w);
                            let from = num(w, "start_ms").unwrap_or(at);
                            Word {
                                gap: !spaced || t.ends_with(' '),
                                text: t.trim().to_string(),
                                from,
                                to: num(w, "end_ms").unwrap_or(from).max(from + 1.0),
                            }
                        })
                        .collect()
                }
                _ if rtl => vec![Word { text: line.clone(), gap: true, ..Word::default() }],
                _ => line
                    .split_whitespace()
                    .map(|w| Word { text: w.into(), gap: true, ..Word::default() })
                    .collect(),
            };
            words.retain(|w| !w.text.is_empty());
            if let (Some(at), None) = (at, timed) {
                // Nobody said when each word is sung: long ones take longer, and the line ends
                // before the next begins.
                let n = words.len();
                let weigh = |i: usize, w: &Word| weight(&w.text, i + 1 == n);
                let all: f64 = words.iter().enumerate().map(|(i, w)| weigh(i, w)).sum();
                let end = num(row, "end_time_ms").filter(|e| *e > at).unwrap_or(until).min(until);
                let over = (BEAT * all).max(500.0).min((end - at).max(0.0) * 0.92);
                let mut done = 0.0;
                for i in 0..n {
                    words[i].from = at + over * done / all;
                    done += weigh(i, &words[i]);
                    words[i].to = (at + over * done / all).max(words[i].from + 1.0);
                }
            }
            if let (Some(at), Some(q), false) = (at, quiet, words.is_empty()) {
                if at - q >= REST {
                    lines.push(rest(q, at));
                }
            }
            quiet = num(row, "end_time_ms").or(timed.and(words.last().map(|w| w.to)));
            if at.is_some() || !words.is_empty() {
                let under = [get(row, "romanized"), get(row, "translation")];
                let under = under.into_iter().filter(|s| !s.is_empty()).collect();
                lines.push(Line { at, until, words, under, rtl });
            }
        }
        // A silence that the source spelled out as several empty lines is one.
        lines.dedup_by(|b, a| {
            let same = a.words.is_empty() && b.words.is_empty();
            if same {
                a.until = b.until;
            }
            same
        });
        for i in 1..lines.len() {
            if let Some(at) = lines[i].at {
                lines[i - 1].until = at;
            }
        }
        Song { lines, synced, guess: false }
    }

    /// The same for words without times, in a song `of` ms long. A line lights up as a whole: which
    /// word is being sung is more than can be guessed.
    pub fn guessed(data: &Value, of: f64) -> Option<Song> {
        let mut data = data.clone();
        let rows = data.get_mut("lines")?.as_array_mut()?;
        let words = |r: &Value| r.get("text").and_then(Value::as_str).unwrap_or("").to_string();
        // Songs open with a few bars, close with a few, and breathe between lines and verses.
        let beats: Vec<f64> = rows
            .iter()
            .map(|r| match words(r).split_whitespace().collect::<Vec<_>>() {
                w if w.is_empty() => 6.0,
                w => 2.5 + w.iter().map(|w| weight(w, false)).sum::<f64>(),
            })
            .collect();
        let all: f64 = beats.iter().sum();
        let from = (of * 0.07).clamp(3000.0, 16_000.0);
        let to = of * 0.95;
        if all <= 0.0 || to <= from {
            return None;
        }
        let mut done = 0.0;
        for (r, b) in rows.iter_mut().zip(beats) {
            let at = (from + (to - from) * done / all).round();
            done += b;
            r.as_object_mut()?.insert("time_ms".into(), at.into());
        }
        rows.retain(|r| !words(r).is_empty());
        data.as_object_mut()?.insert("synced".into(), true.into());
        let mut song = Song::new(&data);
        song.guess = true;
        for l in &mut song.lines {
            let at = l.at.unwrap_or_default();
            l.words.iter_mut().for_each(|w| (w.from, w.to) = (at, at + 380.0));
        }
        Some(song)
    }

    /// What is being sung at `ms`.
    pub fn at(&self, ms: f64) -> Option<String> {
        let l = &self.lines[self.singing(ms)?];
        Some(l.text()).filter(|s| !s.is_empty() && ms < l.until)
    }

    /// Whether somebody sings in each of `n` even parts of a song `of` ms long; empty when nobody
    /// said when the lines are sung.
    pub fn sung_parts(&self, of: f64, n: usize) -> Vec<bool> {
        if !self.synced || self.guess || of <= 0.0 {
            return Vec::new();
        }
        let mut parts = vec![false; n];
        for l in &self.lines {
            let (Some(from), Some(last)) = (l.at, l.words.last()) else { continue };
            let part = |ms: f64| ((ms / of * n as f64).max(0.0) as usize).min(n - 1);
            let to = last.to.min(l.until).max(from);
            parts[part(from)..=part(to)].fill(true);
        }
        parts
    }

    /// Words sung by `ms`, and the line they are in counted from one, of how many.
    pub fn score(&self, ms: f64) -> (usize, usize, usize) {
        let sung = |l: &&Line| l.at.is_some_and(|t| t <= ms) && !l.words.is_empty();
        let words = self.lines.iter().flat_map(|l| &l.words).filter(|w| w.from <= ms).count();
        let all = self.lines.iter().filter(|l| !l.words.is_empty()).count();
        (if self.synced { words } else { 0 }, self.lines.iter().filter(sung).count(), all)
    }

    /// The last line that has started.
    fn singing(&self, ms: f64) -> Option<usize> {
        self.lines.iter().rposition(|l| l.at.is_some_and(|t| t <= ms))
    }
}

// --- the view ----------------------------------------------------------------------------------

/// Where the lines are, which says how large they sing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sing {
    Panel,
    Mini,
    Stage,
    Focus,
}

impl Sing {
    fn size(self, w: f32) -> f32 {
        match self {
            Sing::Mini => 19.0,
            Sing::Panel => 23.0,
            Sing::Stage if face::now() != Face::Lithic => (w * 0.042).clamp(22.0, 42.0),
            Sing::Stage => (w * 0.052).clamp(26.0, 46.0),
            Sing::Focus => (w * 0.056).clamp(28.0, 54.0),
        }
        .round()
    }
    fn large(self) -> bool {
        matches!(self, Sing::Stage | Sing::Focus)
    }
    /// How far down the view the singing line stands.
    fn anchor(self) -> f32 {
        if self.large() {
            0.42
        } else {
            0.44
        }
    }
    fn side(self) -> f32 {
        if self.large() {
            28.0
        } else {
            18.0
        }
    }
    /// Blackletter needs room to be read; the narrow views use the text face.
    fn font(self) -> Font {
        if self.large() {
            theme::display()
        } else {
            theme::bold()
        }
    }
}

pub struct Verse {
    song: Arc<Song>,
    /// Where the song is, in ms, and when that was so.
    pos: f64,
    at: Instant,
    live: bool,
    held: bool,
    sing: Sing,
    ink: Color,
    accent: Color,
    /// What the singing line is written in: the accent, or what can be read on it.
    on: Color,
}

impl Verse {
    pub fn new(l: &Look, song: Arc<Song>, pos: f64, live: bool, held: bool, sing: Sing) -> Verse {
        let accent = mix(l.accent, l.p.ink, 0.12);
        let solid = face::now() == Face::Material;
        let on = if solid { l.on_accent(l.accent) } else { accent };
        let accent = if solid { l.accent } else { accent };
        Verse { song, pos, at: Instant::now(), live, held, sing, ink: l.p.ink, accent, on }
    }
    fn clock(&self, now: Instant) -> f64 {
        let on = now.saturating_duration_since(self.at).as_secs_f64().min(3.0);
        self.pos + if self.live { on * 1000.0 } else { 0.0 }
    }
}

/// A number on its way to another, without overshooting.
#[derive(Debug, Clone, Copy, Default)]
struct Spring {
    at: f32,
    speed: f32,
}

impl Spring {
    /// Moves for `dt` seconds; true while it is still going.
    fn step(&mut self, to: f32, stiff: f32, dt: f32, near: f32) -> bool {
        let far = self.at - to;
        let push = (self.speed + stiff * far) * dt;
        let fall = (-stiff * dt).exp();
        self.speed = (self.speed - stiff * push) * fall;
        self.at = to + (far + push) * fall;
        if (self.at - to).abs() < near && self.speed.abs() < near * 8.0 {
            *self = Spring { at: to, speed: 0.0 };
        }
        self.at != to
    }
}

struct Piece {
    para: Para,
    at: Point,
    size: Size,
    word: usize,
}

struct Row {
    pieces: Vec<Piece>,
    under: Vec<(Para, f32, f32)>,
    y: f32,
    size: Size,
    // How it stands now: its own scroll offset, how lit it is, how clear while waiting.
    scroll: Spring,
    lit: Spring,
    tone: Spring,
}

impl Row {
    fn mid(&self) -> f32 {
        self.y + self.size.height / 2.0
    }
}

#[derive(Default)]
struct State {
    key: Option<(usize, u32, u32)>,
    /// Keeps the address above from being used again.
    song: Option<Arc<Song>>,
    rows: Vec<Row>,
    height: f32,
    last: Option<Instant>,
    born: Option<Instant>,
    /// The time last drawn: small corrections backwards are waited out.
    ms: f64,
    active: Option<usize>,
    /// The slab behind the singing line: top (scrolled), height and width.
    slab: (Spring, Spring, Spring),
    hand: f32,
    touched: Option<Instant>,
    over: Option<usize>,
    placed: bool,
}

fn spec(s: &str, size: f32, font: Font, w: f32) -> text::Text<String, Font> {
    text::Text {
        content: s.to_string(),
        bounds: Size::new(w, f32::INFINITY),
        size: Pixels(size),
        line_height: text::LineHeight::Relative(1.2),
        font,
        align_x: text::Alignment::Left,
        align_y: Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::WordOrGlyph,
    }
}

fn row(line: &Line, y: f32, size: f32, font: Font, room: f32) -> Row {
    let pitch = size * 1.2;
    let space = size * if font.family == theme::bold().family { 0.27 } else { 0.22 };
    let (mut pieces, mut x, mut top, mut wide) = (Vec::new(), 0.0f32, 0.0f32, 0.0f32);
    let mut tall = pitch;
    // Where the word being laid began: it may come in syllables, and they stay together.
    let mut head = 0;
    for (word, w) in line.words.iter().enumerate() {
        let para = Para::new(spec(&w.text, size, font, room));
        let b = para.raw().min_bounds();
        if word > 0 && line.words[word - 1].gap {
            head = word;
        }
        let from = pieces.get(head).map_or(0.0, |p: &Piece| p.at.x);
        if x + b.width > room && from > 0.0 && x - from + b.width <= room {
            for p in &mut pieces[head..] {
                p.at = Point::new(p.at.x - from, top + tall);
            }
            (x, top, tall) = (x - from, top + tall, pitch);
        }
        if x > 0.0 && x + b.width > room {
            (x, top, tall) = (0.0, top + tall, pitch);
        }
        tall = tall.max(b.height);
        let left = if line.rtl { (room - b.width).max(0.0) } else { x };
        pieces.push(Piece { para, at: Point::new(left, top), size: b, word });
        x += b.width + if w.gap { space } else { 0.0 };
        wide = wide.max(left + b.width);
    }
    let mut h = top + tall;
    let mut under = Vec::new();
    for s in &line.under {
        let para = Para::new(spec(s, (size * 0.54).max(12.0), theme::ui(), room));
        let b = para.raw().min_bounds();
        let left = if from_right(s) { (room - b.width).max(0.0) } else { 0.0 };
        wide = wide.max(left + b.width);
        under.push((para, left, h + 2.0));
        h += b.height + 2.0;
    }
    let still = Spring::default();
    let size = Size::new(wide, h);
    Row { pieces, under, y, size, scroll: still, lit: still, tone: still }
}

/// How high a word is thrown when it is sung, `ms` after it began: up, down a little too far, and
/// to rest.
fn hop(ms: f64) -> f32 {
    if !(0.0..BOUNCE).contains(&ms) || fade::still() {
        return 0.0;
    }
    let t = (ms / BOUNCE) as f32;
    (t * std::f32::consts::PI * 3.0).sin() * (-4.2 * t).exp() * (1.0 - t) * 1.75
}

/// Something that differs from word to word but not from frame to frame, 0 to 1.
fn chance(n: usize) -> f32 {
    ((n as f32 * 12.9898).sin() * 43_758.547).fract().abs()
}

/// 0 to 1 with soft ends.
fn soft(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl State {
    /// The furthest the list can be scrolled by hand.
    fn ends(&self, synced: bool, anchor: f32, h: f32) -> (f32, f32) {
        let (Some(a), Some(z)) = (self.rows.first(), self.rows.last()) else { return (0.0, 0.0) };
        if synced {
            return (a.mid(), z.mid());
        }
        let top = h * anchor - 16.0;
        (top, (self.height + 32.0 - h * (1.0 - anchor)).max(top))
    }

    /// Moves everything on to `now`. True while there is more to move.
    fn step(&mut self, v: &Verse, now: Instant, h: f32) -> bool {
        let dt = self.last.map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f32());
        self.last = Some(now);
        let ms = v.clock(now);
        self.ms = if ms < self.ms && self.ms - ms < 400.0 && v.live { self.ms } else { ms };
        self.active = v.song.singing(self.ms).filter(|_| v.song.synced);
        let (lo, hi) = self.ends(v.song.synced, v.sing.anchor(), h);
        let free = v.held || !v.song.synced;
        self.hand = self.hand.clamp(lo, hi.max(lo));
        let to = match self.active {
            _ if free => self.hand,
            Some(i) => self.rows[i].mid(),
            None => lo,
        };
        if !free {
            self.hand = to;
        }
        // The first time there is nowhere to come from; after a long sleep nobody saw it leave.
        let jump = !self.placed || fade::still() || dt > 1.5;
        self.placed = true;
        let dt = if jump { 10.0 } else { dt.min(0.05) };
        let mut busy = false;
        let near = self.active.unwrap_or(0);
        for (i, r) in self.rows.iter_mut().enumerate() {
            // Lines below set off a little later, one after the other.
            let late = (i as f32 - near as f32).clamp(0.0, 9.0);
            let stiff = if free { 40.0 } else { 13.0 / (1.0 + 0.075 * late) };
            busy |= r.scroll.step(to, stiff, dt, 0.05);
            let on = self.active == Some(i);
            busy |= r.lit.step(if on { 1.0 } else { 0.0 }, if on { 15.0 } else { 9.0 }, dt, 0.002);
            let away = i.abs_diff(near) as f32;
            let tone = match (v.song.synced, free, self.over == Some(i)) {
                (false, ..) => 0.9,
                (_, _, true) => 0.95,
                (_, true, _) => 0.72,
                _ if i < near => 0.17 + 0.16 * (-(away - 1.0) / 1.6).exp(),
                _ => 0.27 + 0.28 * (-(away - 1.0) / 2.2).exp(),
            };
            busy |= r.tone.step(tone, 9.0, dt, 0.002);
        }
        if let Some(r) = self.active.and_then(|i| self.rows.get(i)) {
            let (y, tall, wide) = (r.y, r.size.height, r.size.width);
            busy |= self.slab.0.step(y, 14.0, dt, 0.05);
            busy |= self.slab.1.step(tall, 14.0, dt, 0.05);
            busy |= self.slab.2.step(wide, 11.0, dt, 0.05);
        }
        busy
    }

    /// The row under a point of the view.
    fn row_at(&self, p: Point, b: Rectangle, anchor: f32) -> Option<usize> {
        let mid = b.y + b.height * anchor;
        self.rows.iter().position(|r| {
            let y = mid + r.y - r.scroll.at;
            !r.pieces.is_empty() && p.y >= y - 4.0 && p.y < y + r.size.height + 4.0
        })
    }
}

impl Widget<Message, Theme, Renderer> for Verse {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn size(&self) -> Size<Length> {
        Size::new(Fill, Fill)
    }
    fn layout(&mut self, tree: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let node = layout::atomic(limits, Fill, Fill);
        let s = tree.state.downcast_mut::<State>();
        let w = node.size().width;
        let (size, font) = (self.sing.size(w), self.sing.font());
        let key = (Arc::as_ptr(&self.song) as usize, w.to_bits(), theme::letter(font).to_bits());
        if s.key != Some(key) {
            let same = s.song.as_ref().is_some_and(|o| Arc::ptr_eq(o, &self.song));
            // Smaller while waiting, so that size has the whole width to itself.
            let room = (w - 2.0 * self.sing.side()).clamp(60.0, 1160.0);
            let mut y = 0.0;
            s.rows = (self.song.lines.iter())
                .map(|l| {
                    let r = row(l, y, size, font, room);
                    y += r.size.height + size * if self.sing.large() { 0.34 } else { 0.42 };
                    r
                })
                .collect();
            s.height = y;
            (s.key, s.song) = (Some(key), Some(self.song.clone()));
            (s.placed, s.over) = (false, None);
            if !same {
                (s.born, s.ms, s.hand) = (None, 0.0, 0.0);
            }
        }
        node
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
        _: &Rectangle,
    ) {
        let s = tree.state.downcast_mut::<State>();
        let (b, anchor) = (layout.bounds(), self.sing.anchor());
        match event {
            Event::Window(window::Event::RedrawRequested(now)) => {
                let now = *now;
                let born = *s.born.get_or_insert(now);
                let mut busy = s.step(self, now, b.height);
                busy |= now.saturating_duration_since(born) < Duration::from_millis(900);
                if !self.live || !self.song.synced {
                    if busy {
                        shell.request_redraw();
                    }
                    return;
                }
                let line = s.active.and_then(|i| self.song.lines.get(i));
                // Light crossing the words, and the gems of a silence, move all the while.
                busy |= line.is_some_and(|l| {
                    l.words.is_empty()
                        || l.words.last().is_some_and(|w| s.ms < w.to.max(w.from + BOUNCE) + 60.0)
                });
                if busy {
                    shell.request_redraw();
                } else {
                    let next = self.song.lines[s.active.map_or(0, |i| i + 1)..]
                        .iter()
                        .find_map(|l| l.at)
                        .map_or(2000.0, |t| (t - s.ms).clamp(8.0, 2000.0));
                    shell.request_redraw_at(now + Duration::from_millis(next as u64));
                }
                if self.held && s.touched.is_some_and(|t| now.saturating_duration_since(t) >= HOLD)
                {
                    s.touched = None;
                    shell.publish(Message::LyricsHold(false));
                }
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if cursor.is_over(b) => {
                let by = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => y * 60.0,
                    mouse::ScrollDelta::Pixels { y, .. } => *y,
                };
                let (lo, hi) = s.ends(self.song.synced, anchor, b.height);
                s.hand = (s.hand - by).clamp(lo, hi.max(lo));
                s.touched = Some(Instant::now());
                if self.song.synced && !self.held {
                    shell.publish(Message::LyricsHold(true));
                }
                shell.request_redraw();
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft) => {
                let over = cursor
                    .position_over(b)
                    .filter(|_| self.song.synced)
                    .and_then(|p| s.row_at(p, b, anchor));
                if over != s.over {
                    s.over = over;
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let row = cursor.position_over(b).and_then(|p| s.row_at(p, b, anchor));
                if let Some(at) = row.and_then(|i| self.song.lines.get(i)).and_then(|l| l.at) {
                    // Let it go back, however little.
                    s.ms = 0.0;
                    shell.publish(Message::LyricsSeek(at));
                    shell.capture_event();
                }
            }
            _ => {}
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
        let s = tree.state.downcast_ref::<State>();
        if s.over.is_some() && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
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
        let Some(clip) = b.intersection(viewport) else { return };
        let Some(now) = s.last else { return };
        let mid = b.y + b.height * self.sing.anchor();
        let left = b.x + self.sing.side();
        let since = s.born.map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f32());
        let edge = b.height * 0.16;
        let first = s.active.unwrap_or(0);
        r.with_layer(clip, |r| {
            self.draw_slab(s, r, b, mid);
            for (i, row) in s.rows.iter().enumerate() {
                // Coming in, the lines rise one after the other from the singing one outwards.
                let turn = i.abs_diff(first).min(12) as f32 * 0.04;
                let come = if fade::still() { 1.0 } else { soft((since - turn) / 0.42) };
                let yc = mid + row.mid() - row.scroll.at + (1.0 - come) * 26.0;
                let half = row.size.height / 2.0;
                if come <= 0.0 || yc + half < clip.y || yc - half > clip.y + clip.height {
                    continue;
                }
                let near = (yc - b.y).min(b.y + b.height - yc);
                let clear = come * soft(near / edge + 0.1);
                let lit = row.lit.at.clamp(0.0, 1.0);
                // In steps, so that letters are cut at a dozen sizes and not at hundreds.
                let line = &self.song.lines[i];
                let pop = if face::now() == Face::Minimal { 0.0 } else { 0.045 }
                    * hop(s.ms - line.at.unwrap_or(f64::MAX))
                    * lit;
                let k = ((waiting() + (1.0 - waiting()) * lit + pop) * 60.0).round() / 60.0;
                if line.words.is_empty() {
                    self.draw_rest(s, r, line, Point::new(left, yc), lit * clear, now);
                    continue;
                }
                let shift = if line.rtl {
                    (b.width - 2.0 * self.sing.side()).clamp(60.0, 1160.0) * (1.0 - k)
                } else {
                    0.0
                };
                let place = Transformation::translate(left + shift, yc - half * k)
                    * Transformation::scale(k);
                r.with_transformation(place, |r| {
                    self.draw_row(s, r, row, line, clear, lit);
                });
            }
        });
    }
}

impl Verse {
    /// A slab of light behind the singing line. It breathes with the bass.
    fn draw_slab(&self, s: &State, r: &mut Renderer, b: Rectangle, mid: f32) {
        let Some(row) = s.active.and_then(|i| s.rows.get(i)) else { return };
        let words = self.song.lines.get(s.active.unwrap_or(0)).is_some_and(|l| !l.words.is_empty());
        let heard = super::viz::levels();
        let bass = heard.iter().take(6).sum::<f32>() / 6.0;
        let a = row.lit.at * if words { 0.10 + 0.14 * bass.min(1.0) } else { 0.0 };
        if a < 0.004 {
            return;
        }
        let pad = self.sing.size(b.width) * 0.26;
        let line = &self.song.lines[s.active.unwrap_or(0)];
        // How far the line is, for the shapes that fill as it is sung.
        let last = line.words.last().map_or(line.until, |w| w.to);
        let from = line.at.unwrap_or_default();
        let done = ((s.ms - from) / (last - from).max(1.0)).clamp(0.0, 1.0) as f32;
        let clear = if words { row.lit.at.clamp(0.0, 1.0) } else { 0.0 };
        let top = mid + s.slab.0.at - row.scroll.at;
        let (side, wide) = (self.sing.side(), s.slab.2.at);
        match face::now() {
            Face::Lithic => {}
            Face::Material => return self.draw_pill(r, b, (top, s.slab.1.at, wide), done, clear),
            Face::Glass => return self.draw_glass(r, b, (top, s.slab.1.at, wide), done, clear),
            Face::Minimal => {
                // One thin line under the words, drawn while they are sung.
                let bounds = Rectangle {
                    x: b.x + side,
                    y: top + s.slab.1.at + pad * 0.4,
                    width: (wide * done).max(1.0),
                    height: 2.0,
                };
                let q = renderer::Quad { bounds, snap: false, ..renderer::Quad::default() };
                return r.fill_quad(q, alpha(self.accent, clear));
            }
            _ => return,
        }
        let bounds = Rectangle {
            x: b.x + 4.0,
            y: mid + s.slab.0.at - row.scroll.at - pad,
            width: b.width - 8.0,
            height: s.slab.1.at + 2.0 * pad,
        };
        let light = gradient::Linear::new(Radians(std::f32::consts::FRAC_PI_2))
            .add_stop(0.0, alpha(self.accent, a))
            .add_stop(0.55, alpha(self.accent, a * 0.35))
            .add_stop(1.0, alpha(self.accent, 0.0));
        let border = Border { radius: (-pad.min(12.0)).into(), ..Border::default() };
        r.fill_quad(
            renderer::Quad { bounds, border, snap: false, ..renderer::Quad::default() },
            light,
        );
    }

    /// Where a shape around the singing line stands: as wide as its words.
    fn around(&self, b: Rectangle, (top, tall, wide): (f32, f32, f32)) -> Rectangle {
        let (side, pad) = (self.sing.side(), self.sing.size(b.width) * 0.26);
        Rectangle {
            x: b.x,
            y: top - pad,
            width: (wide + 2.0 * side + pad).min(b.width),
            height: tall + 2.0 * pad,
        }
    }

    /// Material: one solid shape in the accent with the words on it. It takes every line's own
    /// size on the way, and fills with a second tone while the line is sung.
    fn draw_pill(&self, r: &mut Renderer, b: Rectangle, at: (f32, f32, f32), done: f32, a: f32) {
        if a < 0.004 {
            return;
        }
        let bounds = self.around(b, at);
        let border = Border { radius: (bounds.height / 2.0).min(44.0).into(), ..Border::default() };
        let q = renderer::Quad { bounds, border, snap: false, ..renderer::Quad::default() };
        r.fill_quad(q, alpha(self.accent, a));
        let part = Rectangle { width: bounds.width * done, ..bounds };
        if !self.song.guess && part.width >= 1.0 {
            r.with_layer(part, |r| r.fill_quad(q, alpha(self.on, 0.12 * a)));
        }
    }

    /// Glass: a clear sheet under the singing line, with a light that goes along with the words.
    fn draw_glass(&self, r: &mut Renderer, b: Rectangle, at: (f32, f32, f32), done: f32, a: f32) {
        if a < 0.004 {
            return;
        }
        let bounds = self.around(b, at);
        let dark = theme::luma(self.ink) > 0.5;
        let (rest, bright, rim) = if dark { (0.10, 0.34, 0.42) } else { (0.34, 0.86, 0.9) };
        let white = |k: f32| alpha(Color::WHITE, k * a);
        let p = if self.song.guess { 0.5 } else { done };
        let light = gradient::Linear::new(Radians(std::f32::consts::FRAC_PI_2))
            .add_stop((p - 0.42).max(0.0), white(rest))
            .add_stop(p.clamp(0.002, 0.998), white(bright))
            .add_stop((p + 0.22).min(1.0), white(rest));
        let border = Border {
            radius: (bounds.height / 2.0).min(34.0).into(),
            width: 1.0,
            color: white(rim),
        };
        let shadow = iced::Shadow {
            color: alpha(Color::BLACK, if dark { 0.22 } else { 0.08 } * a),
            offset: iced::Vector::new(0.0, 10.0),
            blur_radius: 30.0,
        };
        r.fill_quad(renderer::Quad { bounds, border, shadow, snap: false }, light);
    }

    /// Three cut gems that fill while nobody sings.
    fn draw_rest(&self, s: &State, r: &mut Renderer, l: &Line, at: Point, a: f32, now: Instant) {
        let (Some(from), true) = (l.at, a > 0.01) else { return };
        let done = ((s.ms - from) / (l.until - from).max(1.0)).clamp(0.0, 1.0) as f32;
        let beat = now.saturating_duration_since(s.born.unwrap_or(now)).as_secs_f32();
        let size = if self.sing.large() { 17.0 } else { 11.0 };
        for i in 0..3 {
            let full = soft(done * 3.0 - i as f32);
            let swell = 1.0 + 0.10 * (beat * 2.6 - i as f32 * 0.7).sin();
            let d = size * swell * (0.62 + 0.38 * full) * (0.6 + 0.4 * a);
            let c = mix(alpha(self.ink, 0.28), self.accent, full);
            let x = at.x + size * 0.5 + i as f32 * size * 1.7;
            let bounds = Rectangle { x: x - d / 2.0, y: at.y - d / 2.0, width: d, height: d };
            let border = Border { radius: (-d / 2.0).into(), ..Border::default() };
            r.fill_quad(
                renderer::Quad { bounds, border, snap: false, ..renderer::Quad::default() },
                alpha(c, c.a * a),
            );
        }
    }

    /// A cut gem that bounces from word to word, landing on each as it is sung and knocking a few
    /// splinters off it.
    fn draw_gem(&self, s: &State, r: &mut Renderer, row: &Row, l: &Line, a: f32) {
        let Some(i) = row.pieces.iter().rposition(|p| l.words[p.word].from <= s.ms) else { return };
        let here = &row.pieces[i];
        let em = row.pieces[0].size.height / 1.2;
        let top = |p: &Piece| Point::new(p.at.x + p.size.width / 2.0, p.at.y + em * 0.06);
        let (from, since) = (top(here), s.ms - l.words[here.word].from);
        let mut gem = |x: f32, y: f32, d: f32, a: f32| {
            let bounds = Rectangle { x: x - d / 2.0, y: y - d / 2.0, width: d, height: d };
            let border = Border { radius: (-d / 2.0).into(), ..Border::default() };
            let q = renderer::Quad { bounds, border, snap: false, ..renderer::Quad::default() };
            r.fill_quad(q, alpha(self.accent, a));
        };
        let at = match row.pieces.get(i + 1) {
            Some(next) => {
                let (to, gap) = (top(next), l.words[next.word].from - l.words[here.word].from);
                // It rests on a long word and leaves in time for the next.
                let fly = gap.clamp(1.0, 460.0);
                let t = ((since - (gap - fly)) / fly).clamp(0.0, 1.0) as f32;
                let high = em * (0.20 + 0.16 * (fly / 460.0) as f32);
                let y = from.y + (to.y - from.y) * t - high * 4.0 * t * (1.0 - t);
                Point::new(from.x + (to.x - from.x) * t, y)
            }
            // After the last it hops on the spot and goes out.
            None => Point::new(from.x, from.y - em * 0.30 * hop(since).abs()),
        };
        let gone = if row.pieces.len() == i + 1 { 1.0 - soft((since / 900.0) as f32) } else { 1.0 };
        gem(at.x, at.y, em * 0.23, a * gone);
        let t = (since / 480.0) as f32;
        if self.sing.large() && t < 1.0 {
            for n in 0..4 {
                let k = here.word * 7 + n;
                let side = (n as f32 - 1.5) * 0.30 + (chance(k) - 0.5) * 0.24;
                let x = from.x + side * em * 1.6 * (1.0 - (1.0 - t).powi(2));
                let y = from.y - em * ((0.5 + 0.5 * chance(k + 3)) * 1.7 * t - 1.6 * t * t);
                gem(x, y, em * 0.10 * (1.0 - t * 0.6), a * (1.0 - t) * 0.9);
            }
        }
    }

    fn draw_row(&self, s: &State, r: &mut Renderer, row: &Row, l: &Line, clear: f32, lit: f32) {
        let whole = |p: &Piece, at: Point| {
            // Blackletter and script reach out of their boxes.
            let m = p.size.height * 0.5;
            Rectangle {
                x: at.x - m,
                y: at.y - m,
                width: p.size.width + 2.0 * m,
                height: p.size.height + 2.0 * m,
            }
        };
        let quiet = row.tone.at + (0.42 - row.tone.at) * lit;
        let solid = face::now() == Face::Material;
        let ink = if solid { mix(self.ink, self.on, lit) } else { self.ink };
        for p in &row.pieces {
            let w = &l.words[p.word];
            // How much of it has been sung.
            let sung = if lit > 0.0 { ((s.ms - w.from) / (w.to - w.from)) as f32 } else { 0.0 };
            let sung = if l.rtl { soft(lit) } else { sung.clamp(0.0, 1.0) };
            let calm =
                matches!(face::now(), Face::Minimal | Face::Glass | Face::Magazine | Face::Ink);
            let up = if l.rtl || calm { 0.0 } else { hop(s.ms - w.from) * lit };
            let at = Point::new(p.at.x, p.at.y - up * p.size.height * 0.27);
            let area = whole(p, at);
            // It swells as it jumps, standing on its own foot.
            let k = ((1.0 + 0.16 * up.max(0.0)) * 50.0).round() / 50.0;
            let foot = Point::new(at.x + p.size.width / 2.0, at.y + p.size.height * 0.8);
            let grow = Transformation::translate(foot.x * (1.0 - k), foot.y * (1.0 - k))
                * Transformation::scale(k);
            r.with_transformation(grow, |r| {
                let hidden = sung >= 1.0 && lit > 0.98;
                if !hidden {
                    r.fill_paragraph(p.para.raw(), at, alpha(ink, quiet * clear), area);
                }
                if sung <= 0.0 {
                    return;
                }
                let hot = |a: f32| alpha(self.on, a * lit * clear);
                if sung >= 1.0 || l.rtl {
                    let a = if l.rtl { sung } else { 1.0 };
                    return r.fill_paragraph(p.para.raw(), at, hot(a), area);
                }
                // The light's edge is soft: a fainter copy reaches a little further.
                let m = at.x - area.x;
                for (ahead, a) in [(0.34, 0.30), (0.16, 0.45), (0.0, 1.0)] {
                    let reach = (sung * p.size.width + ahead * p.size.height).min(p.size.width);
                    let part = Rectangle { width: m + reach, ..area };
                    r.fill_paragraph(p.para.raw(), at, hot(a), part);
                }
            });
        }
        if !l.rtl && lit > 0.02 && !fade::still() && face::now() == Face::Lithic {
            self.draw_gem(s, r, row, l, lit * clear);
        }
        for (para, x, y) in &row.under {
            let c = if solid { ink } else { mix(self.ink, self.accent, lit * 0.5) };
            let a = (row.tone.at * 0.8 + (0.85 - row.tone.at * 0.8) * lit) * clear;
            let size = para.raw().min_bounds();
            let at = Point::new(*x, *y);
            let area = Rectangle::new(at, Size::new(size.width + 8.0, size.height + 8.0));
            r.fill_paragraph(para.raw(), at, alpha(c, a), area);
        }
    }
}

impl<'a> From<Verse> for Element<'a, Message> {
    fn from(v: Verse) -> Self {
        Element::new(v)
    }
}

// --- one line at a time --------------------------------------------------------------------------

/// The line being sung, or one `step` lines from it, set as large as fits: for the interfaces whose
/// lyrics are not a list. It keeps time itself and turns to the next line on its own.
/// What happens to a word as it is sung.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Voice {
    /// It takes on its ink.
    Plain,
    /// Magazine: printed in the second colour first, a rule under it.
    Print(Color),
    /// Arcade: typed letter by letter by a block that blinks.
    Type(Color),
    /// Comic: it slams onto the page.
    Slam(Color),
    /// Ink: it soaks into the paper while a brush runs under it.
    Brush(Color),
}
/// How long a line that is over takes to go (s).
const OUT: f32 = 0.52;
/// How long after its last word a line still moves (ms).
const AFTER: f64 = 700.0;

pub struct Sung {
    voice: Voice,
    verse: Verse,
    step: i32,
    size: f32,
    font: Font,
    leading: f32,
    /// How tall it may become; it is set smaller until it fits.
    tall: f32,
    inks: (Color, Color),
    capitals: bool,
    centred: bool,
    outline: Option<(Color, f32)>,
}

impl Sung {
    pub fn new(verse: Verse, step: i32, size: f32, font: Font, inks: (Color, Color)) -> Sung {
        Sung {
            voice: Voice::Plain,
            verse,
            step,
            size,
            font,
            leading: 1.05,
            tall: f32::INFINITY,
            inks,
            capitals: false,
            centred: false,
            outline: None,
        }
    }
    pub fn voice(mut self, v: Voice) -> Self {
        self.voice = v;
        self
    }
    pub fn leading(mut self, k: f32) -> Self {
        self.leading = k;
        self
    }
    pub fn within(mut self, h: f32) -> Self {
        self.tall = h;
        self
    }
    pub fn capitals(mut self) -> Self {
        self.capitals = true;
        self
    }
    pub fn centred(mut self) -> Self {
        self.centred = true;
        self
    }
    pub fn outline(mut self, c: Color, px: f32) -> Self {
        self.outline = Some((c, px));
        self
    }
    /// The line to show: none before the first and after the last.
    fn line(&self, ms: f64) -> Option<usize> {
        let now = self.verse.song.singing(ms).map_or(-1, |i| i as i32);
        usize::try_from(now + self.step).ok().filter(|i| *i < self.verse.song.lines.len())
    }
}

#[derive(Default)]
struct Shown {
    line: Option<usize>,
    key: Option<(usize, Option<usize>, u32, u32)>,
    pieces: Vec<Piece>,
    /// The line before, on its way out: how it stood, how tall and how wide.
    old: Vec<Piece>,
    old_size: Size,
    size: f32,
    ms: f64,
    since: Option<Instant>,
}

impl Widget<Message, Theme, Renderer> for Sung {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Shown>()
    }
    fn state(&self) -> tree::State {
        let ms = self.verse.pos;
        tree::State::new(Shown { line: self.line(ms), ms, ..Shown::default() })
    }
    fn size(&self) -> Size<Length> {
        Size::new(Fill, Length::Shrink)
    }
    fn layout(&mut self, tree: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let s = tree.state.downcast_mut::<Shown>();
        let w = limits.max().width;
        let song = Arc::as_ptr(&self.verse.song) as usize;
        if s.key.is_some_and(|k| k.0 != song) {
            s.line = self.line(self.verse.pos);
        }
        let key = Some((song, s.line, w.to_bits(), self.size.to_bits()));
        if s.key != key {
            // A new width is no new line.
            let turned = s.key.is_some_and(|k| k.0 == song && k.1 != s.line);
            s.key = key;
            s.old.clear();
            if turned && self.leaves() && !fade::still() {
                let wide = s.pieces.iter().map(|p| p.at.x + p.size.width).fold(0.0, f32::max);
                let tall = s.pieces.last().map_or(0.0, |p| p.at.y + s.size * self.leading);
                s.old_size = Size::new(wide, tall);
                std::mem::swap(&mut s.old, &mut s.pieces);
            }
            s.since = None;
            s.size = self.size;
            s.pieces.clear();
            let rest = Word { text: "\u{2026}".into(), gap: true, ..Word::default() };
            let line = s.line.map(|i| &self.verse.song.lines[i]);
            let words = match line {
                Some(l) if l.words.is_empty() => std::slice::from_ref(&rest),
                Some(l) => &l.words[..],
                None => &[],
            };
            loop {
                let (pieces, h, wide) = self.set(words, s.size, w);
                if (h <= self.tall && wide <= w + 1.0) || s.size <= 14.0 || words.is_empty() {
                    s.pieces = pieces;
                    break;
                }
                s.size *= 0.92;
            }
        }
        let h =
            s.pieces.last().map_or(self.size * self.leading, |p| p.at.y + s.size * self.leading);
        layout::Node::new(limits.resolve(Fill, Length::Shrink, Size::new(w, h)))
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
        viewport: &Rectangle,
    ) {
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return };
        let (s, v) = (tree.state.downcast_mut::<Shown>(), &self.verse);
        let ms = v.clock(*now);
        s.ms = if ms < s.ms && s.ms - ms < 400.0 && v.live { s.ms } else { ms };
        let since = *s.since.get_or_insert(*now);
        let line = self.line(s.ms);
        if line != s.line {
            s.line = line;
            shell.invalidate_layout();
            shell.request_redraw();
            return;
        }
        if !layout.bounds().intersects(viewport) {
            return;
        }
        // Words that move as they are sung do so all through their line.
        let moves = v.live
            && self.step == 0
            && self.voice != Voice::Plain
            && !fade::still()
            && line.is_some_and(|i| {
                let l = &v.song.lines[i];
                let of = |w: &Word| (w.from..w.to + AFTER).contains(&s.ms);
                self.voice_blinks() || l.words.iter().any(of)
            });
        let entering = now.saturating_duration_since(since).as_secs_f32();
        if entering > OUT {
            s.old = Vec::new();
        }
        if moves || entering < if s.old.is_empty() { 0.32 } else { OUT + 0.02 } {
            shell.request_redraw();
        } else if v.live {
            // The next word or the next line, whichever comes first.
            let song = &v.song;
            let turn = song.lines[song.singing(s.ms).map_or(0, |i| i + 1)..].iter();
            let turn = turn.filter_map(|l| l.at).next();
            let word = line
                .filter(|_| self.step == 0)
                .and_then(|i| song.lines[i].words.iter().map(|w| w.from).find(|t| *t > s.ms));
            let next = [turn, word].into_iter().flatten().fold(f64::MAX, f64::min);
            let wait = (next - s.ms).clamp(8.0, 2000.0) as u64;
            shell.request_redraw_at(*now + Duration::from_millis(wait));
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
        let s = tree.state.downcast_ref::<Shown>();
        let b = layout.bounds();
        let Some(clip) = b.expand(self.size * 0.4).intersection(viewport) else { return };
        let words = s.line.map(|i| &self.verse.song.lines[i].words[..]).unwrap_or_default();
        let come = match s.since {
            _ if fade::still() => 1.0,
            // It waits for the last one to be out of the way.
            Some(t) if !s.old.is_empty() => soft((t.elapsed().as_secs_f32() - 0.14) / 0.3),
            Some(t) => soft(t.elapsed().as_secs_f32() / 0.3),
            None => 0.0,
        };
        if let Some(t) = s.since.filter(|_| !s.old.is_empty()) {
            self.draw_old(s, r, b, t.elapsed().as_secs_f32() / OUT, *viewport);
        }
        let up = (1.0 - come) * self.size * 0.18;
        let part = |p: &Piece| Point::new(b.x + p.at.x, b.y + p.at.y + up);
        if let Some((c, px)) = self.outline {
            for p in &s.pieces {
                let at = part(p);
                for i in 0..12 {
                    let a = i as f32 / 12.0 * std::f32::consts::TAU;
                    let at = Point::new(at.x + a.cos() * px, at.y + a.sin() * px);
                    r.fill_paragraph(p.para.raw(), at, alpha(c, come), clip);
                }
            }
        }
        for p in &s.pieces {
            let word = words.get(p.word).filter(|_| self.step == 0);
            let at = part(p);
            match word.filter(|_| self.voice != Voice::Plain && !fade::still()) {
                Some(w) => self.draw_word(r, p, at, w, (s.ms, s.size), come, clip),
                None => {
                    let sung = word.is_none_or(|w| w.from <= s.ms);
                    let c = if sung { self.inks.0 } else { self.inks.1 };
                    r.fill_paragraph(p.para.raw(), at, alpha(c, c.a * come), clip);
                }
            }
        }
    }
}

impl Sung {
    /// Whether a line that is over does something before it is gone.
    fn leaves(&self) -> bool {
        self.step == 0 && matches!(self.voice, Voice::Brush(_) | Voice::Print(_))
    }
    /// The last line going: cut through and falling apart, or taken up with its page.
    fn draw_old(&self, s: &Shown, r: &mut Renderer, b: Rectangle, t: f32, view: Rectangle) {
        if t >= 1.0 {
            return;
        }
        let area = Rectangle::new(b.position(), s.old_size).expand(self.size * 0.4);
        let line = |r: &mut Renderer, by: (f32, f32), a: f32, clip: Rectangle| {
            let c = self.inks.0;
            for p in &s.old {
                let at = Point::new(b.x + p.at.x + by.0, b.y + p.at.y + by.1);
                r.fill_paragraph(p.para.raw(), at, alpha(c, c.a * a), clip);
            }
        };
        let Voice::Brush(hot) = self.voice else {
            let up = -self.size * 0.5 * soft(t * 1.6);
            return line(r, (0.0, up), 1.0 - soft(t * 1.9), view);
        };
        // The blade is through first; then the halves know it.
        let apart = soft((t - 0.16) / 0.6);
        let a = 1.0 - soft((t - 0.3) / 0.6);
        let half = area.height / 2.0;
        let (dx, dy) = (self.size * 0.42 * apart, self.size * 0.13 * apart);
        for (side, y) in [(-1.0, area.y), (1.0, area.y + half)] {
            let by = (dx * side, dy * side);
            let part = Rectangle { x: area.x + by.0, y: y + by.1, height: half, ..area };
            if let Some(part) = part.intersection(&view) {
                r.with_layer(part, |r| line(r, by, a, part));
            }
        }
        if let Some(view) = area.expand(self.size).intersection(&view) {
            r.with_layer(view, |r| {
                crate::widgets::flourish::blade(r, area, t, -0.16, [self.inks.0, hot]);
            });
        }
    }

    fn voice_blinks(&self) -> bool {
        matches!(self.voice, Voice::Type(_))
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_word(
        &self,
        r: &mut Renderer,
        p: &Piece,
        at: Point,
        w: &Word,
        (ms, size): (f64, f32),
        come: f32,
        clip: Rectangle,
    ) {
        let (ink, wait) = self.inks;
        let put = |r: &mut Renderer, c: Color, k: f32, clip: Rectangle| {
            if k > 0.0 {
                r.fill_paragraph(p.para.raw(), at, alpha(c, c.a * come * k), clip);
            }
        };
        let since = ms - w.from;
        if since < 0.0 {
            return put(r, wait, 1.0, clip);
        }
        let done = (since / (w.to - w.from).max(1.0)).clamp(0.0, 1.0) as f32;
        // From the end of the word on: 1, falling to 0.
        let glow = 1.0 - soft(((ms - w.to) / AFTER) as f32);
        let bar = |r: &mut Renderer, x: f32, y: f32, wide: f32, tall: f32, c: Color| {
            let bounds = Rectangle { x, y, width: wide, height: tall };
            let q = renderer::Quad { bounds, snap: false, ..renderer::Quad::default() };
            r.fill_quad(q, c);
        };
        let foot = at.y + size * self.leading * 0.5 + size * 0.43;
        match self.voice {
            Voice::Plain => put(r, ink, 1.0, clip),
            Voice::Print(hot) => {
                put(r, mix(ink, hot, glow), 1.0, clip);
                let y = foot + size * 0.05;
                bar(
                    r,
                    at.x,
                    y,
                    p.size.width * done,
                    (size * 0.03).max(2.0),
                    alpha(hot, glow * come),
                );
            }
            Voice::Brush(hot) => {
                let wet = soft((since / 420.0) as f32);
                put(r, wait, 1.0 - wet, clip);
                put(r, ink, wet, clip);
                let bounds = Rectangle {
                    x: at.x - size * 0.06,
                    y: foot - size * 0.06,
                    width: p.size.width + size * 0.12,
                    height: size * 0.26,
                };
                if glow > 0.0 {
                    use crate::widgets::scene::{scene, Kind};
                    let c = alpha(hot, 0.9 * glow * come);
                    let p = [done.max(0.02), size * 0.11, w.from as f32 % 97.0];
                    scene(Kind::Stroke, &p, &[c]).paint(r, bounds);
                }
            }
            Voice::Type(hot) => {
                // Its letters are all as wide as each other.
                let n = w.text.chars().count().max(1) as f32;
                // Typed faster than it is sung, so that it can be read in time.
                let typed = (done * 1.6 * n).ceil().min(n);
                let x = at.x + p.size.width * typed / n;
                let open = Rectangle { width: (x - clip.x).max(0.0), ..clip };
                put(r, wait, 1.0, clip);
                put(r, ink, 1.0, open);
                let blink = (ms / 260.0) as i64 % 2 == 0 || typed < n;
                let c = alpha(hot, come);
                let up = Point::new(at.x + p.size.width / 2.0, at.y - size * 0.1);
                let t = (since / 620.0) as f32;
                crate::widgets::flourish::rises(r, "+10", up, size * 0.5, self.font, c, t);
                if ms < w.to + 160.0 && blink {
                    let c = alpha(hot, come);
                    bar(r, x + size * 0.06, at.y + size * 0.2, size * 0.5, size * 0.94, c);
                }
            }
            Voice::Slam(hot) => {
                // It falls from above the page, lands, and gives a little.
                let t = (since / 300.0).min(1.0) as f32;
                let k = 1.0 + 0.46 * (1.0 - t).powi(3) - 0.07 * (t * std::f32::consts::PI).sin();
                // In steps, so that letters are cut at a few sizes only.
                let k = (k * 16.0).round() / 16.0;
                let (x, y) = (at.x + p.size.width / 2.0, at.y + p.size.height / 2.0);
                let to = Transformation::translate(x * (1.0 - k), y * (1.0 - k))
                    * Transformation::scale(k);
                r.with_transformation(to, |r| put(r, mix(ink, hot, glow), 1.0, clip.expand(80.0)));
            }
        }
    }

    /// The words in lines of `w`: where each stands, how tall and how wide they became.
    fn set(&self, words: &[Word], size: f32, w: f32) -> (Vec<Piece>, f32, f32) {
        let pitch = size * self.leading;
        let space = size * theme::letter(self.font) * 0.56;
        let (mut out, mut x, mut top, mut wide) = (Vec::<Piece>::new(), 0.0f32, 0.0f32, 0.0f32);
        let mut row = 0;
        let middle = |row: &mut [Piece], used: f32| {
            row.iter_mut().for_each(|p| p.at.x += ((w - used) / 2.0).max(0.0));
        };
        // Syllables of a word stay together.
        let mut head = 0;
        for (i, word) in words.iter().enumerate() {
            let text = if self.capitals { word.text.to_uppercase() } else { word.text.clone() };
            let mut spec = spec(&text, size, self.font, f32::INFINITY);
            spec.wrapping = text::Wrapping::None;
            spec.line_height = text::LineHeight::Relative(self.leading);
            let para = Para::new(spec);
            let b = para.raw().min_bounds();
            if i == 0 || words[i - 1].gap {
                head = i;
            }
            let from = out.get(head).map_or(x, |p| p.at.x);
            if x + b.width > w && from > 0.0 {
                let used = out[..head].last().map_or(0.0, |p| p.at.x + p.size.width);
                for p in &mut out[head..] {
                    p.at = Point::new(p.at.x - from, top + pitch);
                }
                if self.centred {
                    middle(&mut out[row..head], used);
                }
                (row, x, top) = (head, x - from, top + pitch);
            }
            out.push(Piece { para, at: Point::new(x, top), size: b, word: i });
            wide = wide.max(x + b.width);
            x += b.width + if word.gap { space } else { 0.0 };
        }
        if self.centred {
            let used = out.last().map_or(0.0, |p| p.at.x + p.size.width);
            middle(&mut out[row..], used);
        }
        (out, top + pitch, wide)
    }
}

impl<'a> From<Sung> for Element<'a, Message> {
    fn from(s: Sung) -> Self {
        Element::new(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn song() -> Song {
        Song::new(&json!({ "synced": true, "lines": [
            { "time_ms": 9000, "end_time_ms": 11000, "text": "one two" },
            { "time_ms": 12000, "text": "hello", "words": [
                { "text": "hel", "start_ms": 12000, "end_ms": 12400 },
                { "text": "lo ", "start_ms": 12400, "end_ms": 13000 }] },
            { "time_ms": 30000, "text": "" },
            { "time_ms": 31000, "text": "" },
            { "time_ms": 40000, "text": "\u{6cc}\u{6c1} \u{62f}\u{644}" },
        ] }))
    }

    #[test]
    fn silences_get_a_line_and_words_a_time() {
        let s = song();
        let kinds: Vec<_> = s.lines.iter().map(|l| (l.at.unwrap(), l.words.len())).collect();
        // The intro, two lines, the long rest after the second, the marked one joined to it.
        assert_eq!(kinds, [(0.0, 0), (9000.0, 2), (12000.0, 2), (30000.0, 0), (40000.0, 1)]);
        assert_eq!((s.lines[0].until, s.lines[3].until), (9000.0, 40000.0));
        assert!(!s.lines[2].words[0].gap && s.lines[2].words[1].gap, "syllables stay together");
        assert!(s.lines[4].rtl);
        let w = &s.lines[1].words;
        assert!(
            w[0].from == 9000.0 && w[0].to <= w[1].from + 1.0 && w[1].to <= 9000.0 + 0.9 * 3000.0
        );
    }

    #[test]
    fn a_word_in_syllables_is_not_split_over_lines() {
        let word = |text: &str, gap| Word { text: text.into(), gap, ..Word::default() };
        let words = vec![word("stillness", true), word("remem", false), word("bering", true)];
        let line = Line { words, ..Line::default() };
        let whole = row(&line, 0.0, 20.0, theme::ui(), 1000.0);
        let w = |i: usize| whole.pieces[i].size.width;
        // Room for the first syllable but not the second, then for neither word on one line.
        let r = row(&line, 0.0, 20.0, theme::ui(), w(0) + w(1) + 10.0);
        let at = |i: usize| r.pieces[i].at;
        assert_eq!((at(1).x, at(1).y > at(0).y, at(2).y), (0.0, true, at(1).y));
        assert!((at(2).x - w(1)).abs() < 0.1);
        let r = row(&line, 0.0, 20.0, theme::ui(), w(1) + 1.0);
        assert!(r.pieces[2].at.y > r.pieces[1].at.y);
    }

    #[test]
    fn untimed_words_are_spread_over_the_song() {
        let data = json!({ "synced": false, "lines": [{ "text": "Call me when you need it" },
            { "text": "" }, { "text": "I'm riding" }, { "text": "Late at night, you know" }] });
        let s = Song::guessed(&data, 160_000.0).unwrap();
        assert!(s.synced && s.guess);
        let at: Vec<f64> =
            s.lines.iter().filter(|l| !l.words.is_empty()).map(|l| l.at.unwrap()).collect();
        assert_eq!(at.len(), 3);
        assert!(
            at[0] >= 3000.0 && at.windows(2).all(|w| w[0] < w[1]) && at[2] < 152_000.0,
            "{at:?}"
        );
        assert!(s.sung_parts(160_000.0, 10).is_empty(), "a guess is not drawn into the timeline");
        assert_eq!(s.score(at[1] + 1.0), (8, 2, 3));
        assert!(Song::guessed(&json!({ "lines": [] }), 9e4).is_none());
    }

    #[test]
    fn a_word_jumps_and_lands() {
        assert_eq!((hop(-1.0), hop(0.0), hop(BOUNCE)), (0.0, 0.0, 0.0));
        let all: Vec<f32> = (0..BOUNCE as usize).map(|t| hop(t as f64)).collect();
        let high = all.iter().copied().fold(0.0, f32::max);
        let low = all.iter().copied().fold(0.0, f32::min);
        assert!(high > 0.75 && high < 1.1, "{high}");
        assert!(low < -0.1 && low > -high / 2.0, "{low}");
    }

    #[test]
    fn the_line_being_sung() {
        let s = song();
        let at = |ms| s.singing(ms);
        assert_eq!((at(-1.0), at(0.0), at(9000.0), at(12999.0)), (None, Some(0), Some(1), Some(2)));
        assert_eq!(at(1e9), Some(4));
        let plain =
            Song::new(&json!({ "synced": false, "lines": [{ "text": "a" }, { "text": "" }] }));
        assert!(plain.singing(1e9).is_none() && plain.lines.len() == 1);
    }

    fn verse(pos: f64, live: bool, held: bool) -> Verse {
        let t = theme::resolve("paper", "dark");
        let l = Look { accent: t.p.sun, t };
        Verse::new(&l, Arc::new(song()), pos, live, held, Sing::Stage)
    }
    fn state(v: &Verse) -> State {
        let mut y = 0.0;
        let rows = v.song.lines.iter().map(|l| {
            let r = row(l, y, 30.0, theme::ui(), 500.0);
            y += r.size.height + 10.0;
            r
        });
        let rows = rows.collect();
        State { rows, height: y, ..State::default() }
    }

    #[test]
    fn it_opens_at_the_right_line_even_while_paused() {
        let v = verse(12500.0, false, false);
        let mut s = state(&v);
        s.step(&v, Instant::now(), 600.0);
        assert_eq!(s.active, Some(2));
        assert_eq!(s.rows[2].scroll.at, s.rows[2].mid());
        assert_eq!((s.rows[2].lit.at, s.rows[1].lit.at), (1.0, 0.0));
    }

    #[test]
    fn it_glides_to_the_next_line_and_rests() {
        let (v, t) = (verse(11990.0, false, false), Instant::now());
        let mut s = state(&v);
        s.step(&v, t, 600.0);
        let v = verse(12010.0, false, false);
        let ms = |n: u64| t + Duration::from_millis(n);
        assert!(s.step(&v, ms(16), 600.0));
        let (from, to) = (s.rows[1].mid(), s.rows[2].mid());
        assert!(s.rows[2].scroll.at > from && s.rows[2].scroll.at < to, "no jump");
        assert!(s.rows[4].scroll.at < s.rows[2].scroll.at, "lines below follow later");
        let mut n = 16;
        while s.step(&v, ms(n), 600.0) {
            n += 16;
            assert!(n < 2500, "comes to rest");
        }
        assert_eq!(s.rows[4].scroll.at, to);
    }

    #[test]
    fn a_hand_on_the_wheel_is_left_alone() {
        let (v, t) = (verse(12500.0, false, true), Instant::now());
        let mut s = state(&v);
        s.hand = s.rows[1].mid();
        s.step(&v, t, 600.0);
        assert_eq!(s.rows[0].scroll.at, s.rows[1].mid());
        s.hand = 1e9;
        s.step(&v, t + Duration::from_secs(3), 600.0);
        assert_eq!(s.hand, s.rows[4].mid(), "never past the end");
    }
}
