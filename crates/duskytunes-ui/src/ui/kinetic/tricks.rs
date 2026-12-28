//! How words and letters of the moving lyrics come, what they do while they are sung, and how they
//! go. Which interface has which of them is in `style.rs`.

use super::space::{v3, Turn, V3};
use super::{chance, lands, soft, springs, ROOM};
use crate::face::{self, Face};
use iced::Vector;
use iced_wgpu::slicing::{Cut, FAR};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// How something is shown right now. Lengths are letter sizes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub by: Vector,
    /// Away from us.
    pub deep: f32,
    /// Clockwise, the upper edge away from us, and the right side away from us.
    pub turn: f32,
    pub tip: f32,
    pub swing: f32,
    pub grow: f32,
    /// How much wider and taller it is.
    pub wide: f32,
    pub tall: f32,
    pub see: f32,
    /// How much is out of focus.
    pub ghost: f32,
    /// The part that shows: left, top, right, bottom.
    pub part: [f32; 4],
    /// The part stays where it is while the word moves behind it.
    pub still: bool,
    /// Smeared by more than it moves, and away from the middle.
    pub blur: Vector,
    pub burst: f32,
    /// How bright the light around it is, and how much of the letters is light themselves.
    pub halo: f32,
    pub flash: f32,
    /// A gleam on it: where it is (-1 to 1), and how strong.
    pub gleam: (f32, f32),
    /// How far its colours are apart.
    pub parts: f32,
}

pub const REST: Pose = Pose {
    by: Vector::ZERO,
    deep: 0.0,
    turn: 0.0,
    tip: 0.0,
    swing: 0.0,
    grow: 1.0,
    wide: 1.0,
    tall: 1.0,
    see: 1.0,
    ghost: 0.0,
    part: [0.0, 0.0, 1.0, 1.0],
    still: false,
    blur: Vector::ZERO,
    burst: 0.0,
    halo: 1.0,
    flash: 0.0,
    gleam: (0.0, 0.0),
    parts: 0.0,
};

impl Pose {
    pub fn and(self, o: Pose) -> Pose {
        Pose {
            by: self.by + o.by,
            deep: self.deep + o.deep,
            turn: self.turn + o.turn,
            tip: self.tip + o.tip,
            swing: self.swing + o.swing,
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
            blur: self.blur + o.blur,
            burst: self.burst + o.burst,
            halo: self.halo * o.halo,
            flash: self.flash.max(o.flash),
            gleam: if self.gleam.1 > o.gleam.1 { self.gleam } else { o.gleam },
            parts: self.parts.max(o.parts),
        }
    }
    pub fn turned(&self) -> Turn {
        Turn::of(self.tip, self.swing, self.turn)
    }
}

/// How a word comes or goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Trick {
    /// What only this interface does (`comes` and `goes`).
    Own,
    /// Two halves along a slanted cut.
    Slash,
    /// The same with a torn edge.
    Tear,
    Letters(Hand),
    Blinds,
    /// Falls apart in squares.
    Grain,
    /// Printed dots.
    Dots,
    Iris,
    Flip,
    Pixels,
    Ripple,
    Strips,
    Stretch,
    /// Towards the camera and past it.
    Through,
    Shatter,
    Burn,
    Smoke,
    Bleed,
    Swirl,
    Tiles,
    Clock,
    Weave,
    Melt,
    Flag,
    Dust,
    /// Out of nothing but light.
    Flare,
    /// Over and over through the air.
    Tumble,
    /// Like a sign that hangs on its upper edge.
    Hinge,
    Door,
    /// So fast that only a streak is seen.
    Smear,
    /// From far away in the depth.
    Zoom,
    /// Light bursts out of it in all directions.
    Rays,
    Focus,
    /// A gleam runs over it, and behind the gleam it is there.
    Scan,
}

/// What every letter does by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
    /// Open like a row of doors.
    Unfold,
    /// Stand up one after the other.
    Topple,
    /// Out of the depth.
    Fly,
    /// From behind the camera.
    Land,
    /// Around the word and into their place.
    Orbit,
    Spiral,
    /// Long while they fall, flat when they land.
    Stretchy,
    /// Every second one from above, the others from below.
    Zip,
    /// Far apart at first.
    Spread,
    Focus,
    /// Each one lights up.
    Spark,
}

/// What happens to the strong word while it is sung.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
    /// The light around it flares up.
    Flash,
    Gleam,
    /// Its colours come apart for a moment.
    Parts,
    /// A round glass wanders over it.
    Lens,
    /// Jumps at the camera and back.
    Jump,
    Rays,
    Ripples,
    Shake,
    /// Its letters come forward one after the other.
    Swell,
    /// Turns once around itself.
    Whirl,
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
    pub pivot: V3,
}

pub fn whole(pose: Pose) -> Piece {
    Piece { pose, cut: None, pivot: V3::default() }
}

/// How long before it is sung a word has to set off (ms). It is there then, but still settles.
pub fn lead(t: Trick, own: f64) -> f64 {
    match t {
        Trick::Own => own,
        Trick::Letters(_) | Trick::Zoom | Trick::Tumble => 560.0,
        Trick::Through | Trick::Smear => 380.0,
        _ => 480.0,
    }
}
/// How much longer than that it takes until nothing moves any more.
pub const SETTLES: f64 = 1.5;

/// The two sides of the cut.
fn halves(w: &Word) -> [Cut; 2] {
    let (angle, at) = (w.cut.0 + FRAC_PI_2, w.cut.1);
    [Cut::Band { angle, from: -FAR, to: at }, Cut::Band { angle, from: at, to: FAR }]
}

/// `each`: which letter, how many, and where its middle is.
fn letters(w: &Word, mut each: impl FnMut(usize, usize, f32) -> Piece) -> Vec<Piece> {
    let n = w.edges.len().saturating_sub(1);
    if n < 2 {
        return vec![each(0, 1, 0.0)];
    }
    let mid = w.wide / 2.0;
    // Their feet stand where they were measured, and that is below the middle.
    let at = |x: f32| (x - mid) * w.slant.cos() + 0.3 * w.slant.sin();
    (0..n)
        .map(|k| {
            let (a, b) = (w.edges[k], w.edges[k + 1]);
            // They reach a little into each other, or a line would show where they were cut.
            let from = if k == 0 { -FAR } else { at(a) - 0.012 };
            let to = if k + 1 == n { FAR } else { at(b) + 0.012 };
            let cut = Some(Cut::Band { angle: w.slant, from, to });
            let x = (a + b) / 2.0 - mid;
            let one = each(k, n, x);
            Piece { cut, pivot: one.pivot + v3(x, 0.0, 0.0), ..one }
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
    // How much of it is there, for what goes over the word bit by bit.
    let there = if out { 1.0 - soft(x) } else { soft(x / 0.86) };
    let see = if out { 1.0 - soft((x - 0.35) / 0.65) } else { soft(x / 0.3) };
    let seen = Pose { see, ..REST };
    // From its middle to its sides, with the room around it.
    let half = w.wide / 2.0 + ROOM;
    let side = if (w.n + w.seed).is_multiple_of(2) { 1.0 } else { -1.0 };
    let one = |pose: Pose, cut: Cut| vec![Piece { cut: Some(cut), ..whole(pose) }];
    let bit = Pose { halo: there * there, ..REST };
    let lean = if chance(w.seed + 3) > 0.0 { 0.7 } else { -0.7 };
    let seed = ((w.n * 7 + w.seed) % 61) as f32;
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
                let halo = 1.0 - away;
                Piece { cut: Some(cut), ..whole(Pose { by, turn, halo, ..seen }) }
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
                    swing: k * away * 0.8,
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
            letters(w, |k, n, at| {
                // What is typed is typed from its beginning, and so do dominoes.
                let first = (if w.rtl { n - 1 - k } else { k }) as f32 / n as f32;
                let first = match hand {
                    Hand::Type | Hand::Topple | Hand::Unfold => first,
                    _ => order(k, n),
                };
                by_itself(hand, (x, first), out, (w.n * 53 + k, k, at))
            })
        }
        Trick::Blinds => {
            let angle = [0.0, FRAC_PI_2, 0.6][w.seed % 3];
            one(bit, Cut::Blinds { angle, pitch: 0.17, open: there })
        }
        Trick::Grain => {
            let cell = match face::now() {
                Face::Desktop => 0.09,
                Face::Dither => 0.05,
                _ => 0.032,
            };
            let by = Vector::new(if out { 0.25 * lean * away } else { 0.0 }, 0.0);
            let lean = if out { -lean } else { lean };
            one(Pose { by, ..bit }, Cut::Grain { cell, part: there, lean })
        }
        Trick::Dots => one(bit, Cut::Dots { pitch: 0.12, part: there, lean }),
        Trick::Iris => {
            let radius = half.hypot(0.5 + ROOM) * 1.04 * (1.0 - away);
            one(bit, Cut::Iris { radius, soft: 0.05 })
        }
        Trick::Flip => {
            let turn = side * away * FRAC_PI_2 * 0.98;
            let see = if out { 1.0 - soft((x - 0.75) / 0.25) } else { soft(x / 0.12) };
            let (tip, swing) = if w.seed.is_multiple_of(2) { (turn, 0.0) } else { (0.0, turn) };
            vec![whole(Pose { tip, swing, see, deep: 0.5 * away, ..REST })]
        }
        Trick::Pixels => {
            let step = ((if out { 1.0 - x } else { x }) * 5.4) as usize;
            let cell = [0.4, 0.27, 0.17, 0.09, 0.05][step.min(4)];
            one(seen, Cut::Pixels { cell })
        }
        Trick::Ripple => {
            let amount = 0.2 * if out { soft(x) } else { away };
            one(seen, Cut::Ripple { amount, length: 1.4, phase: x * 6.0 + w.n as f32 })
        }
        Trick::Strips => {
            one(seen, Cut::Strips { pitch: 0.14, amount: 2.4 * away, seed: (w.n % 61) as f32 })
        }
        Trick::Weave => one(seen, Cut::Weave { pitch: 0.09, amount: 2.2 * away, seed }),
        Trick::Stretch => {
            let (wide, tall) = if out {
                // As a tube television went dark.
                (1.0 + 0.7 * away, (1.0 - x).powi(2).max(0.02))
            } else {
                (1.0 + 1.8 * away, 1.0 - 0.6 * away)
            };
            vec![whole(Pose { wide, tall, flash: if out { away } else { 0.0 }, ..seen })]
        }
        Trick::Through => {
            let deep = if out { -6.0 } else { -4.2 } * away;
            vec![whole(Pose { deep, turn: side * 0.1 * away, ..seen })]
        }
        Trick::Zoom => {
            let deep = if out { 22.0 } else { 17.0 } * away;
            vec![whole(Pose { deep, turn: side * 0.5 * away, ..seen })]
        }
        Trick::Shatter => {
            let far = if out { 1.5 } else { 1.2 } * away;
            let pose = Pose { deep: -0.4 * away, turn: side * 0.05 * away, ..bit };
            one(pose, Cut::Shatter { cell: 0.24, far, seed, part: there })
        }
        Trick::Burn => {
            let by = Vector::new(0.0, if out { -0.12 * x } else { 0.0 });
            one(Pose { by, halo: 0.4 + 1.2 * there, ..REST }, Cut::Burn { part: there, seed })
        }
        Trick::Smoke => {
            let far = if out { soft(x) } else { away } * 0.9;
            let by = Vector::new(0.2 * lean * far, if out { -0.5 } else { 0.25 } * far);
            one(Pose { by, ..bit }, Cut::Smoke { part: there, far, seed })
        }
        Trick::Bleed => one(bit, Cut::Bleed { part: there, seed, half: 0.6 * half + 0.25 }),
        Trick::Swirl => {
            let turn = side * if out { 5.0 * away } else { 4.0 * away };
            let grow = 1.0 - 0.45 * away;
            one(Pose { grow, turn: side * 0.7 * away, ..seen }, Cut::Swirl { turn, radius: 0.9 })
        }
        Trick::Tiles => one(bit, Cut::Tiles { cell: 0.19, part: there, lean: lean * 1.6 }),
        Trick::Clock => one(bit, Cut::Clock { angle: -FRAC_PI_2, part: there }),
        Trick::Melt => {
            let far = if out { 2.6 * x * x } else { 1.6 * away };
            let by = Vector::new(0.0, if out { 0.5 * away } else { -0.7 * away });
            one(Pose { by, ..seen }, Cut::Melt { far, pitch: 0.17, seed })
        }
        Trick::Flag => {
            let k = if out { soft(x) } else { away };
            let pose = Pose { by: Vector::new(side * 1.2 * away, 0.0), swing: side * k, ..seen };
            one(pose, Cut::Flag { amount: 0.3 * k, length: 1.9, phase: -x * 11.0 })
        }
        Trick::Dust => {
            let far = if out { 1.3 * x * x } else { 0.9 * away };
            let by = Vector::new(lean * 0.6 * if out { away } else { 0.0 }, -0.2 * away);
            one(Pose { by, ..bit }, Cut::Dust { cell: 0.035, far, seed, part: there })
        }
        Trick::Flare => {
            let light = if out { soft(x * 1.6) } else { 1.0 - soft((x - 0.12) / 0.6) };
            let pose = Pose {
                flash: light,
                halo: 1.0 + 3.0 * light,
                ghost: light * light,
                grow: 1.0 + 0.12 * away,
                burst: 0.12 * light,
                ..seen
            };
            vec![whole(pose)]
        }
        Trick::Tumble => {
            let pose = Pose {
                tip: 3.4 * away * side,
                swing: 2.1 * away,
                turn: 1.1 * away,
                deep: if out { 5.0 } else { 7.0 } * away,
                by: Vector::new(-side * 2.4, if out { 1.6 } else { -1.8 }) * away,
                ..seen
            };
            vec![whole(pose)]
        }
        Trick::Hinge => {
            // It swings a few times before it hangs still.
            let tip = if out { 1.5 * away } else { -1.45 * swings(x) };
            vec![Piece { pivot: v3(0.0, -0.52, 0.0), ..whole(Pose { tip, ..seen }) }]
        }
        Trick::Door => {
            let swing = if out { -1.5 * away } else { 1.52 * away };
            let left = if w.rtl { half - ROOM } else { ROOM - half };
            vec![Piece { pivot: v3(left, 0.0, 0.0), ..whole(Pose { swing, ..seen }) }]
        }
        Trick::Smear => {
            let by = Vector::new(
                if out { 7.0 } else { -6.0 } * away * if w.rtl { -1.0 } else { 1.0 },
                0.0,
            );
            let blur =
                Vector::new(2.4 * if out { soft(x * 1.6) } else { away.sqrt() * (1.0 - x) }, 0.0);
            vec![whole(Pose { by, blur, wide: 1.0 + 0.5 * away, ..seen })]
        }
        Trick::Rays => {
            let light = if out { soft(x * 1.5) } else { 1.0 - soft(x / 0.8) };
            let pose =
                Pose { burst: 1.1 * light, flash: 0.7 * light, halo: 1.0 + 2.0 * light, ..seen };
            vec![whole(pose)]
        }
        Trick::Focus => {
            let ghost = if out { soft(x * 1.5) } else { 1.0 - soft(x / 0.62) };
            vec![whole(Pose { ghost, grow: 1.0 + 0.16 * away, deep: 0.6 * away, ..seen })]
        }
        Trick::Scan => {
            let wide = 0.5;
            let k = if out { soft(x) } else { soft(x / 0.8) };
            let to = -half + (2.0 * half + wide) * if out { 1.0 - k } else { k };
            let angle = if w.rtl { PI } else { 0.0 };
            let at = (to - wide * 0.6) / half * if w.rtl { -1.0 } else { 1.0 };
            let gleam = (at, 1.0 - soft((k - 0.85) / 0.15));
            one(Pose { gleam, ..bit }, Cut::Wipe { angle, to, soft: wide })
        }
    }
}

/// Swings out: from 1 to 0, and a little to the other side and back.
fn swings(x: f32) -> f32 {
    (-4.2 * x).exp() * (x * 9.5).cos() * (1.0 - x)
}

/// `first`: when it is its turn, from 0 to 1. `(n, k, at)`: a number of its own, which letter it is,
/// and where it stands in the word.
fn by_itself(
    hand: Hand,
    (x, first): (f32, f32),
    out: bool,
    (n, k, at): (usize, usize, f32),
) -> Piece {
    let v = ((x - 0.4 * first) / 0.6).clamp(0.0, 1.0);
    let away = if out { v * v } else { 1.0 - lands(v) };
    let see = if out { 1.0 - soft((v - 0.35) / 0.65) } else { soft(v / 0.3) };
    let seen = Pose { see, ..REST };
    let by = Vector::new;
    let side = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
    let pose = match hand {
        Hand::Rise => {
            let y = if out { -1.2 } else { 1.2 } * away;
            // Where nothing hides it any more it must not be seen.
            Pose { by: by(0.0, y), still: true, see: f32::from(away < 0.999), ..REST }
        }
        Hand::Drop if out => {
            Pose { by: by(0.0, 2.2 * away), turn: chance(n) * 0.9 * away, tip: 1.2 * away, ..seen }
        }
        Hand::Drop => Pose { by: by(0.0, -1.3 * (1.0 - springs(v))), ..seen },
        Hand::Pop => {
            let k = if out { 1.0 - away } else { springs(v) };
            Pose { grow: k.max(0.02), ..seen }
        }
        Hand::Spin => Pose { turn: 2.6 * side * away, grow: 1.0 - 0.75 * away, ..seen },
        Hand::Type => {
            let there = if out { x < 0.9 * (1.0 - first) } else { x > 0.62 * first };
            Pose { see: f32::from(there), ..REST }
        }
        Hand::Gather => Pose {
            by: by(chance(n) * 3.0, chance(n + 50) * 2.0) * away,
            deep: chance(n + 30) * 3.0 * away,
            turn: chance(n + 90) * 2.2 * away,
            tip: chance(n + 7) * 2.0 * away,
            swing: chance(n + 13) * 2.0 * away,
            ..seen
        },
        Hand::Board => {
            // Over its lower edge, with a small knock at the end.
            let knock =
                if out { 0.0 } else { 0.16 * (v * PI * 3.0).sin() * (1.0 - v) * soft(v * 3.0) };
            let see = f32::from(away < 0.985);
            Pose { tip: away * FRAC_PI_2 + knock, see, ..REST }
        }
        Hand::Rush => Pose { by: by(if out { 4.4 } else { -3.8 } * away, 0.0), ..seen },
        Hand::Soft => Pose { by: by(0.0, if out { -0.25 } else { 0.25 } * away), ..seen },
        Hand::Unfold => Pose { swing: if out { -1.55 } else { 1.55 } * away, ..seen },
        Hand::Topple => {
            let tip = if out { 1.6 * away } else { 1.55 * swings(v).max(-0.4) };
            let one = whole(Pose { tip: -tip, ..seen });
            return Piece { pivot: v3(0.0, 0.42, 0.0), ..one };
        }
        Hand::Fly => Pose {
            deep: if out { 18.0 } else { 16.0 } * away,
            by: by(chance(n) * 2.4, chance(n + 50) * 1.6) * away,
            turn: chance(n + 90) * 1.4 * away,
            ..seen
        },
        Hand::Land => Pose {
            deep: -4.6 * away,
            tip: chance(n + 9) * 0.9 * away,
            by: by(at * 0.5, chance(n) * 0.5) * away,
            ..seen
        },
        Hand::Orbit => {
            // Around the middle of the word, once.
            let a = TAU * 0.9 * away;
            let r = at + (1.4 + 0.3 * at.abs()) * away * if at < 0.0 { -1.0 } else { 1.0 };
            let y = 0.5 * chance(n) * away;
            Pose { by: by(r * a.cos() - at, y), deep: r * a.sin(), swing: -a * 0.35, ..seen }
        }
        Hand::Spiral => {
            let (sin, cos) = (5.4 * away + n as f32).sin_cos();
            Pose {
                by: by(cos, sin) * (2.2 * away),
                turn: -5.0 * away,
                grow: 1.0 - 0.6 * away,
                ..seen
            }
        }
        Hand::Stretchy if out => {
            Pose { by: by(0.0, 1.8 * away), tall: 1.0 + 1.3 * away, wide: 1.0 - 0.4 * away, ..seen }
        }
        Hand::Stretchy => {
            let u = (v / 0.42).min(1.0);
            let after = ((v - 0.3) / 0.7).clamp(0.0, 1.0);
            let shake = (after * 3.0 * PI).cos() * (1.0 - after).powi(2) * soft(after * 8.0);
            Pose {
                by: by(0.0, -1.7 * (1.0 - u * u)),
                tall: 1.0 + 0.8 * (1.0 - u) - 0.24 * shake,
                wide: 1.0 - 0.3 * (1.0 - u) + 0.18 * shake,
                ..seen
            }
        }
        Hand::Zip => Pose {
            by: by(0.0, 1.25 * side * away),
            still: true,
            see: f32::from(away < 0.999),
            ..REST
        },
        Hand::Spread => {
            Pose { by: by(at * if out { 1.4 } else { 1.1 } * away, 0.0), ghost: 0.8 * away, ..seen }
        }
        Hand::Focus => {
            let ghost = if out { soft(v * 1.5) } else { 1.0 - soft(v / 0.6) };
            Pose { ghost, grow: 1.0 + 0.3 * away, by: by(0.0, -0.14 * away), ..seen }
        }
        Hand::Spark => {
            let light = if out { soft(v * 1.7) } else { 1.0 - soft((v - 0.1) / 0.6) };
            Pose { flash: light, burst: 0.3 * light, halo: 1.0 + 2.0 * light, ..seen }
        }
    };
    whole(pose)
}

/// How long the strong word goes on after it was sung (ms).
pub const BEAT: f32 = 950.0;

/// The strong word, `ms` after it was sung. The ones that are drawn behind it come first.
pub fn beaten(beat: Beat, ms: f32, w: &Word) -> Vec<Piece> {
    if !(0.0..BEAT).contains(&ms) {
        return vec![whole(REST)];
    }
    // Strikes at once and dies away. At the end there is nothing left of it.
    let end = 1.0 - soft((ms - BEAT + 260.0) / 250.0);
    let hit = |over: f32| soft(ms / 45.0) * (-(ms / over)).exp() * end;
    let one = |pose: Pose| vec![whole(pose)];
    match beat {
        Beat::Cut => {
            let far = 0.2 * soft(ms / 50.0) * (1.0 - soft((ms - 130.0) / 420.0));
            if far < 0.002 {
                return one(REST);
            }
            let (sin, cos) = w.cut.0.sin_cos();
            let by = Vector::new(cos * far - sin * far * 0.14, sin * far + cos * far * 0.14);
            let [up, low] = halves(w);
            let part =
                |by: Vector, cut: Cut| Piece { cut: Some(cut), ..whole(Pose { by, ..REST }) };
            vec![part(by * -1.0, up), part(by, low)]
        }
        Beat::Echoes => {
            // Out into the depth, one behind the other.
            let far = lands(ms / 620.0);
            let a = soft(ms / 90.0) * (1.0 - soft((ms - 300.0) / 620.0));
            let copy = |i: f32| {
                let by = Vector::new(0.0, i * 0.62 * far);
                let (deep, see) = (i.abs() * 1.2 * far, 0.4 / i.abs() * a);
                whole(Pose { by, deep, see, halo: 0.0, ..REST })
            };
            vec![copy(-3.0), copy(3.0), copy(-2.0), copy(2.0), copy(-1.0), copy(1.0), whole(REST)]
        }
        Beat::Wave | Beat::Swell => letters(w, |k, n, _| {
            let t = (ms - k as f32 * (BEAT - 380.0) / n.max(12) as f32) / 380.0;
            let up = (t.clamp(0.0, 1.0) * PI).sin().powi(2);
            whole(if beat == Beat::Wave {
                Pose { by: Vector::new(0.0, -0.2 * up), ..REST }
            } else {
                Pose { deep: -1.3 * up, flash: 0.25 * up, ..REST }
            })
        }),
        Beat::Throb => one(Pose { grow: 1.0 + 0.16 * hit(190.0), ..REST }),
        Beat::Flash => {
            let k = hit(260.0);
            one(Pose { flash: 0.75 * k, halo: 1.0 + 3.5 * k, grow: 1.0 + 0.05 * k, ..REST })
        }
        Beat::Gleam => {
            let at = -1.3 + 2.6 * soft(ms / 800.0) * 1.05;
            one(Pose { gleam: (if w.rtl { -at } else { at }, end), ..REST })
        }
        Beat::Parts => {
            let k = hit(170.0);
            let by = Vector::new(0.05 * k * (ms * 0.06).sin(), 0.0);
            one(Pose { parts: 0.11 * k, by, ..REST })
        }
        Beat::Lens => {
            let (at, half) = (soft(ms / 850.0) * 2.0 - 1.0, w.wide / 2.0 + 0.4);
            let power = 0.38 * soft(ms / 160.0) * end;
            let cut = Cut::Lens { at: at * half * 1.1, radius: 0.55, power };
            vec![Piece { cut: Some(cut), ..whole(REST) }]
        }
        Beat::Jump => {
            let k = (ms / 420.0).min(1.0);
            let up = (k * PI).sin() * (1.0 - 0.2 * k);
            one(Pose { deep: -1.7 * up, turn: 0.05 * up * chance(w.n).signum(), ..REST })
        }
        Beat::Rays => {
            let k = hit(300.0);
            one(Pose { flash: 0.45 * k, halo: 1.0 + 3.0 * k, burst: 0.25 * k, ..REST })
        }
        Beat::Ripples => {
            let k = hit(330.0);
            let cut = Cut::Ripple { amount: 0.075 * k, length: 0.5, phase: ms * 0.012 };
            vec![Piece { cut: Some(cut), ..whole(REST) }]
        }
        Beat::Shake => {
            let k = hit(150.0);
            let by = Vector::new((ms * 0.083).sin(), (ms * 0.107).cos()) * (0.07 * k);
            one(Pose { by, turn: 0.03 * k * (ms * 0.06).sin(), ..REST })
        }
        Beat::Whirl => {
            let k = soft(ms / 760.0);
            let turn = (1.0 - (1.0 - k).powi(2)) * PI;
            // Past its edge the back would be seen, which is the same word the wrong way round.
            let swing = if turn > FRAC_PI_2 { turn - PI } else { turn };
            one(Pose { swing, deep: -0.6 * turn.sin(), ..REST })
        }
        Beat::None | Beat::Ring | Beat::Line => one(REST),
    }
}

#[cfg(test)]
pub mod tests {
    use super::super::style::{style, Style};
    use super::*;

    const EDGES: [f32; 5] = [0.0, 0.6, 1.0, 1.7, 2.2];
    pub fn word(n: usize, seed: usize) -> Word<'static> {
        let cut = (-0.2, 0.05);
        Word { wide: 2.2, edges: &EDGES, slant: 0.0, n, rtl: false, seed, cut }
    }
    fn all() -> Vec<(Face, Trick, bool)> {
        let mut all = Vec::new();
        for f in Face::ALL {
            face::put_on(f);
            let Style { comes, goes, .. } = style();
            all.extend(comes.iter().map(|t| (f, *t, false)));
            all.extend(goes.iter().map(|t| (f, *t, true)));
        }
        all.retain(|t| t.1 != Trick::Own);
        all
    }
    /// How much of a piece shows at most.
    fn shows(p: &Piece) -> f32 {
        let cut = match p.cut {
            Some(
                Cut::Grain { part, .. }
                | Cut::Dots { part, .. }
                | Cut::Shatter { part, .. }
                | Cut::Burn { part, .. }
                | Cut::Smoke { part, .. }
                | Cut::Bleed { part, .. }
                | Cut::Tiles { part, .. }
                | Cut::Clock { part, .. }
                | Cut::Dust { part, .. },
            ) => part,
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

    /// What is read has to be what is heard.
    #[test]
    fn with_every_trick_a_word_is_there_when_it_is_sung() {
        for (f, t, out) in all() {
            face::put_on(f);
            for seed in 0..if out { 0 } else { 8 } {
                let all = pieces(t, (1.0 / SETTLES) as f32, out, &word(4, seed));
                let n = all.len() as f32;
                let see = all.iter().map(shows).sum::<f32>() / n;
                let q = |k: fn(&Pose) -> f32| all.iter().map(|p| k(&p.pose).abs()).sum::<f32>() / n;
                assert!(see > 0.72, "{f:?} {t:?}: {see}");
                assert!(q(|p| p.by.x) + q(|p| p.by.y) < 0.3, "{f:?} {t:?}");
                assert!(q(|p| p.tip).max(q(|p| p.swing)).max(q(|p| p.turn)) < 0.45, "{f:?} {t:?}");
                assert!(q(|p| p.ghost) < 0.4 && q(|p| p.deep) < 1.7, "{f:?} {t:?}");
            }
        }
    }

    /// Nothing may jump, or it looks like a mistake.
    #[test]
    fn every_trick_moves_without_jumps() {
        use Hand::Type;
        for (f, t, out) in all() {
            face::put_on(f);
            // These two are meant to go in steps.
            if matches!(t, Trick::Letters(Type) | Trick::Pixels) {
                continue;
            }
            let w = word(4, 6);
            let mut was = pieces(t, 0.001, out, &w);
            for i in 1..200 {
                let now = pieces(t, 0.001 + i as f32 / 200.0, out, &w);
                if now.len() == was.len() {
                    for (a, b) in was.iter().zip(&now).filter(|(a, b)| shows(a).min(shows(b)) > 0.1)
                    {
                        let (a, b) = (a.pose, b.pose);
                        let far = (a.by.x - b.by.x).hypot(a.by.y - b.by.y);
                        // What goes into the depth looks smaller, and so does its way.
                        let far = far.max((a.deep - b.deep).abs() * 0.4);
                        assert!(far < 0.3, "{f:?} {t:?} out {out} at {i}: {far}");
                        let turn = (a.turn - b.turn).abs().max((a.tip - b.tip).abs());
                        assert!(turn.max((a.swing - b.swing).abs()) < 0.2, "{f:?} {t:?} at {i}");
                    }
                }
                was = now;
            }
            if !out {
                // Just before the end it already looks as it does at the end.
                for p in pieces(t, 0.985, out, &w) {
                    let p = p.pose;
                    let far = p.by.x.abs() + p.by.y.abs() + p.deep.abs() * 0.5;
                    let turn = p.turn.abs() + p.tip.abs() + p.swing.abs();
                    assert!(far < 0.06 && turn < 0.04, "{t:?} {p:?}");
                    assert!((p.grow * p.wide * p.tall - 1.0).abs() < 0.05, "{t:?} {p:?}");
                    assert!(p.flash < 0.03 && p.ghost < 0.03, "{t:?} {p:?}");
                }
            }
        }
    }

    #[test]
    fn the_strong_word_comes_to_rest_again() {
        use Beat::*;
        let all = [Cut, Echoes, Wave, Throb, Ring, Line, Flash, Gleam, Parts, Lens, Jump, Rays];
        for b in all.into_iter().chain([Ripples, Shake, Swell, Whirl]) {
            for p in beaten(b, BEAT - 1.0, &word(1, 1)) {
                let q = p.pose;
                let by = q.by.y.abs() + q.deep.abs() * 0.2 < 0.01 || q.see < 0.01;
                assert!(by && (q.grow - 1.0).abs() < 0.01, "{b:?} {p:?}");
                assert!(q.flash < 0.02 && q.halo < 1.1 && q.parts < 0.01, "{b:?} {p:?}");
                assert!(q.gleam.1 < 0.05 && q.swing.abs() < 0.02, "{b:?} {p:?}");
            }
            assert_eq!(beaten(b, BEAT, &word(1, 1)), [whole(REST)]);
        }
    }

    #[test]
    fn letters_leave_no_gap_between_them() {
        let one = |_: usize, _: usize, _: f32| whole(REST);
        let all = letters(&Word { slant: 0.22, ..word(1, 1) }, one);
        let ends: Vec<(f32, f32)> = all
            .iter()
            .map(|p| match p.cut {
                Some(Cut::Band { from, to, .. }) => (from, to),
                _ => panic!(),
            })
            .collect();
        assert_eq!((ends[0].0, ends[3].1), (-FAR, FAR));
        assert!(ends.windows(2).all(|e| (0.0..0.03).contains(&(e[0].1 - e[1].0))));
        assert_eq!(letters(&Word { edges: &[], ..word(1, 1) }, one), [whole(REST)]);
    }
}
