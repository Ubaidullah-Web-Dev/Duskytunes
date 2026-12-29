//! The lyrics view. One widget lays out the lines, keeps time and scrolls itself. It only asks for
//! new frames while something moves. Lines are laid out once at their full size and drawn smaller
//! while they wait.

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

/// After scrolling by hand, wait this long before following again.
const HOLD: Duration = Duration::from_secs(5);
/// A silence longer than this (ms) gets its own line.
const REST: f64 = 4500.0;
/// A guess for how long a syllable takes (ms), for songs that only time whole lines.
const BEAT: f64 = 265.0;
const BOUNCE: f64 = 620.0;
fn waiting() -> f32 {
    match face::now() {
        Face::Minimal | Face::Glass => 0.64,
        _ => 0.78,
    }
}

type Para = Plain<<Renderer as text::Renderer>::Paragraph>;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Word {
    pub(super) text: String,
    pub(super) from: f64,
    pub(super) to: f64,
    pub(super) gap: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Line {
    pub(super) at: Option<f64>,
    pub(super) until: f64,
    pub(super) words: Vec<Word>,
    under: Vec<String>,
    /// Written right to left, so the words must stay in one piece.
    pub(super) rtl: bool,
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
    /// No timing at all: spread the lines over the song by how long they take to sing.
    pub guess: bool,
}

/// Estimates how long a word is sung, in syllables. Short words are quicker, a comma adds a pause,
/// and the last word is held.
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
        // A final "e" is mostly silent: "time", "gone".
        if n > 1 && bare.ends_with('e') && !bare.ends_with("le") && !bare.ends_with("ee") {
            n -= 1;
        }
        n.max(1) as f64
    } else if bare.chars().any(|c| c as u32 >= 0x2e80) {
        // In Chinese, Japanese and Korean, one letter is about one syllable.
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

/// The words of `text`, sung one after the other between `at` and `end`. Long ones take longer.
fn spread(text: &str, at: f64, end: f64, gap: bool) -> Vec<Word> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let n = words.len();
    if n == 1 {
        return vec![Word { text: words[0].into(), from: at, to: end, gap }];
    }
    let weigh = |i: usize| weight(words[i], i + 1 == n);
    let all: f64 = (0..n).map(weigh).sum();
    let over = (BEAT * all).max(500.0).min((end - at).max(0.0) * 0.92);
    let mut done = 0.0;
    (0..n)
        .map(|i| {
            let from = at + over * done / all;
            done += weigh(i);
            let to = (at + over * done / all).max(from + 1.0);
            Word { text: words[i].into(), from, to, gap: gap || i + 1 < n }
        })
        .collect()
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
            // Some sources use a special apostrophe that no font has.
            s.replace(['\u{2032}', '\u{00b4}'], "'")
        };
        let rows = data.get("lines").and_then(Value::as_array).map(Vec::as_slice);
        let rows = rows.unwrap_or_default();
        let mut lines: Vec<Line> = Vec::with_capacity(rows.len() + 4);
        let rest = |from: f64, to: f64| Line { at: Some(from), until: to, ..Line::default() };
        let mut quiet = Some(0.0);
        for (i, row) in rows.iter().enumerate() {
            let at = num(row, "time_ms").filter(|_| synced);
            let next = rows[i + 1..].iter().find_map(|r| num(r, "time_ms"));
            let until = next.unwrap_or_else(|| num(row, "end_time_ms").unwrap_or(f64::MAX));
            let mut line = get(row, "text");
            if line.chars().all(|c| "\u{2669}\u{266a}\u{266b}\u{266c} ".contains(c)) {
                // Some sources write a music note where nobody sings.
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
                    // Some sources split words into syllables and mark where the spaces go.
                    let spaced = ws.iter().any(|w| raw(w).ends_with(' '));
                    ws.iter()
                        .flat_map(|w| {
                            let t = raw(w);
                            let from = num(w, "start_ms").unwrap_or(at);
                            let to = num(w, "end_ms").unwrap_or(from).max(from + 1.0);
                            let gap = !spaced || t.ends_with(' ');
                            // Some only say when each half of a line starts.
                            spread(&t, from, to, gap)
                        })
                        .collect()
                }
                _ if rtl => vec![Word { text: line.clone(), gap: true, ..Word::default() }],
                _ => spread(&line, 0.0, 0.0, true),
            };
            words.retain(|w| !w.text.is_empty());
            if let (Some(at), None) = (at, timed) {
                // No timing for single words, so estimate it.
                let end = num(row, "end_time_ms").filter(|e| *e > at).unwrap_or(until).min(until);
                let one = std::mem::take(&mut words);
                words = spread(&line, at, end, true);
                if rtl {
                    // Kept in one piece, or the words would stand in the wrong order.
                    let to = words.last().map_or(end, |w| w.to);
                    words = one.into_iter().map(|w| Word { from: at, to, ..w }).collect();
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

    /// The same for lyrics without times. The whole line lights up, because guessing single words
    /// would be wrong too often.
    pub fn guessed(data: &Value, of: f64) -> Option<Song> {
        let mut data = data.clone();
        let rows = data.get_mut("lines")?.as_array_mut()?;
        let words = |r: &Value| r.get("text").and_then(Value::as_str).unwrap_or("").to_string();
        // Songs usually have an intro and an outro, and pauses between lines.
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

    pub fn at(&self, ms: f64) -> Option<String> {
        let l = &self.lines[self.singing(ms)?];
        Some(l.text()).filter(|s| !s.is_empty() && ms < l.until)
    }
    /// How many letters its longer lines have. The longest ones may wrap.
    fn letters(&self) -> f32 {
        let wide = |c: char| if c as u32 >= 0x2e80 { 2 } else { 1 };
        let of = |l: &Line| -> usize {
            l.words.iter().map(|w| w.text.chars().map(wide).sum::<usize>() + w.gap as usize).sum()
        };
        let mut all: Vec<usize> = self.lines.iter().map(of).filter(|n| *n > 0).collect();
        all.sort_unstable();
        all.get(all.len() * 3 / 4).map_or(30.0, |n| *n as f32)
    }

    /// For each of `n` equal parts of the song: does somebody sing there? Empty if the lyrics have
    /// no times.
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

    pub fn score(&self, ms: f64) -> (usize, usize, usize) {
        let sung = |l: &&Line| l.at.is_some_and(|t| t <= ms) && !l.words.is_empty();
        let words = self.lines.iter().flat_map(|l| &l.words).filter(|w| w.from <= ms).count();
        let all = self.lines.iter().filter(|l| !l.words.is_empty()).count();
        (if self.synced { words } else { 0 }, self.lines.iter().filter(sung).count(), all)
    }

    pub fn singing(&self, ms: f64) -> Option<usize> {
        self.lines.iter().rposition(|l| l.at.is_some_and(|t| t <= ms))
    }
    /// The line to show as the current one. It moves into place a moment before it is sung, or it
    /// would always look late, but not while the line before is still going.
    pub(super) fn facing(&self, ms: f64) -> Option<usize> {
        const EARLY: f64 = 260.0;
        let now = self.singing(ms);
        let next = now.map_or(0, |i| i + 1);
        let sung = now.and_then(|i| self.lines[i].words.last()).map_or(0.0, |w| w.to);
        let at = self.lines.get(next).and_then(|l| l.at);
        let soon = at.is_some_and(|t| t - EARLY.min(t - sung).max(90.0) <= ms);
        if soon {
            Some(next)
        } else {
            now
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sing {
    Panel,
    Mini,
    Stage,
    Focus,
}

impl Sing {
    /// The least size in a view of this width.
    fn least(self, w: f32) -> f32 {
        match self {
            Sing::Mini if face::now() == Face::Scrapbook => 30.0,
            Sing::Mini if face::now() == Face::Cinema => 24.0,
            Sing::Mini => 19.0,
            Sing::Stage if face::now() == Face::Scrapbook => (w * 0.062).clamp(34.0, 64.0),
            Sing::Panel => match face::now() {
                Face::Arcade => 14.0,
                Face::Comic | Face::Magazine => 25.0,
                Face::Minimal => 21.0,
                Face::Scrapbook => 33.0,
                Face::Deco => 22.0,
                Face::Cinema => 28.0,
                Face::Desktop => 20.0,
                _ => 23.0,
            },
            Sing::Stage if face::now() != Face::Lithic => (w * 0.042).clamp(22.0, 42.0),
            Sing::Stage => (w * 0.052).clamp(26.0, 46.0),
            Sing::Focus => (w * 0.056).clamp(28.0, 54.0),
        }
        .round()
    }
    /// How wide a line may get.
    fn room(self, w: f32) -> f32 {
        (w - 2.0 * self.side()).max(60.0)
    }
    /// The words grow with the view until the long lines of the song fill the width, or until only
    /// a few lines would be left. `letters`: how long those lines are.
    fn size(self, view: Size, letters: f32) -> f32 {
        let least = self.least(view.width);
        let em = theme::letter(self.font());
        let across = 0.92 * self.room(view.width) / (letters.max(8.0) * em);
        let most = match self {
            Sing::Panel => least * 1.4,
            Sing::Mini => view.height / 7.5,
            Sing::Stage | Sing::Focus => view.height / 13.0,
        };
        across.min(most).max(least).round()
    }
    fn large(self) -> bool {
        matches!(self, Sing::Stage | Sing::Focus)
    }
    fn anchor(self) -> f32 {
        if self.large() {
            0.42
        } else {
            0.44
        }
    }
    fn side(self) -> f32 {
        if face::now() == Face::Metro {
            // Room for the line with its stations.
            return if self.large() { 70.0 } else { 42.0 };
        }
        if face::now() == Face::Cosmos {
            // Room for the constellation.
            return if self.large() { 92.0 } else { 54.0 };
        }
        if self.large() {
            28.0
        } else if self == Sing::Panel && matches!(face::now(), Face::Material | Face::Glass) {
            // Room for the pill around the line.
            30.0
        } else {
            18.0
        }
    }
    /// The blackletter font needs space to be readable, so narrow views use the text font.
    fn font(self) -> Font {
        if self.large() || face::now() != Face::Lithic {
            theme::display()
        } else {
            theme::bold()
        }
    }
}

pub struct Verse {
    pub(super) song: Arc<Song>,
    pos: f64,
    /// Playback speed.
    pub(super) pace: f64,
    at: Instant,
    pub(super) live: bool,
    held: bool,
    sing: Sing,
    ink: Color,
    accent: Color,
    on: Color,
    ground: Color,
    /// Of the letters. The layout sets it.
    size: f32,
}

/// What is drawn now is seen a good frame later (ms).
const SHOWN: f64 = 20.0;

impl Verse {
    pub fn new(l: &Look, song: Arc<Song>, pos: f64, live: bool, held: bool, sing: Sing) -> Verse {
        let accent = mix(l.accent, l.p.ink, 0.12);
        let solid = face::now() == Face::Material;
        let on = if solid { l.on_accent(l.accent) } else { accent };
        let accent = if solid { l.accent } else { accent };
        let (accent, on) =
            if face::now() == Face::Metro { (l.accent, l.p.ink) } else { (accent, on) };
        let (accent, on) = if face::now() == Face::Scrapbook {
            (super::faces::scrapbook::marker(l), l.p.ink)
        } else {
            (accent, on)
        };
        let (accent, on) = if face::now() == Face::Desktop {
            (super::faces::desktop::select(l), Color::WHITE)
        } else {
            (accent, on)
        };
        let (accent, on) = if face::now() == Face::Cinema {
            use super::faces::cinema::{celluloid, screen};
            (celluloid(l), screen(l).0)
        } else {
            (accent, on)
        };
        let ground = if sing == Sing::Panel { l.p.paper_lift } else { l.p.paper };
        Verse {
            song,
            pos,
            pace: 1.0,
            at: Instant::now(),
            live,
            held,
            sing,
            ink: l.p.ink,
            accent,
            on,
            ground,
            size: sing.least(0.0),
        }
    }
    pub fn pace(mut self, speed: f64) -> Self {
        self.pace = speed;
        self
    }
    pub(super) fn clock(&self, now: Instant) -> f64 {
        let on = now.saturating_duration_since(self.at).as_secs_f64().min(3.0);
        self.pos + if self.live { (on * 1000.0 + SHOWN) * self.pace } else { 0.0 }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Spring {
    at: f32,
    speed: f32,
}

impl Spring {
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
    /// How much larger it is while it is sung.
    swell: f32,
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
    key: Option<(usize, u32, u32, Font)>,
    song: Option<Arc<Song>>,
    letters: f32,
    rows: Vec<Row>,
    height: f32,
    last: Option<Instant>,
    born: Option<Instant>,
    /// Ignore small jumps backwards, or the highlight would flicker.
    ms: f64,
    active: Option<usize>,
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
        align_x: text::Alignment::Default,
        align_y: Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::WordOrGlyph,
    }
}

fn row(line: &Line, y: f32, size: f32, font: Font, room: f32) -> Row {
    let pitch = size * 1.2;
    let space = size
        * match face::now() {
            Face::Arcade => 0.75,
            Face::Scrapbook => 0.36,
            _ if font.family == theme::bold().family => 0.27,
            _ => 0.22,
        };
    let (mut pieces, mut x, mut top, mut wide) = (Vec::new(), 0.0f32, 0.0f32, 0.0f32);
    let mut tall = pitch;
    // A word can come in syllables that must stay together.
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
    // A short line takes more of the room, one in several rows has none to spare.
    let one_row = top == 0.0 && !line.rtl;
    let swell = if one_row { (0.96 * room / wide.max(1.0)).clamp(1.0, 1.26) } else { 1.0 };
    let size = Size::new(wide, h);
    Row { pieces, under, y, size, swell, scroll: still, lit: still, tone: still }
}

fn hop(ms: f64) -> f32 {
    if !(0.0..BOUNCE).contains(&ms) || fade::still() {
        return 0.0;
    }
    let t = (ms / BOUNCE) as f32;
    (t * std::f32::consts::PI * 3.0).sin() * (-4.2 * t).exp() * (1.0 - t) * 1.75
}

fn chance(n: usize) -> f32 {
    ((n as f32 * 12.9898).sin() * 43_758.547).fract().abs()
}

fn soft(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl State {
    fn ends(&self, synced: bool, anchor: f32, h: f32) -> (f32, f32) {
        let (Some(a), Some(z)) = (self.rows.first(), self.rows.last()) else { return (0.0, 0.0) };
        if synced {
            return (a.mid(), z.mid());
        }
        let top = h * anchor - 16.0;
        (top, (self.height + 32.0 - h * (1.0 - anchor)).max(top))
    }

    fn step(&mut self, v: &Verse, now: Instant, h: f32) -> bool {
        let dt = self.last.map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f32());
        self.last = Some(now);
        let ms = v.clock(now);
        self.ms = if ms < self.ms && self.ms - ms < 400.0 && v.live { self.ms } else { ms };
        self.active = v.song.facing(self.ms).filter(|_| v.song.synced);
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
        // Do not animate the first time, or after a long pause.
        let jump = !self.placed || fade::still() || dt > 1.5;
        self.placed = true;
        let dt = if jump { 10.0 } else { dt.min(0.05) };
        let mut busy = false;
        let near = self.active.unwrap_or(0);
        for (i, r) in self.rows.iter_mut().enumerate() {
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
            let (tall, wide) = (r.size.height * r.swell, r.size.width * r.swell);
            let y = r.mid() - tall / 2.0;
            busy |= self.slab.0.step(y, 14.0, dt, 0.05);
            busy |= self.slab.1.step(tall, 14.0, dt, 0.05);
            busy |= self.slab.2.step(wide, 11.0, dt, 0.05);
        }
        busy
    }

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
        let same = s.song.as_ref().is_some_and(|o| Arc::ptr_eq(o, &self.song));
        if !same {
            s.letters = self.song.letters();
        }
        let (size, font) = (self.sing.size(node.size(), s.letters), self.sing.font());
        self.size = size;
        let key = (Arc::as_ptr(&self.song) as usize, w.to_bits(), size.to_bits(), font);
        if s.key != Some(key) {
            let room = self.sing.room(w);
            let apart = match face::now() {
                // The minutes run between the lines.
                Face::Chrono => 0.66,
                _ if self.sing.large() => 0.4,
                _ => 0.54,
            };
            let mut y = 0.0;
            s.rows = (self.song.lines.iter())
                .map(|l| {
                    let r = row(l, y, size, font, room);
                    y += r.size.height + size * apart;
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
                        .map_or(2000.0, |t| (t - 260.0 - s.ms).clamp(8.0, 2000.0));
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
            if face::now() == Face::Metro {
                self.draw_track(s, r, b, mid);
            }
            if face::now() == Face::Cosmos {
                self.draw_stars(s, r, b, mid);
            }
            self.draw_slab(s, r, b, mid);
            for (i, row) in s.rows.iter().enumerate() {
                let turn = i.abs_diff(first).min(12) as f32 * 0.04;
                let come = if fade::still() { 1.0 } else { soft((since - turn) / 0.42) };
                let yc = mid + row.mid() - row.scroll.at + (1.0 - come) * 26.0;
                let half = row.size.height / 2.0;
                if come <= 0.0 || yc + half < clip.y || yc - half > clip.y + clip.height {
                    continue;
                }
                let lit = row.lit.at.clamp(0.0, 1.0);
                // A line in several rows is gone when its outer row is, or that would be cut.
                let outer = (half - self.size * 0.6).max(0.0) * (1.0 - lit);
                let near = (yc - b.y).min(b.y + b.height - yc) - outer;
                let clear = come * soft(near / edge + 0.1);
                // Only a dozen sizes, because every new size means new letters in the text cache.
                let line = &self.song.lines[i];
                let pop = if face::now() == Face::Minimal { 0.0 } else { 0.045 }
                    * hop(s.ms - line.at.unwrap_or(f64::MAX))
                    * lit;
                let k = waiting() + (row.swell - waiting()) * lit + pop;
                let k = (k * 60.0).round() / 60.0;
                if line.words.is_empty() {
                    self.draw_rest(s, r, line, Point::new(left, yc), lit * clear, now);
                    continue;
                }
                let shift = if line.rtl { self.sing.room(b.width) * (1.0 - k) } else { 0.0 };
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
    fn draw_slab(&self, s: &State, r: &mut Renderer, b: Rectangle, mid: f32) {
        let Some(row) = s.active.and_then(|i| s.rows.get(i)) else { return };
        let words = self.song.lines.get(s.active.unwrap_or(0)).is_some_and(|l| !l.words.is_empty());
        let heard = super::viz::levels();
        let bass = heard.iter().take(6).sum::<f32>() / 6.0;
        let a = row.lit.at * if words { 0.10 + 0.14 * bass.min(1.0) } else { 0.0 };
        if a < 0.004 {
            return;
        }
        let pad = self.size * 0.26;
        let line = &self.song.lines[s.active.unwrap_or(0)];
        let last = line.words.last().map_or(line.until, |w| w.to);
        let from = line.at.unwrap_or_default();
        let done = ((s.ms - from) / (last - from).max(1.0)).clamp(0.0, 1.0) as f32;
        let clear = if words { row.lit.at.clamp(0.0, 1.0) } else { 0.0 };
        let top = mid + s.slab.0.at - row.scroll.at;
        let (side, wide) = (self.sing.side(), s.slab.2.at);
        match face::now() {
            Face::Lithic => {}
            Face::Material => return self.draw_pill(r, b, (top, s.slab.1.at, wide), done, clear),
            Face::Desktop => return self.draw_choice(r, b, (top, s.slab.1.at, wide), done, clear),
            Face::Glass => return self.draw_glass(r, b, (top, s.slab.1.at, wide), done, clear),
            Face::Scrapbook => {
                return self.draw_marker(s, r, (b.x + side, top, wide), clear);
            }
            Face::Deco => {
                let foot = top + s.slab.1.at + pad * 1.15;
                // Not while it crosses the words on its way to the next line.
                let runs = (s.slab.0.speed.abs() / (pad * 12.0)).min(1.0);
                return self.draw_gilt(r, (b.x + side, foot, wide), done, clear * (1.0 - runs));
            }
            Face::Summit => {
                // A low ridge below the line, red as far as it is sung.
                if clear < 0.004 {
                    return;
                }
                use crate::widgets::scene::{scene, Kind};
                let area = self.around(b, (top, s.slab.1.at, wide));
                let far = if self.song.guess { 1.0 } else { done };
                let high = (pad * 0.9).clamp(6.0, 20.0);
                let at = Rectangle {
                    x: area.x + pad * 0.6,
                    y: area.y + area.height - pad * 0.5 - high * 0.55,
                    width: (area.width - pad * 1.4).max(20.0),
                    height: high + 6.0,
                };
                let seed = (s.active.unwrap_or(0) % 11) as f32 * 0.09;
                for (to, ink) in
                    [(1.0, alpha(self.ink, 0.22 * clear)), (far, alpha(self.accent, clear))]
                {
                    scene(Kind::Crest, &[to, seed, high], &[ink, Color::TRANSPARENT]).paint(r, at);
                }
                return;
            }
            Face::Piano => {
                // One string below the line, brass as far as it is sung.
                if clear < 0.004 {
                    return;
                }
                use crate::widgets::scene::{scene, Kind};
                let area = self.around(b, (top, s.slab.1.at, wide));
                let far = if self.song.guess { 1.0 } else { done };
                let at = Rectangle {
                    x: area.x + pad * 0.4,
                    y: area.y + area.height - pad * 0.5 - 9.0,
                    width: (area.width - pad * 0.8).max(20.0),
                    height: 18.0,
                };
                // It swings while the line moves on.
                let speed = (s.slab.0.speed.abs() / (pad * 12.0)).min(1.0);
                let inks = [alpha(self.accent, clear), alpha(self.ink, 0.24 * clear)];
                scene(Kind::Swing, &[far, 9.0, 0.5 * speed, 1.0], &inks).paint(r, at);
                return;
            }
            Face::Departures => {
                // The row of a board, and a strip of lamps along its foot that go on as it is sung.
                if clear < 0.004 {
                    return;
                }
                let area = self.around(b, (top, s.slab.1.at, wide));
                let dark = theme::luma(self.ground) < theme::luma(self.ink);
                let back = if dark { Color::BLACK } else { self.ink };
                let quad = |bounds, c: Color, round: f32| {
                    let border = Border { radius: round.into(), ..Border::default() };
                    (renderer::Quad { bounds, border, ..renderer::Quad::default() }, c)
                };
                let (q, c) = quad(area, alpha(back, if dark { 0.34 } else { 0.07 } * clear), 6.0);
                r.fill_quad(q, c);
                let long = if self.song.guess { 1.0 } else { done };
                let room = area.width - pad * 1.2;
                let n = (room / 15.0).floor().max(4.0);
                for i in 0..n as usize {
                    let on = (i as f32 + 0.5) / n < long;
                    let c = if on { self.accent } else { alpha(self.ink, 0.2) };
                    let at = Rectangle {
                        x: area.x + pad * 0.6 + i as f32 * room / n,
                        y: area.y + area.height - 5.5,
                        width: room / n - 5.0,
                        height: 2.5,
                    };
                    let (q, c) = quad(at, alpha(c, c.a * clear), 1.2);
                    r.fill_quad(q, c);
                }
                return;
            }
            Face::Pool => {
                // A lane rope below the line. Its balls turn red as far as it is sung.
                use crate::widgets::scene::{scene, Kind};
                if clear < 0.004 {
                    return;
                }
                let area = self.around(b, (top, s.slab.1.at, wide));
                let light = theme::luma(self.ground) < theme::luma(self.ink);
                let dark = if light { Color::BLACK } else { self.ink };
                let rest = mix(self.ground, dark, 0.42);
                let long = if self.song.guess { 1.0 } else { done };
                let rope = Rectangle {
                    x: area.x + pad * 0.6,
                    y: area.y + area.height - 7.0,
                    width: area.width - pad * 1.2,
                    height: 20.0,
                };
                let p = [rope.width * long, 0.0, -1.0, 0.0, 0.0, 6.0, -1.0, 0.0];
                let white = if light { Color::WHITE } else { mix(self.ground, self.accent, 0.3) };
                let white = alpha(white, clear);
                let rest = alpha(rest, clear);
                let none = Color::TRANSPARENT;
                let shade = alpha(Color::BLACK, 0.2 * clear);
                let inks = [alpha(self.accent, clear), white, rest, white, none, none, none, shade];
                scene(Kind::Lane, &p, &inks).paint(r, rope);
                return;
            }
            Face::Gallery => {
                // A lamp shines on the line, and a thin line below it says how far it is.
                use crate::widgets::scene::{scene, Kind};
                if clear < 0.004 {
                    return;
                }
                let area = self.around(b, (top, s.slab.1.at, wide));
                let hall = face::hall(self.ground, self.ink, self.accent);
                let light = if theme::luma(self.ground) < 0.3 { 0.16 } else { 0.55 };
                scene(Kind::Pool, &[clear, 0.0], &[alpha(hall.light, light)])
                    .paint(r, area.expand([area.height * 0.35, 30.0]));
                let long = if self.song.guess { 1.0 } else { done };
                let foot = Rectangle {
                    x: area.x + pad * 0.6,
                    y: area.y + area.height - 3.0,
                    width: (area.width - pad * 1.2) * long,
                    height: 2.0,
                };
                let q = renderer::Quad { bounds: foot, snap: false, ..renderer::Quad::default() };
                r.fill_quad(q, alpha(self.accent, clear));
                return;
            }
            Face::Mercury => {
                // Metal runs along below the line, as far as it is sung.
                use crate::widgets::scene::{scene, Kind};
                if clear < 0.004 {
                    return;
                }
                let area = self.around(b, (top, s.slab.1.at, wide));
                let foot = Rectangle {
                    x: area.x - 6.0,
                    y: area.y + area.height - 13.0,
                    height: 26.0,
                    ..area
                };
                let long = if self.song.guess { 1.0 } else { done };
                let loud = if fade::still() { 0.0 } else { bass.min(1.0) };
                let p = [14.0 + (foot.width - 28.0) * long, loud, -1.0, 6.0, 14.0, 0.0, 0.0, 1.8];
                let inks = face::metal(self.accent).map(|c| alpha(c, clear));
                scene(Kind::Stream, &p, &[inks[0], inks[1], alpha(Color::BLACK, 0.16 * clear)])
                    .paint(r, foot);
                return;
            }
            Face::Dither => {
                // Dots lie behind the line, and the voice draws them together below it.
                use crate::widgets::scene::{scene, Kind};
                if clear < 0.004 {
                    return;
                }
                let area = self.around(b, (top, s.slab.1.at, wide));
                let p = [3.0, 0.5 * clear, -0.04, 0.0, 1.0];
                scene(Kind::Shade, &p, &[alpha(self.accent, 0.15)]).paint(r, area);
                let foot = Rectangle { y: area.y + area.height - 4.0, height: 4.0, ..area };
                let long = if self.song.guess { 1.0 } else { done };
                let p = [2.0, 3.0 * clear, 0.1, 0.0, 2.2];
                scene(Kind::Shade, &p, &[self.accent])
                    .paint(r, Rectangle { width: (foot.width * long).max(4.0), ..foot });
                return;
            }
            Face::Blueprint => {
                // The line has a box whose lines cross, and the voice is measured on its lower edge.
                use crate::widgets::scene::{scene, Kind};
                if clear < 0.004 {
                    return;
                }
                const ROOM: f32 = 10.0;
                let area = self.around(b, (top, s.slab.1.at, wide));
                let area = Rectangle { x: area.x + 6.0, width: area.width - 6.0, ..area };
                let inks = [alpha(self.ink, 0.6 * clear), alpha(self.ink, 0.06)];
                scene(Kind::Crossed, &[ROOM, 7.0, clear, 1.3], &inks).paint(r, area.expand(ROOM));
                if !self.song.guess {
                    let quad = |r: &mut Renderer, bounds| {
                        let q = renderer::Quad { bounds, snap: false, ..Default::default() };
                        r.fill_quad(q, alpha(self.accent, clear));
                    };
                    let (foot, long) = (area.y + area.height, area.width * done);
                    quad(r, Rectangle { y: foot - 1.5, width: long, height: 3.0, ..area });
                    let x = area.x + long;
                    quad(r, Rectangle { x: x - 0.8, y: foot - 7.0, width: 1.6, height: 14.0 });
                }
                return;
            }
            Face::Cards => {
                // A card lies behind the line. Its suit runs along the lower edge with the voice.
                use crate::widgets::scene::{scene, Kind};
                if clear < 0.004 {
                    return;
                }
                let area = self.around(b, (top, s.slab.1.at, wide)).expand([4.0, 0.0]);
                let quad = |r: &mut Renderer, bounds, c: Color, line: Color, radius: f32| {
                    let border = iced::Border { color: line, width: 1.0, radius: radius.into() };
                    r.fill_quad(renderer::Quad { bounds, border, ..Default::default() }, c);
                };
                quad(r, area, alpha(self.ink, 0.075 * clear), Color::TRANSPARENT, 10.0);
                let inner = area.shrink(6.0);
                quad(r, inner, Color::TRANSPARENT, alpha(self.ink, 0.26 * clear), 5.0);
                let foot = inner.y + inner.height;
                let x =
                    inner.x + 4.0 + (inner.width - 8.0) * if self.song.guess { 0.0 } else { done };
                let run = Rectangle { y: foot - 1.0, width: x - inner.x, height: 1.0, ..inner };
                quad(r, run, alpha(self.accent, clear), Color::TRANSPARENT, 0.0);
                for (at, turn) in
                    [(inner.position(), 0.0), (Point::new(x, foot), done * std::f32::consts::TAU)]
                {
                    let area = Rectangle::new(at, Size::ZERO).expand(7.0);
                    scene(Kind::Suit, &[1.0, turn], &[alpha(self.accent, clear)]).paint(r, area);
                }
                return;
            }
            Face::Prix => {
                // A plate leans behind the line, and the colour drives through it.
                use crate::widgets::scene::{scene, Kind};
                if clear < 0.004 {
                    return;
                }
                // It stays inside, or its slanted ends would be cut off.
                let area = self.around(b, (top, s.slab.1.at, wide));
                let room = b.x + b.width - area.x;
                let area = Rectangle { width: (area.width + 10.0).min(room), ..area };
                let lean = (area.height * 0.2).min(20.0);
                let back = alpha(self.ink, 0.07 * clear);
                scene(Kind::Slant, &[lean], &[back]).paint(r, area);
                if !self.song.guess && done > 0.002 {
                    let ink = [alpha(self.accent, 0.2 * clear)];
                    scene(Kind::Slant, &[lean, 0.0, 0.0, done], &ink).paint(r, area);
                    let x = area.x + (area.width - lean) * done - 4.0;
                    let front = Rectangle { x, width: lean + 5.0, ..area };
                    let ink = [alpha(self.accent, 0.9 * clear)];
                    scene(Kind::Slant, &[lean], &ink).paint(r, front);
                }
                return;
            }
            Face::Chrono => {
                let size = self.size;
                let foot = top + s.slab.1.at + size * 0.38;
                let runs = (s.slab.0.speed.abs() / (pad * 12.0)).min(1.0);
                let marks = alpha(self.ink, 0.3);
                let at = (b.x + side, foot, wide);
                return minutes(
                    r,
                    at,
                    size,
                    done,
                    clear * (1.0 - runs),
                    [marks, self.accent, self.ink],
                );
            }
            // A caption under a film.
            Face::Cinema => {
                let bounds = Rectangle {
                    x: b.x + side - pad * 1.6,
                    y: top - pad * 0.7,
                    width: wide + pad * 3.2,
                    height: s.slab.1.at + pad * 1.4,
                };
                let line = alpha(self.on, 0.22 * clear);
                let border = Border { radius: 3.0.into(), width: 1.0, color: line };
                let q = renderer::Quad { bounds, border, snap: false, ..renderer::Quad::default() };
                return r.fill_quad(q, alpha(self.accent, clear));
            }
            Face::Minimal => {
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
        // Brightest where the line begins.
        let turn = std::f32::consts::FRAC_PI_2 * if line.rtl { -1.0 } else { 1.0 };
        let light = gradient::Linear::new(Radians(turn))
            .add_stop(0.0, alpha(self.accent, a))
            .add_stop(0.55, alpha(self.accent, a * 0.35))
            .add_stop(1.0, alpha(self.accent, 0.0));
        let border = Border { radius: (-pad.min(12.0)).into(), ..Border::default() };
        r.fill_quad(
            renderer::Quad { bounds, border, snap: false, ..renderer::Quad::default() },
            light,
        );
    }

    /// Below the line runs a bar of gold with a diamond at its end, as far as it is sung.
    fn draw_gilt(&self, r: &mut Renderer, (x, y, wide): (f32, f32, f32), done: f32, a: f32) {
        let k = if self.sing.large() { 1.5 } else { 1.0 };
        let mut quad = |x: f32, y: f32, w: f32, h: f32, round: f32, c: Color| {
            let bounds = Rectangle { x, y, width: w, height: h };
            let border = Border { radius: round.into(), ..Border::default() };
            let q = renderer::Quad { bounds, border, snap: false, ..renderer::Quad::default() };
            r.fill_quad(q, c);
        };
        for up in [-2.0, 1.0] {
            quad(x, y + up * k, wide, 1.0, 0.0, alpha(self.accent, 0.4 * a));
        }
        quad(x, y - 2.0 * k, wide * done, 3.0 * k + 1.0, 0.0, alpha(self.accent, a));
        let d = 11.0 * k;
        quad(x + wide * done - d / 2.0, y - d / 2.0, d, d, -d / 2.0, alpha(self.ink, a));
    }

    /// The line of Metro down the side: every line of the song is a station, and it is travelled as
    /// far as the song has come.
    fn draw_track(&self, s: &State, r: &mut Renderer, b: Rectangle, mid: f32) {
        let k = if self.sing.large() { 1.6 } else { 1.0 };
        let thick = 7.0 * k;
        let x = b.x + 15.0 * k;
        let ahead = mix(self.accent, self.ground, 0.56);
        let here = s.active.and_then(|i| s.rows.get(i));
        let here = here.map(|row| mid + s.slab.0.at + s.slab.1.at / 2.0 - row.scroll.at);
        let split = here.unwrap_or(b.y + b.height).clamp(b.y, b.y + b.height);
        let edge = (b.height * 0.14).max(1.0);
        let mut part = |from: f32, to: f32, c: Color| {
            let tall = to - from;
            if tall < 1.0 {
                return;
            }
            let bounds = Rectangle { x: x - thick / 2.0, y: from, width: thick, height: tall };
            // It fades out above and below, like the words.
            let seen = |y: f32| alpha(c, soft((y - b.y).min(b.y + b.height - y) / edge));
            let light = [0.0, 0.08, 0.2, 0.5, 0.8, 0.92, 1.0]
                .into_iter()
                .fold(gradient::Linear::new(Radians(std::f32::consts::PI)), |g, k| {
                    g.add_stop(k, seen(from + tall * k))
                });
            let q = renderer::Quad { bounds, snap: false, ..renderer::Quad::default() };
            r.fill_quad(q, light);
        };
        part(b.y, split, self.accent);
        part(split, b.y + b.height, ahead);
        for (i, row) in s.rows.iter().enumerate() {
            let y = mid + row.mid() - row.scroll.at;
            if y < b.y - 20.0 || y > b.y + b.height + 20.0 {
                continue;
            }
            let lit = row.lit.at.clamp(0.0, 1.0);
            let clear = soft((y - b.y).min(b.y + b.height - y) / edge);
            let gone = s.active.is_none_or(|a| i <= a);
            let ink = if gone { self.ink } else { mix(self.ink, self.ground, 0.38) };
            let d = (13.0 + 11.0 * lit) * k;
            let bounds = Rectangle { x: x - d / 2.0, y: y - d / 2.0, width: d, height: d };
            let border = Border {
                radius: (d / 2.0).into(),
                width: (3.0 + 1.5 * lit) * k,
                color: alpha(ink, clear),
            };
            let q = renderer::Quad { bounds, border, snap: false, ..renderer::Quad::default() };
            r.fill_quad(q, alpha(self.ground, clear));
        }
    }

    /// Every line of the song is a star beside it, and they are joined as they are sung.
    fn draw_stars(&self, s: &State, r: &mut Renderer, b: Rectangle, mid: f32) {
        const MOST: usize = 12;
        let k = if self.sing.large() { 1.55 } else { 1.0 };
        let now = s.active.unwrap_or(0);
        let seen = |i: &usize| {
            let y = mid + s.rows[*i].mid() - s.rows[*i].scroll.at - b.y;
            (-120.0..b.height + 120.0).contains(&y)
        };
        let from = (0..=now).rev().take(MOST / 2).take_while(seen).last().unwrap_or(now);
        let all: Vec<usize> = (from..s.rows.len()).take(MOST).take_while(seen).collect();
        let places: Vec<Point> = all
            .iter()
            .map(|i| {
                let row = &s.rows[*i];
                // The same line always hangs in the same place.
                let sway =
                    ((*i as f32 * 2.399).sin() * 0.62 + (*i as f32 * 1.1).cos() * 0.38) * 11.0;
                let at = (24.0 + sway) * k;
                Point::new(at, mid + row.mid() - row.scroll.at - b.y)
            })
            .collect();
        if places.is_empty() {
            return;
        }
        let done = s.active.and_then(|i| self.song.lines.get(i)).map_or(0.0, |l| {
            let from = l.at.unwrap_or_default();
            ((s.ms - from) / (l.until - from).max(1.0)).clamp(0.0, 1.0) as f32
        });
        let drawn = if s.active.is_some() { (now - from) as f32 + done } else { -1.0 };
        let area = Rectangle { width: self.sing.side(), ..b };
        let p = [drawn, 7.0 * k, 1.2 * k.sqrt(), 1.0, 1.0, b.height * 0.16, 0.42];
        let sky = crate::widgets::scene::figure(&places, p, [self.accent, self.ink]);
        sky.paint(r, area);
    }

    fn around(&self, b: Rectangle, (top, tall, wide): (f32, f32, f32)) -> Rectangle {
        let (side, pad) = (self.sing.side(), self.size * 0.26);
        let gap = if self.sing == Sing::Panel { side - 18.0 } else { 0.0 };
        Rectangle {
            x: b.x + gap,
            y: top - pad,
            width: (wide + 2.0 * (side - gap) + pad).min(b.width - 2.0 * gap),
            height: tall + 2.0 * pad,
        }
    }

    /// The text marker goes over the line as it is sung, row by row.
    fn draw_marker(&self, s: &State, r: &mut Renderer, (x, top, wide): (f32, f32, f32), a: f32) {
        use crate::widgets::scene::{scene, Kind};
        let Some(i) = s.active.filter(|_| a > 0.01) else { return };
        let (row, line) = (&s.rows[i], &self.song.lines[i]);
        let k = wide / row.size.width.max(1.0);
        let em = self.size.max(row.pieces.first().map_or(20.0, |p| p.size.height)) * k;
        for (n, (y, from, to, at)) in rows_of(&row.pieces, &line.words, s.ms).iter().enumerate() {
            let done = if line.rtl { 1.0 } else { ((at - from) / (to - from).max(1.0)).min(1.0) };
            if done <= 0.0 {
                continue;
            }
            let out = em * 0.12;
            let area = Rectangle {
                x: x + from * k - out,
                y: top + y * k + em * 0.19,
                width: (to - from) * k + 2.0 * out,
                height: em * 0.72,
            };
            let p = [done, (i * 5 + n * 3) as f32 % 37.0, 2.0];
            scene(Kind::Marker, &p, &[alpha(self.accent, self.accent.a * a)]).paint(r, area);
        }
    }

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

    /// The line is selected, and what is sung of it is a little lighter.
    fn draw_choice(&self, r: &mut Renderer, b: Rectangle, at: (f32, f32, f32), done: f32, a: f32) {
        if a < 0.004 {
            return;
        }
        let bounds = self.around(b, at);
        let q = |bounds| renderer::Quad { bounds, ..renderer::Quad::default() };
        r.fill_quad(q(bounds), alpha(self.accent, a));
        if !self.song.guess {
            let part = Rectangle {
                width: bounds.width * done,
                y: bounds.y + bounds.height - 4.0,
                height: 4.0,
                ..bounds
            };
            r.fill_quad(q(part), alpha(self.on, 0.75 * a));
        }
    }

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
            let round = |radius: f32| Border { radius: radius.into(), ..Border::default() };
            let (bounds, border) = match face::now() {
                Face::Lithic => (bounds, round(-d / 2.0)),
                // Three strokes that fill one after the other.
                Face::Minimal | Face::Magazine => {
                    let (w, h) = (size * 1.4, if face::now() == Face::Minimal { 2.0 } else { 5.0 });
                    let x = at.x + i as f32 * size * 1.7;
                    (Rectangle { x, y: at.y - h / 2.0, width: w, height: h }, round(0.0))
                }
                Face::Arcade => (bounds, round(0.0)),
                Face::Comic => {
                    (bounds, Border { width: 2.0, color: alpha(self.ink, a), ..round(d / 2.0) })
                }
                _ => (bounds, round(d / 2.0)),
            };
            r.fill_quad(
                renderer::Quad { bounds, border, snap: false, ..renderer::Quad::default() },
                alpha(c, c.a * a),
            );
        }
    }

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
                let fly = gap.clamp(1.0, 460.0);
                let t = ((since - (gap - fly)) / fly).clamp(0.0, 1.0) as f32;
                let high = em * (0.20 + 0.16 * (fly / 460.0) as f32);
                let y = from.y + (to.y - from.y) * t - high * 4.0 * t * (1.0 - t);
                Point::new(from.x + (to.x - from.x) * t, y)
            }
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
            let m = p.size.height * 0.5;
            Rectangle {
                x: at.x - m,
                y: at.y - m,
                width: p.size.width + 2.0 * m,
                height: p.size.height + 2.0 * m,
            }
        };
        let quiet = row.tone.at + (0.42 - row.tone.at) * lit;
        let solid = matches!(face::now(), Face::Material | Face::Desktop | Face::Cinema);
        let ink = if solid { mix(self.ink, self.on, lit) } else { self.ink };
        for p in &row.pieces {
            let w = &l.words[p.word];
            let sung = if lit > 0.0 { ((s.ms - w.from) / (w.to - w.from)) as f32 } else { 0.0 };
            let sung = if l.rtl { soft(lit) } else { sung.clamp(0.0, 1.0) };
            let calm = matches!(
                face::now(),
                Face::Minimal
                    | Face::Glass
                    | Face::Magazine
                    | Face::Ink
                    | Face::Metro
                    | Face::Cosmos
                    | Face::Scrapbook
                    | Face::Deco
                    | Face::Desktop
                    | Face::Cinema
                    | Face::Chrono
                    | Face::Prix
                    | Face::Cards
                    | Face::Blueprint
                    | Face::Dither
                    | Face::Mercury
                    | Face::Gallery
                    | Face::Pool
                    | Face::Departures
                    | Face::Piano
                    | Face::Summit
            );
            let up = if l.rtl || calm { 0.0 } else { hop(s.ms - w.from) * lit };
            let at = Point::new(p.at.x, p.at.y - up * p.size.height * 0.27);
            let area = whole(p, at);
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

/// Shows one line at a time, as large as it fits, for interfaces without a lyrics list. It keeps
/// time itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Voice {
    Plain,
    Print(Color),
    Type(Color),
    Slam(Color),
    Brush(Color),
    /// A line is laid below the words, with a station at its end.
    Line(Color),
    /// Every word is a star below the line, and they are joined as it is sung.
    Stars(Color),
    /// Turns to gold, with a gleam where the voice is.
    Gild(Color),
    /// Written by hand on a stroke of a text marker: its colour, and that of the pencil.
    Write(Color, Color),
    /// A dark box behind the words, as below a film. It grows as they are sung.
    Caption(Color),
    /// The minutes of a watch run below the words, with its hand where the voice is: the colour of
    /// what is sung, and that of the hand.
    Time(Color, Color),
    /// Only the outlines of the words, which are filled in as they are sung. How long the line takes
    /// is measured below. The colour is what lies behind.
    Drafted(Color),
    /// Made of dots until it is sung. The colour is the paper that shows between them.
    Develops(Color),
    /// Light comes down over every word like the sun over a mountain, its top first. Its colour.
    Dawn(Color),
    /// Every word goes down like a key when it is sung, and strikes the string below it. Its colour.
    Struck(Color),
    /// Every word comes up out of the water when it is sung. The colour of its shadow on the ground.
    Surfaces(Color),
    /// A lamp follows the voice, and what it has shone on can be read. The colour of its light.
    Lit(Color),
    /// Filled with metal as it is sung: the darkest and the brightest tone of the letters.
    Pours(Color, Color),
    /// A suit hops from word to word, and is another one every time.
    Hops(Color),
    /// Every word comes with the air a car leaves behind.
    Speed(Color),
    /// Selected as it is sung, with the mark of a text field after it.
    Select(Color),
}
/// The suit that hops along above the words: spade, heart, club, diamond, and again.
fn hops(
    r: &mut Renderer,
    from: Point,
    pieces: &[Piece],
    words: &[Word],
    (ms, size): (f64, f32),
    (ink, hot, come): (Color, Color, f32),
) {
    use crate::widgets::scene::{scene, Kind};
    let place = |word: usize| {
        let p = pieces.iter().find(|p| p.word == word)?;
        Some(Point::new(from.x + p.at.x + p.size.width / 2.0, from.y + p.at.y + size * 0.02))
    };
    let n = words.iter().rposition(|w| w.from <= ms).unwrap_or(0);
    let Some(a) = place(n) else { return };
    let next = words.get(n + 1).and_then(|w| Some((w.from, place(n + 1)?)));
    let (mut at, mut u) = (a, 0.0);
    if let Some((then, to)) = next {
        // It leaves in time to be there when the word begins.
        let start = words[n].from.max(then - 300.0);
        u = ((ms - start) / (then - start).max(1.0)).clamp(0.0, 1.0) as f32;
        let k = soft(u);
        let high = size * 0.3 * (std::f32::consts::PI * u).sin();
        at = Point::new(a.x + (to.x - a.x) * k, a.y + (to.y - a.y) * k - high);
    }
    let last = words.last().map_or(ms, |w| w.to);
    let gone = 1.0 - soft(((ms - last) / 500.0) as f32);
    let suit = (n + usize::from(u > 0.5)) % 4;
    let ink = alpha(if suit % 2 == 1 { hot } else { ink }, come * gone);
    // It is turned over in the air.
    let thin = (std::f32::consts::PI * u).sin();
    let d = (size * 0.27).clamp(9.0, 24.0);
    let area = Rectangle::new(at, Size::ZERO).expand(d / 2.0);
    scene(Kind::Suit, &[suit as f32, 0.0, thin * 0.94], &[ink]).paint(r, area);
}

/// The light of a lamp behind the word that is sung. It glides on to the next one.
fn shines(
    r: &mut Renderer,
    from: Point,
    pieces: &[Piece],
    words: &[Word],
    (ms, size): (f64, f32),
    light: Color,
) {
    use crate::widgets::scene::{scene, Kind};
    let place = |word: usize| {
        let p = pieces.iter().find(|p| p.word == word)?;
        Some((p.at.x + p.size.width / 2.0, p.at.y + p.size.height / 2.0, p.size.width))
    };
    let n = words.iter().rposition(|w| w.from <= ms).unwrap_or(0);
    let Some(a) = place(n) else { return };
    let (mut x, mut y, mut wide) = a;
    if let Some((then, to)) = words.get(n + 1).and_then(|w| Some((w.from, place(n + 1)?))) {
        let start = words[n].from.max(then - 380.0);
        let k = soft(((ms - start) / (then - start).max(1.0)) as f32);
        x += (to.0 - x) * k;
        y += (to.1 - y) * k;
        wide += (to.2 - wide) * k;
    }
    let last = words.last().map_or(ms, |w| w.to);
    let gone = 1.0 - soft(((ms - last) / 900.0) as f32);
    let come = words.first().map_or(1.0, |w| soft(((ms - w.from + 300.0) / 400.0) as f32));
    let half = Size::new(wide / 2.0 + size * 1.1, size * 1.25);
    let at = Point::new(from.x + x - half.width, from.y + y - half.height);
    let area = Rectangle::new(at, Size::new(half.width * 2.0, half.height * 2.0));
    scene(Kind::Pool, &[come * gone, 1.0], &[light]).paint(r, area);
}

const OUT: f32 = 0.52;
const AFTER: f64 = 700.0;

pub struct Sung {
    voice: Voice,
    verse: Verse,
    step: i32,
    size: f32,
    font: Font,
    leading: f32,
    tall: f32,
    least: f32,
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
            least: 14.0,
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
    /// The smallest it may get to fit.
    pub fn least(mut self, size: f32) -> Self {
        self.least = size;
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
    /// A pause in Mercury: one drop runs along and takes up those that lie before it.
    fn draw_drops(
        &self,
        r: &mut Renderer,
        line: &Line,
        at: Point,
        (ms, size): (f64, f32),
        come: f32,
    ) {
        use crate::widgets::scene::{scene, Kind};
        let from = line.at.unwrap_or_default();
        let done = ((ms - from) / (line.until - from).max(1.0)).clamp(0.0, 1.0) as f32;
        let big = (size * 0.2).max(4.0);
        let (end, wide) = (big * 1.6, big * 17.0);
        let area = Rectangle { x: at.x - end, y: at.y - big * 2.0, width: wide, height: big * 4.0 };
        let p = [end + (wide - 2.0 * end) * done, 0.0, -1.0, big, end, 0.0, 1.0, big * 0.3];
        let [dark, bright] = face::metal(self.verse.accent).map(|c| alpha(c, come));
        scene(Kind::Stream, &p, &[dark, bright, Color::TRANSPARENT]).paint(r, area);
    }

    /// Nothing before the first line or after the last.
    fn line(&self, ms: f64) -> Option<usize> {
        let now = self.verse.song.singing(ms).map_or(-1, |i| i as i32);
        usize::try_from(now + self.step).ok().filter(|i| *i < self.verse.song.lines.len())
    }
}

/// How the words of a line are set: width, size, leading, height and least size, font, capitals
/// and centred.
type Cut = ([u32; 5], Font, bool, bool);

#[derive(Default)]
struct Shown {
    line: Option<usize>,
    key: Option<(usize, Option<usize>, Cut)>,
    pieces: Vec<Piece>,
    old: Vec<Piece>,
    old_size: Size,
    /// How many stars the line before had.
    old_stars: usize,
    size: f32,
    ms: f64,
    since: Option<Instant>,
    stars: usize,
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
        let sizes = [w, self.size, self.leading, self.tall, self.least].map(f32::to_bits);
        let key = Some((song, s.line, (sizes, self.font, self.capitals, self.centred)));
        if s.key != key {
            // A new width is not a new line, so do not animate.
            let turned = s.key.is_some_and(|k| k.0 == song && k.1 != s.line);
            s.key = key;
            s.old.clear();
            if turned && self.leaves() && !fade::still() {
                let wide = s.pieces.iter().map(|p| p.at.x + p.size.width).fold(0.0, f32::max);
                let tall = s.pieces.last().map_or(0.0, |p| p.at.y + s.size * self.leading);
                s.old_size = Size::new(wide, tall);
                s.old_stars = s.stars;
                std::mem::swap(&mut s.old, &mut s.pieces);
            }
            s.since = None;
            s.size = self.size;
            s.pieces.clear();
            s.stars = s.line.map_or(0, |i| self.verse.song.lines[i].words.len().min(12));
            // Mercury draws the pause itself, see `draw_drops`.
            let sign = if face::now() == Face::Mercury { "\u{a0}" } else { "\u{2026}" };
            let rest = Word { text: sign.into(), gap: true, ..Word::default() };
            let line = s.line.map(|i| &self.verse.song.lines[i]);
            let words = match line {
                Some(l) if l.words.is_empty() => std::slice::from_ref(&rest),
                Some(l) => &l.words[..],
                None => &[],
            };
            loop {
                let (pieces, h, wide) = self.set(words, s.size, w);
                if (h <= self.tall && wide <= w + 1.0) || s.size <= self.least || words.is_empty() {
                    s.pieces = pieces;
                    break;
                }
                s.size *= 0.92;
            }
        }
        let h =
            s.pieces.last().map_or(self.size * self.leading, |p| p.at.y + s.size * self.leading);
        layout::Node::new(limits.resolve(Fill, Length::Shrink, Size::new(w, h + self.below())))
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
        let moves = v.live
            && self.step == 0
            && self.voice != Voice::Plain
            && !fade::still()
            && line.is_some_and(|i| {
                let l = &v.song.lines[i];
                let of = |w: &Word| (w.from..w.to + AFTER).contains(&s.ms);
                self.voice_blinks() || self.draws_on(l, s.ms) || l.words.iter().any(of)
            });
        let entering = now.saturating_duration_since(since).as_secs_f32();
        if entering > OUT {
            s.old = Vec::new();
        }
        if moves || entering < if s.old.is_empty() { 0.32 } else { OUT + 0.02 } {
            shell.request_redraw();
        } else if v.live {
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
            Some(t) if !s.old.is_empty() => soft((t.elapsed().as_secs_f32() - 0.14) / 0.3),
            Some(t) => soft(t.elapsed().as_secs_f32() / 0.3),
            None => 0.0,
        };
        if let Some(t) = s.since.filter(|_| !s.old.is_empty()) {
            self.draw_old(s, r, b, t.elapsed().as_secs_f32() / OUT, *viewport);
        }
        let up = (1.0 - come) * self.size * 0.18;
        if let (Voice::Stars(hot), Some(line)) = (self.voice, s.line) {
            let line = &self.verse.song.lines[line];
            let area = Rectangle { height: b.height - self.below(), ..b };
            let drawn = if fade::still() { 99.0 } else { joined(&line.words, s.ms) };
            self.draw_line(r, area, (s.stars, s.line.unwrap_or(0)), drawn, hot, come);
        }
        if let (Voice::Write(mark, _), Some(i)) = (self.voice, s.line) {
            let words = &self.verse.song.lines[i].words;
            let ms = if fade::still() { f64::MAX } else { s.ms };
            let rows = rows_of(&s.pieces, words, ms);
            self.draw_marks(r, b, &rows, (s.size, i), alpha(mark, mark.a * come));
        }
        if let (Voice::Caption(c), Some(i)) = (self.voice, s.line) {
            let words = &self.verse.song.lines[i].words;
            let ms = if fade::still() { f64::MAX } else { s.ms };
            let rows = rows_of(&s.pieces, words, ms);
            self.draw_caption(r, b, &rows, alpha(c, c.a * come), up);
        }
        if let (Voice::Time(hot, hand), Some(i)) = (self.voice, s.line) {
            let words = &self.verse.song.lines[i].words;
            let ms = if fade::still() { f64::MAX } else { s.ms };
            for (y, from, to, at) in rows_of(&s.pieces, words, ms) {
                let foot = b.y + y + up + s.size * (self.leading * 0.5 + 0.62);
                let done = (at - from) / (to - from).max(1.0);
                // The hand is only in the row that is sung.
                let hand = if done > 0.0 && done < 1.0 { hand } else { Color::TRANSPARENT };
                let inks = [alpha(self.inks.1, 0.55 * self.inks.1.a), hot, hand];
                minutes(r, (b.x + from, foot, to - from), s.size, done, come, inks);
            }
        }
        if let (Voice::Drafted(_), Some(i)) = (self.voice, s.line) {
            self.draw_length(r, b, s, &self.verse.song.lines[i].words, come);
        }
        if let (Voice::Lit(light), Some(i), false) = (self.voice, s.line, fade::still()) {
            let words = &self.verse.song.lines[i].words;
            let from = Point::new(b.x, b.y + up);
            shines(r, from, &s.pieces, words, (s.ms, s.size), alpha(light, light.a * come));
        }
        if let (Voice::Hops(hot), Some(i), false) = (self.voice, s.line, fade::still()) {
            let words = &self.verse.song.lines[i].words;
            let from = Point::new(b.x, b.y + up);
            hops(r, from, &s.pieces, words, (s.ms, s.size), (self.inks.0, hot, come));
        }
        if let (Voice::Select(c), Some(i), false) = (self.voice, s.line, fade::still()) {
            self.draw_selection(s, r, b, (&self.verse.song.lines[i], alpha(c, come), up));
        }
        let part = |p: &Piece| Point::new(b.x + p.at.x, b.y + p.at.y + up);
        if let (Face::Mercury, Some(line)) =
            (face::now(), s.line.map(|i| &self.verse.song.lines[i]))
        {
            if line.words.is_empty() {
                let at = Point::new(b.x, b.y + up + s.size * self.leading * 0.5);
                return self.draw_drops(r, line, at, (s.ms, s.size), come);
            }
        }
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
        if let (Voice::Select(_), false) = (self.voice, fade::still()) {
            // White as far as it is selected. Two voices can overlap, so the row decides.
            let rows = rows_of(&s.pieces, words, s.ms);
            for p in &s.pieces {
                let Some(row) = rows.iter().find(|q| (q.0 - p.at.y).abs() <= 1.0) else { continue };
                let x = (b.x + row.3 + if row.3 > row.1 { 3.0 } else { 0.0 }).round();
                let left = Rectangle { width: (x - clip.x).clamp(0.0, clip.width), ..clip };
                let rest =
                    Rectangle { x: clip.x + left.width, width: clip.width - left.width, ..clip };
                for (c, clip) in [(Color::WHITE, left), (self.inks.0, rest)] {
                    if clip.width > 0.0 {
                        r.fill_paragraph(p.para.raw(), part(p), alpha(c, c.a * come), clip);
                    }
                }
            }
            return;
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
        if let (Voice::Develops(paper), Some(i)) = (self.voice, s.line) {
            use crate::widgets::scene::{scene, Kind};
            let rows = rows_of(&s.pieces, &self.verse.song.lines[i].words, s.ms);
            for (y, from, to, at) in rows.into_iter().filter(|q| q.3 < q.2) {
                let area = Rectangle {
                    x: b.x + from - 2.0,
                    y: b.y + y + up - s.size * 0.1,
                    width: to - from + s.size * 0.3,
                    height: s.size * (self.leading + 0.2),
                };
                let Some(clip) = area.intersection(viewport) else { continue };
                let cell = (s.size / 34.0).round().clamp(1.0, 3.0);
                let front = if at > from { at - from + 2.0 } else { -s.size };
                let p = [front, s.size * 0.7, cell, 0.56];
                r.with_layer(clip, |r| scene(Kind::Veil, &p, &[paper]).paint(r, area));
            }
        }
        if let (Voice::Write(_, c), Some(i), false) = (self.voice, s.line, fade::still()) {
            self.draw_pencil(s, r, b, &self.verse.song.lines[i], c, *viewport);
        }
    }
}

/// The marks of a dial below words, lit as far as they are sung. `foot`: where the line lies.
fn minutes(
    r: &mut Renderer,
    (x, foot, wide): (f32, f32, f32),
    size: f32,
    done: f32,
    a: f32,
    [marks, lit, hand]: [Color; 3],
) {
    use crate::widgets::scene::{scene, Kind};
    const ROOM: f32 = 7.0;
    if a < 0.01 || wide < 8.0 {
        return;
    }
    let high = (size * 0.19).clamp(4.0, 11.0);
    let (up, low) = (high * 1.9 + 4.0, 8.0);
    let area = Rectangle { x: x - ROOM, y: foot - up, width: wide + 2.0 * ROOM, height: up + low };
    let shade = Color { a: hand.a * a, ..Color::BLACK };
    let at = if done > 0.0 { done } else { -1.0 };
    let p = [at, 0.0, 0.0, -1.0, up, high, high * 0.22];
    let inks = [alpha(marks, marks.a * a), alpha(lit, lit.a * a), alpha(hand, hand.a * a), shade];
    scene(Kind::Scale, &p, &inks).paint(r, area);
}

/// The rows of a line: how far down each is, where it begins and ends, and where the song is in it.
fn rows_of(pieces: &[Piece], words: &[Word], ms: f64) -> Vec<(f32, f32, f32, f32)> {
    let mut all: Vec<(f32, f32, f32, f32)> = Vec::new();
    for (i, p) in pieces.iter().enumerate() {
        let (from, to) = (p.at.x, p.at.x + p.size.width);
        if all.last().is_none_or(|r| (r.0 - p.at.y).abs() > 1.0) {
            all.push((p.at.y, from, to, from));
        }
        let Some(row) = all.last_mut() else { continue };
        (row.1, row.2) = (row.1.min(from), row.2.max(to));
        let Some(w) = words.get(p.word).filter(|w| w.from <= ms) else { continue };
        let done = ((ms - w.from) / (w.to - w.from).max(1.0)).min(1.0) as f32;
        row.3 = from + p.size.width * done;
        // Between two words it goes on to the next one.
        let next = pieces.get(i + 1).filter(|n| (n.at.y - p.at.y).abs() < 1.0);
        if let Some((n, w2)) = next.and_then(|n| Some((n, words.get(n.word)?))) {
            let t = ((ms - w.to) / (w2.from - w.to).max(1.0)).clamp(0.0, 1.0) as f32;
            row.3 += (n.at.x - to).max(0.0) * t * f32::from(done >= 1.0);
        }
    }
    all
}

/// How many stars of a line are joined at `ms`. It travels evenly from word to word.
fn joined(words: &[Word], ms: f64) -> f32 {
    let n = words.len().min(12);
    let at = |i: usize| words[(i * words.len() / n.max(1)).min(words.len() - 1)].from;
    let Some(i) = (0..n).rev().find(|i| at(*i) <= ms) else { return -1.0 };
    if i + 1 >= n {
        return i as f32;
    }
    let part = (ms - at(i)) / (at(i + 1) - at(i)).max(1.0);
    i as f32 + part.clamp(0.0, 1.0) as f32
}

impl Sung {
    fn leaves(&self) -> bool {
        self.step == 0
            && matches!(
                self.voice,
                Voice::Brush(_)
                    | Voice::Print(_)
                    | Voice::Stars(_)
                    | Voice::Write(..)
                    | Voice::Gild(_)
            )
    }
    fn draw_caption(
        &self,
        r: &mut Renderer,
        b: Rectangle,
        rows: &[(f32, f32, f32, f32)],
        c: Color,
        up: f32,
    ) {
        let (pad, tall) = (self.size * 0.24, self.size * self.leading);
        for (y, from, _, at) in rows.iter().filter(|q| q.3 > q.1) {
            let bounds = Rectangle {
                x: b.x + from - pad,
                y: b.y + y + up,
                width: at - from + 2.0 * pad,
                height: tall,
            };
            let border = Border { radius: 3.0.into(), ..Border::default() };
            r.fill_quad(renderer::Quad { bounds, border, ..renderer::Quad::default() }, c);
        }
    }
    fn draw_selection(
        &self,
        s: &Shown,
        r: &mut Renderer,
        b: Rectangle,
        (line, c, up): (&Line, Color, f32),
    ) {
        let rows = rows_of(&s.pieces, &line.words, s.ms);
        let tall = (s.size * self.leading).round();
        let quad = |r: &mut Renderer, x: f32, y: f32, w: f32, h: f32, c: Color| {
            let bounds = Rectangle { x: x.round(), y: y.round(), width: w.round(), height: h };
            r.fill_quad(renderer::Quad { bounds, ..renderer::Quad::default() }, c);
        };
        let mut mark = rows.first().map(|q| (q.1, q.0));
        for (y, from, _, at) in rows {
            if at > from {
                let (x, wide) = (b.x + from - 3.0, at - from + 6.0);
                quad(r, x, b.y + y + up, wide, tall, c);
                mark = Some((at + 3.0, y));
            }
        }
        if let Some((x, y)) = mark.filter(|_| (s.ms / 420.0) as i64 % 2 == 0) {
            let ink = alpha(self.inks.0, c.a);
            quad(r, b.x + x + 1.0, b.y + y + up, (s.size * 0.05).max(2.0), tall, ink);
        }
    }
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
        if let Voice::Stars(hot) = self.voice {
            // The words go out, their stars stay a little longer and rise into the sky.
            line(r, (0.0, -self.size * 0.16 * soft(t * 1.6)), 1.0 - soft(t * 2.2), view);
            let b = Rectangle { y: b.y - self.size * 1.1 * t * t, height: s.old_size.height, ..b };
            let line = s.line.unwrap_or(1).saturating_sub(1);
            return self.draw_line(r, b, (s.old_stars, line), 99.0, hot, 1.0 - soft(t));
        }
        if let Voice::Write(mark, _) = self.voice {
            // Rubbed out from the left, the marker under it with it.
            let gone = soft(t * 1.25);
            let from = area.x + area.width * gone;
            let part = Rectangle { x: from, width: (area.x + area.width - from).max(0.0), ..area };
            let Some(part) = part.intersection(&view) else { return };
            return r.with_layer(part, |r| {
                let rows = rows_of(&s.old, &[], 0.0);
                let full: Vec<_> = rows.iter().map(|q| (q.0, q.1, q.2, q.2)).collect();
                let i = s.line.unwrap_or(1).saturating_sub(1);
                self.draw_marks(r, b, &full, (s.size, i), alpha(mark, mark.a * (1.0 - t)));
                line(r, (0.0, 0.0), 1.0 - 0.6 * t, part);
            });
        }
        if let Voice::Gild(_) = self.voice {
            // The doors of a lift close over it.
            let wide = area.width * (1.0 - soft(t * 1.5));
            let part = Rectangle { x: area.center_x() - wide / 2.0, width: wide, ..area };
            let Some(part) = part.intersection(&view) else { return };
            return r.with_layer(part, |r| line(r, (0.0, 0.0), 1.0 - 0.7 * t, part));
        }
        let Voice::Brush(hot) = self.voice else {
            let up = -self.size * 0.5 * soft(t * 1.6);
            return line(r, (0.0, up), 1.0 - soft(t * 1.9), view);
        };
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

    fn draw_marks(
        &self,
        r: &mut Renderer,
        b: Rectangle,
        rows: &[(f32, f32, f32, f32)],
        (size, i): (f32, usize),
        c: Color,
    ) {
        use crate::widgets::scene::{scene, Kind};
        let out = size * 0.1;
        for (n, (y, from, to, at)) in rows.iter().enumerate().filter(|(_, q)| q.3 > q.1) {
            let area = Rectangle {
                x: b.x + from - out,
                y: b.y + y + size * self.leading * 0.5 - size * 0.34,
                width: to - from + 2.0 * out,
                height: size * 0.7,
            };
            // A little ahead of the pencil.
            let done = ((at - from + out * 2.0) / area.width).clamp(0.0, 1.0);
            scene(Kind::Marker, &[done, (i * 5 + n * 3) as f32 % 37.0, 3.5], &[c]).paint(r, area);
        }
    }
    /// The pencil that writes the words. It goes on to the next one by itself and leaves at the
    /// end of the line.
    fn draw_pencil(
        &self,
        s: &Shown,
        r: &mut Renderer,
        b: Rectangle,
        l: &Line,
        c: Color,
        view: Rectangle,
    ) {
        use crate::widgets::scene::{scene, Kind};
        const COMES: f64 = 500.0;
        let (Some(first), Some(last)) = (s.pieces.first(), s.pieces.last()) else { return };
        let Some(w0) = l.words.get(first.word) else { return };
        let end = l.words.get(last.word).map_or(w0.to, |w| w.to);
        if l.rtl || s.ms < w0.from - COMES || s.ms > end + AFTER {
            return;
        }
        let size = s.size;
        let foot = |p: &Piece| b.y + p.at.y + size * self.leading * 0.5 + size * 0.2;
        let i = s.pieces.iter().rposition(|p| l.words[p.word].from <= s.ms);
        let mut at = Point::new(b.x + first.at.x, foot(first));
        if let Some(i) = i {
            let (p, w) = (&s.pieces[i], &l.words[s.pieces[i].word]);
            let done = ((s.ms - w.from) / (w.to - w.from).max(1.0)).clamp(0.0, 1.0) as f32;
            // Up and down once for every letter.
            let n = w.text.chars().count().max(1) as f32;
            let up = (done * n * std::f32::consts::TAU).cos() * 0.5 - 0.5;
            at = Point::new(b.x + p.at.x + p.size.width * done, foot(p) + up * size * 0.24);
            if let Some(next) = s.pieces.get(i + 1).filter(|_| done >= 1.0) {
                let w2 = &l.words[next.word];
                let t = soft(((s.ms - w.to) / (w2.from - w.to).max(1.0)) as f32);
                let to = Point::new(b.x + next.at.x, foot(next));
                let lift = (t * std::f32::consts::PI).sin() * size * 0.16;
                at = Point::new(at.x + (to.x - at.x) * t, at.y + (to.y - at.y) * t - lift);
            }
        }
        let come = soft(((s.ms - w0.from + COMES) / COMES) as f32);
        let go = soft(((s.ms - end) / AFTER) as f32);
        let away = (1.0 - come).max(go);
        at = Point::new(at.x + away * size * 0.9, at.y - away * size * 0.7);
        let u = (size * 0.13).clamp(7.0, 17.0);
        let long = u * 9.4;
        let area =
            Rectangle { x: at.x - 6.0, y: at.y - long, width: long + 6.0, height: long + 8.0 };
        let Some(clip) = area.intersection(&view) else { return };
        let see = |c: Color| alpha(c, c.a * (1.0 - away));
        let grey = |v: u8| Color::from_rgb8(v, v, v);
        let inks = [
            see(c),
            see(Color::from_rgb8(240, 214, 170)),
            see(grey(48)),
            see(grey(186)),
            see(Color::from_rgb8(232, 146, 156)),
            see(Color::from_rgb8(40, 28, 14)),
        ];
        r.with_layer(clip, |r| {
            scene(Kind::Pencil, &[6.0, long, -0.86, u], &inks).paint(r, area);
        });
    }

    /// Room below the words.
    fn below(&self) -> f32 {
        if matches!(self.voice, Voice::Stars(_)) && self.step == 0 {
            self.size * 1.06
        } else if matches!(self.voice, Voice::Drafted(_)) && self.step == 0 {
            30.0
        } else {
            0.0
        }
    }
    /// The measure below a line: how long it is, and how far the voice is.
    fn draw_length(&self, r: &mut Renderer, b: Rectangle, s: &Shown, words: &[Word], come: f32) {
        use crate::widgets::scene::{scene, Kind};
        let (Some(a), Some(z)) = (words.first(), words.last()) else { return };
        let wide = s.pieces.iter().map(|p| p.at.x + p.size.width).fold(0.0, f32::max);
        let last = s.pieces.last().map_or(0.0, |p| p.at.y + s.size * self.leading);
        let area = Rectangle { x: b.x, y: b.y + last + 4.0, width: wide.max(120.0), height: 22.0 };
        let (hot, ink) = self.inks;
        let said = format!("{:.1} s", (z.to - a.from).max(0.0) / 1000.0);
        let gap = said.chars().count() as f32 * 4.3 + 8.0;
        let k = if fade::still() { 1.0 } else { come };
        scene(Kind::Dim, &[gap, k], &[alpha(ink, 0.7 * k)]).paint(r, area);
        let done = ((s.ms - a.from) / (z.to - a.from).max(1.0)).clamp(0.0, 1.0) as f32;
        if done > 0.0 && !self.verse.song.guess {
            let (y, half) = (area.center_y(), area.width / 2.0);
            // Not over the number in its middle.
            for (from, to) in [(0.0, half - gap), (half + gap, area.width)] {
                let to = (area.width * done).min(to);
                let bounds =
                    Rectangle { x: area.x + from, y: y - 1.5, width: to - from, height: 3.0 };
                if to > from {
                    let q = renderer::Quad { bounds, snap: false, ..renderer::Quad::default() };
                    r.fill_quad(q, alpha(hot, k));
                }
            }
        }
        let word = crate::widgets::flourish::words(&said, 14.5, face::PLAN);
        r.fill_text(word, area.center(), alpha(ink, k), area.expand(10.0));
    }
    fn draws_on(&self, l: &Line, ms: f64) -> bool {
        let span = l.words.first().zip(l.words.last());
        matches!(self.voice, Voice::Stars(_) | Voice::Write(..) | Voice::Drafted(_))
            && span.is_some_and(|(a, z)| (a.from..z.to + AFTER).contains(&ms))
    }
    /// The constellation of a line, below its words. `(n, i)`: how many stars, and which line it is.
    fn draw_line(
        &self,
        r: &mut Renderer,
        b: Rectangle,
        (n, i): (usize, usize),
        drawn: f32,
        hot: Color,
        a: f32,
    ) {
        if n < 2 || a <= 0.01 {
            return;
        }
        let tall = self.size * 1.06;
        // The largest star may reach further than its place.
        let area = Rectangle { y: b.y + b.height, height: tall + self.size * 0.3, ..b };
        let pitch = (self.size * 1.9).min((b.width - self.size) / (n - 1) as f32);
        let from = (b.width - pitch * (n - 1) as f32) / 2.0;
        let places: Vec<Point> = (0..n)
            .map(|k| {
                let seed = (i * 13 + k) as f32;
                let (x, y) = ((seed * 1.7).sin() * 0.16, (seed * 2.3).sin() * 0.2);
                let side = if k % 2 == 0 { -0.17 } else { 0.17 };
                Point::new(from + (k as f32 + x) * pitch, tall * (0.56 + side + y * 0.8))
            })
            .collect();
        let r0 = (self.size * 0.15).clamp(6.0, 16.0);
        let p = [drawn, r0, (self.size * 0.014).max(1.1), 1.0, 1.0, 0.0, 0.45 * a];
        let inks = [alpha(hot, a), alpha(self.inks.0, a)];
        crate::widgets::scene::figure(&places, p, inks).paint(r, area);
    }

    fn voice_blinks(&self) -> bool {
        matches!(self.voice, Voice::Type(_) | Voice::Select(_))
    }

    /// Only the edge of a word.
    #[allow(clippy::too_many_arguments)]
    fn hollow(
        &self,
        r: &mut Renderer,
        p: &Piece,
        at: Point,
        size: f32,
        (line, paper): (Color, Color),
        come: f32,
        clip: Rectangle,
    ) {
        // Small letters are too thin to have an outline.
        if size < 30.0 {
            return r.fill_paragraph(p.para.raw(), at, alpha(line, 0.72 * line.a * come), clip);
        }
        let px = (size * 0.02).clamp(0.8, 1.5);
        for i in 0..8 {
            let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            let at = Point::new(at.x + cos * px, at.y + sin * px);
            r.fill_paragraph(p.para.raw(), at, alpha(line, come), clip);
        }
        r.fill_paragraph(p.para.raw(), at, alpha(paper, come), clip);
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
            if let Voice::Surfaces(_) = self.voice {
                // Below the surface everything is a little lower and moves a little.
                let sway = ((ms / 900.0) as f32 + at.x * 0.02).sin() * size * 0.012;
                let at = Point::new(at.x + sway, at.y + size * 0.05);
                return r.fill_paragraph(p.para.raw(), at, alpha(wait, wait.a * come), clip);
            }
            if let Voice::Drafted(paper) = self.voice {
                return self.hollow(r, p, at, size, (wait, paper), come, clip);
            }
            return put(r, wait, 1.0, clip);
        }
        let done = (since / (w.to - w.from).max(1.0)).clamp(0.0, 1.0) as f32;
        let glow = 1.0 - soft(((ms - w.to) / AFTER) as f32);
        let bar = |r: &mut Renderer, x: f32, y: f32, wide: f32, tall: f32, c: Color| {
            let bounds = Rectangle { x, y, width: wide, height: tall };
            let q = renderer::Quad { bounds, snap: false, ..renderer::Quad::default() };
            r.fill_quad(q, c);
        };
        let foot = at.y + size * self.leading * 0.5 + size * 0.43;
        match self.voice {
            Voice::Develops(_) => {
                let part =
                    Rectangle { width: (at.x + p.size.width * done - clip.x).max(0.0), ..clip };
                if done < 1.0 {
                    put(r, wait, 1.0, clip);
                }
                put(r, ink, 1.0, if done >= 1.0 { clip } else { part });
            }
            Voice::Surfaces(shade) => {
                let u = (since / 520.0) as f32;
                let up = soft(u);
                // Up, a little too far, and it bobs once.
                let bob = (u * 5.2).sin() * (-u * 1.9).exp() * size * 0.05;
                let at = Point::new(at.x, at.y + size * 0.05 * (1.0 - up) - bob);
                let low = Point::new(at.x + size * 0.05 * up, at.y + size * 0.13 * up);
                let dark = alpha(shade, shade.a * up * come);
                r.fill_paragraph(p.para.raw(), low, dark, clip);
                r.fill_paragraph(p.para.raw(), at, alpha(mix(wait, ink, up), come), clip);
                let k = (since / 1100.0) as f32;
                if k < 1.0 {
                    use crate::widgets::scene::{scene, Kind};
                    let room = size * (0.3 + 0.6 * soft(k));
                    let area = Rectangle {
                        x: at.x - room,
                        y: at.y + size * self.leading * 0.5 - size * 0.4 - room,
                        width: p.size.width + 2.0 * room,
                        height: size * 0.8 + 2.0 * room,
                    };
                    let a = (1.0 - k) * come;
                    let inks = [alpha(ink, 0.5 * a), alpha(shade, 0.8 * a)];
                    scene(Kind::Around, &[room, k * 3.4, 0.4, 0.0], &inks).paint(r, area);
                }
            }
            Voice::Dawn(sun) => {
                // The edge of the light lies aslant, so that long words are not lit all at once.
                let t = (since / 1000.0) as f32;
                if done < 1.0 {
                    r.fill_paragraph(p.para.raw(), at, alpha(wait, wait.a * come), clip);
                }
                let warm = 1.0 - soft((t - 0.12) / 0.75);
                let full = alpha(mix(ink, sun, 0.92 * warm), come);
                if done >= 1.0 {
                    r.fill_paragraph(p.para.raw(), at, full, clip);
                    return;
                }
                const N: usize = 6;
                let one = p.size.width / N as f32;
                for i in 0..N {
                    let late = 0.45 * i as f32 / (N - 1) as f32;
                    let k = soft((done - late) / 0.55);
                    if k <= 0.0 {
                        continue;
                    }
                    let x = at.x + one * i as f32;
                    let from = if i == 0 { clip.x } else { x };
                    let to = if i + 1 == N { clip.x + clip.width } else { x + one };
                    let tall = clip.height * (0.12 + 0.88 * k);
                    let part =
                        Rectangle { x: from, width: (to - from).max(0.0), height: tall, ..clip };
                    r.fill_paragraph(p.para.raw(), at, full, part);
                }
            }
            Voice::Struck(brass) => {
                use crate::widgets::scene::{scene, Kind};
                // Down fast, and up again in its own time.
                let t = (since / 1000.0) as f32;
                let deep = (t / 0.07).min(1.0) * (-(t - 0.07).max(0.0) * 6.5).exp();
                let at = Point::new(at.x, at.y + size * 0.05 * deep);
                let clip = Rectangle { height: clip.height + size * 0.1, ..clip };
                let part =
                    Rectangle { width: (at.x + p.size.width * done - clip.x).max(0.0), ..clip };
                if done < 1.0 {
                    r.fill_paragraph(p.para.raw(), at, alpha(wait, wait.a * come), clip);
                }
                let full = alpha(mix(ink, brass, 0.55 * deep), come);
                r.fill_paragraph(p.para.raw(), at, full, if done >= 1.0 { clip } else { part });
                let gone = 1.0 - soft(((ms - w.to) / 900.0) as f32);
                if gone > 0.0 {
                    let tall = (size * 0.3).clamp(9.0, 24.0);
                    let area = Rectangle {
                        x: at.x - 3.0,
                        y: at.y + size * (self.leading * 0.5 + 0.47) - tall / 2.0,
                        width: p.size.width + 6.0,
                        height: tall,
                    };
                    let inks = [alpha(brass, gone * come), Color::TRANSPARENT];
                    scene(Kind::Swing, &[done, t], &inks).paint(r, area);
                }
            }
            Voice::Lit(_) => {
                let part =
                    Rectangle { width: (at.x + p.size.width * done - clip.x).max(0.0), ..clip };
                if done < 1.0 {
                    put(r, wait, 1.0, clip);
                }
                put(r, ink, 1.0, if done >= 1.0 { clip } else { part });
            }
            Voice::Pours(dark, bright) => {
                let full = Rectangle { width: at.x + p.size.width * done - clip.x, ..clip };
                if done < 1.0 {
                    put(r, wait, 1.0, clip);
                }
                if full.width <= 0.0 {
                    return;
                }
                if size < 26.0 {
                    return put(r, mix(dark, bright, 0.45), 1.0, full);
                }
                // The letters mirror a room: a bright sky, a dark horizon, and light from below.
                let (top, tall) = (at.y + size * (self.leading * 0.5 - 0.42), size * 0.84);
                let n = (size / 5.0).clamp(7.0, 14.0) as usize;
                for i in 0..n {
                    let y = |i: usize| match i {
                        0 => clip.y,
                        i if i >= n => clip.y + clip.height,
                        i => (top + tall * i as f32 / n as f32).round(),
                    };
                    let band = Rectangle { y: y(i), height: y(i + 1) - y(i), ..full };
                    let Some(band) = band.intersection(&clip) else { continue };
                    let x = (i as f32 + 0.5) / n as f32;
                    let tone = match x {
                        x if x < 0.5 => 1.0 - 0.75 * x,
                        x if x < 0.62 => 0.625 * (0.62 - x) / 0.12,
                        x => 0.12 + 0.9 * (x - 0.62) / 0.38,
                    };
                    put(r, mix(dark, bright, tone.clamp(0.0, 1.0)), 1.0, band);
                }
            }
            Voice::Drafted(paper) => {
                let part =
                    Rectangle { width: (at.x + p.size.width * done - clip.x).max(0.0), ..clip };
                if done < 1.0 {
                    let rest = Rectangle {
                        x: clip.x + part.width,
                        width: clip.width - part.width,
                        ..clip
                    };
                    self.hollow(r, p, at, size, (wait, paper), come, rest);
                }
                put(r, ink, 1.0, if done >= 1.0 { clip } else { part });
            }
            Voice::Speed(hot) => {
                let front = at.x + p.size.width * done;
                let part = Rectangle { width: (front - clip.x).max(0.0), ..clip };
                put(r, wait, 1.0, clip);
                put(r, mix(ink, hot, glow * 0.9), 1.0, if done >= 1.0 { clip } else { part });
                // Lines behind the front, which then fly on and get shorter.
                let gone = 1.0 - glow;
                let top = foot - size * 0.86;
                for (i, k) in [0.72f32, 1.0, 0.8, 0.56].into_iter().enumerate() {
                    let y = top + size * (0.13 + 0.21 * i as f32);
                    let fly = size * 1.5 * gone * k;
                    let long = size * k * (0.3 + 0.75 * done) * glow * glow;
                    // It leans with the letters.
                    let x = front + size * 0.12 - size * 0.05 * i as f32 + fly;
                    let c = alpha(hot, 0.8 * glow * come * (1.0 - done * 0.25));
                    if done < 1.0 || gone > 0.0 {
                        bar(r, x, y, long * done.min(0.55), (size * 0.035).max(1.5), c);
                    }
                }
            }
            Voice::Caption(_) | Voice::Time(..) | Voice::Hops(_) => {
                let part =
                    Rectangle { width: (at.x + p.size.width * done - clip.x).max(0.0), ..clip };
                put(r, wait, 1.0, clip);
                put(r, ink, 1.0, if done >= 1.0 { clip } else { part });
            }
            Voice::Plain | Voice::Select(_) => put(r, ink, 1.0, clip),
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
            Voice::Line(hot) => {
                let part =
                    Rectangle { width: (at.x + p.size.width * done - clip.x).max(0.0), ..clip };
                put(r, wait, 1.0, clip);
                put(r, ink, 1.0, part);
                let (thick, y) = ((size * 0.09).max(4.0), foot + size * 0.1);
                // On to the next word, so that it stays one line.
                let wide = (p.size.width + size * 0.3) * done;
                bar(r, at.x, y, wide, thick, alpha(hot, come));
                if done < 1.0 {
                    let d = thick * 2.2;
                    let bounds = Rectangle {
                        x: at.x + wide - d / 2.0,
                        y: y + (thick - d) / 2.0,
                        width: d,
                        height: d,
                    };
                    let line = alpha(ink, come);
                    let border = Border { color: line, width: d * 0.2, radius: (d / 2.0).into() };
                    let q =
                        renderer::Quad { bounds, border, snap: false, ..renderer::Quad::default() };
                    r.fill_quad(q, Color { a: come, ..face::on(ink) });
                }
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
                let n = w.text.chars().count().max(1) as f32;
                // Typed faster than it is sung, so there is time to read it.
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
            Voice::Stars(hot) => {
                let part =
                    Rectangle { width: (at.x + p.size.width * done - clip.x).max(0.0), ..clip };
                put(r, wait, 1.0, clip);
                put(r, mix(ink, hot, glow * 0.75), 1.0, part);
            }
            Voice::Gild(hot) => {
                put(r, wait, 1.0, clip);
                let x = at.x - size * 0.1 + (p.size.width + size * 0.2) * done;
                let upto = |x: f32| Rectangle { width: (x - clip.x).max(0.0), ..clip };
                put(r, ink, 1.0, if done >= 1.0 { clip } else { upto(x) });
                // The gleam is brightest at the edge, and goes out after the word.
                for (back, k) in [(0.9, 0.4), (0.5, 0.6), (0.2, 1.0)] {
                    let from = (x - size * back).max(clip.x);
                    let part = Rectangle { x: from, width: (x - from).max(0.0), ..clip };
                    if part.width > 0.5 {
                        put(r, hot, k * glow, part);
                    }
                }
            }
            Voice::Write(..) => {
                // Faint like a first draft, then in ink up to where the pencil is.
                let part =
                    Rectangle { width: (at.x + p.size.width * done - clip.x).max(0.0), ..clip };
                put(r, wait, 1.0, clip);
                put(r, ink, 1.0, if done >= 1.0 { clip } else { part });
            }
            Voice::Slam(hot) => {
                let t = (since / 300.0).min(1.0) as f32;
                let k = 1.0 + 0.46 * (1.0 - t).powi(3) - 0.07 * (t * std::f32::consts::PI).sin();
                // Only a few sizes, to keep the text cache small.
                let k = (k * 16.0).round() / 16.0;
                let (x, y) = (at.x + p.size.width / 2.0, at.y + p.size.height / 2.0);
                let to = Transformation::translate(x * (1.0 - k), y * (1.0 - k))
                    * Transformation::scale(k);
                r.with_transformation(to, |r| put(r, mix(ink, hot, glow), 1.0, clip.expand(80.0)));
            }
        }
    }

    fn set(&self, words: &[Word], size: f32, w: f32) -> (Vec<Piece>, f32, f32) {
        let pitch = size * self.leading;
        // The crossbar of a handwritten t reaches far to the left.
        let wide = if self.font.family == face::PEN.family { 1.1 } else { 0.56 };
        let space = size * theme::letter(self.font) * wide;
        let (mut out, mut x, mut top, mut wide) = (Vec::<Piece>::new(), 0.0f32, 0.0f32, 0.0f32);
        let mut row = 0;
        let middle = |row: &mut [Piece], used: f32| {
            row.iter_mut().for_each(|p| p.at.x += ((w - used) / 2.0).max(0.0));
        };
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
        // The test song: an intro, two lines, a long pause, then a line that belongs to the one
        // before.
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
    fn words_grow_with_their_view() {
        for sing in [Sing::Mini, Sing::Stage, Sing::Focus] {
            let of = |w, h, letters| sing.size(Size::new(w, h), letters);
            assert!(of(1200.0, 420.0, 40.0) > of(420.0, 420.0, 40.0), "{sing:?}: wider");
            assert!(of(1900.0, 1300.0, 30.0) > of(1900.0, 500.0, 30.0), "{sing:?}: higher");
            assert!(of(900.0, 900.0, 20.0) >= of(900.0, 900.0, 60.0), "{sing:?}: short lines");
            assert_eq!(of(300.0, 100.0, 50.0), sing.least(300.0));
        }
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
        let (v, t) = (verse(11700.0, false, false), Instant::now());
        let mut s = state(&v);
        s.step(&v, t, 600.0);
        // A moment before 12000, when the line starts.
        let v = verse(11760.0, false, false);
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
