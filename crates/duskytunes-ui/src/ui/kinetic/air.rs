//! What is in the air of the room: dust, petals, sparks. It is always around the camera, some of it
//! near and some far, so that every move of the camera can be felt. Quick ones turn into streaks.

use super::letters::{sprite, Sprite};
use super::space::{v3, Eye, Flat, Stand, Turn};
use super::{chance, soft};
use iced::advanced::image::{Image, Renderer as _};
use iced::{Color, Point, Rectangle, Renderer, Size};
use iced_wgpu::posing::posed;

#[derive(Debug, Clone, Copy)]
pub struct Air {
    pub sprites: &'static [Sprite],
    pub many: usize,
    /// How large one is where the words are, in pixels of a window 1000 high.
    pub size: f32,
    /// Where they drift, in the same pixels each second.
    pub drift: (f32, f32),
    pub see: f32,
}

/// How far the room with all of them reaches, in distances of the camera.
const WIDE: f32 = 2.5;

/// `time` in seconds. `k`: how visible all of it is. `near`: those before the words, else the ones
/// behind them. `size`: how large the line is that the camera looks at.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    r: &mut Renderer,
    air: &Air,
    eye: &Eye,
    time: f32,
    tall: f32,
    inks: &[Color],
    k: f32,
    near: bool,
) {
    let room = eye.far * WIDE;
    let look = eye.look;
    let ahead = look.turn.turns(v3(0.0, 0.0, 1.0));
    let from = look.at - ahead * (eye.far / look.zoom);
    // The middle of the room lies before the camera, nobody sees what is behind it.
    let mid = from + ahead * (room * 0.42);
    let unit = tall / 1000.0;
    let edge = |v: f32| 1.0 - soft((v.abs() - 0.38) / 0.12);
    for i in 0..air.many {
        let c = |k: usize| chance(i * 13 + k);
        let pace = 1.0 + 0.5 * c(5);
        let sway = (time * (0.4 + 0.25 * c(6)) + i as f32).sin() * 14.0 * unit;
        let at = v3(
            c(0) * room * 0.5 + air.drift.0 * unit * time * pace + sway,
            c(1) * room * 0.5 + air.drift.1 * unit * time * pace + sway * 0.4,
            c(2) * room * 0.5,
        );
        let part = |a: f32, m: f32| ((a - m) / room + 0.5).rem_euclid(1.0) - 0.5;
        let off = [part(at.x, mid.x), part(at.y, mid.y), part(at.z, mid.z)];
        let see = edge(off[0]) * edge(off[1]) * edge(off[2]);
        let place = mid + v3(off[0], off[1], off[2]) * room;
        let Some((on, deep)) = eye.sees(place).filter(|_| see > 0.01) else { continue };
        let deep = deep * look.zoom;
        if (deep < 0.86) != near || !eye.screen.expand(60.0).contains(on) {
            continue;
        }
        // What is close is large, soft and faint, and never right in the face.
        let see = see * soft((deep - 0.16) / 0.3) * if near { 0.55 } else { 1.0 };
        let blink = 0.75 + 0.25 * (time * (0.9 + 0.5 * c(8)) + i as f32 * 1.7).sin();
        let kind = air.sprites[i % air.sprites.len()];
        let ink = inks[i % inks.len()];
        let a = ink.a * see * k * air.see * blink;
        if a < 0.012 {
            continue;
        }
        let size = air.size * unit * (1.0 + 0.6 * c(3));
        let flat = matches!(kind, Sprite::Petal | Sprite::Sheet | Sprite::Suit(_));
        // Paper turns over while it falls. Everything else always faces us.
        let turn = if flat {
            let t = time * (0.5 + 0.4 * c(4)) + i as f32;
            look.turn.then(Turn::of(t.sin() * 1.1, (t * 0.8).cos() * 1.1, t * 0.6))
        } else if kind == Sprite::Streak {
            look.turn
        } else {
            look.turn.then(Turn::of(0.0, 0.0, 0.1 * c(7)))
        };
        let is = Flat::new(Stand::new(place, turn, 1.0));
        let v = v3(air.drift.0, air.drift.1, 0.0) * (unit * pace * super::SHUTTER);
        let was = Flat { at: is.at - v, ..is };
        let half = size * if kind == Sprite::Streak { 2.4 } else { 1.0 };
        let Some((mut p, _)) = eye.poses(is, was, (half, half * 2.5)) else { continue };
        p.tint = [ink.r, ink.g, ink.b, if kind == Sprite::Drop { 0.25 } else { 1.0 }];
        let smear = p.smear[0][0].hypot(p.smear[0][1]);
        // A streak is as bright as the dot it comes from, only longer.
        let a = a * (1.0 + smear / half * 0.35).min(1.7);
        let area = Rectangle::new(Point::new(-half, -half), Size::new(2.0 * half, 2.0 * half));
        let room = area.expand(smear * 0.5 + 1.0);
        posed(p, || r.draw_image(Image::new(sprite(kind)).opacity(a.min(1.0)), area, room));
    }
}
