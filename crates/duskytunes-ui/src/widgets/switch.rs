//! The on/off switch. Each interface draws its own.

use super::fade::Fade;
use crate::face::{self, Face};
use crate::theme::{alpha, mix};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::{window, Border, Color, Element, Event, Length, Rectangle, Renderer, Size, Theme};
use std::time::Duration;

const SLIDE: Duration = Duration::from_millis(230);

fn measure(f: Face) -> Size {
    let (w, h) = match f {
        Face::Lithic => (48.0, 26.0),
        Face::Minimal => (44.0, 26.0),
        Face::Material => (54.0, 32.0),
        Face::Glass => (54.0, 30.0),
        Face::Magazine => (52.0, 24.0),
        Face::Arcade => (56.0, 28.0),
        Face::Comic => (58.0, 33.0),
        Face::Ink => (56.0, 28.0),
        Face::Metro => (62.0, 28.0),
        Face::Cosmos => (56.0, 28.0),
        Face::Scrapbook => (56.0, 30.0),
        Face::Deco => (58.0, 26.0),
        Face::Desktop => (60.0, 28.0),
        Face::Cinema => (60.0, 30.0),
        Face::Summit => (56.0, 27.0),
        Face::Piano => (52.0, 30.0),
        Face::Departures => (46.0, 30.0),
        Face::Pool => (54.0, 30.0),
        Face::Gallery => (54.0, 28.0),
        Face::Mercury => (56.0, 30.0),
        Face::Dither => (58.0, 28.0),
        Face::Blueprint => (62.0, 28.0),
        Face::Cards => (56.0, 32.0),
        Face::Prix => (62.0, 28.0),
        Face::Chrono => (58.0, 30.0),
    };
    Size::new(w, h)
}

#[derive(Clone, Copy)]
pub struct Inks {
    pub ink: Color,
    pub paper: Color,
    pub line: Color,
    pub tint: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub loud: Color,
}

pub struct Switch<M> {
    pub on: bool,
    pub inks: Inks,
    pub msg: M,
}

struct State {
    slide: Fade,
    hot: Fade,
    over: bool,
    pressed: bool,
}

/// `k`: how far it is on. `hot`: how far the pointer has lit it.
fn paint(r: &mut Renderer, b: Rectangle, f: Face, c: Inks, (k, hot, held): (f32, f32, bool)) {
    let mut quad = |x: f32, y: f32, w: f32, h: f32, ground: Color, border: Border| {
        let bounds = Rectangle { x: b.x + x, y: b.y + y, width: w, height: h };
        r.fill_quad(renderer::Quad { bounds, border, ..renderer::Quad::default() }, ground);
    };
    let edge =
        |color: Color, width: f32, radius: f32| Border { color, width, radius: radius.into() };
    let bare = |radius: f32| edge(Color::TRANSPARENT, 0.0, radius);
    let (w, h) = (b.width, b.height);
    // 1 in the middle of the way, 0 at both ends.
    let mid = 1.0 - (2.0 * k - 1.0).powi(2);
    let at = |from: f32, to: f32| from + (to - from) * k;
    match f {
        Face::Lithic => {
            let line = mix(mix(c.line, c.accent, k), c.accent, hot * 0.5);
            quad(0.0, 0.0, w, h, mix(c.tint, c.accent, k), edge(line, 1.0, -8.0));
            // The groove the stone slides in.
            let groove = mix(c.line, alpha(c.on_accent, 0.35), k);
            quad(10.0, h / 2.0 - 1.0, w - 20.0, 2.0, groove, bare(0.0));
            let (kw, kh) = (18.0 + 9.0 * mid, 18.0 - 4.0 * mid);
            let x = at(4.0, w - 4.0 - kw);
            quad(x, (h - kh) / 2.0, kw, kh, mix(c.ink, c.on_accent, k), bare(-6.0));
        }
        Face::Minimal => {
            let d = 12.0 + 2.0 * hot;
            let x = at(0.0, w - d);
            quad(0.0, h / 2.0 - 0.5, w, 1.0, c.line, bare(0.0));
            quad(0.0, h / 2.0 - 1.0, x, 2.0, c.accent, bare(0.0));
            let line = mix(alpha(c.ink, 0.7), c.accent, k);
            quad(x, (h - d) / 2.0, d, d, mix(c.paper, c.accent, k), edge(line, 1.5, d / 2.0));
        }
        Face::Material => {
            let line = mix(alpha(c.ink, 0.55), c.accent, k);
            quad(0.0, 0.0, w, h, mix(c.tint, c.accent, k), edge(line, 2.0, h / 2.0));
            let d = at(16.0, 24.0) + if held { 4.0 } else { 0.0 };
            let long = d + 12.0 * mid;
            let x = at(16.0, w - 16.0) - long / 2.0;
            let glow = alpha(mix(c.ink, c.accent, k), 0.14 * hot);
            quad(x - 8.0, (h - d) / 2.0 - 8.0, long + 16.0, d + 16.0, glow, bare(d / 2.0 + 8.0));
            let knob = mix(alpha(c.ink, 0.7), c.on_accent, k);
            quad(x, (h - d) / 2.0, long, d, knob, bare(d / 2.0));
        }
        Face::Glass => {
            let ground = mix(alpha(c.ink, 0.16 + 0.06 * hot), alpha(c.accent, 0.92), k);
            quad(0.0, 0.0, w, h, ground, edge(alpha(c.ink, 0.28), 1.0, h / 2.0));
            let (kw, kh) = (24.0 + 9.0 * mid, 24.0);
            let x = at(3.0, w - 3.0 - kw);
            let shade = alpha(Color::BLACK, 0.18);
            quad(x - 1.0, 4.0, kw + 2.0, kh + 1.0, shade, bare(kh / 2.0));
            let knob = mix(Color::WHITE, c.on_accent, k);
            quad(x, 3.0, kw, kh, knob, bare(kh / 2.0));
            // The light on its upper edge.
            quad(x + 6.0, 5.0, kw - 12.0, 5.0, alpha(Color::WHITE, 0.35), bare(2.5));
        }
        Face::Magazine => {
            quad(0.0, 0.0, w, h, alpha(c.accent, 0.14 * k), edge(c.ink, 1.0, 0.0));
            let kw = w / 2.0 - 3.0 + 8.0 * mid;
            let x = at(3.0, w - 3.0 - kw);
            quad(x, 3.0, kw, h - 6.0, mix(alpha(c.ink, 0.55 + 0.2 * hot), c.accent, k), bare(0.0));
        }
        Face::Arcade => {
            // It moves in steps of one big pixel.
            let step = |v: f32| (v / 4.0).round() * 4.0;
            quad(4.0, 0.0, w - 8.0, h, c.ink, bare(0.0));
            quad(0.0, 4.0, w, h - 8.0, c.ink, bare(0.0));
            quad(4.0, 4.0, w - 8.0, h - 8.0, c.paper, bare(0.0));
            let x = step(at(4.0, w - 24.0));
            quad(4.0, 4.0, x, h - 8.0, c.accent, bare(0.0));
            quad(x, 4.0, 20.0, h - 8.0, mix(c.ink, c.loud, k.max(hot * 0.5)), bare(0.0));
            quad(x + 4.0, 8.0, 4.0, 4.0, alpha(Color::WHITE, 0.6), bare(0.0));
        }
        Face::Comic => {
            let (w, h) = (w - 3.0, h - 3.0);
            let down = if held { 2.0 } else { 0.0 };
            quad(3.0, 3.0, w, h, c.ink, bare(h / 2.0));
            quad(down, down, w, h, mix(c.paper, c.accent, k), edge(c.ink, 3.0, h / 2.0));
            let past = k + 0.16 * (k * std::f32::consts::PI).sin();
            let (kw, kh) = (24.0 + 6.0 * mid, 24.0 - 5.0 * mid + 2.0 * hot);
            let x = 3.0 + (w - 6.0 - kw) * past;
            let knob = mix(c.loud, Color::WHITE, k);
            quad(x + down, (h - kh) / 2.0 + down, kw, kh, knob, edge(c.ink, 3.0, kh / 2.0));
        }
        Face::Ink => {
            // One stroke of the brush, heavier at its start, and a seal that is pressed on it.
            let stroke = alpha(c.ink, 0.28 + 0.12 * hot);
            quad(2.0, h / 2.0 - 3.0, w * 0.6, 6.0, stroke, bare(3.0));
            quad(w * 0.3, h / 2.0 - 1.5, w * 0.7 - 2.0, 3.0, stroke, bare(1.5));
            let d = 20.0 + 3.0 * mid;
            let x = at(0.0, w - d);
            quad(2.0, h / 2.0 - 3.0, x, 6.0, alpha(c.accent, 0.55 * k), bare(3.0));
            let line = mix(alpha(c.ink, 0.75), c.accent, k);
            quad(x, (h - d) / 2.0, d, d, mix(c.paper, c.accent, k), edge(line, 2.0, 5.0));
            quad(x + 7.0, h / 2.0 - 3.0, d - 14.0, 6.0, alpha(c.paper, k), bare(1.0));
        }
        Face::Cosmos => {
            // The moon on its orbit: a thin crescent at one end, full at the other.
            let line = alpha(mix(c.ink, c.accent, k), 0.45 + 0.25 * hot);
            quad(0.0, 0.0, w, h, alpha(c.accent, 0.16 * k), edge(line, 1.2, h / 2.0));
            let d = 20.0 + 2.0 * hot;
            let x = at(4.0, w - 4.0 - d);
            let y = (h - d) / 2.0;
            let lit = mix(alpha(c.ink, 0.8), c.accent, k);
            quad(x, y, d, d, lit, bare(d / 2.0));
            // The shadow slides off it and shrinks away behind.
            let s = d * (0.94 - 0.94 * k);
            if s > 0.5 {
                quad(x + d * 0.04, y + (d - s) / 2.0, s * 0.92, s, c.paper, bare(s / 2.0));
            }
            for (i, r) in [(0.30, 2.4), (0.52, 1.6)] {
                let there = (k - 0.6).max(0.0) * 2.5;
                quad(
                    w * i - 12.0 * k,
                    h * (0.35 + i * 0.5),
                    r,
                    r,
                    alpha(c.accent, there),
                    bare(r / 2.0),
                );
            }
        }
        Face::Scrapbook => {
            // A box drawn by pen. It is coloured in, and what slides in it is ticked.
            use super::scene::{scene, Kind};
            let all = Rectangle { x: b.x, y: b.y, width: w, height: h };
            let fill = Rectangle { x: b.x + 4.0, y: b.y + 6.0, width: w - 8.0, height: h - 12.0 };
            scene(Kind::Marker, &[k, 3.0, 1.5], &[alpha(c.accent, 0.5 * k)]).paint(r, fill);
            let p = [6.0, 1.0, 2.0, 5.0, 1.0, 0.0, 0.8 + 0.5 * hot, 0.0];
            scene(Kind::Pen, &p, &[c.ink]).paint(r, all);
            let d = 18.0 + 2.0 * hot;
            let at = Rectangle {
                x: b.x + at(6.0, w - 6.0 - d),
                y: b.y + (h - d) / 2.0,
                width: d,
                height: d,
            };
            r.fill_quad(
                renderer::Quad {
                    bounds: at,
                    border: edge(c.ink, 2.0, 3.0),
                    ..renderer::Quad::default()
                },
                mix(c.paper, c.accent, k),
            );
            if k > 0.3 {
                r.with_layer(at.expand(4.0), |r| {
                    let p = [5.0, (k - 0.3) / 0.7, 2.4, 2.0, 1.0, 0.0, 0.5, 0.0];
                    scene(Kind::Pen, &p, &[c.on_accent]).paint(r, at.shrink(1.0));
                });
            }
        }
        Face::Deco => {
            // A diamond that slides through a frame and is gilded on its way.
            use super::scene::{scene, Kind};
            let gold = mix(alpha(c.ink, 0.6), c.accent, k);
            let cut = crate::face::steps(5.0);
            quad(0.0, 0.0, w, h, alpha(c.accent, 0.12 * k + 0.05 * hot), edge(gold, 1.4, cut));
            let from = 12.0;
            quad(from, h / 2.0 - 0.5, w - 2.0 * from, 1.0, alpha(gold, 0.55), bare(0.0));
            quad(from, h / 2.0 - 1.5, (w - 2.0 * from) * k, 3.0, c.accent, bare(0.0));
            let (d, x) = (26.0, at(1.0, w - 27.0));
            let area = Rectangle { x: b.x + x, y: b.y + (h - d) / 2.0, width: d, height: d };
            r.with_layer(area.expand(2.0), |r| {
                let p = [13.0 + hot, 0.0, 0.0];
                scene(Kind::Gem, &p, &[c.paper]).paint(r, area);
                scene(Kind::Gem, &[10.5 + hot, 0.0, 0.26], &[gold]).paint(r, area);
            });
        }
        // A snap hook whose sleeve is screwed shut.
        Face::Summit => {
            use super::scene::{scene, Kind};
            let g = crate::face::alp(c.paper, c.ink, c.accent);
            let off = mix(c.paper, c.ink, if g.night { 0.46 } else { 0.42 });
            let inks = [
                g.red,
                off,
                g.metal,
                alpha(Color::BLACK, if g.night { 0.6 } else { 0.34 }),
                alpha(Color::WHITE, 0.8),
                alpha(c.ink, 0.06),
            ];
            scene(Kind::Link, &[k, hot, f32::from(held)], &inks).paint(r, b);
        }
        // A pedal that goes down.
        Face::Piano => {
            use super::scene::{scene, Kind};
            let g = crate::face::grand(c.paper, c.ink, c.accent);
            let off = mix(c.paper, c.ink, if g.night { 0.42 } else { 0.46 });
            let inks = [
                g.brass,
                alpha(c.ink, 0.2),
                off,
                alpha(Color::BLACK, 0.5),
                alpha(Color::WHITE, 0.7),
            ];
            scene(Kind::Pedal, &[k, hot, f32::from(held)], &inks).paint(r, b);
        }
        // One flap falls over its hinge: a dash, or a tick.
        Face::Departures => {
            use super::scene::{scene, Kind};
            let g = crate::face::airport(c.paper, c.ink, c.accent);
            let inks = [g.upper, g.sign, g.letter, g.on_sign, g.gap, alpha(Color::BLACK, 0.5)];
            scene(Kind::Flap, &[k, hot, f32::from(held)], &inks).paint(r, b);
        }
        // A small pool that is filled, and a ball that rolls through it.
        Face::Pool => {
            use super::scene::{scene, Kind};
            let g = crate::face::basin(c.paper, c.ink, c.accent);
            let dry = mix(c.paper, c.ink, 0.16);
            let line = if g.night { g.edge } else { mix(c.paper, c.ink, 0.1) };
            let inks = [g.water, g.light, line, dry, g.red, g.white, alpha(Color::BLACK, 0.34)];
            scene(Kind::Paddling, &[k, hot, f32::from(held)], &inks).paint(r, b);
        }
        // A lamp runs along its track and goes on.
        Face::Gallery => {
            use super::scene::{scene, Kind};
            let p = [k, hot, f32::from(held)];
            let on = mix(c.accent, c.paper, 0.0);
            let inks = [alpha(c.ink, 0.85), alpha(c.ink, 0.5), Color::WHITE, on, c.on_accent];
            scene(Kind::Dimmer, &p, &inks).paint(r, b);
        }
        // The drop runs over to the other side.
        Face::Mercury => {
            use super::scene::{scene, Kind};
            let [dark, bright] = crate::face::metal(c.accent);
            let p = [k, hot, f32::from(held)];
            let inks = [dark, bright, alpha(c.ink, 0.5), c.accent];
            scene(Kind::Joins, &p, &inks).paint(r, b);
        }
        // The dots gather on the side it is pushed away from.
        Face::Dither => {
            use super::scene::{scene, Kind};
            let p = [k, hot, f32::from(held)];
            scene(Kind::Toggle, &p, &[c.ink, c.accent, c.paper]).paint(r, b);
        }
        // The sign for a switch on a circuit diagram: a lever that closes the line.
        Face::Blueprint => {
            use super::scene::{scene, Kind};
            let p = [k, hot, f32::from(held)];
            scene(Kind::Contact, &p, &[c.ink, c.accent, c.paper]).paint(r, b);
        }
        // A card that is turned over on its way, with a heart on its face.
        Face::Cards => {
            use super::scene::{scene, Kind};
            let line = mix(alpha(c.ink, 0.36 + 0.3 * hot), c.accent, k);
            quad(0.0, 3.0, w, h - 6.0, mix(c.tint, alpha(c.accent, 0.3), k), edge(line, 1.0, 7.0));
            let (cw, ch) =
                (19.0 + if held { 1.5 } else { 0.0 }, 27.0 + if held { 2.0 } else { 0.0 });
            let x = b.x + at(6.0 + 9.5, w - 6.0 - 9.5);
            let mid = iced::Point::new(x, b.y + h / 2.0);
            let dark = crate::theme::luma(c.paper) < 0.4;
            let light = Color::from_rgb8(252, 248, 238);
            let red = crate::ui::faces::cards::rich(c.accent, 5.2);
            let shadow = alpha(Color::BLACK, if dark { 0.4 } else { 0.24 });
            let inks = [light, c.ink, red, red, alpha(light, 0.75), shadow];
            let area = |r: f32| Rectangle::new(mid, iced::Size::ZERO).expand(r);
            let p = [0.0, cw, ch, 1.0 - k, 0.0, 0.0, 2.0, 0.0];
            scene(Kind::Leaf, &p, &inks).paint(r, area(26.0));
            let thin = (std::f32::consts::PI * (1.0 - k)).cos();
            if thin > 0.05 {
                r.with_layer(b, |r| {
                    scene(Kind::Suit, &[1.0, 0.0, 1.0 - thin], &[red]).paint(r, area(7.0));
                });
            }
        }
        // A plate races over the line to the other side.
        Face::Prix => {
            use super::scene::{scene, Kind};
            const LEAN: f32 = 7.0;
            let line = mix(alpha(c.ink, 0.45 + 0.3 * hot), c.accent, k);
            let area = |x: f32, y: f32, w: f32, h: f32| Rectangle {
                x: b.x + x,
                y: b.y + y,
                width: w,
                height: h,
            };
            let none = Color::TRANSPARENT;
            let all = area(0.0, 0.0, w, h);
            // The flag lies where the plate stood.
            let dark = [c.tint, none, alpha(c.ink, 0.8), alpha(c.paper, 0.9)];
            scene(Kind::Slant, &[LEAN, 14.0, 0.0, 0.0, 7.0], &dark).paint(r, all);
            let gone = k.max(0.001);
            scene(Kind::Slant, &[LEAN, 0.0, 0.0, gone], &[alpha(c.accent, k.min(0.92))])
                .paint(r, area(14.0 * k, 0.0, w - 14.0 * k, h));
            scene(Kind::Slant, &[LEAN, 0.0, 1.6], &[none, line]).paint(r, all);
            let wide = 25.0 + 6.0 * (k * (1.0 - k) * 4.0) + if held { 2.0 } else { 0.0 };
            let x = at(3.0, w - wide - 3.0);
            let knob = mix(c.ink, c.on_accent, k);
            scene(Kind::Slant, &[LEAN * 0.8], &[knob]).paint(r, area(x, 3.5, wide, h - 7.0));
        }
        // A small dial that rolls to the other side, so its hand turns with it.
        Face::Chrono => {
            let line = mix(alpha(c.ink, 0.36 + 0.3 * hot), c.accent, k);
            quad(0.0, 0.0, w, h, mix(c.tint, c.accent, k), edge(line, 1.2, h / 2.0));
            let mark = mix(alpha(c.ink, 0.5), alpha(c.on_accent, 0.75), k);
            for i in 0..5 {
                let tall = if i == 2 { 8.0 } else { 5.0 };
                quad(16.2 + i as f32 * 6.4, (h - tall) / 2.0, 1.2, tall, mark, bare(0.0));
            }
            let d = 24.0 + if held { 2.0 } else { 0.0 };
            let x = at(3.0, w - 27.0) - (d - 24.0) / 2.0;
            let y = (h - d) / 2.0;
            let rim = mix(mix(c.ink, c.paper, 0.3), c.on_accent, k);
            let face = mix(c.paper, c.on_accent, k);
            quad(x, y, d, d, face, edge(rim, 2.0, d / 2.0));
            // Its middle lies a little below that of the picture.
            let size = 25.0;
            let hand = Rectangle {
                x: b.x + x + (d - size) / 2.0,
                y: b.y + h / 2.0 - size * 18.5 / 34.0,
                width: size,
                height: size,
            };
            let none = Color::TRANSPARENT;
            let ink = mix(c.ink, c.accent, k);
            let clip = Rectangle { x: b.x + x, y: b.y + y, width: d, height: d };
            r.with_layer(clip, |r| {
                use super::scene::{scene, Kind};
                scene(Kind::Lap, &[(0.75 + 0.5 * k).fract(), -1.0, 0.5], &[none, none, ink])
                    .paint(r, hand);
            });
        }
        // One picture on a strip of film is pushed along.
        Face::Cinema => {
            let line = mix(alpha(c.ink, 0.3 + 0.3 * hot), c.accent, k);
            quad(0.0, 0.0, w, h, mix(c.tint, c.accent, k), edge(line, 1.0, 3.0));
            let hole = mix(alpha(c.ink, 0.34), alpha(c.on_accent, 0.6), k);
            for i in 0..7 {
                let x = 5.0 + i as f32 * 7.6;
                quad(x, 3.0, 4.4, 2.8, hole, bare(1.0));
                quad(x, h - 5.8, 4.4, 2.8, hole, bare(1.0));
            }
            let kw = 24.0 + if held { 3.0 } else { 0.0 };
            let x = at(3.0, w - 3.0 - kw);
            let knob = mix(c.ink, c.on_accent, k);
            quad(x, 7.5, kw, h - 15.0, knob, bare(1.5));
            // The horizon of a landscape, with its sun up when it is on.
            let sun = 5.0;
            let y = h / 2.0 + 3.0 - 5.0 * k;
            quad(
                x + kw / 2.0 - sun / 2.0,
                y - 1.0,
                sun,
                sun.min(h - 10.5 - y),
                mix(c.paper, c.accent, k),
                bare(sun / 2.0),
            );
            quad(x + 3.0, h - 11.0, kw - 6.0, 1.4, mix(c.paper, c.accent, k), bare(0.0));
        }
        Face::Desktop => {
            // A block that is pushed along a well. The part behind it lights up.
            use crate::face::{RAISED, SUNK};
            let well = mix(c.paper, c.ink, 0.16);
            quad(0.0, 0.0, w, h, well, edge(c.ink, 1.0, SUNK));
            let (kw, kh) = (26.0, h - 6.0);
            let x = at(3.0, w - 3.0 - kw).round();
            quad(3.0, 3.0, x, kh, crate::theme::deep(c.accent, 6.5), bare(0.0));
            let block = mix(c.paper, Color::WHITE, 0.12 * hot);
            quad(x, 3.0, kw, kh, block, edge(c.ink, 1.0, RAISED));
            for i in 0..3 {
                let x = x + kw / 2.0 - 5.0 + i as f32 * 4.0;
                quad(x, 9.0, 2.0, h - 18.0, alpha(c.ink, 0.45 + 0.25 * k), bare(0.0));
            }
        }
        Face::Metro => {
            // A short line with two stations, and one carriage that goes between them.
            let y = h - 9.0;
            quad(6.0, y - 3.0, w - 12.0, 6.0, alpha(c.ink, 0.3), bare(3.0));
            quad(6.0, y - 3.0, (w - 12.0) * k, 6.0, c.accent, bare(3.0));
            for x in [0.0, w - 14.0] {
                quad(x, y - 7.0, 14.0, 14.0, c.paper, edge(c.ink, 3.0, 7.0));
            }
            let (kw, kh) = (28.0, 17.0 + hot);
            let x = at(1.0, w - 1.0 - kw);
            let body = mix(c.paper, c.accent, k);
            quad(x, y - 1.0 - kh, kw, kh, body, edge(c.ink, 2.0, 5.0));
            let glass = mix(c.ink, c.on_accent, k);
            for i in 0..3 {
                quad(x + 5.0 + i as f32 * 6.5, y + 3.0 - kh, 5.0, 6.0, glass, bare(1.5));
            }
        }
    }
}

impl<M: Clone> Widget<M, Theme, Renderer> for Switch<M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State {
            slide: Fade::resting(self.on),
            hot: Fade::default(),
            over: false,
            pressed: false,
        })
    }
    fn size(&self) -> Size<Length> {
        {
            let s = measure(face::now());
            Size::new(Length::Fixed(s.width), Length::Fixed(s.height))
        }
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(measure(face::now()))
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        let s = tree.state.downcast_mut::<State>();
        let over = cursor.is_over(layout.bounds());
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                s.pressed = true;
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if s.pressed => {
                s.pressed = false;
                if over {
                    shell.publish(self.msg.clone());
                    shell.capture_event();
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                s.over = over;
                let moving = s.slide.step(self.on, *now, SLIDE);
                if s.hot.step(over, *now, super::fade::QUICK) || moving {
                    shell.request_redraw();
                }
            }
            _ => {}
        }
        if over != s.over {
            shell.request_redraw();
        }
    }
    fn draw(
        &self,
        tree: &Tree,
        r: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let (b, s) = (layout.bounds(), tree.state.downcast_ref::<State>());
        paint(r, b, face::now(), self.inks, (s.slide.at, s.hot.at, s.pressed));
    }
    fn mouse_interaction(
        &self,
        _: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}

impl<'a, M: Clone + 'a> From<Switch<M>> for Element<'a, M> {
    fn from(s: Switch<M>) -> Self {
        Element::new(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_only_moves_when_it_changes() {
        let t = std::time::Instant::now();
        let mut f = Fade::resting(true);
        assert!(!f.step(true, t, SLIDE) && f.at == 1.0);
        assert!(f.step(false, t, SLIDE));
        assert!(!f.step(false, t + SLIDE, SLIDE) && f.at == 0.0);
    }
}
