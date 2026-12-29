//! The moving lyrics of the whole screen. The lines stand in a room, and a camera flies from one to
//! the next while the words come and go in it. Every interface has its own letters, effects, ways to
//! fly and things in the air (`style.rs`). The words are drawn as pictures ahead of time, because
//! letters cannot be turned, smeared or cut.

mod air;
mod forms;
mod letters;
mod moves;
mod space;
mod style;
mod tricks;

pub use self::letters::{again, fresh};

use self::forms::Place;
use self::letters::{measured, printed, slant, sprite, Ground, Job, Pic, Print, Sprite};
use self::space::{v3, Camera, Eye, Flat, Look as Seen, Stand, Turn, V3};
use self::style::{around, comes, font, goes, style, Plan, Style};
use self::tricks::{Beat, Piece, Pose, Trick, Word, BEAT, REST, SETTLES};
use super::kit::Look;
use super::verse::{Song, Verse};
use crate::app::Message;
use crate::face::{self, Face};
use crate::theme::{self, alpha, mix};
use crate::widgets::fade;
use crate::widgets::scene::{figure, scene, Kind};
use iced::advanced::image::{FilterMethod, Image, Renderer as _};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{
    window, Color, Element, Event, Fill, Length, Point, Rectangle, Renderer, Size, Theme, Vector,
};
use iced_wgpu::posing::{self, posed, Posed};
use iced_wgpu::slicing::Cut;
use std::f32::consts::PI;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

/// How long a line stays when nobody sings after it, and how long it takes to leave (ms).
const STAYS: f64 = 3200.0;
const OUT: (f64, f64) = (420.0, 950.0);
/// The way an interface always had takes this much longer than its numbers say.
const CALM: f64 = 1.4;
/// How long before it is needed the pictures of a line are made (ms).
const EARLY: f64 = 900.0;
/// After this many ms a camera with a quickness of 1 is there, but for the last few pixels.
const ARRIVES: f64 = 6300.0;
/// The quickest it may ever fly.
const QUICKEST: f32 = 12.5;
/// How long the shutter of the camera is open (s). What moves in that time is smeared.
const SHUTTER: f32 = 0.015;
/// More words than this are shown in several parts.
const MOST: usize = 9;
/// The largest letters that are drawn (real pixels). Above that they are enlarged.
const SHARP: f32 = 330.0;
/// How much of the whole screen the words of a line may cover in a frame, counting every look that
/// is taken to smear them.
const WORK: f32 = 3.0;
/// Empty room around the letters of a picture, in letter sizes.
const ROOM: f32 = 0.34;

#[derive(Debug, Clone, PartialEq)]
struct Token {
    text: String,
    from: f64,
    to: f64,
    /// Below 1 where the words come quickly: it comes in that much faster. Above 1 it takes its time.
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
    /// When it begins to leave, and how long that takes.
    leave: f64,
    out: f64,
    /// The word that is held longest.
    strong: Option<usize>,
    rtl: bool,
    plan: Plan,
    /// How long before it is sung the slowest of its words sets off (ms).
    lead: f64,
    /// When the camera sets off to it, and how quickly it has to go to be there in time.
    fly: f64,
    quick: f32,
    /// The same words were there before: everybody waits for them.
    again: bool,
}

impl Shot {
    fn from(&self) -> f64 {
        self.words[0].from
    }
    fn gone(&self) -> f64 {
        self.leave + self.out
    }
    /// When its first word sets off.
    fn sets_off(&self) -> f64 {
        self.from() - self.lead * self.words[0].haste
    }
    /// When something of it is seen for the first time.
    fn begins(&self) -> f64 {
        self.fly.max(self.from() - 2500.0).min(self.sets_off())
    }
    /// What stands on a card or in a window stays in one piece.
    fn solid(&self, i: usize) -> bool {
        self.strong == Some(i)
            && matches!(face::now(), Face::Material | Face::Cards | Face::Desktop)
    }
    fn trick(&self, i: usize) -> Trick {
        match if self.strong == Some(i) { self.plan.loud } else { self.plan.comes } {
            Trick::Letters(_) if self.solid(i) => Trick::Own,
            t => t,
        }
    }
    fn exit(&self, i: usize) -> Trick {
        match self.plan.goes {
            Trick::Letters(_) if self.solid(i) => Trick::Own,
            t => t,
        }
    }
    fn beat(&self, i: usize) -> Beat {
        match self.plan.beat {
            Beat::Wave | Beat::Swell if self.solid(i) => Beat::Jump,
            b => b,
        }
    }
    /// How long a word has been on its way, and how long it needs until it is sung (ms).
    fn since(&self, i: usize, ms: f64, own: f64) -> (f64, f64) {
        let (w, lead) = (&self.words[i], tricks::lead(self.trick(i), own));
        ((ms - w.from) / w.haste + lead, lead)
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

fn shots(song: &Song, st: &Style) -> Vec<Shot> {
    let mut all: Vec<Shot> = Vec::new();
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
                None => words.push(Token::new(w.text.trim(), w.from, w.to)),
            }
            open = !w.gap;
        }
        words.retain(|w| !w.text.is_empty());
        for i in 1..words.len() {
            words[i].haste = ((words[i].from - words[i - 1].from) / 260.0).clamp(0.7, 1.0);
        }
        if words.is_empty() {
            continue;
        }
        all.extend(parts(&words).into_iter().map(|p| Shot {
            strong: strongest(p),
            leave: p[p.len() - 1].to + STAYS,
            out: OUT.1,
            words: p.to_vec(),
            rtl: l.rtl,
            plan: style::plan(st, 0, 0, (p.len(), 0.0), 2000.0, false),
            lead: 0.0,
            fly: f64::MIN,
            quick: st.lens.quick,
            again: false,
        }));
    }
    // The same song always looks the same, and every other song different.
    let name = all.iter().take(3).flat_map(|s| &s.words).flat_map(|w| w.text.bytes());
    let name = name.fold(7usize, |a, b| (a * 31 + usize::from(b)) % 9973);
    let own = st.way.lead * CALM;
    let mut heard = std::collections::HashSet::new();
    for i in 0..all.len() {
        let said: Vec<String> = all[i].words.iter().map(|w| w.text.to_lowercase()).collect();
        let last = i.checked_sub(1).and_then(|k| all[k].words.last()).map_or(-1e6, |w| w.from);
        let time = all[i].from() - last;
        let s = &mut all[i];
        s.again = !heard.insert(said);
        let words = (s.words.len(), s.words[s.words.len() - 1].from - s.words[0].from);
        s.plan = style::plan(st, name, i, words, time, s.again);
        s.lead = (0..s.words.len()).map(|i| tricks::lead(s.trick(i), own)).fold(0.0, f64::max);
        // With time enough the first word comes calmly, so that the screen is never empty for long.
        s.words[0].haste = 1.0 + 0.45 * ((time - 900.0) / 900.0).clamp(0.0, 1.0);
    }
    let flight = ARRIVES / f64::from(st.lens.quick);
    for i in 1..all.len() {
        let sung = all[i].from();
        let (last, end) = all[i - 1].words.last().map_or((0.0, 0.0), |w| (w.from, w.to));
        // It sets off so softly that a word can still be read then.
        let mut fly = sung - flight;
        if fly < end {
            fly = end.min(sung - flight * 0.6);
        }
        let fly = fly.max(last + (0.35 * (sung - last)).clamp(90.0, 260.0)).min(sung - 40.0);
        let old = &mut all[i - 1];
        old.leave = old.leave.min((fly - 80.0).max(last + 110.0));
        // It may still fall apart while the camera flies past.
        old.out = (sung + 160.0 - old.leave).clamp(OUT.0, OUT.1);
        all[i].fly = fly;
        let quick = (ARRIVES / (sung - fly).max(1.0)) as f32;
        all[i].quick = quick.clamp(st.lens.quick, QUICKEST);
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

/// Between -1 and 1, always the same for the same number.
fn chance(n: usize) -> f32 {
    let v = ((n as f32 + 1.0) * 12.9898).sin() * 43_758.547;
    (v - v.floor()) * 2.0 - 1.0
}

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

/// The colours of the words, and of what is drawn around them.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Inks {
    plain: Color,
    hot: Color,
    page: Color,
    dark: Color,
    more: [Color; 6],
}

/// How much room on the graphics card the pictures of two or three lines need, in pages of 4 MB.
pub const PAGES: usize = 6;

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

    fn job(&self, st: &Style, shot: &Shot, i: usize, place: &Place, seed: usize) -> Job {
        let c = &self.inks;
        let strong = shot.strong == Some(i);
        let ink = if strong { c.hot } else { c.plain };
        let none = Color::TRANSPARENT;
        let job = Job {
            text: spelled(&shot.words[i].text, st),
            font: font(i + seed, strong),
            size: (place.size * self.scale * st.lens.near.min(1.2)).min(SHARP),
            inks: [ink, none, none],
            down: None,
            ground: Ground::None,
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

fn spelled(s: &str, st: &Style) -> String {
    if st.way.capitals {
        s.to_uppercase()
    } else {
        s.to_string()
    }
}

/// A small word that is not sung: points, or how long something is.
struct Note {
    pic: Pic,
    wide: f32,
}

/// A line whose places are known and whose pictures are being made.
struct Set {
    shot: usize,
    places: Vec<Place>,
    /// Where the letters of each word are, at size 1.
    edges: Vec<Vec<f32>>,
    pics: Vec<Option<Pic>>,
    notes: Vec<Note>,
    /// How wide the notes are, at size 1.
    wide: Vec<f32>,
    from: Option<mpsc::Receiver<(usize, Pic)>>,
}

impl Set {
    /// Takes the pictures that are ready, but only so many of them: they go to the graphics card in
    /// the next frame, and all at once would make it late. True while some are missing.
    fn take(&mut self, most: usize) -> bool {
        let Some(rx) = &self.from else { return false };
        for _ in 0..most {
            match rx.try_recv() {
                Ok((i, pic)) if i < self.pics.len() => self.pics[i] = Some(pic),
                Ok((i, pic)) => {
                    let wide = self.wide[i - self.pics.len()];
                    self.notes.push(Note { pic, wide });
                }
                Err(mpsc::TryRecvError::Empty) => return true,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.from = None;
                    return false;
                }
            }
        }
        true
    }
    /// The letters of all words, as they lie on the wall.
    fn all(&self) -> Rectangle {
        let one = |p: &Place| {
            let (w, h) = (p.wide, p.size);
            Rectangle { x: p.mid.x - w / 2.0, y: p.mid.y - h / 2.0, width: w, height: h }
        };
        self.places.iter().map(one).reduce(|a, b| a.union(&b)).unwrap_or_default()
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
            0.3 * (self.places[i].mid.x - all.x) / all.width.max(1.0)
        } else {
            0.34 * i as f32 / self.places.len().max(1) as f32
        };
        ((out - late) / 0.66).clamp(0.0, 1.0)
    }
    /// `whole`: the cut goes through the whole line, and not just through this word.
    fn word(&self, shot: &Shot, i: usize, whole: bool) -> Word<'_> {
        let (p, seed) = (&self.places[i], shot.plan.seed);
        let (angle, on) = self.line(seed);
        // How far the cut is from the middle of this word.
        let far = on - Point::new(p.mid.x, p.mid.y);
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
    /// The parts of a word at this time. The ones at the back come first.
    fn pieces(&self, shot: &Shot, i: usize, ms: f64, own: f64) -> Vec<Piece> {
        let (since, lead) = shot.since(i, ms, own);
        if since < 0.0 {
            return Vec::new();
        }
        let (n, strong) = (self.shot * 17 + i, shot.strong == Some(i));
        let out = ((ms - shot.leave) / shot.out) as f32;
        let trick = shot.trick(i);
        // Whatever it does, it goes on until it is done, also when the line leaves already.
        let mut coming = match trick {
            Trick::Own => vec![tricks::whole(comes(since / CALM, n, strong))],
            t => {
                let x = (since / (lead * SETTLES)) as f32;
                tricks::pieces(t, x, false, &self.word(shot, i, false))
            }
        };
        let sung = (ms - shot.words[i].from) as f32;
        let going = (out > 0.0).then(|| match shot.exit(i) {
            Trick::Own => vec![tricks::whole(goes(out, i, self.places.len(), n))],
            t => tricks::pieces(t, self.turn_of(i, t, out), true, &self.word(shot, i, true)),
        });
        let beaten = (strong && (0.0..BEAT).contains(&sung))
            .then(|| tricks::beaten(shot.beat(i), sung, &self.word(shot, i, false)));
        // Only one of them can take the word apart. What the others do happens to all of it.
        for more in [beaten, going].into_iter().flatten() {
            coming = together(coming, more);
        }
        coming
    }
}

fn together(a: Vec<Piece>, b: Vec<Piece>) -> Vec<Piece> {
    let one = |p: &Piece| p.cut.is_none() && p.pivot == V3::default();
    let with = |all: Vec<Piece>, k: Pose| -> Vec<Piece> {
        all.into_iter().map(|p| Piece { pose: k.and(p.pose), ..p }).collect()
    };
    match (&a[..], &b[..]) {
        ([k], _) if one(k) => {
            let k = k.pose;
            with(b, k)
        }
        (_, [k]) if one(k) => {
            let k = k.pose;
            with(a, k)
        }
        // The newer one is what is looked at.
        _ => b,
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
    /// Goes on while music plays (s).
    time: f64,
    /// 1 while music plays. In a pause it goes to 0, and what was smeared becomes sharp.
    open: f32,
    camera: Camera,
    last: Option<Instant>,
    /// Where every line stands, for a room of this size.
    stands: Vec<Stand>,
    room: Size,
    pace: Pace,
}

/// How far away the camera stands.
fn far(room: Size) -> f32 {
    (room.width * 0.95).max(room.height * 1.5).max(200.0)
}

impl State {
    fn begin(&mut self, song: &Song, st: &Style) {
        self.shots = shots(song, st);
        self.camera.placed = false;
        self.settle(self.room);
    }
    /// Finds a place for every line.
    fn settle(&mut self, room: Size) {
        self.room = room;
        let mut at = Stand::new(V3::default(), Turn::NONE, 1.0);
        self.stands.clear();
        for (i, s) in self.shots.iter().enumerate() {
            if i > 0 {
                at = s.plan.by.from(at, room, far(room));
            }
            self.stands.push(at);
        }
    }
    /// The last line that has begun.
    fn now(&self) -> Option<usize> {
        self.shots.partition_point(|s| s.sets_off() <= self.ms).checked_sub(1)
    }
    /// The line the camera looks at.
    fn seen(&self) -> usize {
        self.shots.partition_point(|s| s.fly <= self.ms).saturating_sub(1)
    }
    /// What the camera should look at: the words that are there, and the one that comes next.
    fn aim(&self, st: &Style, room: Size) -> Option<(Seen, f32)> {
        let (l, i, ms) = (&st.lens, self.seen(), self.ms);
        let (shot, stand) = (self.shots.get(i)?, self.stands.get(i)?);
        let set = self.sets.iter().find(|x| x.shot == i);
        let (calm, form) = (fade::still(), shot.plan.form);
        let span = (shot.leave - shot.from()).max(2600.0);
        // From one side of the line to the other while it is sung.
        let slow = (((ms - shot.from()) / span).clamp(-0.3, 1.2) + 0.3) as f32 / 1.5;
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let c = |k: usize| chance(i * 7 + k);
        let k = if calm { 0.0 } else { (soft(slow) * 2.0 - 1.0) * side };
        let swing = (l.sway * (0.75 + 0.25 * c(1)) * k).to_radians();
        let tip = (l.sway * 0.4 * c(2) * (1.0 - 1.6 * slow)).to_radians() * k.abs();
        let roll = (l.roll * c(3) * k).to_radians();
        let ahead = f64::from(2600.0 / l.quick).max(420.0) + shot.lead * 0.5;
        let mut turn = Turn::of(tip, swing, roll);
        let mut boxes: Vec<[V3; 4]> = Vec::new();
        if let Some(x) = set {
            let there = |k: &usize| *k == 0 || calm || shot.words[*k].from - ahead <= ms;
            let n = (0..x.places.len()).filter(there).count();
            let first = if form.follows() && !calm {
                // One after the other, and where the path goes it looks that way too.
                turn = turn.then(x.places[n.max(1) - 1].turn);
                n.max(1) - 1
            } else {
                0
            };
            for p in &x.places[first..n.max(1)] {
                let own = Stand::new(p.mid, p.turn, 1.0);
                let (w, h) = (p.wide / 2.0, p.size * 0.5);
                boxes.push(
                    [(-w, -h), (w, -h), (-w, h), (w, h)].map(|(x, y)| own.place(v3(x, y, 0.0))),
                );
            }
        }
        if boxes.is_empty() {
            let (w, h) = (room.width * 0.4, room.height * 0.3);
            boxes.push([(-w, -h), (w, -h), (-w, h), (w, h)].map(|(x, y)| v3(x, y, 0.0)));
        }
        let near = if form.follows() { l.near * 1.1 } else { l.near };
        let (at, mut zoom) = framed(&boxes, turn, room, near);
        if !calm {
            zoom *= 1.0 + 0.045 * slow;
            // On its way it moves back a little, to show where it goes.
            let way = ((ms - shot.fly) / (shot.from() - shot.fly).max(1.0)) as f32;
            if i > 0 && (0.0..0.7).contains(&way) {
                zoom *= 1.0 - shot.plan.by.hop() * (way / 0.7 * PI).sin();
            }
        }
        let look =
            Seen { at: stand.place(at), turn: stand.turn.then(turn), zoom: zoom / stand.size };
        // Once it is there it may be as slow as it likes.
        let quick = if ms < shot.from() { shot.quick } else { l.quick };
        Some((look, if form.follows() { quick.max(6.5) } else { quick }))
    }
}

/// Where to look, and how close, so that all of it is seen and nothing is cut off, however it
/// stands in the room.
fn framed(boxes: &[[V3; 4]], turn: Turn, room: Size, near: f32) -> (V3, f32) {
    let all = || boxes.iter().flatten();
    let n = (boxes.len() * 4) as f32;
    let mut at = all().fold(V3::default(), |a, p| a + *p) * (1.0 / n);
    let mut zoom = 0.7f32;
    let screen = Rectangle::with_size(room);
    for _ in 0..6 {
        let look = Seen { at, turn, zoom };
        let eye = Eye { mid: Point::ORIGIN, far: far(room), look, was: look, screen };
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for p in all() {
            let Some((q, _)) = eye.sees(*p) else { continue };
            b = [b[0].min(q.x), b[1].min(q.y), b[2].max(q.x), b[3].max(q.y)];
        }
        if b[0] > b[2] {
            zoom *= 0.6;
            continue;
        }
        at = at + turn.turns(v3((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0, 0.0)) * (1.0 / zoom);
        let (w, h) = ((b[2] - b[0]).max(1.0), (b[3] - b[1]).max(1.0));
        zoom = (zoom * (room.width * 0.88 / w).min(room.height * 0.9 / h)).clamp(0.2, near);
    }
    (at, zoom)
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
        let (b, st) = (layout.bounds(), style());
        let song = &self.verse.song;
        let face = face::now() as usize;
        if !s.song.as_ref().is_some_and(|o| Arc::ptr_eq(o, song)) {
            let pace = s.pace;
            *s = State { song: Some(song.clone()), room: b.size(), pace, ..State::default() };
            s.begin(song, &st);
        }
        let gap = s.last.map(|t| now.saturating_duration_since(t));
        if let Some(gap) = gap.filter(|_| self.verse.live) {
            s.pace.note(gap);
        }
        let dt = s.pace.even(gap.map_or(0.016, |g| g.as_secs_f64())).min(0.05);
        s.last = Some(*now);
        // Its own clock, which is only led by the one of the player. That one jumps a little
        // whenever the player says where it is.
        let ms = self.verse.clock(*now);
        let live = self.verse.live;
        let on = s.ms + if live { dt * 1000.0 * self.verse.pace } else { 0.0 };
        let off = ms - on;
        if off.abs() > 1500.0 {
            // Somebody jumped. Do not fly over the whole song.
            s.camera.placed = false;
        }
        s.ms = if off.abs() > 350.0 { ms } else { on + off * (1.0 - (-dt * 7.0).exp()) };
        if live {
            s.time += dt;
        }
        let to = f32::from(live);
        s.open += (to - s.open) * (1.0 - (-dt as f32 * 11.0).exp());
        if (to - s.open).abs() < 0.02 {
            s.open = to;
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
                if s.key.is_some_and(|k| k.0 != key.0) {
                    s.begin(song, &st);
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
            s.sets.push(self.set(&st, &s.shots[i], i, b.size()));
        }
        for x in &mut s.sets {
            let soon = s.shots[x.shot].begins() - s.ms < 60.0;
            waits |= x.take(if soon { 4 } else { 1 });
        }
        if waits {
            shell.request_redraw_at(*now + Duration::from_millis(8));
        }

        let aim = s.aim(&st, b.size());
        if let Some((to, quick)) = aim {
            if fade::still() {
                s.camera.placed = false;
            } else if !s.camera.placed {
                // The first look comes from further away, and from the side.
                let side = 0.5 * chance(s.shots.len()).signum();
                let turn = to.turn.then(Turn::of(0.12, side, 0.08 * side));
                s.camera.follow(Seen { turn, zoom: to.zoom * 0.5, ..to }, quick, 0.0);
            }
            s.camera.follow(to, quick, dt as f32);
        }
        if !live {
            // It comes to rest, and then nothing has to be drawn any more.
            let c = &s.camera;
            if s.open > 0.0
                || c.speed.long() > 1.0
                || c.spin.long() > 0.002
                || c.dolly.abs() > 0.002
            {
                shell.request_redraw();
            }
            return;
        }
        let there = |x: &Set| s.shots[x.shot].begins() <= s.ms;
        if (st.air.is_some() && !fade::still()) || s.sets.iter().any(there) {
            shell.request_redraw();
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
        let (b, st, calm) = (layout.bounds(), style(), fade::still());
        let mut sets: Vec<&Set> = s.sets.iter().filter(|x| x.shot < s.stands.len()).collect();
        sets.sort_by_key(|x| x.shot);
        if !s.camera.placed {
            return;
        }
        let eye = self.eye(s, &st, b, *viewport);
        let tired = s.pace.ease;
        let air = st.air.as_ref().filter(|_| !calm);
        let inks = self.dust();
        // Over a video there is enough to look at already.
        let k = if self.film { 0.7 } else { 1.0 };
        let dust = |r: &mut Renderer, near: bool| {
            if let Some(a) = air {
                r.with_layer(*viewport, |r| {
                    air::draw(r, a, &eye, s.time as f32, b.height * 1.45, &inks, k, near);
                });
            }
        };
        posing::within(*viewport, || {
            dust(r, false);
            for set in sets {
                let shot = &s.shots[set.shot];
                let t = (s.ms - shot.leave) / shot.out;
                // Without animations an old line makes room at once.
                if t < if calm { 0.0 } else { 1.0 } {
                    let line = s.stands[set.shot];
                    let (out, room, foot) = (t.max(0.0) as f32, b.size(), b.y + b.height);
                    let all = Shown {
                        set,
                        shot,
                        line,
                        ms: s.ms,
                        out,
                        st: &st,
                        room,
                        foot,
                        open: s.open,
                        tired,
                    };
                    self.draw_shot(r, &all, &eye);
                }
            }
            dust(r, true);
        });
    }
}

/// Notices when the computer cannot keep up. Then there is less light around the words and they
/// smear less, because smooth comes before pretty.
#[derive(Debug, Default, Clone, Copy)]
struct Pace {
    /// Which part of the frames came late lately.
    late: f32,
    tired: bool,
    /// The same from 0 to 1, so that nobody sees it change.
    ease: f32,
    /// The usual time between two frames (s).
    step: f64,
}
impl Pace {
    fn note(&mut self, gap: Duration) {
        let gap = gap.as_secs_f32();
        // After a pause between two lines nothing was late.
        if gap > 0.12 {
            return;
        }
        self.late += (f32::from(gap > 0.022) - self.late) * 0.012;
        self.tired = self.late > if self.tired { 0.03 } else { 0.22 };
        self.ease = (self.ease + if self.tired { 0.02 } else { -0.01 }).clamp(0.0, 1.0);
    }
    /// The screen shows frames evenly, but they are reported a little early or late. Whoever moves by
    /// the reported time seems to tremble.
    fn even(&mut self, gap: f64) -> f64 {
        if self.step == 0.0 {
            self.step = gap.clamp(0.004, 0.034);
        }
        let usual = (0.6..1.5).contains(&(gap / self.step));
        self.step += (gap.clamp(0.004, 0.034) - self.step) * if usual { 0.08 } else { 0.02 };
        if usual {
            self.step
        } else {
            gap
        }
    }
}

/// A line while it is drawn.
struct Shown<'a> {
    set: &'a Set,
    shot: &'a Shot,
    line: Stand,
    ms: f64,
    out: f32,
    st: &'a Style,
    /// What the line may take up, and where that ends on the screen.
    room: Size,
    foot: f32,
    /// How long the shutter is open, as a part of its time.
    open: f32,
    /// How much the computer has to be spared.
    tired: f32,
}
impl Shown<'_> {
    fn stand(&self, i: usize) -> Stand {
        self.set.places[i].stand(&self.line)
    }
    /// Since it was sung (ms).
    fn sung(&self, i: usize) -> f32 {
        (self.ms - self.shot.words[i].from) as f32
    }
    /// Since the word set off.
    fn since(&self, i: usize) -> (f32, f32) {
        let (a, b) = self.shot.since(i, self.ms, self.st.way.lead * CALM);
        (a as f32, b as f32)
    }
}

/// Draws a word so faintly that nobody sees it, which keeps it on the graphics card.
fn unseen(r: &mut Renderer, pic: &Pic, view: Rectangle) {
    for h in [&pic.sharp, &pic.ghost, &pic.halo] {
        let at = Rectangle::new(view.position(), PIXEL);
        r.draw_image(Image::new(h.handle.clone()).opacity(0.004_f32), at, at);
    }
}
const PIXEL: Size = Size::new(1.0, 1.0);

/// Something flat in the room. `mid`: from the middle of `base`. What is drawn lies at zero.
fn lay(
    r: &mut Renderer,
    eye: &Eye,
    base: &Stand,
    mid: V3,
    size: Size,
    draw: impl FnOnce(&mut Renderer, Rectangle),
) {
    let flat = Flat::new(Stand::new(base.place(mid), base.turn, base.size));
    let half = (size.width / 2.0, size.height / 2.0);
    if let Some((p, _)) = eye.poses(flat, flat, half).filter(|_| half.0 > 0.4 && half.1 > 0.4) {
        posed(p, || draw(r, Rectangle::with_size(size)));
    }
}
/// A box of colour. Its place is from the middle of `base`.
fn slab(
    r: &mut Renderer,
    eye: &Eye,
    base: &Stand,
    b: Rectangle,
    round: f32,
    c: Color,
    line: Option<(f32, Color)>,
) {
    let (wide, ink) = line.unwrap_or((0.0, Color::TRANSPARENT));
    // Its edge needs a pixel around it.
    let b = b.expand(1.0);
    let mid = b.center();
    lay(r, eye, base, v3(mid.x, mid.y, 0.0), b.size(), |r, area| {
        scene(Kind::Slab, &[round, wide], &[c, ink]).paint(r, area);
    });
}

/// How far the parts of a cut word fly out of its picture, in letter sizes.
fn reach(cut: &Cut) -> f32 {
    match *cut {
        Cut::Strips { amount, .. } | Cut::Ripple { amount, .. } | Cut::Flag { amount, .. } => {
            amount
        }
        Cut::Weave { amount, .. } => amount * 1.4,
        Cut::Shatter { far, .. } | Cut::Dust { far, .. } => far * 1.25,
        Cut::Smoke { far, .. } => far * 1.3,
        Cut::Melt { far, .. } => far * 2.0,
        Cut::Swirl { radius, .. } => radius * 0.4,
        _ => 0.0,
    }
}

/// The pose with everything that smears it: the camera, its own way and its line.
fn moved(mut p: Posed, pose: &Pose, place: &Place, open: f32, slid: Vector) -> Posed {
    let blur = pose.blur * (place.size * open) + if pose.still { slid } else { Vector::ZERO };
    p.smear[0] = [p.smear[0][0] + blur.x, p.smear[0][1] + blur.y];
    p.smear[1][0] += pose.burst * open;
    p.smear[2][1] += pose.burst * open;
    p
}

/// How much larger its picture has to be for what flies out of it, and for how far it smears.
fn flies(p: &Posed, piece: &Piece, place: &Place) -> Size {
    if piece.pose.still {
        return Size::ZERO;
    }
    let far = (piece.cut.as_ref().map_or(0.0, reach) + piece.pose.parts) * place.size;
    let ([m, x, y], all) = (p.smear, boxed(place));
    let along = |i: usize| {
        m[i].abs() + x[i].abs() * all.width / 2.0 + y[i].abs() * all.height / 2.0 + 2.0 * far
    };
    Size::new(along(0), along(1))
}

/// How often the shader looks at every pixel of it (`in_space` in image.wgsl).
fn looks(p: &Posed, cut: Option<&Cut>) -> f32 {
    let far = p.smear[0][0].hypot(p.smear[0][1]);
    let costly = matches!(
        cut,
        Some(Cut::Shatter { .. } | Cut::Burn { .. } | Cut::Smoke { .. } | Cut::Bleed { .. })
    );
    if far > 0.9 * p.fine {
        (far / (5.0 * p.fine)).clamp(2.0, if costly { 3.0 } else { 6.0 })
    } else {
        1.0
    }
}

impl Kinetic {
    /// Finds a place for the words of a line, and has their pictures made.
    fn set(&self, st: &Style, shot: &Shot, i: usize, room: Size) -> Set {
        let (mut wide, edges): (Vec<f32>, Vec<Vec<f32>>) = (0..shot.words.len())
            .map(|k| {
                let font = font(k + i, shot.strong == Some(k));
                measured(&spelled(&shot.words[k].text, st), font)
            })
            .unzip();
        // Without animations everything stands still in the middle.
        let form = if fade::still() { forms::Form::Rows } else { shot.plan.form };
        let around = around();
        if let Some(w) = shot.strong.and_then(|k| wide.get_mut(k)) {
            *w += around;
        }
        let mut places =
            forms::compose(form, &wide, &st.way, room, far(room), shot.rtl, shot.strong, i);
        if let Some(p) = shot.strong.and_then(|k| places.get_mut(k)) {
            p.wide -= around * p.size;
        }
        let mut jobs: Vec<Job> =
            (0..places.len()).map(|k| self.job(st, shot, k, &places[k], i)).collect();
        let notes = self.notes(shot, &places);
        let wide = notes.iter().map(|j| measured(&j.text, j.font).0).collect();
        let pics = places.iter().map(|_| None).collect();
        jobs.extend(notes);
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
        Set { shot: i, places, edges, pics, notes: Vec::new(), wide, from: Some(rx) }
    }
    /// What some write next to the words.
    fn notes(&self, shot: &Shot, places: &[Place]) -> Vec<Job> {
        let none = Color::TRANSPARENT;
        let size = places.first().map_or(40.0, |p| p.size) * 0.3 * self.scale;
        let note = |text: String, font| Job {
            text,
            font,
            size: size.clamp(18.0, 90.0),
            inks: [self.inks.hot, none, none],
            down: None,
            ground: Ground::None,
        };
        match face::now() {
            Face::Arcade => ["+10", "+50"].map(|t| note(t.into(), face::PIXEL)).into(),
            Face::Blueprint => {
                let long = shot.strong.map_or(0.0, |i| shot.words[i].to - shot.words[i].from);
                vec![note(format!("{:.2} s", long / 1000.0), face::PLAN)]
            }
            _ => Vec::new(),
        }
    }
    /// What the things in the air are made of.
    fn dust(&self) -> Vec<Color> {
        let c = &self.inks;
        match face::now() {
            Face::Cards => vec![c.plain, c.hot],
            Face::Summit => vec![c.hot, mix(c.plain, c.hot, 0.35)],
            Face::Piano => vec![c.hot, mix(c.plain, c.hot, 0.5)],
            Face::Departures => vec![c.hot, mix(c.plain, c.page, 0.5)],
            Face::Pool => vec![c.plain, mix(c.plain, c.page, 0.4)],
            Face::Gallery => {
                vec![face::hall(c.plain, c.plain, c.hot).light, mix(c.hot, c.plain, 0.5)]
            }
            Face::Mercury => vec![mix(c.plain, c.hot, 0.35), c.hot, mix(c.more[0], c.plain, 0.4)],
            Face::Scrapbook => vec![
                Color::from_rgb8(250, 246, 236),
                c.more[2],
                Color::from_rgb8(222, 198, 160),
                c.hot,
            ],
            Face::Ink => vec![c.hot, mix(c.plain, c.hot, 0.5)],
            Face::Lithic | Face::Dither | Face::Blueprint => {
                vec![mix(c.plain, c.hot, 0.35), c.plain]
            }
            _ => vec![mix(c.plain, c.hot, 0.45), c.hot, c.more[0], c.more[1]],
        }
    }
    /// True where light can shine. On white paper it is a soft shade of colour instead.
    fn dark(&self) -> bool {
        theme::luma(self.inks.page) < 0.4
    }

    /// The camera, with all that happens to it besides flying.
    fn eye(&self, s: &State, st: &Style, b: Rectangle, screen: Rectangle) -> Eye {
        let l = &st.lens;
        let (mut look, mut was) = (s.camera.view(), s.camera.was(SHUTTER * s.open));
        if !fade::still() {
            let flow = crate::ui::viz::flowing();
            let bass = flow.iter().take(4).sum::<f32>() / 4.0;
            let (hit, shake) = self.hit(s, l);
            let zoom = (1.0 + hit) * (1.0 + 0.014 * if self.verse.live { bass } else { 0.0 });
            // It leans into its curves.
            let fast = look.turn.back().turns(s.camera.speed) * (look.zoom / b.width.max(1.0));
            let lean = |v: f32, most: f32| most * (v / 2.4).tanh() * l.bank;
            // And whoever holds it breathes.
            let t = s.time as f32;
            let wave =
                |a: f32, b: f32| ((t * a).sin() + (t * b + 1.3).sin() * 0.6) * 0.006 * l.hand;
            let more = Turn::of(
                lean(fast.y, 0.05) + wave(1.7, 3.1) + shake.y,
                lean(fast.x, 0.05) + wave(1.3, 2.3) + shake.x,
                lean(fast.x, 0.075) + wave(1.1, 1.9),
            );
            for v in [&mut look, &mut was] {
                v.turn = v.turn.then(more);
                v.zoom *= zoom;
            }
        }
        Eye { mid: b.center(), far: far(b.size()), look, was, screen }
    }
    /// The jump forward at a loud word, and how the ground trembles then.
    fn hit(&self, s: &State, l: &style::Lens) -> (f32, Vector) {
        let Some(shot) = s.shots.get(s.seen()) else { return (0.0, Vector::ZERO) };
        let Some(i) = shot.strong else { return (0.0, Vector::ZERO) };
        let t = (s.ms - shot.words[i].from) as f32;
        if !(0.0..1200.0).contains(&t) {
            return (0.0, Vector::ZERO);
        }
        let loud = if shot.again { 1.5 } else { 1.0 };
        let push = l.punch * loud * soft(t / 80.0) * (-t / 330.0).exp();
        let shakes = matches!(face::now(), Face::Comic) || shot.plan.beat == Beat::Shake;
        let k = f32::from(shakes) * 0.011 * loud * soft(t / 30.0) * (-t / 130.0).exp();
        (push, Vector::new((t * 0.071).sin() * k, (t * 0.093).cos() * k))
    }

    fn draw_shot(&self, r: &mut Renderer, a: &Shown, eye: &Eye) {
        let view = eye.screen;
        if a.since(0).0 < 0.0 {
            // Drawn unseen, so the pictures are on the graphics card when they are needed.
            let notes = a.set.notes.iter().map(|n| &n.pic);
            a.set.pics.iter().flatten().chain(notes).for_each(|pic| unseen(r, pic, view));
            return;
        }
        let calm = fade::still();
        r.with_layer(view, |r| {
            if !calm {
                self.behind(r, a, eye);
            }
            self.under(r, a, eye);
        });
        r.with_layer(view, |r| {
            a.set.notes.iter().for_each(|n| unseen(r, &n.pic, view));
            // Behind the words, so that nothing lies on the letters.
            let loud = a.shot.strong.filter(|i| !calm && a.st.air.is_some() && a.sung(*i) >= 0.0);
            if let Some(i) = loud {
                self.draw_sparks(r, a, i, eye);
            }
            self.draw_words(r, a, eye);
        });
        if !calm {
            r.with_layer(view, |r| self.over(r, a, eye));
        }
    }

    fn draw_words(&self, r: &mut Renderer, a: &Shown, eye: &Eye) {
        let (calm, own) = (fade::still(), a.st.way.lead * CALM);
        let bass = crate::ui::viz::flowing().iter().take(5).sum::<f32>() / 5.0;
        let mut all: Vec<(f32, usize, Piece, Posed, Vector)> = Vec::new();
        for i in 0..a.set.places.len() {
            let Some(pic) = &a.set.pics[i] else { continue };
            // What is not drawn at all would have to be loaded again.
            unseen(r, pic, eye.screen);
            let (place, stand) = (&a.set.places[i], a.stand(i));
            let (is, was) = if calm {
                if a.since(i).0 < 0.0 {
                    continue;
                }
                (vec![tricks::whole(REST)], Vec::new())
            } else {
                let early = a.ms - f64::from(SHUTTER * a.open) * 1000.0 * self.verse.pace;
                (a.set.pieces(a.shot, i, a.ms, own), a.set.pieces(a.shot, i, early, own))
            };
            if is.is_empty() {
                continue;
            }
            if !calm {
                self.draw_halo(r, a, i, &is, bass, eye);
            }
            let same = is.len() == was.len();
            for (k, p) in is.into_iter().enumerate() {
                let old = if same { was[k] } else { p };
                let half = (place.wide / 2.0, place.size / 2.0);
                let poses = eye.poses(lies(&stand, place, &p), lies(&stand, place, &old), half);
                let Some((posed, deep)) = poses else { continue };
                // Behind its line a word moves, but not its place.
                let slid = if p.pose.still { p.pose.by - old.pose.by } else { Vector::ZERO };
                all.push((deep, i, p, posed, slid));
            }
        }
        // What is further away is drawn first.
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        // When many letters fly past at once they smear less, or this frame would come too late.
        let work: f32 = all
            .iter()
            .map(|(_, i, piece, p, slid)| {
                let place = &a.set.places[*i];
                let p = moved(*p, &piece.pose, place, a.open, *slid * place.size);
                let [x0, y0, x1, y1] = piece.pose.part;
                let part = boxed(place).size();
                let part = Size::new(part.width * (x1 - x0), part.height * (y1 - y0));
                let part = part.expand(flies(&p, piece, place));
                let seen = p.around((part.width / 2.0, part.height / 2.0));
                let seen = seen.and_then(|b| b.intersection(&eye.screen));
                seen.map_or(0.0, |b| b.area() * looks(&p, piece.cut.as_ref()))
            })
            .sum();
        let most = eye.screen.area() * WORK * (1.0 - 0.5 * a.tired);
        let spare = (most / work.max(1.0)).clamp(0.25, 1.0);
        for (deep, i, piece, posed, slid) in all {
            if let Some(pic) = &a.set.pics[i] {
                let slid = slid * a.set.places[i].size;
                self.draw_piece(r, a, i, pic, piece, posed, slid, deep, spare, eye);
            }
        }
    }

    /// The light around a word.
    fn draw_halo(
        &self,
        r: &mut Renderer,
        a: &Shown,
        i: usize,
        all: &[Piece],
        bass: f32,
        eye: &Eye,
    ) {
        let (Some(pic), place) = (&a.set.pics[i], &a.set.places[i]) else { return };
        let strong = a.shot.strong == Some(i);
        let n = all.len() as f32;
        let sum = |k: fn(&Pose) -> f32| all.iter().map(|p| k(&p.pose)).sum::<f32>() / n;
        let there = |p: &Pose| {
            let hidden = if p.still { (1.0 - p.by.y.abs()).max(0.0) } else { 1.0 };
            p.see * p.halo * hidden * (p.part[2] - p.part[0]).max(0.0)
        };
        let loud = if strong { 1.5 } else { 0.7 } * if a.shot.again { 1.25 } else { 1.0 };
        let sung = a.sung(i);
        // It lights up when it is sung, and then glows on with the music.
        let hit = soft((sung + 60.0) / 120.0) * (-(sung.max(0.0)) / 520.0).exp();
        let k = a.st.glow
            * loud
            * (0.62 + 1.1 * hit + 0.55 * bass)
            * if self.dark() { 1.0 } else { 0.5 };
        let see = (sum(there) * k).min(0.95) * (1.0 - a.tired);
        if see < 0.01 {
            return;
        }
        let pose = if n < 1.5 {
            Pose { still: false, ..all[0].pose }
        } else {
            let by = all.iter().fold(Vector::ZERO, |v, p| v + p.pose.by) * (1.0 / n);
            Pose { by, deep: sum(|p| p.deep), ..REST }
        };
        let grow = pose.grow * (1.05 + 0.05 * bass);
        let piece = tricks::whole(Pose { grow, ..pose });
        let flat = lies(&a.stand(i), place, &piece);
        let half = (place.wide / 2.0, place.size / 2.0);
        let Some((mut p, deep)) = eye.poses(flat, flat, half) else { return };
        let c = &self.inks;
        let ink = if strong { c.hot } else { mix(c.plain, c.hot, 0.55) };
        // On light paper only a colour looks like light. Anything near black would be a smudge.
        let ink = match self.dark() {
            true => mix(ink, Color::WHITE, 0.12 + 0.4 * hit),
            false => mix(c.hot, c.page, 0.3 + 0.7 * (1.0 - theme::luma(c.hot) * 5.0).max(0.0)),
        };
        p.tint = [ink.r, ink.g, ink.b, 1.0];
        // It is so soft that nobody would see it smear.
        (p.smear, p.fine) = ([[0.0; 2]; 3], 1.0);
        let area = boxed(place);
        put(r, &pic.halo, area, area, p, see * close(deep, eye), None);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_piece(
        &self,
        r: &mut Renderer,
        a: &Shown,
        i: usize,
        pic: &Pic,
        piece: Piece,
        mut p: Posed,
        slid: Vector,
        deep: f32,
        spare: f32,
        eye: &Eye,
    ) {
        let Piece { pose, mut cut, .. } = piece;
        let (place, size) = (&a.set.places[i], a.set.places[i].size);
        // On a path the words that were sung stand between us and the next one.
        let past = if a.shot.plan.form.follows() {
            soft((deep * eye.look.zoom - 0.42) / 0.3)
        } else {
            // And a line that leaves makes way when the camera flies through it.
            1.0 - soft(a.out * 3.0) * (1.0 - soft((deep * eye.look.zoom - 0.3) / 0.45))
        };
        let see = pose.see * close(deep, eye) * past * clears(&p, place, a.foot);
        if see <= 0.004 || pose.part[2] <= pose.part[0] || pose.part[3] <= pose.part[1] {
            return;
        }
        let all = boxed(place);
        let mut at = all;
        let [x0, y0, mut x1, y1] = pose.part;
        if x1 < 1.0 && face::now() == Face::Ink && cut.is_none() {
            // A brush does not end in a straight line: the ink gets thinner to its front.
            let half = place.wide / size / 2.0 + ROOM;
            cut = Some(Cut::Wipe { angle: 0.0, to: half * (2.0 * x1 - 1.0), soft: 0.8 });
            x1 = 1.0;
        }
        let mut shown = Rectangle {
            x: all.x + all.width * x0,
            y: all.y + all.height * y0,
            width: all.width * (x1 - x0),
            height: all.height * (y1 - y0),
        };
        if pose.still {
            // Behind its line the word is hidden closer to the letters than its picture goes.
            at = at + pose.by * size;
            shown = shown.shrink([size * ROOM * 0.45, 0.0]);
            if let Some(Cut::Band { angle, from, to }) = cut {
                let off = pose.by.y * angle.sin();
                cut = Some(Cut::Band { angle, from: from + off, to: to + off });
            }
        }
        let spare = spare * (1.0 - 0.65 * a.tired);
        p = moved(p, &pose, place, a.open, slid);
        p.smear = p.smear.map(|v| v.map(|v| v * spare));
        let c = &self.inks;
        let light = if self.dark() { mix(c.hot, Color::WHITE, 0.72) } else { c.hot };
        p.tint = [light.r, light.g, light.b, (pose.flash * 0.9).clamp(0.0, 1.0)];
        p.gleam = [pose.gleam.0 * all.width / 2.0, pose.gleam.1 * 0.85, size * 0.34];
        p.parts = pose.parts * size;
        if !pose.still {
            // Room for what flies out of it, and for how far it smears.
            let more = flies(&p, &Piece { cut, ..piece }, place);
            shown = shown.expand([more.height / 2.0, more.width / 2.0]);
        }
        let corners = cut.map(|c| c.corners(size, shown.height / 2.0));
        // Far before or behind what is looked at, nothing is sharp.
        let off = ((deep * eye.look.zoom).max(0.05).ln().abs() - 0.42) / 0.9;
        let ghost = pose.ghost.max(soft(off));
        // The blurred one has pixels five times as large.
        let soft_one = Posed { fine: 1.6, ..p };
        put(r, &pic.ghost, at, shown, soft_one, see * soft(ghost * 1.4), corners);
        put(r, &pic.sharp, at, shown, p, see * soft((1.0 - ghost) * 1.4), corners);
    }
    /// Light behind the line, and the strong word again, huge and faint.
    fn behind(&self, r: &mut Renderer, a: &Shown, eye: &Eye) {
        let c = &self.inks;
        let see = 1.0 - soft(a.out * 1.2);
        let (room, far) = (a.room, eye.far);
        let since = a.since(0).0;
        if matches!(face::now(), Face::Cinema | Face::Deco | Face::Lithic)
            && self.dark()
            && !self.film
        {
            // It swings slowly while the line is there.
            let k = soft(since / 1400.0) * see;
            let swing = 0.16 * chance(a.set.shot) + 0.1 * (since / 2600.0).sin();
            let size = Size::new(room.width * 1.5, room.height * 2.6);
            let lean = if face::now() == Face::Deco { -0.2 } else { 0.06 };
            let ink = alpha(mix(c.hot, Color::WHITE, 0.35), 0.2);
            lay(r, eye, &a.line, v3(0.0, -room.height * 0.35, far * 0.22), size, |r, area| {
                scene(Kind::Shaft, &[k, lean, swing, 0.17], &[ink]).paint(r, area);
            });
        }
        let Some(i) = a.shot.strong else { return };
        let (place, sung) = (&a.set.places[i], a.sung(i));
        let echo = a.st.echo * soft(sung / 700.0) * see;
        if let (Some(pic), true) = (&a.set.pics[i], echo > 0.004) {
            // It stands far behind, so it moves less than the words when the camera does.
            let k = 3.6 + 0.00016 * sung.clamp(0.0, 6000.0);
            let mut base = a.stand(i);
            base.at = base.place(v3(-place.mid.x * 0.4, -place.mid.y * 0.4, far * 0.62));
            let flat = Flat::new(base).wide(k, k);
            if let Some((mut p, _)) = eye.poses(flat, flat, (place.wide / 2.0, place.size / 2.0)) {
                (p.smear, p.fine) = ([[0.0; 2]; 3], 1.0);
                put(r, &pic.ghost, boxed(place), boxed(place), p, echo, None);
            }
        }
        if a.shot.plan.beat == Beat::Rays || (a.shot.again && a.st.glow > 0.35) {
            let k = soft((sung + 40.0) / 110.0) * (-(sung.max(0.0)) / 620.0).exp() * see;
            if k > 0.01 && sung > -40.0 {
                let d = place.wide.max(place.size * 2.2) * (1.9 + 0.5 * lands(sung / 900.0));
                let ink = if self.dark() { mix(c.hot, Color::WHITE, 0.3) } else { c.hot };
                let ink = alpha(ink, if self.dark() { 0.85 } else { 0.5 });
                let p = [k, a.set.shot as f32 * 1.7, sung * 0.00004, 17.0];
                let mid = v3(0.0, 0.0, place.size * 0.4);
                lay(r, eye, &a.stand(i), mid, Size::new(d, d * 0.8), |r, area| {
                    scene(Kind::Shine, &p, &[ink]).paint(r, area);
                });
            }
        }
    }

    /// What is behind the words.
    fn under(&self, r: &mut Renderer, a: &Shown, eye: &Eye) {
        let (c, calm) = (&self.inks, fade::still());
        let see = 1.0 - soft(a.out * 1.3);
        if see < 0.01 {
            return;
        }
        let (set, shot, room) = (a.set, a.shot, a.room);
        let flat = calm || shot.plan.form.flat();
        let line = &a.line;
        // How long the line has been there, from 0 on.
        let since = if calm { 1e6 } else { a.since(0).0 };
        // The strong word: where it stands, how large it is, and since when it is on its way.
        let strong = shot.strong.filter(|i| a.since(*i).0 >= 0.0).map(|i| {
            let p = &set.places[i];
            (i, a.stand(i), p.wide, p.size, if calm { 1e6 } else { a.since(i).0 })
        });
        if let (Some(s), false) = (strong, calm) {
            self.draw_beat(r, a, s.0, see, eye);
        }
        let middle = |x: f32, y: f32, w: f32, h: f32| Rectangle {
            x: x - w / 2.0,
            y: y - h / 2.0,
            width: w,
            height: h,
        };
        match (face::now(), strong) {
            (Face::Comic, Some((_, base, wide, size, since))) => {
                let k = springs((since - 120.0) / 620.0) * (1.0 - 0.5 * soft(a.out));
                let (w, h) = ((wide * 1.56 + size) * k, size * 2.04 * k);
                let area = Size::new(w.min(room.width * 1.04), h.min(room.height * 1.02));
                let ink = alpha(Color::from_rgb8(18, 16, 20), see);
                let fill = alpha(c.hot, see);
                lay(r, eye, &base, v3(0.0, 0.0, size * 0.1), area, |r, area| {
                    scene(Kind::Burst, &[15.0, 0.7, size * 0.06], &[fill, ink]).paint(r, area);
                });
            }
            (Face::Ink, Some((_, base, wide, size, since))) => {
                let done = soft((since - 260.0) / 760.0);
                if done > 0.02 {
                    let p = [done, size * 0.15, set.shot as f32 % 23.0];
                    let area = Size::new(wide + size * 0.24, size * 0.42);
                    lay(r, eye, &base, v3(0.0, size * 0.43, 0.0), area, |r, area| {
                        let ink = alpha(c.hot, 0.8 * see);
                        scene(Kind::Stroke, &p, &[ink]).paint(r, area);
                    });
                }
            }
            (Face::Glass, Some((_, base, wide, size, since))) => {
                let k = lands(since / 1100.0);
                let area = middle(0.0, 0.0, wide + size * 0.6 * k, size * 1.2);
                let edge = Some((1.4, alpha(Color::WHITE, 0.34 * see * k)));
                slab(r, eye, &base, area, size * 0.42, alpha(Color::WHITE, 0.12 * see * k), edge);
            }
            (Face::Material, _) => {
                let k =
                    if calm { 1.0 } else { springs(since / 1400.0) } * (1.0 - 0.2 * soft(a.out));
                let d = room.height * 1.08 * k;
                let ink = alpha(c.hot, 0.13 * see);
                let live = self.verse.live && !calm;
                lay(r, eye, line, v3(0.0, 0.0, eye.far * 0.12), Size::new(d, d), |r, area| {
                    scene(Kind::Cookie, &[12.0, 0.03], &[ink]).live(live).paint(r, area);
                });
            }
            (Face::Metro, _) => self.draw_lines(r, a, see, eye),
            (Face::Magazine, _) if flat => {
                // A rule below every row but the last.
                let last = set.places.last().map_or(0, |p| p.row);
                for (row, from, to) in rows_of(set, shot).into_iter().filter(|q| q.0 < last) {
                    let Some(p) = set.places.iter().find(|p| p.row == row) else { continue };
                    let done = ((a.ms - from) / (to - from).max(400.0)) as f32;
                    let done = soft(if calm { f32::from(done >= 0.0) } else { done });
                    if done > 0.0 {
                        let area = Rectangle {
                            x: -room.width / 2.0,
                            y: p.mid.y + p.size * a.st.way.leading / 2.0,
                            width: room.width * done,
                            height: 1.5,
                        };
                        slab(r, eye, line, area, 0.0, alpha(c.plain, 0.45 * see), None);
                    }
                }
            }
            (Face::Cosmos, _) if set.places.len() > 1 => {
                // Every word hangs on a star, and a line runs from one to the next.
                let up = |i: usize| a.stand(i).place(v3(0.0, -set.places[i].size * 0.62, 0.0));
                let spots: Option<Vec<Point>> =
                    (0..set.places.len()).map(|i| eye.sees(up(i)).map(|p| p.0)).collect();
                let Some(mut stars) = spots else { return };
                // Only as large as it has to be, this is one of the expensive ones.
                let all = stars.iter().map(|p| Rectangle::new(*p, Size::ZERO));
                let all = all.reduce(|a, b| a.union(&b)).unwrap_or(eye.screen).expand(70.0);
                let Some(area) = all.intersection(&eye.screen) else { return };
                stars.iter_mut().for_each(|p| *p -= Vector::new(area.x, area.y));
                let n = shot.words.iter().rposition(|w| w.from <= a.ms);
                let done = n.map_or(-1.0, |i| {
                    let w = &shot.words[i];
                    let next = shot.words.get(i + 1).map_or(w.to, |n| n.from);
                    i as f32 + ((a.ms - w.from) / (next - w.from).max(1.0)).min(1.0) as f32
                });
                let done = if calm { n.map_or(-1.0, |i| i as f32) } else { done };
                let size = set.places[0].size;
                let p = [done, (size * 0.1).clamp(5.0, 15.0), 1.2, 1.0, 1.0, 0.0, 0.0];
                let inks = [alpha(c.hot, 0.5 * see), alpha(c.plain, 0.9 * see)];
                figure(&stars, p, inks).paint(r, area);
            }
            (Face::Summit, Some((_, base, wide, size, since))) => {
                // The strong word stands on a ridge, and a flag is planted at its end.
                let k = lands(since / 420.0);
                if k <= 0.01 {
                    return;
                }
                let g = face::alp(c.page, c.plain, c.hot);
                let area = Size::new(wide + size * 0.7, size * 0.34);
                let inks = [alpha(g.red, 0.95 * see), Color::TRANSPARENT];
                let p = [k, 0.37, area.height * 0.55];
                lay(r, eye, &base, v3(0.0, size * 0.56, size * 0.02), area, |r, area| {
                    scene(Kind::Crest, &p, &inks).paint(r, area);
                });
                let out = lands((since - 180.0) / 420.0);
                if out > 0.01 {
                    let t = if calm { 0.4 } else { since / 1000.0 };
                    let area = Size::new(size * 0.34, size * 0.5);
                    let at = v3(wide * 0.5 + size * 0.19, -size * 0.14, size * 0.04);
                    let inks = [alpha(g.red, see), alpha(g.cloth, see), alpha(g.snow, 0.0)];
                    lay(r, eye, &base, at, area, |r, area| {
                        scene(Kind::Pennant, &[2.0, out, t], &inks).paint(r, area);
                    });
                }
            }
            (Face::Piano, Some((_, base, wide, size, since))) => {
                // Three strings below the strong word, and it has struck them.
                let k = lands(since / 260.0);
                if k <= 0.01 {
                    return;
                }
                let g = face::grand(c.page, c.plain, c.hot);
                let t = if calm { 9.0 } else { (since / 1000.0).max(0.0) };
                for i in 0..3 {
                    let i = i as f32;
                    let area =
                        Size::new((wide + size * (0.5 - 0.12 * i)) * (0.4 + 0.6 * k), size * 0.24);
                    let p = [1.0, t + 0.02 * i, 0.0, 1.0];
                    let inks = [alpha(g.brass, (0.95 - 0.26 * i) * k * see), Color::TRANSPARENT];
                    let down = v3(0.0, size * (0.5 + 0.085 * i), size * 0.02);
                    lay(r, eye, &base, down, area, |r, area| {
                        scene(Kind::Swing, &p, &inks).paint(r, area);
                    });
                }
            }
            (Face::Departures, Some((_, base, wide, size, since))) => {
                // The strong word stands on a flap of its own.
                let k = if calm { 1.0 } else { lands((since + 60.0) / 300.0) };
                if k <= 0.01 {
                    return;
                }
                let g = face::airport(c.page, c.plain, c.hot);
                let (w, h) = (wide + size * 0.36, size * 1.06);
                let area = Size::new(w, h);
                let p = [1.0, 1.0, w, h, 0.0, 0.0, size * 0.06];
                let inks = [g.upper, g.lower, g.gap].map(|c| alpha(c, 0.94 * k * see));
                lay(r, eye, &base, v3(0.0, 0.0, size * 0.06), area, |r, area| {
                    scene(Kind::Rack, &p, &inks).paint(r, area);
                });
            }
            (Face::Pool, Some((_, base, wide, size, since))) => {
                // Rings run away from the strong word, as from anything that floats.
                if calm {
                    return;
                }
                let k = lands((since - 120.0) / 700.0);
                if k <= 0.01 {
                    return;
                }
                let room = size * 1.1;
                let area = Size::new(wide + size * 0.2 + room * 2.0, size * 0.96 + room * 2.0);
                let gone = 1.0 - 0.6 * lands((since - 900.0) / 2600.0);
                let foam = alpha(c.plain, 0.5 * k * gone * see);
                let inks = [foam, alpha(c.dark, 0.34 * k * gone * see)];
                let loud = crate::ui::viz::flowing().iter().take(6).sum::<f32>() / 6.0;
                lay(r, eye, &base, v3(0.0, size * 0.03, size * 0.05), area, |r, area| {
                    scene(Kind::Around, &[room, since / 1000.0, loud, 0.0], &inks).paint(r, area);
                });
            }
            (Face::Gallery, Some((_, base, wide, size, since))) => {
                // The strong word is a picture: it gets a frame, and light from a lamp.
                let k = if calm { 1.0 } else { ((since - 240.0) / 1000.0).clamp(0.0, 1.0) };
                if k <= 0.01 {
                    return;
                }
                let light = face::hall(c.plain, c.plain, c.hot).light;
                let area = Size::new(wide + size * 2.6, size * 3.0);
                let on = face::flicker(k);
                lay(r, eye, &base, v3(0.0, -size * 0.1, size * 0.5), area, |r, area| {
                    scene(Kind::Pool, &[on, 1.0], &[alpha(light, 0.3 * see)]).paint(r, area);
                });
                let thick = (size * 0.05).clamp(2.5, 12.0);
                let room = thick * 2.0;
                let area = Size::new(wide + size * 0.72 + room * 2.0, size * 1.42 + room * 2.0);
                let inks = [alpha(c.hot, see), alpha(Color::BLACK, 0.3 * see)];
                lay(r, eye, &base, v3(0.0, size * 0.03, size * 0.06), area, |r, area| {
                    scene(Kind::Bound, &[room, thick, k], &inks).paint(r, area);
                });
            }
            (Face::Mercury, Some((_, base, wide, size, since))) => {
                // The strong word stands on a stream that has just run in.
                let k = if calm { 1.0 } else { lands((since - 260.0) / 900.0) };
                if k <= 0.01 {
                    return;
                }
                let big = (size * 0.09).clamp(5.0, 20.0);
                let live = self.verse.live && !calm;
                let area = Size::new(wide + big * 4.0, big * 4.0);
                let (from, long) = (big * 1.5, wide + big);
                let p = [from + long * k, 0.0, -1.0, big, from, f32::from(live), 0.0, big * 0.26];
                let [dark, bright] = face::metal(c.hot).map(|c| alpha(c, see));
                let below = alpha(Color::BLACK, 0.2 * see);
                lay(r, eye, &base, v3(0.0, size * 0.43, 0.0), area, |r, area| {
                    let s = scene(Kind::Stream, &p, &[dark, bright, below]);
                    s.live(live).paint(r, area);
                });
            }
            (Face::Dither, Some((_, base, wide, size, since))) => {
                // Light falls on the wall behind the strong word, in dots.
                let k = if calm { 1.0 } else { lands((since - 260.0) / 1100.0) };
                let glow = if self.verse.live && !calm {
                    0.12 * crate::ui::viz::flowing().iter().take(6).sum::<f32>() / 6.0
                } else {
                    0.0
                };
                let p = [5.0, (0.5 + glow) * k, -0.02, 4.0, 0.8];
                let area = Size::new(wide + size * 3.0, size * 2.5);
                lay(r, eye, &base, v3(0.0, 0.0, size * 0.6), area, |r, area| {
                    scene(Kind::Shade, &p, &[alpha(c.hot, 0.3 * see)]).paint(r, area);
                });
            }
            (Face::Blueprint, _) => {
                // The lines that letters are written between, and the length of the strong word.
                let rows = if flat { set.places.last().map_or(0, |p| p.row) + 1 } else { 0 };
                for row in 0..rows {
                    let Some(p) = set.places.iter().find(|p| p.row == row) else { continue };
                    let k = if calm { 1.0 } else { lands((since - 90.0 * row as f32) / 900.0) };
                    for (y, seen) in [(-0.355, 0.3), (0.355, 0.5)] {
                        let area = Rectangle {
                            x: -room.width / 2.0,
                            y: p.mid.y + p.size * y,
                            width: room.width * k,
                            height: 1.0,
                        };
                        slab(r, eye, line, area, 0.0, alpha(c.plain, seen * see), None);
                    }
                }
                let Some((_, base, wide, size, since)) = strong else { return };
                let k = lands((since - 330.0) / 700.0);
                let Some(note) = set.notes.first() else { return };
                let tall = (size * 0.15).clamp(12.0, 30.0);
                let gap = note.wide * tall / 2.0 + tall * 0.5;
                if k <= 0.0 || wide < 2.0 * gap + 26.0 {
                    return;
                }
                let at = v3(0.0, size * 0.55, 0.0);
                lay(r, eye, &base, at, Size::new(wide, 24.0), |r, area| {
                    scene(Kind::Dim, &[gap, k], &[alpha(c.hot, see)]).paint(r, area);
                });
                write(r, eye, &base, at, note, tall, see * soft((k - 0.6) / 0.4));
            }
            (Face::Cards, _) => {
                // A large suit lies behind the line, and is turned over when the next one comes.
                let turned = if calm { 1.0 } else { lands(since / 1000.0) } * (1.0 - soft(a.out));
                let d = room.height * 1.05;
                let n = set.shot % 4;
                let ink = if n % 2 == 1 { c.hot } else { c.plain };
                let p = [n as f32, 0.0, 1.0 - turned];
                lay(r, eye, line, v3(0.0, 0.0, eye.far * 0.14), Size::new(d, d), |r, area| {
                    scene(Kind::Suit, &p, &[alpha(ink, 0.1 * see)]).paint(r, area);
                });
            }
            (Face::Prix, _) if flat => {
                // The road runs below the words, and the car is where the voice is.
                let (from, to) = (shot.from(), shot.words.last().map_or(a.ms, |w| w.to));
                let done = ((a.ms - from) / (to - from).max(400.0)).clamp(0.0, 1.0) as f32;
                let foot = set.places.iter().map(|p| p.mid.y + p.size * a.st.way.leading / 2.0);
                let foot = foot.fold(f32::MIN, f32::max);
                let tall = (room.height * 0.075).clamp(20.0, 60.0);
                let y = (foot + tall * 1.2).min(room.height / 2.0 + tall * 0.1);
                let k = if calm { 1.0 } else { lands(since / 900.0) };
                let wide = room.width * k;
                if wide < 60.0 {
                    return;
                }
                let at = v3((wide - room.width) / 2.0, y, 0.0);
                // While the camera is close it would run through the name of the song.
                let low = eye.sees(line.place(v3(0.0, y + tall / 2.0, 0.0))).map_or(1e6, |p| p.0.y);
                let see = see * (1.0 - soft((low - a.foot + 4.0) / 30.0));
                let h = tall * 0.4;
                if see < 0.01 {
                    return;
                }
                let p = [done, 0.0, -see, 0.0, h, h * 1.6, h, 1.0];
                let road = alpha(mix(c.page, c.plain, 0.24), 0.8);
                let kerb = alpha(mix(c.hot, Color::from_rgb8(214, 32, 47), 0.5), 0.8);
                let helmet = Color::from_rgb8(255, 210, 63);
                let (driven, mark) = (alpha(c.hot, 0.85), alpha(c.plain, 0.5));
                let inks = [Color::WHITE, c.hot, c.dark, helmet, driven, road, mark, kerb];
                lay(r, eye, line, at, Size::new(wide, tall), |r, area| {
                    scene(Kind::Straight, &p, &inks).paint(r, area);
                });
            }
            (Face::Chrono, _) => {
                // The ring of a watch. Its marks light up as the line is sung.
                let (from, to) = (shot.from(), shot.words.last().map_or(a.ms, |w| w.to));
                let done = ((a.ms - from) / (to - from).max(400.0)).clamp(-0.01, 1.0) as f32;
                let k = if calm { 1.0 } else { 0.9 + 0.1 * lands(since / 1200.0) };
                let d = room.height * 1.6 * k;
                let p = [(done * 60.0).floor() / 60.0, 60.0, 5.0, 1.0 - k, 1.0];
                let inks = [alpha(c.plain, 0.26 * see), alpha(c.hot, 0.8 * see)];
                lay(r, eye, line, v3(0.0, 0.0, eye.far * 0.12), Size::new(d, d), |r, area| {
                    scene(Kind::Tally, &p, &inks).paint(r, area);
                });
            }
            (Face::Desktop, Some((_, base, wide, size, since))) => {
                // The trail a window leaves when the computer is too slow for it.
                let k = soft((since - 200.0) / 520.0) * (1.0 - soft((since - 1300.0) / 1000.0));
                let k = if calm { 0.0 } else { k };
                for i in (1..5).rev().filter(|_| k > 0.02) {
                    let far = size * 0.13 * i as f32 * k;
                    let area = middle(-far, size * -0.03 - far, wide + size * 0.44, size * 1.54);
                    let seen = see * (0.62 - 0.12 * i as f32);
                    let mut base = base;
                    base.at = base.place(v3(0.0, 0.0, size * 0.3 * i as f32 * k));
                    let edge = Some((2.0, alpha(Color::WHITE, seen)));
                    slab(r, eye, &base, area, 0.0, alpha(c.page, 0.7 * seen), edge);
                }
            }
            (Face::Deco, _) if flat => {
                let all = set.all();
                let k = if calm { 1.0 } else { lands(since / 1400.0) };
                let wide = (room.width * 0.62).min(900.0);
                let ink = alpha(c.hot, 0.9 * see);
                for y in [all.y - 20.0, all.y + all.height + 20.0] {
                    lay(r, eye, line, v3(0.0, y, 0.0), Size::new(wide, 28.0), |r, area| {
                        scene(Kind::Ornament, &[k, 1.0], &[ink]).paint(r, area);
                    });
                }
            }
            _ => {}
        }
    }

    /// Rings that spread from the strong word into the depth, or a line below it.
    fn draw_beat(&self, r: &mut Renderer, a: &Shown, i: usize, see: f32, eye: &Eye) {
        let (c, place, ms) = (self.inks.hot, &a.set.places[i], a.sung(i));
        let (wide, size, base) = (place.wide, place.size, a.stand(i));
        match a.shot.plan.beat {
            Beat::Ring if (0.0..BEAT).contains(&ms) => {
                for (k, late) in [0.0, 110.0, 220.0].into_iter().enumerate() {
                    let t = ((ms - late) / (BEAT - 220.0)).clamp(0.0, 1.0);
                    let d = wide.max(size) * (0.8 + 1.3 * lands(t));
                    let thick = size * 0.05 * (1.0 - t) + 0.8;
                    let ink = alpha(c, 0.6 * see * soft(t / 0.06) * (1.0 - soft(t)));
                    if ink.a > 0.01 {
                        // The light around it needs room as well.
                        let soft = size * 0.1;
                        let area = Size::new(d + 2.0 * soft, d + 2.0 * soft);
                        let z = size * (0.3 + 0.8 * k as f32 * t);
                        lay(r, eye, &base, v3(0.0, 0.0, z), area, |r, area| {
                            scene(Kind::Hoop, &[thick, soft], &[ink]).paint(r, area);
                        });
                    }
                }
            }
            Beat::Line => {
                let k = lands(ms / 620.0);
                let area = Rectangle {
                    x: -wide / 2.0,
                    y: size * 0.51,
                    width: wide * k,
                    height: size * 0.06,
                };
                if k > 0.0 {
                    slab(r, eye, &base, area, 0.0, alpha(c, 0.9 * see), None);
                }
            }
            _ => {}
        }
    }

    /// Below the words runs the line of a train, from one to the next, with a station for each. It
    /// goes around corners and into the depth where they do.
    fn draw_lines(&self, r: &mut Renderer, a: &Shown, see: f32, eye: &Eye) {
        let (c, places) = (&self.inks, &a.set.places);
        let sung = |i: usize| a.ms >= a.shot.words[i].from;
        let side = if a.shot.rtl { 0.5 } else { -0.5 };
        let foot = |i: usize, k: f32| {
            let p = &places[i];
            a.stand(i).place(v3(p.wide * k, p.size * 0.64, 0.0))
        };
        for i in (0..places.len()).filter(|i| sung(*i)) {
            let (p, w) = (&places[i], &a.shot.words[i]);
            let ink = alpha(c.more[(a.set.shot + p.row) % 3], see);
            let until = a.shot.words.get(i + 1).map_or(w.to, |n| n.from).max(w.from + 1.0);
            let done = ((a.ms - w.from) / (until - w.from)).min(1.0) as f32;
            let on = places.get(i + 1).is_some_and(|n| n.row == p.row);
            let from = foot(i, side);
            let to = if on { foot(i + 1, side) } else { foot(i, -side) };
            let way = (to - from) * done;
            let (long, thick) = (way.long(), (p.size * 0.075).max(5.0));
            if long < 3.0 {
                continue;
            }
            let down = a.stand(i).turn.turns(v3(0.0, a.line.size, 0.0));
            let flat = Flat { at: from + way * 0.5, right: way * (1.0 / long), down };
            let size = Size::new(long + 2.0, thick + 2.0);
            if let Some((p, _)) = eye.poses(flat, flat, (size.width / 2.0, size.height / 2.0)) {
                posed(p, || {
                    scene(Kind::Slab, &[0.0], &[ink]).paint(r, Rectangle::with_size(size));
                });
            }
        }
        for i in (0..places.len()).filter(|i| sung(*i)) {
            let p = &places[i];
            // It jumps up when the train is there.
            let k = if fade::still() { 1.0 } else { springs(a.sung(i) / 520.0) };
            let d = (p.size * 0.075).max(5.0) * 2.3 * k;
            if d < 3.0 {
                continue;
            }
            let area = Rectangle {
                x: p.wide * side - d / 2.0,
                y: p.size * 0.64 - d / 2.0,
                width: d,
                height: d,
            };
            let line = Some((d * 0.2, alpha(c.plain, see)));
            slab(r, eye, &a.stand(i), area, d / 2.0, alpha(c.page, see), line);
        }
    }

    /// What is in front of the words.
    fn over(&self, r: &mut Renderer, a: &Shown, eye: &Eye) {
        let (c, set, shot) = (&self.inks, a.set, a.shot);
        if shot.plan.goes == Trick::Slash && a.out > 0.0 {
            // What cuts the line in two.
            let all = set.all();
            let long = all.expand([all.width * 0.12, all.width * 0.12]);
            let tilt = set.line(shot.plan.seed).0.tan() * long.width / long.height;
            let (mid, out) = (long.center(), a.out);
            lay(r, eye, &a.line, v3(mid.x, mid.y, -4.0), long.size(), |r, area| {
                crate::widgets::flourish::blade(r, area, out, tilt, [c.plain, c.hot]);
            });
        }
        match face::now() {
            // Chips of stone fall where a word is cut.
            Face::Lithic => {
                for (i, p) in
                    set.places.iter().enumerate().filter(|(i, _)| a.shot.trick(*i) == Trick::Own)
                {
                    let since = a.since(i).0 / CALM as f32;
                    for k in 0..9 {
                        let n = set.shot * 97 + i * 11 + k;
                        let t = (since - k as f32 * 46.0) / 640.0;
                        if !(0.0..1.0).contains(&t) {
                            continue;
                        }
                        let x = p.wide * (soft(k as f32 * 46.0 / 430.0) - 0.5);
                        let fall = -0.25 * t + 1.1 * t * t;
                        let at = v3(
                            x + chance(n) * p.size * 0.5 * t,
                            p.size * (0.05 + chance(n + 50) * 0.2 + fall),
                            -p.size * (0.3 + 0.5 * chance(n + 3)) * t,
                        );
                        let d = (p.size * (0.035 + 0.018 * chance(n + 9))).max(2.0);
                        let ink = alpha(mix(c.plain, c.hot, 0.35), 0.8 * (1.0 - t));
                        let turn = Turn::of(t * 5.0, t * 3.0 * chance(n + 4), t * 4.0);
                        speck(r, eye, &a.stand(i), at, turn, (d, d), Sprite::Square, ink);
                    }
                }
            }
            Face::Arcade => {
                for (i, p) in set.places.iter().enumerate() {
                    let t = a.sung(i) / 760.0;
                    let strong = shot.strong == Some(i);
                    let Some(note) = set.notes.get(usize::from(strong)) else { continue };
                    if (0.0..1.0).contains(&t) {
                        let tall = p.size * if strong { 0.34 } else { 0.24 };
                        let y = -p.size * 0.5 - tall * 1.6 * (1.0 - (1.0 - t).powi(2));
                        let at = v3(0.0, y, -p.size * 0.4 * t);
                        write(r, eye, &a.stand(i), at, note, tall, 1.0 - t * t);
                    }
                }
            }
            Face::Scrapbook => {
                let Some(i) = shot.strong.filter(|_| a.out <= 0.0) else { return };
                let p = &set.places[i];
                let since = a.sung(i) - 160.0;
                if since < 0.0 {
                    return;
                }
                let k = 1.0 + 0.5 * (1.0 - lands(since / 300.0));
                let (wide, tall) = ((p.size * 0.8).min(p.wide * 0.6), p.size * 0.2);
                let inks = [alpha(c.more[3], soft(since / 90.0)), alpha(Color::BLACK, 0.25)];
                let turn = chance(set.shot) * 0.08;
                let size = [turn, set.shot as f32 % 13.0, wide * k, tall * k];
                let area = Size::new(wide * 2.0, wide * 2.0);
                let at = v3(0.0, -p.size * 0.58, -2.0);
                lay(r, eye, &a.stand(i), at, area, |r, area| {
                    scene(Kind::Tape, &size, &inks).paint(r, area);
                });
            }
            _ => {}
        }
    }

    /// Bits fly out of the strong word when it is sung.
    fn draw_sparks(&self, r: &mut Renderer, a: &Shown, i: usize, eye: &Eye) {
        let (Some(air), p) = (&a.st.air, &a.set.places[i]) else { return };
        let t = a.sung(i) / 1300.0;
        if t >= 1.0 {
            return;
        }
        let inks = self.dust();
        let many = if a.shot.again { 26 } else { 16 };
        let base = a.stand(i);
        let size = p.size.min(a.room.height * 0.2);
        for k in 0..many {
            let n = a.set.shot * 131 + k * 17;
            let side = chance(n) + 0.2 * chance(n + 1);
            // Quickly out, and then the air slows them down while they fall.
            let far = 1.0 - (-4.2 * t).exp();
            let up = -0.9 * (0.55 + 0.45 * chance(n + 2));
            let at = v3(
                side * (p.wide * 0.5 + p.size * 0.9 * far),
                p.size * (chance(n + 3) * 0.3 + up * far + 0.75 * t * t),
                p.size * chance(n + 4) * 2.2 * far,
            );
            let kind = air.sprites[k % air.sprites.len()];
            let d = size * (0.045 + 0.02 * chance(n + 5)) * (1.0 - 0.6 * t);
            let half = match kind {
                Sprite::Star | Sprite::Suit(_) | Sprite::Petal => (d * 1.8, d * 1.8),
                Sprite::Disc | Sprite::Ring => (d * 1.3, d * 1.3),
                Sprite::Streak => (d * 4.0, d * 4.0),
                Sprite::Sheet => (d * 1.6, d * 1.6),
                Sprite::Soft => (d * 1.5, d * 1.5),
                _ => (d, d),
            };
            let turn = if matches!(kind, Sprite::Petal | Sprite::Sheet | Sprite::Suit(_)) {
                Turn::of(t * 6.0 * chance(n + 6), t * 5.0, t * 4.0 * chance(n + 7))
            } else {
                Turn::NONE
            };
            let ink = alpha(inks[k % inks.len()], soft(t / 0.05) * (1.0 - soft((t - 0.45) / 0.55)));
            speck(r, eye, &base, at, turn, half, kind, ink);
        }
    }
}

/// A small thing in the room, its place counted from the middle of `base`.
#[allow(clippy::too_many_arguments)]
fn speck(
    r: &mut Renderer,
    eye: &Eye,
    base: &Stand,
    at: V3,
    turn: Turn,
    half: (f32, f32),
    kind: Sprite,
    ink: Color,
) {
    let flat = Flat::new(Stand::new(base.place(at), base.turn.then(turn), base.size));
    let Some((mut p, deep)) = eye.poses(flat, flat, half).filter(|_| ink.a > 0.01) else { return };
    p.tint = [ink.r, ink.g, ink.b, if kind == Sprite::Drop { 0.3 } else { 1.0 }];
    let area = Rectangle { x: -half.0, y: -half.1, width: half.0 * 2.0, height: half.1 * 2.0 };
    let see = (ink.a * close(deep, eye)).min(1.0);
    posed(p, || r.draw_image(Image::new(sprite(kind)).opacity(see), area, area.expand(1.0)));
}
/// A note, `tall` high.
fn write(r: &mut Renderer, eye: &Eye, base: &Stand, at: V3, note: &Note, tall: f32, see: f32) {
    let place = Place { mid: at, turn: Turn::NONE, wide: note.wide * tall, size: tall, row: 0 };
    let flat = Flat::new(place.stand(base));
    if let Some((p, _)) = eye.poses(flat, flat, (place.wide / 2.0, tall / 2.0)) {
        put(r, &note.pic.sharp, boxed(&place), boxed(&place), p, see, None);
    }
}

/// How a part of a word lies in the room.
fn lies(stand: &Stand, place: &Place, p: &Piece) -> Flat {
    let (pose, size) = (&p.pose, place.size);
    let (kx, ky) = ((pose.grow * pose.wide).max(0.001), (pose.grow * pose.tall).max(0.001));
    let turn = pose.turned();
    // It turns and grows around its own middle, not around the one of the word.
    let off = p.pivot - turn.turns(v3(p.pivot.x * kx, p.pivot.y * ky, 0.0));
    let by = if pose.still { Vector::ZERO } else { pose.by };
    let at = stand.place((v3(by.x, by.y, pose.deep) + off) * size);
    Flat::new(Stand::new(at, stand.turn.then(turn), stand.size)).wide(kx, ky)
}
/// The picture of a word with the room around its letters, from its middle.
fn boxed(p: &Place) -> Rectangle {
    let m = p.size * ROOM;
    let (w, h) = (p.wide + 2.0 * m, p.size + 2.0 * m);
    Rectangle { x: -w / 2.0, y: -h / 2.0, width: w, height: h }
}
/// Below the room are the name of the song and the keys. What rests never stands there, and what
/// flies past gets fainter.
fn clears(p: &Posed, place: &Place, foot: f32) -> f32 {
    let Some(at) = p.sees(Point::new(0.0, place.size * 0.3)) else { return 1.0 };
    1.0 - 0.75 * soft((at.y - foot - 6.0) / 70.0)
}
/// What comes too close to the camera is gone before it is cut off.
fn close(deep: f32, eye: &Eye) -> f32 {
    soft((deep * eye.look.zoom - 0.13) / 0.3)
}
fn put(
    r: &mut Renderer,
    h: &Print,
    at: Rectangle,
    shown: Rectangle,
    p: Posed,
    see: f32,
    corners: Option<iced::border::Radius>,
) {
    if see <= 0.004 {
        return;
    }
    let near = face::now() == Face::Arcade;
    let how = if near { FilterMethod::Nearest } else { FilterMethod::Linear };
    let mut pic = Image::new(h.handle.clone()).opacity(see.min(1.0)).filter_method(how);
    if let Some(c) = corners {
        pic.border_radius = c;
    }
    posed(p, || r.draw_image(pic, h.within(at), shown));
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

    fn song(gaps: &[f64]) -> Song {
        let mut at = 1000.0;
        let mut lines = Vec::new();
        for i in 0..60 {
            let words: Vec<_> = (0..3)
                .map(|k| {
                    let from = at + k as f64 * 200.0;
                    json!({"text": format!("w{i}{k} "), "start_ms": from, "end_ms": from + 180.0})
                })
                .collect();
            lines.push(json!({"time_ms": at, "text": "word word word", "words": words}));
            at += 400.0 + gaps[i % gaps.len()];
        }
        Song::new(&json!({"synced": true, "lines": lines}))
    }

    #[test]
    fn syllables_become_words_and_long_lines_become_parts() {
        let word = |t: &str, a: f64| json!({"text": t, "start_ms": a, "end_ms": a + 200.0});
        let long = "one two three four, five six seven eight nine ten eleven twelve";
        let song = Song::new(&json!({"synced": true, "lines": [
            {"time_ms": 1000, "end_time_ms": 2000, "text": "Summertime now",
             "words": [word("Sum", 1000.0), word("mer", 1200.0), word("time ", 1400.0), word("now", 1600.0)]},
            {"time_ms": 9000, "end_time_ms": 14000, "text": long},
            {"time_ms": 19000, "end_time_ms": 24000, "text": "Summertime now"},
        ]}));
        let all = shots(&song, &style());
        assert_eq!(all[0].words.len(), 2);
        assert_eq!(all[0].words[0].text, "Summertime");
        assert_eq!(all[0].words[0].to, 1600.0);
        assert!(all.len() > 3, "twelve words need more than one part");
        assert_eq!(all[1].words.last().unwrap().text, "four,");
        let n: usize = all[1..all.len() - 1].iter().map(|s| s.words.len()).sum();
        assert_eq!(n, 12, "no word is lost");
        let again: Vec<bool> = all.iter().map(|s| s.again).collect();
        assert!(!again[0] && again[all.len() - 1], "it knows what comes back");
    }

    /// The camera, as it flies from the line before to each of them.
    fn flown(face: Face, song: &Song, room: Size) -> State {
        face::put_on(face);
        let mut s = State { room, ..State::default() };
        s.begin(song, &style());
        s
    }

    #[test]
    fn a_line_can_be_read_before_the_camera_leaves_it() {
        for face in Face::ALL {
            let s = flown(face, &song(&[240.0, 500.0, 900.0, 2600.0]), Size::new(1500.0, 620.0));
            for two in s.shots.windows(2) {
                let (old, new) = (&two[0], &two[1]);
                let last = old.words.last().unwrap().from;
                assert!(old.leave >= last + 80.0 && new.fly >= last + 80.0, "{face:?} {new:?}");
                assert!(new.fly < new.from() && old.leave < new.from(), "{face:?}");
                assert!((OUT.0..=OUT.1).contains(&old.out));
            }
        }
    }

    /// However quickly the lines follow each other, the words have to be on the screen when they
    /// are sung.
    #[test]
    fn the_camera_is_there_when_a_line_is_sung() {
        let room = Size::new(1500.0, 620.0);
        let screen = Rectangle::with_size(room);
        for (gaps, near) in [(vec![900.0, 1400.0, 2600.0], 0.2), (vec![330.0, 420.0], 0.62)] {
            let song = song(&gaps);
            for face in Face::ALL {
                let mut s = flown(face, &song, room);
                let st = style();
                (s.ms, s.camera.placed) = (0.0, false);
                let dt = 0.008;
                let mut next = 1;
                while next < 40 {
                    s.ms += dt * 1000.0;
                    let (to, quick) = s.aim(&st, room).unwrap();
                    s.camera.follow(to, quick, dt as f32);
                    if s.ms >= s.shots[next].from() {
                        let look = s.camera.view();
                        let mid = screen.center();
                        let eye = Eye { mid, far: far(room), look, was: look, screen };
                        let at = eye.sees(s.stands[next].at).map(|p| p.0);
                        let at = at.unwrap_or(Point::new(1e6, 0.0)) - mid;
                        let off = (at.x / room.width).hypot(at.y / room.height);
                        let by = s.shots[next].plan.by;
                        assert!(off < near, "{face:?} {by:?}: {off}");
                        next += 1;
                    }
                }
            }
        }
    }

    #[test]
    fn nothing_of_a_line_is_cut_off() {
        for room in [Size::new(1800.0, 760.0), Size::new(700.0, 560.0), Size::new(380.0, 420.0)] {
            for form in forms::tests::FORMS.into_iter().filter(|f| !f.follows()) {
                for face in [Face::Minimal, Face::Comic, Face::Metro] {
                    face::put_on(face);
                    let wide = [1.6, 0.7, 2.4, 1.1, 3.0];
                    let way = style().way;
                    let far = far(room);
                    let all = forms::compose(form, &wide, &way, room, far, false, Some(2), 5);
                    let boxes: Vec<[V3; 4]> = all
                        .iter()
                        .map(|p| {
                            let own = Stand::new(p.mid, p.turn, 1.0);
                            let (w, h) = (p.wide / 2.0, p.size / 2.0);
                            [(-w, -h), (w, -h), (-w, h), (w, h)]
                                .map(|(x, y)| own.place(v3(x, y, 0.0)))
                        })
                        .collect();
                    let turn = Turn::of(0.06, 0.16, 0.05);
                    let (at, zoom) = framed(&boxes, turn, room, 1.6);
                    let look = Seen { at, turn, zoom };
                    let screen = Rectangle::with_size(room);
                    let eye = Eye { mid: screen.center(), far, look, was: look, screen };
                    for p in boxes.iter().flatten() {
                        let q = eye.sees(*p).unwrap().0;
                        assert!(screen.contains(q), "{form:?} {face:?} {room:?}: {q:?}");
                    }
                    assert!(zoom > 0.45, "{form:?} {face:?}: too far away {zoom}");
                }
            }
        }
    }

    /// Coming, being loud and leaving happen at the same time in a quick song. Nothing may be lost.
    #[test]
    fn a_slow_computer_is_spared_and_a_single_late_frame_is_not_enough() {
        let (quick, slow) = (Duration::from_millis(16), Duration::from_millis(33));
        let mut p = Pace::default();
        for i in 0..600 {
            p.note(if i % 40 == 0 { slow } else { quick });
        }
        assert_eq!(p.ease, 0.0);
        (0..200).for_each(|_| p.note(slow));
        assert_eq!(p.ease, 1.0);
        (0..900).for_each(|_| p.note(quick));
        assert_eq!(p.ease, 0.0);
    }
    #[test]
    fn frames_that_are_reported_unevenly_are_shown_evenly() {
        let mut p = Pace::default();
        let gaps = [0.0133, 0.0201, 0.0151, 0.0181];
        let all: Vec<f64> = (0..400).map(|i| p.even(gaps[i % 4])).collect();
        let last = &all[300..];
        let (least, most) =
            (last.iter().cloned().fold(1.0, f64::min), last.iter().cloned().fold(0.0, f64::max));
        assert!(most - least < 0.001, "{least} {most}");
        assert!((last.iter().sum::<f64>() / 100.0 - 0.01665).abs() < 0.0002);
        // One that is missing is not hidden.
        assert_eq!(p.even(0.0333), 0.0333);
    }
    #[test]
    fn a_word_is_whole_between_coming_and_going() {
        for face in Face::ALL {
            let s = flown(face, &song(&[300.0, 1500.0, 4000.0]), Size::new(1500.0, 620.0));
            let st = style();
            let own = st.way.lead * CALM;
            for (i, shot) in s.shots.iter().enumerate().take(30) {
                let wide = [2.0, 2.0, 2.0];
                let room = s.room;
                let places = forms::compose(
                    shot.plan.form,
                    &wide,
                    &st.way,
                    room,
                    far(room),
                    false,
                    shot.strong,
                    i,
                );
                let edges = vec![vec![0.0, 1.0, 2.0]; 3];
                let (pics, notes) = (Vec::new(), Vec::new());
                let set = Set { shot: i, places, edges, pics, notes, wide: Vec::new(), from: None };
                for k in 0..3 {
                    let at = shot.words[k].from;
                    let see = |ms: f64| {
                        let all = set.pieces(shot, k, ms, own);
                        all.iter().map(|p| p.pose.see).fold(0.0, f32::max)
                    };
                    assert!(see(at) > 0.6, "{face:?} {:?} {:?}", shot.trick(k), shot.plan);
                    assert!(set
                        .pieces(shot, k, at - shot.lead * shot.words[k].haste * 1.01, own)
                        .is_empty());
                }
            }
        }
    }

    #[test]
    fn the_longest_held_word_is_the_strong_one() {
        let token = |s: &str, from: f64, to: f64| Token::new(s, from, to);
        let words =
            [token("I", 0.0, 900.0), token("love", 900.0, 1000.0), token("you", 1000.0, 2500.0)];
        assert_eq!(strongest(&words), Some(2));
    }
}
