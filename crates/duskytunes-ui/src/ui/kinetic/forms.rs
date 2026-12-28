//! How the words of a line stand: in rows as large as they fit, and then on a curve, on two walls,
//! one behind the other, or along a path that the camera follows from word to word.

use super::chance;
use super::space::{v3, Stand, Turn, V3};
use super::style::Way;
use crate::ui::print::Side;
use iced::{Point, Size};
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Form {
    Rows,
    /// Every row begins further in than the one above.
    Stairs,
    /// One word in a row, each as wide as the others.
    Stack,
    /// The strong word is huge, the others are small around it.
    Big,
    /// Around us, like a wide screen.
    Arc,
    /// Bent away from us, like a pillar.
    Pillar,
    /// Some nearer, some further away.
    Depth,
    /// Every row stands before the one above.
    Steps,
    /// On two walls that meet in the middle.
    Corner,
    Wave,
    /// Every word a little askew.
    Scatter,
    /// Like cards in a hand.
    Fan,
    /// Leaning back into the distance.
    Crawl,
    /// Around a pillar, and the camera goes around it with the voice.
    Carousel,
    /// Along a path into the depth, and the camera flies along with the voice.
    Trail,
}

impl Form {
    /// What lies below or behind whole rows only fits these.
    pub fn flat(self) -> bool {
        matches!(self, Form::Rows | Form::Stairs | Form::Stack)
    }
    /// The camera looks at one word after the other.
    pub fn follows(self) -> bool {
        matches!(self, Form::Carousel | Form::Trail)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// The middle of the letters, from the middle of the line.
    pub mid: V3,
    pub turn: Turn,
    pub wide: f32,
    pub size: f32,
    pub row: usize,
}
impl Place {
    /// Where it stands in the room when its line stands at `line`.
    pub fn stand(&self, line: &Stand) -> Stand {
        Stand::new(line.place(self.mid), line.turn.then(self.turn), line.size)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Cell {
    at: Point,
    wide: f32,
    size: f32,
    row: usize,
}

/// Puts words into rows so that they become as large as possible. `wide`: how wide each word is at
/// size 1. `most`: how many rows there may be, and `least`.
fn rows(
    wide: &[f32],
    w: &Way,
    room: Size,
    rtl: bool,
    seed: usize,
    (least, most): (usize, usize),
) -> Vec<Cell> {
    let n = wide.len();
    let row = |a: usize, b: usize| wide[a..b].iter().sum::<f32>() + w.gap * (b - a - 1) as f32;
    let mut best: (f32, Vec<usize>) = (0.0, vec![0, n]);
    for k in least.min(n)..=n.min(most) {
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
    let mut out = vec![Cell::default(); n];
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
            out[i] = Cell { at: Point::new(left, y + off), wide: own, size: *s, row: r };
            x += own + w.gap * s;
        }
        y += s * w.leading;
    }
    out
}

/// A small part of the words above, the strong one huge, and the rest below.
fn big(wide: &[f32], w: &Way, room: Size, rtl: bool, strong: usize) -> Vec<Cell> {
    let n = wide.len();
    let small = Way { most: 0.8, poster: false, stairs: false, loose: 0.0, ..*w };
    let loud = Way { most: 1.0, ..small };
    let parts = [(0, strong, 0.22), (strong, strong + 1, 0.56), (strong + 1, n, 0.22)];
    let (mut out, mut y, mut row) = (Vec::with_capacity(n), 0.0, 0);
    for (a, b, part) in parts.into_iter().filter(|p| p.1 > p.0) {
        let area = Size::new(room.width, room.height * part);
        let how = if a == strong { &loud } else { &small };
        let cells = rows(&wide[a..b], how, area, rtl, 0, (1, 2));
        let last = cells.iter().map(|c| c.row).max().unwrap_or(0);
        out.extend(cells.into_iter().map(|c| Cell {
            at: Point::new(c.at.x, c.at.y + y),
            row: c.row + row,
            ..c
        }));
        (y, row) = (y + area.height, row + last + 1);
    }
    out
}

/// `far`: how far away the camera stands.
#[allow(clippy::too_many_arguments)]
pub fn compose(
    form: Form,
    wide: &[f32],
    way: &Way,
    room: Size,
    far: f32,
    rtl: bool,
    strong: Option<usize>,
    seed: usize,
) -> Vec<Place> {
    let n = wide.len();
    let cells = match form {
        // In a low room a word on each row would be tiny.
        Form::Stack if n <= 5 && (n <= 2 || room.width < 2.7 * room.height) => {
            let way = Way { poster: true, most: 0.62, stairs: false, ..*way };
            rows(wide, &way, room, rtl, seed, (n, n))
        }
        Form::Big if n > 1 => {
            let long = || (0..n).max_by(|a, b| wide[*a].total_cmp(&wide[*b])).unwrap_or(0);
            big(wide, way, room, rtl, strong.unwrap_or_else(long))
        }
        Form::Stairs => {
            rows(wide, &Way { stairs: true, ..*way }, room, rtl, seed, (n.min(3), n.min(6)))
        }
        // Every word may be as large as it likes, it is alone.
        Form::Carousel | Form::Trail => {
            let size = |w: f32| (room.width * 0.62 / w).min(room.height * way.most.max(0.4));
            let one = wide.iter().map(|w| size(*w)).fold(f32::MAX, f32::min);
            let all = wide.iter().enumerate().map(|(i, w)| {
                let size = size(*w).min(one * 1.5);
                Cell { at: Point::ORIGIN, wide: w * size, size, row: i }
            });
            all.collect()
        }
        _ => {
            let from = if matches!(form, Form::Steps | Form::Crawl) { n.min(2) } else { 1 };
            rows(wide, way, room, rtl, seed, (from, 6))
        }
    };
    let last = cells.iter().map(|c| c.row).max().unwrap_or(0).max(1) as f32;
    let mut out: Vec<Place> = cells
        .iter()
        .map(|c| Place {
            mid: v3(
                c.at.x + c.wide / 2.0 - room.width / 2.0,
                c.at.y + way.leading * c.size / 2.0 - room.height / 2.0,
                0.0,
            ),
            turn: Turn::NONE,
            wide: c.wide,
            size: c.size,
            row: c.row,
        })
        .collect();
    let reads = if rtl { -1.0 } else { 1.0 };
    match form {
        Form::Rows | Form::Stairs | Form::Stack | Form::Big => {}
        Form::Arc | Form::Pillar => {
            // The same length along the curve as on the wall.
            let r = room.width * if form == Form::Arc { 0.85 } else { 0.62 };
            let side = if form == Form::Arc { -1.0 } else { 1.0 };
            for p in &mut out {
                let a = p.mid.x / r;
                p.mid = v3(r * a.sin(), p.mid.y, side * r * (1.0 - a.cos()));
                p.turn = Turn::of(0.0, side * a, 0.0);
            }
        }
        Form::Depth => {
            for (i, p) in out.iter_mut().enumerate() {
                let z = far * 0.2 * chance(seed * 7 + i * 3);
                // Further away it is larger, so that it looks as large as the others.
                let k = 1.0 + z / far;
                p.mid = v3(p.mid.x * k, p.mid.y * k, z);
                (p.wide, p.size) = (p.wide * k, p.size * k);
            }
        }
        Form::Steps => {
            for p in &mut out {
                let z = far * 0.2 * (0.5 - p.row as f32 / last);
                let k = 1.0 + z / far;
                p.mid = v3(p.mid.x * k, p.mid.y * k, z);
                (p.wide, p.size) = (p.wide * k, p.size * k);
            }
        }
        Form::Corner => {
            // As when two pages lie open. No word is bent, the ones in the middle stand flat.
            let a = 0.5f32;
            for p in &mut out {
                let half = p.wide / 2.0;
                if p.mid.x.abs() < half {
                    let z = half * a.sin();
                    p.mid.z = z - p.size * 0.1;
                    continue;
                }
                let side = p.mid.x.signum();
                p.mid = v3(p.mid.x * a.cos(), p.mid.y, -p.mid.x.abs() * a.sin());
                p.turn = Turn::of(0.0, -side * a, 0.0);
            }
            let deep = out.iter().map(|p| p.mid.z).fold(f32::MAX, f32::min);
            out.iter_mut().for_each(|p| p.mid.z -= deep / 2.0);
        }
        Form::Wave => {
            for p in &mut out {
                let a = p.mid.x / room.width * TAU * 0.9 + seed as f32 + p.row as f32 * 0.9;
                p.mid = p.mid + v3(0.0, p.size * 0.12 * a.sin(), far * 0.09 * a.cos());
                p.turn = Turn::of(0.0, -0.3 * a.sin(), 0.09 * a.cos());
            }
        }
        Form::Scatter => {
            for (i, p) in out.iter_mut().enumerate() {
                let c = |k: usize| chance(seed * 13 + i * 5 + k);
                p.mid = p.mid + v3(0.0, c(0) * p.size * 0.07, c(1) * far * 0.1);
                p.turn = Turn::of(c(2) * 0.2, c(3) * 0.28, c(4) * 0.085);
                (p.wide, p.size) = (p.wide * 0.94, p.size * 0.94);
            }
        }
        Form::Fan => {
            // Around a point far below.
            let r = room.width * 1.15;
            for p in &mut out {
                let (a, r) = (p.mid.x / r, r - p.mid.y);
                p.mid = v3(r * a.sin(), room.width * 1.15 - r * a.cos(), a * far * 0.05);
                p.turn = Turn::of(0.0, 0.0, a);
            }
        }
        Form::Crawl => {
            let a = 0.52f32;
            for p in &mut out {
                p.mid = v3(p.mid.x, p.mid.y * a.cos(), -p.mid.y * a.sin());
                p.turn = Turn::of(a, 0.0, 0.0);
            }
        }
        Form::Carousel => {
            // Words stand edge to edge, but never closer than an eighth of a turn.
            let widest = out.iter().map(|p| p.wide).fold(0.0, f32::max);
            let a = (TAU / n.max(1) as f32).clamp(0.62, 0.9);
            let r = widest * 0.58 / (a / 2.0).tan();
            for (i, p) in out.iter_mut().enumerate() {
                let a = reads * a * i as f32;
                // A little lower every time, or the first would stand in the way after one turn.
                let y = p.size * 0.5 * i as f32;
                p.mid = v3(r * a.sin(), y, r - r * a.cos());
                p.turn = Turn::of(0.0, a, 0.0);
            }
        }
        Form::Trail => {
            let mut at = v3(0.0, 0.0, 0.0);
            let bend = 0.24 * chance(seed + 5).signum();
            for (i, p) in out.iter_mut().enumerate() {
                let up = chance(seed * 3 + i * 7);
                if i > 0 {
                    let side = if i % 2 == 1 { 0.62 } else { -0.5 };
                    at = at + v3(reads * side * p.wide.max(p.size), up * p.size * 0.7, far * 0.42);
                }
                p.mid = at;
                p.turn = Turn::of(0.1 * up, bend * (i as f32 * 1.3).sin(), 0.1 * up);
            }
        }
    }
    out
}

#[cfg(test)]
pub mod tests {
    use super::super::style::style;
    use super::*;
    use crate::face::{self, Face};

    pub const FORMS: [Form; 15] = {
        use Form::*;
        [
            Rows, Stairs, Stack, Big, Arc, Pillar, Depth, Steps, Corner, Wave, Scatter, Fan, Crawl,
            Carousel, Trail,
        ]
    };

    #[test]
    fn words_never_leave_their_room() {
        for face in Face::ALL {
            face::put_on(face);
            let w = style().way;
            for wide in [vec![9.0], vec![1.0, 2.0], vec![2.2; 9], vec![0.4, 3.0, 5.5, 0.3, 1.0]] {
                for room in [Size::new(1500.0, 600.0), Size::new(500.0, 300.0)] {
                    for (rtl, form) in [false, true].into_iter().flat_map(|r| {
                        [Form::Rows, Form::Stairs, Form::Stack, Form::Big].map(|f| (r, f))
                    }) {
                        for p in compose(form, &wide, &w, room, 1500.0, rtl, Some(0), 3) {
                            let (x, y) = (p.mid.x.abs() + p.wide / 2.0, p.mid.y.abs());
                            assert!(x <= room.width / 2.0 + 0.5, "{face:?} {form:?} {p:?}");
                            let y = y + p.size * w.leading / 2.0;
                            let off = w.loose * p.size + 0.5;
                            assert!(y <= room.height / 2.0 + off, "{face:?} {form:?} {p:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn words_never_stand_in_each_other() {
        face::put_on(Face::Minimal);
        let (way, room) = (style().way, Size::new(1500.0, 620.0));
        for form in FORMS {
            for wide in [vec![1.6, 0.7, 2.4, 1.1], vec![2.0; 9], vec![0.5, 3.8]] {
                for seed in 0..6 {
                    let all = compose(form, &wide, &way, room, 1450.0, false, Some(1), seed);
                    assert_eq!(all.len(), wide.len());
                    for (i, a) in all.iter().enumerate() {
                        assert!(a.size > 20.0 && a.mid.long() < 9000.0, "{form:?} {a:?}");
                        for b in &all[i + 1..] {
                            let far = a.mid - b.mid;
                            let (x, y) = ((a.wide + b.wide) / 2.0, (a.size + b.size) / 2.0);
                            let free = far.x.abs() > x * 0.74
                                || far.y.abs() > y * 0.7
                                || far.z.abs() > 200.0;
                            assert!(free, "{form:?} {seed}: {a:?} {b:?}");
                        }
                    }
                }
            }
        }
    }
}
