//! Shows only a part of a picture, cut at any angle, or bends it. Like in `toning.rs` the numbers
//! travel in the corners, so nothing else has to know. Lengths are parts of a unit the caller
//! chooses, from the middle of the box of the picture.

use crate::core::border::Radius;

const FLAG: f32 = 6.0e7;
const STEP: f32 = 1.0e6;
/// Further away than any picture reaches.
pub const FAR: f32 = 1.0e4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cut {
    /// Between two straight cuts. `angle`: where from the first to the second is.
    Band { angle: f32, from: f32, to: f32 },
    /// Falls apart into squares. `part`: how much is there. `lean`: how much later one side comes.
    Grain { cell: f32, part: f32, lean: f32 },
    /// Slats. `open`: how much of each is there.
    Blinds { angle: f32, pitch: f32, open: f32 },
    /// A round opening with a soft edge.
    Iris { radius: f32, soft: f32 },
    /// Up to a soft edge.
    Wipe { angle: f32, to: f32, soft: f32 },
    /// Up to a torn edge, or with a `rough` below 0 what is behind it.
    Tear { angle: f32, at: f32, rough: f32 },
    /// Dots that grow until they touch, as in print.
    Dots { pitch: f32, part: f32, lean: f32 },
    /// In large squares.
    Pixels { cell: f32 },
    /// As if seen in water.
    Ripple { amount: f32, length: f32, phase: f32 },
    /// Strips that are pushed to the sides.
    Strips { pitch: f32, amount: f32, seed: f32 },
}

impl Cut {
    /// `unit`: how long 1 is, `half`: half the height of the box of the picture.
    pub fn corners(self, unit: f32, half: f32) -> Radius {
        let k = unit / half.max(0.01);
        let (kind, a, b, c) = match self {
            Cut::Band { angle, from, to } => (0.0, angle, from * k, to * k),
            Cut::Grain { cell, part, lean } => (1.0, cell * k, part, lean),
            Cut::Blinds { angle, pitch, open } => (2.0, angle, pitch * k, open),
            Cut::Iris { radius, soft } => (3.0, radius * k, soft * k, 0.0),
            Cut::Wipe { angle, to, soft } => (4.0, angle, to * k, soft * k),
            Cut::Tear { angle, at, rough } => (5.0, angle, at * k, rough * k),
            Cut::Dots { pitch, part, lean } => (6.0, pitch * k, part, lean),
            Cut::Pixels { cell } => (7.0, cell * k, 0.0, 0.0),
            Cut::Ripple { amount, length, phase } => (8.0, amount * k, length * k, phase),
            Cut::Strips { pitch, amount, seed } => (9.0, pitch * k, amount * k, seed),
        };
        Radius { top_left: FLAG + kind * STEP, top_right: a, bottom_right: b, bottom_left: c }
    }
}

/// Only the shader for turned pictures can do it.
pub(crate) fn is_cut(r: &Radius) -> bool {
    r.top_left >= FLAG
}
