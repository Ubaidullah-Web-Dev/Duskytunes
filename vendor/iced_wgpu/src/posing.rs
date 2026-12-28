//! Puts pictures anywhere in space: turned in every direction, seen through a camera, smeared as far
//! as they moved, and lit. iced can only turn a picture on the screen, and has no place for more
//! numbers, so they wait in a list and the picture carries its place in it.

use crate::core::{Point, Rectangle, Size, Transformation};
use std::cell::{Cell, RefCell};

/// Angles from here on are places in the list.
pub(crate) const FLAG: f32 = 20_000.0;
/// More than are ever on the screen. The oldest ones are written over.
const ROOM: usize = 8192;

/// Lengths are pixels of the flat picture, from the middle of its box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Posed {
    /// From there to the screen. The third row is how far away it is, with 1 at its real size.
    pub rows: [[f32; 3]; 3],
    /// How far its middle moved a moment ago, and how much more that is to the right and further down.
    pub smear: [[f32; 2]; 3],
    /// A colour over the picture, and how much of it.
    pub tint: [f32; 4],
    /// A gleam that runs over it: where it is, how strong, how wide.
    pub gleam: [f32; 3],
    /// How far its colours come apart.
    pub parts: f32,
    /// How many of its pixels are on one of the screen.
    pub fine: f32,
}

impl Posed {
    /// Where it lies flat on the screen, with its middle at `at`.
    pub fn flat(at: Point) -> Self {
        Self {
            rows: [[1.0, 0.0, at.x], [0.0, 1.0, at.y], [0.0, 0.0, 1.0]],
            smear: [[0.0; 2]; 3],
            tint: [0.0; 4],
            gleam: [0.0, 0.0, 1.0],
            parts: 0.0,
            fine: 1.0,
        }
    }
    pub fn sees(&self, p: Point) -> Option<Point> {
        let [x, y, w] = self.rows.map(|r| r[0] * p.x + r[1] * p.y + r[2]);
        (w > 0.004).then(|| Point::new(x / w, y / w))
    }
    /// The box around it on the screen. `None` if a part of it is behind the camera.
    pub fn around(&self, half: (f32, f32)) -> Option<Rectangle> {
        let (w, h) = half;
        let mut all = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for (x, y) in [(-w, -h), (w, -h), (-w, h), (w, h)] {
            let p = self.sees(Point::new(x, y))?;
            all = [all[0].min(p.x), all[1].min(p.y), all[2].max(p.x), all[3].max(p.y)];
        }
        let [x, y, right, foot] = all;
        Some(Rectangle { x, y, width: right - x, height: foot - y })
    }
    fn moved(mut self, by: Transformation) -> Self {
        let (k, to) = (by.scale_factor(), by.translation());
        for i in 0..3 {
            self.rows[0][i] = self.rows[0][i] * k + to.x * self.rows[2][i];
            self.rows[1][i] = self.rows[1][i] * k + to.y * self.rows[2][i];
        }
        self
    }
}

/// What can be seen at all. Scenes in space are not drawn larger than this.
pub fn within<T>(screen: Rectangle, draw: impl FnOnce() -> T) -> T {
    let was = SCREEN.replace(screen);
    let out = draw();
    SCREEN.set(was);
    out
}
pub fn screen() -> Rectangle {
    SCREEN.get()
}

const WIDEST: Size = Size::new(4000.0, 4000.0);
thread_local! {
    static SCREEN: Cell<Rectangle> = const { Cell::new(Rectangle {
        x: 0.0,
        y: 0.0,
        width: WIDEST.width,
        height: WIDEST.height,
    }) };
    static NOW: Cell<Option<Posed>> = const { Cell::new(None) };
    static ALL: RefCell<(usize, Vec<Posed>)> = const { RefCell::new((0, Vec::new())) };
}

/// Every picture drawn in `draw` lies like this. Its bounds count from the middle of its box.
pub fn posed<T>(p: Posed, draw: impl FnOnce() -> T) -> T {
    let was = NOW.replace(Some(p));
    let out = draw();
    NOW.set(was);
    out
}
pub fn now() -> Option<Posed> {
    NOW.get()
}

pub(crate) fn noted(by: Transformation) -> Option<f32> {
    let p = NOW.get()?.moved(by);
    Some(ALL.with_borrow_mut(|(next, all)| {
        let at = *next % ROOM;
        *next += 1;
        if at < all.len() {
            all[at] = p;
        } else {
            all.push(p);
        }
        FLAG + at as f32
    }))
}
/// What the shader gets. Nothing for all other pictures.
pub(crate) fn numbers(rotation: f32) -> [[f32; 4]; 6] {
    if rotation < FLAG {
        return [[0.0; 4]; 6];
    }
    let p = ALL.with_borrow(|(_, all)| all.get((rotation - FLAG) as usize).copied());
    let Some(p) = p else { return [[0.0; 4]; 6] };
    let ([a, b, c], [m, x, y]) = (p.rows, p.smear);
    [
        [a[0], a[1], a[2], m[0]],
        [b[0], b[1], b[2], m[1]],
        [c[0], c[1], c[2], p.gleam[0]],
        [x[0], x[1], y[0], y[1]],
        p.tint,
        [p.gleam[1], p.gleam[2], p.parts, p.fine],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_that_is_moved_keeps_its_way_into_the_depth() {
        let mut p = Posed::flat(Point::new(100.0, 50.0));
        p.rows[2] = [0.001, 0.0, 1.0];
        let by = Transformation::translate(10.0, 20.0) * Transformation::scale(2.0);
        let (was, is) = (p.sees(Point::new(30.0, 4.0)), p.moved(by).sees(Point::new(30.0, 4.0)));
        let (was, is) = (was.unwrap(), is.unwrap());
        assert!((is.x - (was.x * 2.0 + 10.0)).abs() < 0.001, "{is:?}");
        assert!((is.y - (was.y * 2.0 + 20.0)).abs() < 0.001, "{is:?}");
    }

    #[test]
    fn the_shader_gets_the_numbers_of_the_right_picture() {
        let one = |x: f32| posed(Posed::flat(Point::new(x, 0.0)), || noted(Transformation::IDENTITY));
        let (a, b) = (one(3.0).unwrap(), one(7.0).unwrap());
        assert_eq!((numbers(a)[0][2], numbers(b)[0][2]), (3.0, 7.0));
        assert_eq!(numbers(1.0), [[0.0; 4]; 6]);
        assert!(noted(Transformation::IDENTITY).is_none());
    }
}
