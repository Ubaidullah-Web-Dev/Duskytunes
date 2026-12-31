//! Duskytunes: a light that falls on words. Whatever text is drawn while it shines takes on its
//! colour where the light reaches it.

use crate::core::{Color, Point, Rectangle};
use std::cell::Cell;

#[derive(Debug, Clone, Copy)]
pub struct Light {
    /// Where it comes from. It shines to the right.
    pub at: Point,
    /// Half its width there, and how much wider it gets on every pixel.
    pub wide: f32,
    pub spread: f32,
    pub reach: f32,
    pub color: Color,
    /// How much words lose where it does not shine.
    pub dim: f32,
}

thread_local! {
    static LIGHT: Cell<Option<Light>> = const { Cell::new(None) };
}

pub fn lit<T>(light: Light, draw: impl FnOnce() -> T) -> T {
    let was = LIGHT.replace(Some(light));
    let out = draw();
    LIGHT.set(was);
    out
}

/// For words on a ground of their own.
pub fn unlit<T>(draw: impl FnOnce() -> T) -> T {
    let was = LIGHT.replace(None);
    let out = draw();
    LIGHT.set(was);
    out
}

/// How wide the pieces of a word are that have one colour each.
const PIECE: f32 = 9.0;

fn soft(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Light {
    /// How bright it is at this place, 0 to 1.
    fn on(&self, p: Point) -> f32 {
        let far = p.x - self.at.x;
        if far < 0.0 || far > self.reach {
            return 0.0;
        }
        let half = (self.wide + far * self.spread).max(1.0);
        let side = 1.0 - soft(((p.y - self.at.y).abs() / half - 0.72) / 0.6);
        side * (1.0 - soft((far / self.reach - 0.55) / 0.45))
    }
}

/// Cuts words into pieces and says which colour each has. `false`: no light reaches them.
pub(crate) fn pieces(
    words: Rectangle,
    clip: Rectangle,
    color: Color,
    mut draw: impl FnMut(Rectangle, Color),
) -> bool {
    let Some(light) = LIGHT.get().filter(|l| l.color.a > 0.0) else {
        return false;
    };
    let inside = words.center_y();
    let far = (inside - light.at.y).abs();
    if far > light.wide + light.reach * light.spread {
        return false;
    }
    let unlit = Color {
        a: color.a * (1.0 - light.dim),
        ..color
    };
    let from = words.x.max(light.at.x);
    let to = (words.x + words.width).min(light.at.x + light.reach);
    let y = inside;
    // Letters may reach a little out of their place.
    let all = words.expand(40.0);
    if to <= from || light.on(Point::new((from + to) / 2.0, y)).max(light.on(Point::new(from, y))) <= 0.0 {
        draw(clip, unlit);
        return true;
    }
    let mut part = |a: f32, b: f32, c: Color| {
        let strip = Rectangle { x: a, width: b - a, ..all };
        let strip = if clip.width.is_finite() {
            strip.intersection(&clip)
        } else {
            Some(strip)
        };
        if let Some(strip) = strip {
            draw(strip, c);
        }
    };
    part(all.x, from, unlit);
    let n = ((to - from) / PIECE).ceil().max(1.0);
    for i in 0..n as usize {
        let at = |i: usize| from + (to - from) * i as f32 / n;
        let (a, b) = (at(i), at(i + 1));
        let k = light.on(Point::new((a + b) / 2.0, y)) * light.color.a;
        let mix = |a: f32, b: f32| a + (b - a) * k;
        let c = Color {
            r: mix(color.r, light.color.r),
            g: mix(color.g, light.color.g),
            b: mix(color.b, light.color.b),
            a: mix(unlit.a, 1.0),
        };
        part(a, b, c);
    }
    part(to, all.x + all.width, unlit);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_change_only_where_the_light_is() {
        let light = Light {
            at: Point::new(100.0, 20.0),
            wide: 5.0,
            spread: 0.1,
            reach: 200.0,
            color: Color::WHITE,
            dim: 0.0,
        };
        let words = Rectangle { x: 80.0, y: 10.0, width: 300.0, height: 20.0 };
        let mut all = Vec::new();
        assert!(!pieces(words, words, Color::BLACK, |r, c| all.push((r, c))));
        assert!(lit(light, || pieces(words, words, Color::BLACK, |r, c| all.push((r, c)))));
        assert!(all.windows(2).all(|p| (p[0].0.x + p[0].0.width - p[1].0.x).abs() < 0.01));
        assert_eq!((all[0].1, all[all.len() - 1].1), (Color::BLACK, Color::BLACK));
        assert!(all[2].1.r > 0.9, "bright near the lamp");
        let away = Rectangle { y: 200.0, ..words };
        assert!(!lit(light, || pieces(away, away, Color::BLACK, |_, _| {})));
    }
}
