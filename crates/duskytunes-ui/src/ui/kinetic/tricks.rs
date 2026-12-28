//! What a line of the moving lyrics can do besides the way its interface always had: be cut in two,
//! come together from its letters, fall into dust. Every interface has a set of its own that suits
//! it, and no line does the same as the one before.

use super::{chance, lands, soft, springs, Pose, REST, ROOM};
use crate::face::{self, Face};
use iced::Vector;
use iced_wgpu::slicing::{Cut, FAR};
use std::f32::consts::{FRAC_PI_2, PI};

/// How a word comes or goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Trick {
    /// What the interface always did (`comes` and `goes`).
    Own,
    /// Two halves along a slanted cut.
    Slash,
    /// The same with a torn edge.
    Tear,
    Letters(Hand),
    Blinds,
    /// Dust, or squares where the interface has large ones.
    Grain,
    /// Printed dots.
    Dots,
    Iris,
    Wipe,
    Flip,
    Pixels,
    Ripple,
    Strips,
    Stretch,
    /// Towards the camera and past it.
    Through,
}

/// What every letter does by itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hand {
    Rise,
    Drop,
    Pop,
    Spin,
    Type,
    /// From all over the place.
    Gather,
    /// Turned over like the leaves of a departure board.
    Board,
    Rush,
    Soft,
}

/// What happens to the strong word while it is sung.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Beat {
    None,
    /// Cut through, and it closes again.
    Cut,
    /// Again above and below.
    Echoes,
    Ring,
    Line,
    /// Its letters jump one after the other.
    Wave,
    Throb,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    pub comes: Trick,
    pub goes: Trick,
    pub beat: Beat,
    /// Every row begins further in than the one above.
    pub stairs: bool,
    /// How far this line is turned from the one before, and how large it is. The camera follows.
    pub turn: f32,
    pub size: f32,
    pub seed: usize,
}

impl Plan {
    pub fn plain() -> Plan {
        let (comes, goes, beat) = (Trick::Own, Trick::Own, Beat::None);
        Plan { comes, goes, beat, stairs: false, turn: 0.0, size: 1.0, seed: 0 }
    }
}

struct Set {
    comes: &'static [Trick],
    goes: &'static [Trick],
    beats: &'static [Beat],
    /// In degrees.
    turns: &'static [i16],
    sizes: &'static [f32],
    stairs: bool,
}

fn set() -> Set {
    use Beat::{Cut as Through2, Echoes, Line, None as Quiet, Ring, Throb, Wave};
    use Hand::*;
    use Trick::*;
    const FLAT: &[i16] = &[0];
    const SAME: &[f32] = &[1.0];
    let set =
        |comes, goes, beats| Set { comes, goes, beats, turns: FLAT, sizes: SAME, stairs: false };
    match face::now() {
        // Stone: it splits, crumbles and is put up in blocks.
        Face::Lithic => set(
            &[Own, Tear, Letters(Rise), Grain, Slash],
            &[Own, Tear, Grain, Letters(Drop)],
            &[Quiet, Throb, Line],
        ),
        Face::Minimal => Set {
            turns: &[0, 0, 90, 0, -90, 0],
            sizes: &[1.0, 1.0, 0.5, 1.0],
            stairs: true,
            ..set(
                &[Own, Letters(Rise), Blinds, Slash, Stretch, Wipe],
                &[Own, Slash, Letters(Rise), Blinds, Stretch],
                &[Quiet, Line, Echoes],
            )
        },
        Face::Material => Set {
            turns: &[0, 14, 0, -14, 0, 90],
            sizes: &[1.0, 1.0, 0.55],
            ..set(
                &[Own, Letters(Pop), Iris, Flip, Stretch, Letters(Spin)],
                &[Own, Iris, Letters(Pop), Flip, Stretch],
                &[Wave, Quiet, Ring, Throb],
            )
        },
        Face::Glass => set(
            &[Own, Ripple, Letters(Soft), Wipe, Through],
            &[Own, Ripple, Wipe, Letters(Soft)],
            &[Ring, Quiet, Wave],
        ),
        // Cut, torn and printed.
        Face::Magazine => Set {
            turns: &[0, 0, 0, 90, 0, 0, -90],
            sizes: &[1.0, 1.0, 0.5],
            ..set(
                &[Own, Slash, Dots, Letters(Rise), Strips, Wipe],
                &[Own, Slash, Tear, Dots, Letters(Rise)],
                &[Echoes, Quiet, Through2, Line],
            )
        },
        Face::Arcade => set(
            &[Own, Pixels, Letters(Type), Letters(Drop), Strips],
            &[Own, Pixels, Grain, Letters(Drop)],
            &[Wave, Quiet, Throb],
        ),
        Face::Comic => Set {
            turns: &[0, 12, -12, 0, 8, -8],
            sizes: &[1.0, 1.0, 0.6],
            ..set(
                &[Own, Slash, Dots, Letters(Pop), Through, Letters(Rush)],
                &[Own, Slash, Tear, Dots, Letters(Gather)],
                &[Through2, Throb, Echoes, Ring],
            )
        },
        // One stroke of the sword, or the paper gets wet.
        Face::Ink => set(
            &[Own, Slash, Ripple, Grain, Letters(Soft)],
            &[Slash, Ripple, Slash, Grain, Own],
            &[Quiet, Through2, Quiet],
        ),
        // A board at the station, and doors.
        Face::Metro => set(
            &[Own, Letters(Board), Blinds, Letters(Rush), Strips],
            &[Own, Letters(Board), Blinds, Letters(Rush)],
            &[Quiet, Wave, Throb],
        ),
        Face::Cosmos => Set {
            turns: &[0, 20, 0, -20, 30, -30],
            sizes: &[1.0, 0.5, 1.0],
            ..set(
                &[Own, Letters(Gather), Iris, Grain, Letters(Spin)],
                &[Own, Letters(Gather), Grain, Iris, Through],
                &[Ring, Quiet, Wave],
            )
        },
        // Scissors, glue and torn paper.
        Face::Scrapbook => Set {
            turns: &[0, 90, 0, -12, -90, 12],
            ..set(
                &[Own, Tear, Slash, Flip, Letters(Gather), Letters(Pop)],
                &[Own, Tear, Slash, Flip, Letters(Drop)],
                &[Quiet, Throb, Wave],
            )
        },
        Face::Deco => set(
            &[Own, Blinds, Letters(Rise), Iris, Flip],
            &[Own, Blinds, Iris, Letters(Rise)],
            &[Quiet, Echoes, Ring],
        ),
        // The old slide shows had all of these.
        Face::Desktop => set(
            &[Own, Letters(Type), Strips, Pixels, Blinds, Grain],
            &[Own, Blinds, Grain, Strips, Letters(Drop)],
            &[Quiet, Throb, Wave],
        ),
        // How a film goes from one scene to the next, and what its titles do.
        Face::Cinema => Set {
            turns: &[0, 0, 0, 90, 0, -90],
            sizes: &[1.0, 1.0, 0.45, 1.0],
            ..set(
                &[Own, Slash, Iris, Letters(Soft), Stretch, Through, Wipe],
                &[Own, Iris, Slash, Wipe, Through, Stretch],
                &[Quiet, Through2, Echoes, Quiet],
            )
        },
        // Shutters, wheels and the leaves of an old clock.
        Face::Chrono => Set {
            turns: &[30, 0, 60, 30, 90],
            ..set(
                &[Own, Letters(Spin), Iris, Letters(Board), Flip],
                &[Own, Letters(Spin), Iris, Letters(Rise), Blinds],
                &[Ring, Quiet, Wave],
            )
        },
        // The corners of the track.
        Face::Prix => Set {
            turns: &[0, 90, 0, 90, 0, -90],
            ..set(
                &[Own, Strips, Letters(Rush), Slash, Wipe],
                &[Own, Slash, Strips, Letters(Rush)],
                &[Quiet, Through2, Throb],
            )
        },
        // Out of the dots and back into them.
        Face::Dither => Set {
            sizes: &[1.0, 0.6, 1.0, 1.0],
            ..set(
                &[Dots, Grain, Own, Pixels, Letters(Soft), Wipe],
                &[Grain, Own, Dots, Pixels],
                &[Quiet, Echoes, Throb],
            )
        },
        // Put together, measured, cut open and rubbed out. The sheet is turned by a quarter.
        Face::Blueprint => Set {
            turns: &[0, 90, 0, 0, -90, 0],
            sizes: &[1.0, 1.0, 0.5, 1.0],
            ..set(
                &[Own, Letters(Gather), Blinds, Letters(Type), Slash, Stretch],
                &[Own, Slash, Grain, Letters(Gather), Blinds],
                &[Quiet, Ring, Through2],
            )
        },
        // Everybody at the table sees it from their own side.
        Face::Cards => Set {
            turns: &[0, 90, 0, 45, -90, 0, -45],
            ..set(
                &[Own, Flip, Letters(Gather), Slash, Letters(Board)],
                &[Own, Flip, Letters(Gather), Slash],
                &[Quiet, Throb, Wave],
            )
        },
    }
}

/// Takes all of them in a new order again and again, and never the same twice in a row.
fn drawn<T: Copy + PartialEq>(all: &[T], i: usize, seed: usize) -> T {
    let n = all.len();
    let order = |round: usize| {
        let mut o: Vec<usize> = (0..n).collect();
        let key = |k: &usize| chance((seed * 7 + round * 131 + k * 17) % 100_003);
        o.sort_by(|a, b| key(a).total_cmp(&key(b)));
        o
    };
    let (round, at) = (i / n, i % n);
    let mut now = order(round);
    if round > 0 {
        let mut last = order(round - 1);
        if round > 1 && n > 2 {
            // The one before may have been changed the same way.
            last = settled(last, *order(round - 2).last().unwrap_or(&0), all);
        }
        now = settled(now, *last.last().unwrap_or(&0), all);
    }
    all[now[at]]
}
fn settled<T: Copy + PartialEq>(mut now: Vec<usize>, last: usize, all: &[T]) -> Vec<usize> {
    if now.len() > 2 && all[now[0]] == all[last] {
        // Not with the last one, what follows relies on that.
        if let Some(k) = (1..now.len() - 1).find(|k| all[now[*k]] != all[last]) {
            now.swap(0, k);
        }
    }
    now
}

/// What line `i` of a song does. The first one comes as the interface always did.
pub fn plan(song: usize, i: usize) -> Plan {
    let (s, seed) = (set(), song * 31 + face::now() as usize * 577 + 7);
    let turn = if i == 0 { 0 } else { drawn(s.turns, i, seed + 3) };
    Plan {
        comes: if i == 0 { Trick::Own } else { drawn(s.comes, i, seed) },
        goes: drawn(s.goes, i, seed + 1),
        beat: drawn(s.beats, i, seed + 2),
        stairs: s.stairs && chance(seed + i * 5) > 0.3,
        turn: f32::from(turn).to_radians(),
        size: if i == 0 { 1.0 } else { drawn(s.sizes, i, seed + 4) },
        seed: (seed + i * 13) % 100_003,
    }
}

/// How long before it is sung a word has to set off (ms).
pub fn lead(t: Trick, own: f64) -> f64 {
    match t {
        Trick::Own => own,
        Trick::Letters(_) => 400.0,
        Trick::Iris | Trick::Wipe | Trick::Through => 280.0,
        _ => 330.0,
    }
}

/// A word as the tricks see it. Everything is measured in letter sizes, from its middle.
#[derive(Debug, Clone, Copy)]
pub struct Word<'a> {
    pub wide: f32,
    /// Where its letters begin and end, from its left side.
    pub edges: &'a [f32],
    /// How far the letters lean.
    pub slant: f32,
    pub n: usize,
    pub rtl: bool,
    /// The same for all words of a line.
    pub seed: usize,
    /// The cut: its angle, and how far below the middle it goes.
    pub cut: (f32, f32),
}

/// A part of a word on its way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    pub pose: Pose,
    pub cut: Option<Cut>,
    /// What it turns and grows around.
    pub pivot: Vector,
}

pub fn whole(pose: Pose) -> Piece {
    Piece { pose, cut: None, pivot: Vector::ZERO }
}

/// The two sides of the cut.
fn halves(w: &Word) -> [Cut; 2] {
    let (angle, at) = (w.cut.0 + FRAC_PI_2, w.cut.1);
    [Cut::Band { angle, from: -FAR, to: at }, Cut::Band { angle, from: at, to: FAR }]
}

fn letters(w: &Word, mut each: impl FnMut(usize, usize) -> Pose) -> Vec<Piece> {
    let n = w.edges.len().saturating_sub(1);
    if n < 2 {
        return vec![whole(each(0, 1))];
    }
    let mid = w.wide / 2.0;
    // Their feet stand where they were measured, and that is below the middle.
    let at = |x: f32| (x - mid) * w.slant.cos() + 0.3 * w.slant.sin();
    (0..n)
        .map(|k| {
            let (a, b) = (w.edges[k], w.edges[k + 1]);
            let from = if k == 0 { -FAR } else { at(a) };
            let to = if k + 1 == n { FAR } else { at(b) };
            let cut = Some(Cut::Band { angle: w.slant, from, to });
            Piece { pose: each(k, n), cut, pivot: Vector::new((a + b) / 2.0 - mid, 0.0) }
        })
        .collect()
}

/// `x`: from 0 to 1. Coming in a word is at rest at 1, going away it is gone there.
pub fn pieces(trick: Trick, x: f32, out: bool, w: &Word) -> Vec<Piece> {
    let x = x.clamp(0.0, 1.0);
    if if out { x <= 0.0 } else { x >= 1.0 } {
        return vec![whole(REST)];
    }
    let away = if out { x * x } else { 1.0 - lands(x) };
    let see = if out { 1.0 - soft((x - 0.35) / 0.65) } else { soft(x / 0.35) };
    let seen = Pose { see, ..REST };
    // From its middle to its sides, with the room around it.
    let half = w.wide / 2.0 + ROOM;
    let side = if (w.n + w.seed).is_multiple_of(2) { 1.0 } else { -1.0 };
    let one = |pose: Pose, cut: Cut| vec![Piece { cut: Some(cut), ..whole(pose) }];
    let lean = if chance(w.seed + 3) > 0.0 { 0.7 } else { -0.7 };
    match trick {
        Trick::Own => vec![whole(REST)],
        Trick::Slash => {
            let (sin, cos) = w.cut.0.sin_cos();
            let [up, low] = halves(w);
            // Its halves come apart at once, and slide along the cut.
            let gap = if out { 0.05 * soft(x * 6.0) } else { 0.0 };
            let far = if out { 1.1 } else { 1.7 } * away;
            let part = |k: f32, cut: Cut| {
                let fall = if out { (0.35 + 0.65 * k) * 0.9 * away } else { 0.0 };
                let by = Vector::new(cos * far - sin * gap, sin * far + cos * gap) * k;
                let by = by + Vector::new(0.0, fall);
                let turn = if out { 0.16 * k * away } else { 0.0 };
                Piece { cut: Some(cut), ..whole(Pose { by, turn, ..seen }) }
            };
            vec![part(-1.0, up), part(1.0, low)]
        }
        Trick::Tear => {
            let angle = 0.3 * chance(w.seed + w.n);
            let at = 0.2 * chance(w.n + 5) * w.wide;
            let part = |k: f32| {
                let by = Vector::new(angle.cos(), angle.sin()) * (k * (0.75 * away + 0.02));
                let fall =
                    if out { (1.0 + 0.5 * chance(w.n * 3 + k as usize)) * away } else { 0.0 };
                let pose = Pose {
                    by: by + Vector::new(0.0, fall),
                    turn: k * away * if out { 0.5 } else { 0.22 },
                    ..seen
                };
                Piece { cut: Some(Cut::Tear { angle, at, rough: -k * 0.17 }), ..whole(pose) }
            };
            vec![part(-1.0), part(1.0)]
        }
        Trick::Letters(hand) => {
            let order = |k: usize, n: usize| match w.seed % 4 {
                0 | 1 => (if w.rtl { n - 1 - k } else { k }) as f32 / n as f32,
                2 => (2 * k + 1).abs_diff(n) as f32 / n as f32,
                _ => (chance(w.n * 41 + k * 7) + 1.0) / 2.0,
            };
            letters(w, |k, n| {
                // What is typed is typed from its beginning.
                let first = (if w.rtl { n - 1 - k } else { k }) as f32 / n as f32;
                let first = if hand == Hand::Type { first } else { order(k, n) };
                by_itself(hand, (x, first), out, w.n * 53 + k)
            })
        }
        Trick::Blinds => {
            let angle = [0.0, FRAC_PI_2, 0.6][w.seed % 3];
            one(REST, Cut::Blinds { angle, pitch: 0.17, open: 1.0 - away })
        }
        Trick::Grain => {
            let cell = match face::now() {
                Face::Arcade => 0.125,
                Face::Desktop => 0.09,
                Face::Dither => 0.05,
                _ => 0.032,
            };
            let part = if out { 1.0 - x } else { soft(x) };
            let by = Vector::new(if out { 0.25 * lean * away } else { 0.0 }, 0.0);
            one(
                Pose { by, ..REST },
                Cut::Grain { cell, part, lean: if out { -lean } else { lean } },
            )
        }
        Trick::Dots => {
            let part = if out { 1.0 - x } else { soft(x) };
            one(REST, Cut::Dots { pitch: 0.12, part, lean })
        }
        Trick::Iris => {
            let radius = half.hypot(0.5 + ROOM) * 1.04 * (1.0 - away);
            one(REST, Cut::Iris { radius, soft: 0.05 })
        }
        Trick::Wipe => {
            let soft = 0.6;
            let to = -half + (2.0 * half + soft) * if out { 1.0 - x } else { lands(x) };
            let angle = if w.rtl != out { PI } else { 0.0 };
            one(REST, Cut::Wipe { angle, to, soft })
        }
        Trick::Flip => {
            let k = (away * FRAC_PI_2).cos().max(0.0);
            let (wide, tall) = if w.seed.is_multiple_of(2) { (k, 1.0) } else { (1.0, k) };
            let see = if out { 1.0 - soft((x - 0.6) / 0.4) } else { soft(x / 0.2) };
            vec![whole(Pose { wide, tall, see, ..REST })]
        }
        Trick::Pixels => {
            let step = ((if out { 1.0 - x } else { x }) * 4.0) as usize;
            let cell = [0.4, 0.27, 0.17, 0.09][step.min(3)];
            one(seen, Cut::Pixels { cell })
        }
        Trick::Ripple => {
            let amount = 0.3 * if out { soft(x) } else { away };
            one(seen, Cut::Ripple { amount, length: 0.95, phase: x * 7.0 + w.n as f32 })
        }
        Trick::Strips => {
            one(seen, Cut::Strips { pitch: 0.14, amount: 2.4 * away, seed: (w.n % 61) as f32 })
        }
        Trick::Stretch => {
            let (wide, tall) = if out {
                // As a tube television went dark.
                (1.0 + 0.7 * away, (1.0 - x).powi(2).max(0.02))
            } else {
                (1.0 + 1.8 * away, 1.0 - 0.6 * away)
            };
            vec![whole(Pose { wide, tall, ..seen })]
        }
        Trick::Through => {
            let grow = 1.0 + if out { 3.4 } else { 1.9 } * away;
            let turn = side * 0.05 * away;
            vec![whole(Pose { grow, turn, ..seen })]
        }
    }
}

/// `first`: when it is its turn, from 0 to 1.
fn by_itself(hand: Hand, (x, first): (f32, f32), out: bool, n: usize) -> Pose {
    let v = ((x - 0.42 * first) / 0.58).clamp(0.0, 1.0);
    let away = if out { v * v } else { 1.0 - lands(v) };
    let see = if out { 1.0 - soft((v - 0.35) / 0.65) } else { soft(v / 0.35) };
    let seen = Pose { see, ..REST };
    let by = Vector::new;
    match hand {
        Hand::Rise => {
            let y = if out { -1.2 } else { 1.2 } * away;
            // Where nothing hides it any more it must not be seen.
            Pose { by: by(0.0, y), still: true, see: f32::from(away < 0.999), ..REST }
        }
        Hand::Drop if out => Pose { by: by(0.0, 2.2 * away), turn: chance(n) * 0.9 * away, ..seen },
        Hand::Drop => Pose { by: by(0.0, -1.3 * (1.0 - springs(v))), ..seen },
        Hand::Pop => {
            let k = if out { 1.0 - away } else { springs(v) };
            Pose { grow: k.max(0.02), ..seen }
        }
        Hand::Spin => {
            let turn = if n.is_multiple_of(2) { 2.4 } else { -2.4 } * away;
            Pose { turn, grow: 1.0 - 0.75 * away, ..seen }
        }
        Hand::Type => {
            let there = if out { x < 0.9 * (1.0 - first) } else { x > 0.9 * first };
            Pose { see: f32::from(there), ..REST }
        }
        Hand::Gather => Pose {
            by: by(chance(n) * 3.0, chance(n + 50) * 2.0) * away,
            turn: chance(n + 90) * 2.2 * away,
            grow: 1.0 + 0.5 * chance(n + 7) * away,
            ..seen
        },
        Hand::Board => Pose { tall: (away * FRAC_PI_2).cos().max(0.0), ..REST },
        Hand::Rush => Pose { by: by(if out { 3.8 } else { -3.2 } * away, 0.0), ..seen },
        Hand::Soft => Pose { by: by(0.0, if out { -0.25 } else { 0.25 } * away), ..seen },
    }
}

/// How long the strong word goes on after it was sung (ms).
pub const BEAT: f32 = 850.0;

/// The strong word, `ms` after it was sung. The ones that are drawn behind it come first.
pub fn beaten(beat: Beat, ms: f32, w: &Word) -> Vec<Piece> {
    if !(0.0..BEAT).contains(&ms) {
        return vec![whole(REST)];
    }
    match beat {
        Beat::Cut => {
            let far = 0.2 * soft(ms / 50.0) * (1.0 - soft((ms - 130.0) / 420.0));
            if far < 0.002 {
                return vec![whole(REST)];
            }
            let (sin, cos) = w.cut.0.sin_cos();
            let by = Vector::new(cos * far - sin * far * 0.14, sin * far + cos * far * 0.14);
            let [up, low] = halves(w);
            let part =
                |by: Vector, cut: Cut| Piece { cut: Some(cut), ..whole(Pose { by, ..REST }) };
            vec![part(by * -1.0, up), part(by, low)]
        }
        Beat::Echoes => {
            let far = lands(ms / 420.0);
            let a = soft(ms / 90.0) * (1.0 - soft((ms - 280.0) / 560.0));
            let copy = |i: f32| {
                let by = Vector::new(0.0, i * 0.78 * far);
                whole(Pose { by, see: 0.36 / i.abs() * a, ..REST })
            };
            vec![copy(-2.0), copy(2.0), copy(-1.0), copy(1.0), whole(REST)]
        }
        Beat::Wave => letters(w, |k, n| {
            let t = (ms - k as f32 * (BEAT - 280.0) / n.max(15) as f32) / 280.0;
            let y = -0.17 * (t.clamp(0.0, 1.0) * PI).sin();
            Pose { by: Vector::new(0.0, y), ..REST }
        }),
        Beat::Throb => {
            let k = 0.13 * soft(ms / 60.0) * (-(ms / 190.0)).exp();
            vec![whole(Pose { grow: 1.0 + k, ..REST })]
        }
        Beat::None | Beat::Ring | Beat::Line => vec![whole(REST)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDGES: [f32; 5] = [0.0, 0.6, 1.0, 1.7, 2.2];
    fn word(n: usize, seed: usize) -> Word<'static> {
        let cut = (-0.2, 0.05);
        Word { wide: 2.2, edges: &EDGES, slant: 0.0, n, rtl: false, seed, cut }
    }
    fn all() -> Vec<(Face, Trick, bool)> {
        let mut all = Vec::new();
        for f in Face::ALL {
            face::put_on(f);
            let s = set();
            all.extend(s.comes.iter().map(|t| (f, *t, false)));
            all.extend(s.goes.iter().map(|t| (f, *t, true)));
        }
        all.retain(|t| t.1 != Trick::Own);
        all
    }
    /// How much of a piece shows at most.
    fn shows(p: &Piece) -> f32 {
        let cut = match p.cut {
            Some(Cut::Grain { part, .. } | Cut::Dots { part, .. }) => part,
            Some(Cut::Blinds { open, .. }) => open,
            Some(Cut::Iris { radius, .. }) => radius,
            Some(Cut::Wipe { to, .. }) => to + 2.2 / 2.0 + ROOM,
            _ => 1.0,
        };
        let hidden = p.pose.still && p.pose.by.y.abs() > 1.15;
        let flat = p.pose.wide.min(p.pose.tall).min(p.pose.grow);
        if hidden {
            0.0
        } else {
            p.pose.see.min(cut).min(flat)
        }
    }

    #[test]
    fn every_trick_ends_where_it_should() {
        for (f, t, out) in all() {
            face::put_on(f);
            for seed in 0..12 {
                let w = word(seed * 3 + 1, seed);
                let (rest, away) = if out { (0.0, 1.0) } else { (1.0, 0.0) };
                assert_eq!(pieces(t, rest, out, &w), [whole(REST)], "{f:?} {t:?}");
                for p in pieces(t, away, out, &w) {
                    assert!(shows(&p) < 0.03, "{f:?} {t:?} out {out}: {p:?}");
                }
            }
        }
    }

    /// Nothing may jump, or it looks like a mistake.
    #[test]
    fn every_trick_moves_without_jumps() {
        use Hand::{Drop, Pop, Type};
        for (f, t, out) in all() {
            face::put_on(f);
            // These two are meant to go in steps.
            if matches!(t, Trick::Letters(Type) | Trick::Pixels) {
                continue;
            }
            // Springs are quicker at first.
            let most = if matches!(t, Trick::Letters(Drop | Pop)) { 0.22 } else { 0.17 };
            let w = word(4, 6);
            let mut was = pieces(t, 0.001, out, &w);
            for i in 1..200 {
                let now = pieces(t, 0.001 + i as f32 / 200.0, out, &w);
                if now.len() == was.len() {
                    for (a, b) in was.iter().zip(&now).filter(|(a, b)| shows(a).min(shows(b)) > 0.1)
                    {
                        let far = (a.pose.by.x - b.pose.by.x).hypot(a.pose.by.y - b.pose.by.y);
                        assert!(far < most, "{f:?} {t:?} out {out} at {i}: {far}");
                    }
                }
                was = now;
            }
            if !out {
                // Just before the end it already looks as it does at the end.
                for p in pieces(t, 0.985, out, &w) {
                    let p = p.pose;
                    assert!(
                        p.by.x.abs() + p.by.y.abs() < 0.06 && p.turn.abs() < 0.03,
                        "{t:?} {p:?}"
                    );
                    assert!((p.grow * p.wide * p.tall - 1.0).abs() < 0.05, "{t:?} {p:?}");
                }
            }
        }
    }

    #[test]
    fn no_line_does_what_the_one_before_did() {
        for f in Face::ALL {
            face::put_on(f);
            let s = set();
            for song in [3, 77, 901] {
                let all: Vec<Plan> = (0..90).map(|i| plan(song, i)).collect();
                assert_eq!((all[0].comes, all[0].turn, all[0].size), (Trick::Own, 0.0, 1.0));
                for two in all.windows(2).skip(1) {
                    assert_ne!(two[0].comes, two[1].comes, "{f:?}");
                    let double = s.goes.iter().filter(|t| **t == two[0].goes).count() > 1;
                    assert!(double || two[0].goes != two[1].goes, "{f:?}");
                }
                for t in s.comes {
                    assert!(all.iter().any(|p| p.comes == *t), "{f:?} never does {t:?}");
                }
            }
            assert_ne!(
                (0..20).map(|i| plan(3, i).comes).collect::<Vec<_>>(),
                (0..20).map(|i| plan(4, i).comes).collect::<Vec<_>>(),
                "every song is different"
            );
        }
    }

    #[test]
    fn interfaces_do_not_share_their_sets() {
        for a in Face::ALL {
            for b in Face::ALL.into_iter().filter(|b| *b != a) {
                face::put_on(a);
                let one = set();
                face::put_on(b);
                let two = set();
                assert!(one.comes != two.comes && one.goes != two.goes, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn the_strong_word_comes_to_rest_again() {
        for b in [Beat::Cut, Beat::Echoes, Beat::Wave, Beat::Throb, Beat::Ring, Beat::Line] {
            for p in beaten(b, BEAT - 1.0, &word(1, 1)) {
                let by = p.pose.by.y.abs() < 0.01 || p.pose.see < 0.01;
                assert!(by && (p.pose.grow - 1.0).abs() < 0.01, "{b:?} {p:?}");
            }
            assert_eq!(beaten(b, BEAT, &word(1, 1)), [whole(REST)]);
        }
    }

    #[test]
    fn letters_leave_no_gap_between_them() {
        let all = letters(&Word { slant: 0.22, ..word(1, 1) }, |_, _| REST);
        let ends: Vec<(f32, f32)> = all
            .iter()
            .map(|p| match p.cut {
                Some(Cut::Band { from, to, .. }) => (from, to),
                _ => panic!(),
            })
            .collect();
        assert_eq!((ends[0].0, ends[3].1), (-FAR, FAR));
        assert!(ends.windows(2).all(|e| e[0].1 == e[1].0));
        assert_eq!(letters(&Word { edges: &[], ..word(1, 1) }, |_, _| REST), [whole(REST)]);
    }
}
