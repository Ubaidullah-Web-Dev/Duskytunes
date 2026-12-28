//! Turns pictures around a point, with the box they are cut to. iced turns the picture alone.

use crate::core::{Point, Rectangle};
use std::cell::Cell;

/// Added to the angle, so the shader can tell this from the turning iced knows. Whole turns.
pub(crate) const FLAG: f32 = std::f32::consts::TAU * 160.0;

thread_local! {
    static NOW: Cell<Option<(f32, Point)>> = const { Cell::new(None) };
}

/// Every picture that is drawn in `draw` is turned by `angle` around `pivot`.
pub fn tilted<T>(angle: f32, pivot: Point, draw: impl FnOnce() -> T) -> T {
    let was = NOW.replace((angle != 0.0).then_some((angle, pivot)));
    let out = draw();
    NOW.set(was);
    out
}

/// How things are turned right now, and around what.
pub fn now() -> Option<(f32, Point)> {
    NOW.get()
}

/// Moves a picture and its box to where they belong. Gives the angle for the shader.
pub(crate) fn turned(bounds: &mut Rectangle, cut: &mut Rectangle) -> Option<f32> {
    let (angle, pivot) = NOW.get()?;
    let (sin, cos) = angle.sin_cos();
    for r in [bounds, cut] {
        let (x, y) = (r.center_x() - pivot.x, r.center_y() - pivot.y);
        r.x += x * cos - y * sin - x;
        r.y += x * sin + y * cos - y;
    }
    Some(FLAG + angle)
}
