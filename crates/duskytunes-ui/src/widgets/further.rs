//! The key beside the name of a row, which opens all of it on a page of its own. Every interface
//! has its own, and each answers the pointer in its own way.

use super::fade::{Fade, QUICK};
use super::scene::{scene, waits, Kind};
use super::slider::Inks;
use super::{icon, label};
use crate::face::{self, steps, Face};
use crate::theme::{alpha, metal, mix};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::border::Radius;
use iced::{
    window, Border, Color, Element, Event, Length, Padding, Point, Rectangle, Renderer, Shadow,
    Size, Theme, Vector,
};

/// What the row holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum About {
    Things,
    Lists,
    People,
}

struct Further<'a, M> {
    /// The words, and the arrow after them.
    parts: [Element<'a, M>; 2],
    inks: Inks,
    msg: M,
}

fn words(about: About) -> &'static str {
    use About::{Lists, People};
    match (face::now(), about) {
        (Face::Lithic | Face::Ink, _) => "See all",
        (Face::Minimal, _) => "All",
        (Face::Material, _) => "Show all",
        (Face::Glass, _) => "View all",
        (Face::Magazine, Lists) => "Dive in",
        (Face::Magazine, _) => "Read on",
        (Face::Arcade, People) => "ALL PLAYERS",
        (Face::Arcade, _) => "MORE",
        (Face::Comic, People) => "MEET THEM ALL!",
        (Face::Comic, _) => "SEE THEM ALL!",
        (Face::Metro, _) => "All stops",
        (Face::Cosmos, _) => "Explore",
        (Face::Scrapbook, _) => "turn the page",
        (Face::Deco, People) => "Full cast",
        (Face::Deco, _) => "Full programme",
        (Face::Desktop, People) => "Address book",
        (Face::Desktop, _) => "Open folder",
        (Face::Cinema, People) => "MEET THE CAST",
        (Face::Cinema, Lists) => "ALL SHOWINGS",
        (Face::Cinema, _) => "KEEP ROLLING",
        (Face::Summit, People) => "The whole rope",
        (Face::Summit, Lists) => "All the maps",
        (Face::Summit, _) => "Follow the marks",
        (Face::Piano, People) => "All the players",
        (Face::Piano, Lists) => "All the scores",
        (Face::Piano, _) => "Lift the lid",
        (Face::Departures, People) => "All passengers",
        (Face::Departures, Lists) => "All flights",
        (Face::Departures, _) => "To all gates",
        (Face::Pool, People) => "The whole team",
        (Face::Pool, Lists) => "All the lanes",
        (Face::Pool, _) => "Dive in",
        (Face::Gallery, People) => "All portraits",
        (Face::Gallery, Lists) => "The whole wall",
        (Face::Gallery, _) => "Into the next room",
        (Face::Mercury, People) => "Meet them all",
        (Face::Mercury, Lists) => "Let them flow",
        (Face::Mercury, _) => "Show more",
        (Face::Dither, People) => "All faces",
        (Face::Dither, Lists) => "Every playlist",
        (Face::Dither, _) => "See all of them",
        (Face::Blueprint, People) => "Everyone",
        (Face::Blueprint, Lists) => "All sheets",
        (Face::Blueprint, _) => "The full set",
        (Face::Cards, People) => "The full court",
        (Face::Cards, Lists) => "Every hand",
        (Face::Cards, _) => "The whole deck",
        (Face::Prix, People) => "Every driver",
        (Face::Prix, Lists) => "All pit boards",
        (Face::Prix, _) => "The full grid",
        (Face::Chrono, People) => "Everyone",
        (Face::Chrono, Lists) => "The whole collection",
        (Face::Chrono, _) => "Show the rest",
    }
}

/// `f`: the letters it is written in, and how large.
pub fn further<'a, M: Clone + 'a>(
    about: About,
    (font, size): (iced::Font, f32),
    inks: Inks,
    msg: M,
) -> Element<'a, M> {
    let arrow = if face::now() == Face::Arcade { "play" } else { "arrow-right" };
    let words = label(words(about)).font(font).size(size).line_height(1.2);
    let parts = [words.into(), icon(arrow, (size * ratio()).round()).into()];
    Element::new(Further { parts, inks, msg })
}

/// The arrow beside the letters.
fn ratio() -> f32 {
    match face::now() {
        Face::Scrapbook => 0.72,
        Face::Comic | Face::Material | Face::Glass => 1.0,
        _ => 0.9,
    }
}
fn room() -> Padding {
    let (y, left, right) = match face::now() {
        Face::Lithic => (7.0, 13.0, 11.0),
        Face::Minimal => (6.0, 0.0, 2.0),
        Face::Material => (7.0, 18.0, 7.0),
        Face::Glass => (7.0, 17.0, 7.0),
        Face::Magazine => (6.0, 2.0, 2.0),
        Face::Arcade => (11.0, 14.0, 13.0),
        Face::Comic => (9.0, 15.0, 12.0),
        Face::Ink => (8.0, 4.0, 4.0),
        Face::Metro => (7.0, 15.0, 7.0),
        Face::Cosmos => (9.0, 4.0, 4.0),
        Face::Scrapbook => (3.0, 10.0, 10.0),
        Face::Deco => (9.0, 20.0, 18.0),
        Face::Desktop => (6.0, 13.0, 11.0),
        Face::Cinema => (8.0, 2.0, 2.0),
        Face::Summit => (10.0, 35.0, 12.0),
        Face::Piano => (9.0, 17.0, 14.0),
        Face::Departures => (9.0, 15.0, 13.0),
        Face::Pool => (9.0, 21.0, 15.0),
        Face::Gallery => (9.0, 15.0, 13.0),
        Face::Mercury => (8.0, 17.0, 15.0),
        Face::Dither => (8.0, 2.0, 2.0),
        Face::Blueprint => (9.0, 3.0, 3.0),
        Face::Cards => (8.0, 17.0, 15.0),
        Face::Prix => (7.0, 20.0, 16.0),
        Face::Chrono => (8.0, 4.0, 9.0),
    };
    Padding { top: y, bottom: y, left, right }
}
/// Between the words and the arrow, and what the arrow's own round ground adds to it.
fn gap() -> (f32, f32) {
    match face::now() {
        Face::Material | Face::Glass | Face::Metro => (11.0, 6.0),
        Face::Minimal => (30.0, 0.0),
        Face::Summit => (12.0, 0.0),
        Face::Piano => (13.0, 0.0),
        Face::Departures => (25.0, 0.0),
        Face::Pool => (10.0, 0.0),
        Face::Gallery => (11.0, 0.0),
        Face::Mercury => (10.0, 0.0),
        Face::Dither => (12.0, 0.0),
        Face::Blueprint => (12.0, 0.0),
        Face::Cards => (11.0, 0.0),
        Face::Prix => (10.0, 0.0),
        Face::Chrono => (17.0, 0.0),
        Face::Arcade | Face::Comic => (9.0, 0.0),
        _ => (8.0, 0.0),
    }
}

#[derive(Default)]
struct State {
    hot: Fade,
    down: Fade,
    over: bool,
    pressed: bool,
}

fn quad(r: &mut Renderer, bounds: Rectangle, c: Color, border: Border) {
    r.fill_quad(renderer::Quad { bounds, border, snap: false, ..renderer::Quad::default() }, c);
}
fn edge(color: Color, width: f32, radius: impl Into<Radius>) -> Border {
    Border { color, width, radius: radius.into() }
}

impl<M: Clone> Further<'_, M> {
    /// The ground of it, and the colours of the words and the arrow on it.
    fn ground(
        &self,
        r: &mut Renderer,
        b: Rectangle,
        arrow: Rectangle,
        k: f32,
        down: f32,
    ) -> [Color; 2] {
        let c = self.inks;
        let none = Color::TRANSPARENT;
        let flat = edge(none, 0.0, 0.0);
        let foot = |x: f32, wide: f32, up: f32, h: f32| Rectangle {
            x: b.x + x,
            y: b.y + b.height - up,
            width: wide.max(0.0),
            height: h,
        };
        // What lies under the arrow alone.
        let disc = |grow: f32| {
            let d = b.height - 8.0 + grow;
            let m = arrow.center();
            Rectangle { x: m.x - d / 2.0, y: m.y - d / 2.0, width: d, height: d }
        };
        match face::now() {
            // A slab with cut corners that is painted from the left.
            Face::Lithic => {
                quad(r, b, alpha(c.ink, 0.05), edge(alpha(c.ink, 0.22), 1.0, -7.0));
                if k > 0.0 {
                    let area = Rectangle { width: b.width * k, ..b };
                    r.with_layer(area, |r| quad(r, b, c.accent, edge(none, 0.0, -7.0)));
                }
                [mix(alpha(c.ink, 0.78), c.on_accent, k); 2]
            }
            // The line to the arrow gets longer.
            Face::Minimal => {
                let y = arrow.center_y();
                let from = arrow.x - 22.0;
                let line =
                    Rectangle { x: from, y: y - 0.75, width: 22.0 + 9.0 * k + 6.0, height: 1.5 };
                quad(r, line, mix(alpha(c.ink, 0.6), c.accent, k), flat);
                [mix(alpha(c.ink, 0.72), c.ink, k), mix(alpha(c.ink, 0.6), c.accent, k)]
            }
            // The ends turn from round to square.
            Face::Material => {
                let round = b.height / 2.0 + (12.0 - b.height / 2.0) * k;
                quad(r, b, mix(c.paper, c.accent, 0.2 + 0.1 * k), edge(none, 0.0, round));
                let d = disc(2.0 * k);
                quad(r, d, c.accent, edge(none, 0.0, d.width / 2.0 + (9.0 - d.width / 2.0) * k));
                [c.ink, c.on_accent]
            }
            Face::Glass => {
                let q = renderer::Quad {
                    bounds: b,
                    border: edge(alpha(Color::WHITE, 0.34 + 0.2 * k), 1.0, b.height / 2.0),
                    shadow: Shadow {
                        color: alpha(Color::BLACK, 0.12 + 0.08 * k),
                        offset: Vector::new(0.0, 4.0),
                        blur_radius: 14.0,
                    },
                    snap: false,
                };
                r.fill_quad(q, alpha(Color::WHITE, 0.14 + 0.12 * k));
                let d = disc(0.0);
                // The bead grows into the whole capsule.
                let x = d.x + (b.x + 4.0 - d.x) * k;
                let bead = Rectangle { x, width: d.x + d.width - x, ..d };
                quad(r, bead, alpha(Color::WHITE, 0.92), edge(none, 0.0, d.height / 2.0));
                let dark = Color::from_rgb(0.12, 0.08, 0.2);
                [mix(c.ink, dark, k), dark]
            }
            // Two rules, the lower one gets thick.
            Face::Magazine => {
                quad(r, foot(0.0, b.width, 3.0, 1.0), alpha(c.ink, 0.35), flat);
                let thick = 3.0;
                quad(r, foot(0.0, b.width * k, 2.0 + thick / 2.0, thick), c.accent, flat);
                [mix(c.ink, c.accent, k); 2]
            }
            // A key that goes down.
            Face::Arcade => {
                let s = 4.0;
                let dark = mix(c.accent, Color::BLACK, 0.42);
                let low = Rectangle { x: b.x, y: b.y + s, width: b.width, height: b.height - s };
                quad(r, low, dark, flat);
                let y = (s * down / 2.0).round() * 2.0;
                let top = Rectangle { y: b.y + y, height: b.height - s, ..b };
                quad(r, top, mix(c.accent, Color::WHITE, 0.24 * k), flat);
                let light = Rectangle { height: 2.0, ..top };
                quad(r, light, alpha(Color::WHITE, 0.45), flat);
                [c.on_accent; 2]
            }
            // A caption that jumps out of the page.
            Face::Comic => {
                let far = 3.0 + 3.0 * k - 4.0 * down;
                let up = Vector::new(-1.5, -1.5) * (k - down);
                quad(r, b + Vector::new(far, far) + up, c.ink, flat);
                quad(r, b + up, mix(c.loud, Color::WHITE, 0.3 * k), edge(c.ink, 3.0, 0.0));
                [face::on(c.loud); 2]
            }
            // A stroke of the brush under it, drawn when the pointer comes.
            Face::Ink => {
                quad(r, foot(0.0, b.width, 3.0, 1.0), alpha(c.ink, 0.25 * (1.0 - k)), flat);
                if k > 0.02 {
                    let area = foot(-4.0, b.width + 8.0, 9.0, 12.0);
                    scene(Kind::Stroke, &[k, 7.0, 5.0], &[c.accent]).paint(r, area);
                }
                [c.ink, mix(alpha(c.ink, 0.7), c.accent, k)]
            }
            // A sign with the interchange ring at its end.
            Face::Metro => {
                quad(r, b, c.ink, edge(none, 0.0, 4.0));
                let line = foot(0.0, b.width * k, 4.0, 4.0);
                let low = Radius { bottom_left: 4.0, bottom_right: 4.0, ..Radius::default() };
                quad(r, line, c.accent, edge(none, 0.0, low));
                let d = disc(-1.0);
                quad(r, d, mix(c.paper, c.accent, k), edge(none, 0.0, d.width / 2.0));
                [c.paper, mix(c.ink, c.on_accent, k)]
            }
            // A star travels along the dotted line and leaves it drawn.
            Face::Cosmos => {
                let y = b.y + b.height - 3.0;
                let n = (b.width / 7.0) as usize;
                for i in 0..=n {
                    let at = i as f32 / n.max(1) as f32;
                    if at >= k {
                        let dot = Rectangle::new(
                            Point::new(b.x + at * (b.width - 2.0), y - 1.0),
                            Size::new(2.0, 2.0),
                        );
                        quad(r, dot, alpha(c.accent, 0.7), edge(none, 0.0, 1.0));
                    }
                }
                let line = Rectangle { x: b.x, y: y - 0.6, width: b.width * k, height: 1.2 };
                quad(r, line, c.accent, flat);
                let (d, x) = (17.0, b.x + b.width * k);
                let star = Rectangle { x: x - d / 2.0, y: y - d / 2.0, width: d, height: d };
                scene(Kind::Star, &[6.0, 0.0, 0.22], &[c.accent, c.accent]).paint(r, star);
                [mix(c.ink, c.accent, 0.4 + 0.6 * k), c.accent]
            }
            // Gone over with a marker.
            Face::Scrapbook => {
                let line = foot(4.0, b.width - 8.0, 4.0, 1.6);
                quad(r, line, alpha(c.ink, 0.5 * (1.0 - k)), edge(none, 0.0, 0.8));
                if k > 0.02 {
                    let area = Rectangle { y: b.y + 5.0, height: b.height - 8.0, ..b };
                    scene(Kind::Marker, &[k, 4.0, 2.5], &[alpha(c.loud, 0.62)]).paint(r, area);
                }
                [c.ink; 2]
            }
            // A grey key.
            Face::Desktop => {
                use crate::face::{RAISED, SUNK};
                let lit = mix(c.paper, Color::WHITE, 0.16 * k);
                quad(r, b, lit, edge(c.ink, 1.0, if down > 0.4 { SUNK } else { RAISED }));
                [c.ink; 2]
            }
            // Red, white, red: the marks along a way. The paint runs on below the words.
            Face::Summit => {
                let g = face::alp(c.paper, c.ink, c.accent);
                let white = if g.night { g.snow } else { Color::WHITE };
                scene(Kind::Blaze, &[k, down, 6.0, 24.0], &[g.red, white]).paint(r, b.expand(6.0));
                let on = ((k - 0.35) / 0.4).clamp(0.0, 1.0);
                [mix(c.ink, face::on(g.red), on), mix(g.red, face::on(g.red), on)]
            }
            // The lid over the keys. It is lifted under the pointer, and they are seen below it.
            Face::Piano => {
                let g = face::grand(c.paper, c.ink, c.accent);
                let shade = alpha(Color::BLACK, if g.night { 0.6 } else { 0.3 });
                let wood = if g.night { mix(g.wood, Color::WHITE, 0.07) } else { g.ebony };
                let inks = [wood, g.ivory, shade, g.brass, g.felt];
                scene(Kind::Lid, &[k * 0.5, down, 10.0], &inks).paint(r, b.expand(10.0));
                [mix(face::on(wood), g.brass, 0.5 * k), g.brass]
            }
            // A sign with an arrow, which leaves to the right while its field grows over the words.
            Face::Departures => {
                let g = face::airport(c.paper, c.ink, c.accent);
                let shade = alpha(Color::BLACK, if g.night { 0.5 } else { 0.3 });
                let inks = [g.frame, g.sign, shade, g.on_sign];
                scene(Kind::Arrow, &[k, down, 10.0], &inks).paint(r, b.expand(10.0));
                [mix(g.letter, g.on_sign, k), Color::TRANSPARENT]
            }
            // A diving board. It gives way under the pointer.
            Face::Pool => {
                let g = face::basin(c.paper, c.ink, c.accent);
                let board = if g.night { mix(g.white, g.deep, 0.08) } else { Color::WHITE };
                let shade = alpha(Color::BLACK, if g.night { 0.5 } else { 0.3 });
                let inks = [board, g.red, shade, alpha(g.line, 0.6)];
                scene(Kind::Plank, &[k, down, 12.0], &inks).paint(r, b.expand(12.0));
                [face::on(board), g.line]
            }
            // A little card on the wall. Under the pointer a frame is put around it.
            Face::Gallery => {
                let hall = face::hall(c.paper, c.ink, c.accent);
                let q = renderer::Quad {
                    bounds: b,
                    border: edge(alpha(c.ink, 0.12), 1.0, 1.0),
                    shadow: Shadow {
                        color: alpha(hall.shade, hall.shade.a * 0.6),
                        offset: Vector::new(0.0, 1.0 + 3.0 * k - 2.0 * down),
                        blur_radius: 3.0 + 9.0 * k,
                    },
                    snap: false,
                };
                r.fill_quad(q, face::label_card(c.paper, c.ink, c.accent));
                if k > 0.002 {
                    let inks = [hall.frame, Color::TRANSPARENT];
                    scene(Kind::Bound, &[4.0, 3.4, k], &inks).paint(r, b.expand(4.0));
                }
                [c.ink, c.accent]
            }
            // A bubble that metal closes around.
            Face::Mercury => {
                let radius = b.height / 2.0;
                quad(r, b, alpha(c.ink, 0.07 + 0.04 * k), edge(none, 0.0, radius));
                if k > 0.002 {
                    let [dark, bright] = face::metal(c.accent);
                    let p = [6.0, radius, k, 1.6 * k];
                    scene(Kind::Rim, &p, &[dark, bright]).paint(r, b.expand(6.0));
                }
                [c.ink; 2]
            }
            // A line of dots that closes under the pointer.
            Face::Dither => {
                let area = foot(0.0, b.width, 3.0, 4.0);
                scene(Kind::Shade, &[2.0, 0.34, 0.34, 0.0, 1.0], &[alpha(c.ink, 0.8 * (1.0 - k))])
                    .paint(r, area);
                if k > 0.002 {
                    let p = [2.0, 2.3 * k, 2.3 * k - 1.2, 0.0, 1.0];
                    scene(Kind::Shade, &p, &[c.accent]).paint(r, area);
                }
                [mix(c.ink, c.accent, k); 2]
            }
            // A line that is measured from its middle to both ends.
            Face::Blueprint => {
                quad(r, foot(0.0, b.width, 5.5, 1.0), alpha(c.ink, 0.5 * (1.0 - k)), flat);
                if k > 0.002 {
                    let area = foot(0.0, b.width, 13.0, 16.0);
                    scene(Kind::Dim, &[0.0, k], &[c.accent]).paint(r, area);
                }
                [mix(c.ink, c.accent, k); 2]
            }
            // The edge of a card. Under the pointer it is turned over to its back.
            Face::Cards => {
                quad(r, b, alpha(c.ink, 0.05), edge(alpha(c.ink, 0.42 * (1.0 - k)), 1.0, 7.0));
                let light = Color::from_rgb8(252, 248, 238);
                if k > 0.002 {
                    let red = crate::ui::faces::cards::rich(c.accent, 6.6);
                    let wide = b.width * k;
                    let part = Rectangle { x: b.center_x() - wide / 2.0, width: wide, ..b };
                    quad(r, part, light, edge(none, 0.0, 7.0));
                    let part = Rectangle {
                        x: part.x + 3.0,
                        y: part.y + 3.0,
                        width: (part.width - 6.0).max(1.0),
                        height: part.height - 6.0,
                    };
                    let lines = alpha(light, 0.42);
                    scene(Kind::Lattice, &[11.0, 0.0], &[red, lines]).round(4.0).paint(r, part);
                }
                [mix(c.ink, light, k); 2]
            }
            // A leaning plate. The colour races through it from the left.
            Face::Prix => {
                let p = |gone: f32| [10.0, 0.0, 0.0, gone];
                let line = [alpha(c.ink, 0.07), alpha(c.ink, 0.3)];
                scene(Kind::Slant, &[10.0, 0.0, 1.2], &line).paint(r, b);
                if k > 0.002 {
                    scene(Kind::Slant, &p(k), &[c.accent]).paint(r, b);
                }
                [mix(c.ink, c.on_accent, k); 2]
            }
            // The arrow lies on a small dial. Its marks light up all around.
            Face::Chrono => {
                let area = disc(6.0);
                let (marks, far) = (alpha(c.ink, 0.42), k * 1.001 - 0.001);
                let rim = alpha(mix(c.ink, c.accent, k), 0.5);
                let inks = [rim, rim, alpha(c.accent, 0.1 + 0.08 * k), marks, c.accent];
                scene(Kind::Bezel, &[6.0, far, 0.6, 0.0], &inks).paint(r, area);
                [mix(c.ink, c.accent, k), mix(alpha(c.ink, 0.8), c.accent, k)]
            }
            // The edge of a film. It runs on, and light goes through its holes.
            Face::Cinema => {
                let pitch = 9.0;
                let n = (b.width / pitch).floor().max(1.0);
                let pitch = b.width / n;
                for i in 0..n as usize {
                    let at = (i as f32 + 0.5 + k) % n;
                    let on = ((k * (n + 2.0) - i as f32) * 0.8).clamp(0.0, 1.0);
                    let c = mix(alpha(c.ink, 0.34), c.accent, on);
                    quad(r, foot(at * pitch - 2.6, 5.2, 4.0, 3.6), c, edge(none, 0.0, 1.1));
                }
                [mix(c.ink, c.accent, k); 2]
            }
            // A small plaque between two diamonds, polished under the pointer.
            Face::Deco => {
                let [light, plain, dark] = metal(c.accent);
                let line = mix(plain, light, k);
                quad(r, b, mix(alpha(c.paper, 0.9), plain, k), edge(line, 1.4, steps(4.0)));
                let inner = Rectangle {
                    x: b.x + 4.0,
                    y: b.y + 4.0,
                    width: b.width - 8.0,
                    height: b.height - 8.0,
                };
                quad(r, inner, none, edge(alpha(mix(line, dark, k), 0.5), 1.0, steps(3.0)));
                let words = mix(c.accent, c.on_accent, k);
                [words, words]
            }
        }
    }
}

impl<M: Clone> Widget<M, Theme, Renderer> for Further<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn children(&self) -> Vec<Tree> {
        self.parts.iter().map(Tree::new).collect()
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.parts);
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        let (pad, (gap, more)) = (room(), gap());
        let free = layout::Limits::new(Size::ZERO, Size::new(limits.max().width, f32::INFINITY));
        let [words, arrow] = &mut self.parts;
        let words = words.as_widget_mut().layout(&mut tree.children[0], r, &free);
        let arrow = arrow.as_widget_mut().layout(&mut tree.children[1], r, &free);
        let (w, a) = (words.size(), arrow.size());
        let high = w.height.max(a.height);
        let y = |h: f32| pad.top + (high - h) / 2.0;
        let x = pad.left + w.width + gap;
        let size = Size::new(x + a.width + more + pad.right, pad.top + high + pad.bottom);
        let parts = vec![
            words.move_to(Point::new(pad.left, y(w.height))),
            arrow.move_to(Point::new(x, y(a.height))),
        ];
        layout::Node::with_children(size, parts)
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
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if s.pressed => {
                s.pressed = false;
                shell.request_redraw();
                if over {
                    shell.publish(self.msg.clone());
                    shell.capture_event();
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                s.over = over;
                let hot = s.hot.step(over, *now, QUICK * 2);
                let down = s.down.step(s.pressed && over, *now, QUICK);
                let late = match face::now() {
                    Face::Ink => waits(Kind::Stroke),
                    Face::Cosmos => waits(Kind::Star),
                    Face::Scrapbook => waits(Kind::Marker),
                    Face::Summit => waits(Kind::Blaze),
                    Face::Piano => waits(Kind::Lid),
                    Face::Departures => waits(Kind::Arrow),
                    Face::Pool => waits(Kind::Plank),
                    Face::Gallery => waits(Kind::Bound),
                    Face::Mercury => waits(Kind::Rim),
                    Face::Dither => waits(Kind::Shade),
                    Face::Blueprint => waits(Kind::Dim),
                    Face::Cards => waits(Kind::Lattice),
                    Face::Prix => waits(Kind::Slant),
                    _ => false,
                };
                if hot || down || late {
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
        theme: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        view: &Rectangle,
    ) {
        let s = tree.state.downcast_ref::<State>();
        let (k, down) = (s.hot.at, s.down.at);
        let mut at = layout.children();
        let (Some(words), Some(arrow)) = (at.next(), at.next()) else { return };
        let inks = self.ground(r, layout.bounds(), arrow.bounds(), k, down);
        let f = face::now();
        // The caption and the key take what is on them along.
        let all = match f {
            Face::Comic => Vector::new(-1.5, -1.5) * (k - down),
            Face::Arcade => Vector::new(0.0, (2.0 * down).round() * 2.0 - 2.0),
            Face::Desktop if down > 0.4 => Vector::new(1.0, 1.0),
            _ => Vector::ZERO,
        };
        let on = match f {
            Face::Material | Face::Glass | Face::Metro => 0.0,
            Face::Minimal => 9.0 * k,
            Face::Arcade => (2.0 * k).round() * 2.0,
            _ => 4.0 * k,
        };
        let moves = [all, all + Vector::new(on, 0.0)];
        for (i, at) in [words, arrow].into_iter().enumerate() {
            let style = renderer::Style { text_color: inks[i] };
            r.with_translation(moves[i], |r| {
                let part = self.parts[i].as_widget();
                part.draw(&tree.children[i], r, theme, &style, at, cursor, view);
            });
        }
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
