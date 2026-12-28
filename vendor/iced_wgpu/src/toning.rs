//! Pictures in two colours, as they are printed on a poster, or in black and white. The colours
//! travel in the corners of the picture, so everything that draws one can do it.

use crate::core::Color;
use crate::core::border::Radius;

/// A corner this large says that the others hold two colours.
const FLAG: f32 = 2.0e7;

/// Dark parts of the picture become `dark`, bright ones `light`. `k`: how much of it, from 0 to 1.
/// `round`: its corners, at most 1000.
pub fn toned(dark: Color, light: Color, k: f32, round: f32) -> Radius {
    let packed = |c: Color| {
        let [r, g, b, _] = c.into_rgba8().map(f32::from);
        r * 65536.0 + g * 256.0 + b
    };
    Radius {
        top_left: FLAG,
        top_right: packed(dark),
        bottom_right: packed(light),
        bottom_left: (round.clamp(0.0, 1000.0) * 4.0).round() * 100.0 + (k.clamp(0.0, 1.0) * 99.0).round(),
    }
}

/// Such corners, and those of `slicing.rs`, must not be scaled with the picture.
pub(crate) fn is_toned(r: &Radius) -> bool {
    r.top_left >= FLAG
}
