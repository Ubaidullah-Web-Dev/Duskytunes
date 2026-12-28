//! Pictures made of square dots in two colours, as old screens and newspapers showed them. Like in
//! `toning.rs` the numbers travel in the corners, so everything that draws a picture can do it.

use crate::core::Color;
use crate::core::border::Radius;

const FLAG: f32 = 3.5e7;

/// Where the picture thins out until nothing is left. The number is how much of it does, 0 to 0.9.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Fades {
    #[default]
    Nowhere,
    Left(f32),
    Down(f32),
    /// All around a circle.
    Round(f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dots {
    pub paper: Color,
    pub ink: Color,
    /// The ink is darker than the paper, so the dark parts of the picture get the dots.
    pub negative: bool,
    /// How large a dot is.
    pub cell: f32,
    /// How much of the real picture shows, from 0 to 1. It comes dot by dot, from the middle.
    pub clear: f32,
    /// What is this dark or darker gets no dots, and how much brighter the rest is made, up to 3.
    pub black: f32,
    pub gain: f32,
    /// Below 1 what lies between gets brighter, above it darker. From 0.5 to 1.9.
    pub bend: f32,
    pub fades: Fades,
}

impl Dots {
    pub fn corners(self) -> Radius {
        let packed = |c: Color| {
            let [r, g, b, _] = c.into_rgba8().map(f32::from);
            r * 65536.0 + g * 256.0 + b
        };
        let (way, much) = match self.fades {
            Fades::Nowhere => (0.0, 0.0),
            Fades::Left(k) => (1.0, k),
            Fades::Down(k) => (2.0, k),
            Fades::Round(k) => (3.0, k),
        };
        let way = way + if self.negative { 4.0 } else { 0.0 };
        let fades = way * 10.0 + (much.clamp(0.0, 0.9) * 10.0).round();
        let cell = (self.cell.clamp(1.0, 16.0) * 4.0).round();
        let bend = ((self.bend.clamp(0.5, 1.9) - 0.5) / 0.075).round();
        let black = (self.black.clamp(0.0, 0.9) * 100.0).round();
        let gain = (self.gain.clamp(0.0, 3.0) * 33.0).round();
        Radius {
            top_left: FLAG + ((cell * 100.0 + black) * 20.0 + bend) * 4.0,
            top_right: packed(self.paper),
            bottom_right: packed(self.ink),
            bottom_left: gain * 10000.0 + fades * 100.0 + (self.clear.clamp(0.0, 1.0) * 99.0).round(),
        }
    }
}

/// The same with another part of the real picture.
pub fn cleared(r: Radius, clear: f32) -> Radius {
    let rest = (r.bottom_left / 100.0).floor() * 100.0;
    Radius { bottom_left: rest + (clear.clamp(0.0, 1.0) * 99.0).round(), ..r }
}
pub fn is_dotted(r: &Radius) -> bool {
    (3.3e7..5.0e7).contains(&r.top_left)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_numbers_survive_in_the_corners() {
        let d = Dots {
            paper: Color::BLACK,
            ink: Color::WHITE,
            negative: false,
            cell: 3.5,
            clear: 1.0,
            black: 0.29,
            gain: 3.0,
            bend: 0.65,
            fades: Fades::Round(0.4),
        };
        let r = d.corners();
        assert!(is_dotted(&r));
        assert_eq!((r.top_left - FLAG) / 4.0, ((14.0 * 100.0 + 29.0) * 20.0) + 2.0);
        assert_eq!(r.bottom_right, 16777215.0);
        assert_eq!(r.bottom_left, 993499.0);
        assert_eq!(cleared(r, 0.0).bottom_left, 993400.0);
        let r = Dots { negative: true, clear: 0.0, ..d }.corners();
        assert_eq!(r.bottom_left, 997400.0);
        assert!(!is_dotted(&crate::toning::toned(Color::BLACK, Color::WHITE, 1.0, 9.0)));
    }
}
