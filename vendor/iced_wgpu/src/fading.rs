//! Draws a group of things partly see-through. iced can only do that for one colour at a time.

use crate::core::Color;
use std::cell::Cell;

thread_local! {
    static SEEN: Cell<f32> = const { Cell::new(1.0) };
}

/// How visible things are right now. Own shaders have to apply it themselves.
pub fn seen() -> f32 {
    SEEN.get()
}

pub fn faded<T>(k: f32, draw: impl FnOnce() -> T) -> T {
    let was = SEEN.replace(SEEN.get() * k.clamp(0.0, 1.0));
    let out = draw();
    SEEN.set(was);
    out
}

pub(crate) fn tone(c: Color) -> Color {
    Color { a: c.a * seen(), ..c }
}
