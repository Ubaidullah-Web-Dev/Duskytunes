//! Bars for the recap, in the manner of each interface. The one under the pointer says what it is.

use super::fade::along;
use super::scene::{scene, Kind};
use crate::face::{self, Face};
use crate::theme::{alpha, fs, mix};
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{self, Renderer as _};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{mouse, renderer, Clipboard, Renderer as _, Shell};
use iced::alignment::Vertical;
use iced::border::Radius;
use iced::{
    gradient, window, Background, Border, Color, Element, Event, Font, Length, Pixels, Point,
    Rectangle, Renderer, Shadow, Size, Theme, Vector,
};
use std::time::{Duration, Instant};

const GROW: Duration = Duration::from_millis(620);
const STEP: Duration = Duration::from_millis(16);
/// Room for the words above and below the bars.
const HEAD: f32 = 26.0;
const FOOT: f32 = 22.0;

pub struct Bar {
    pub worth: f32,
    /// Written under it, if anything.
    pub under: String,
    pub tip: String,
    /// Drawn in the accent.
    pub loud: bool,
}

pub struct Look {
    pub ink: Color,
    pub quiet: Color,
    pub accent: Color,
    pub paper: Color,
    pub chord: [Color; 6],
}

pub struct Chart {
    bars: Vec<Bar>,
    look: Look,
    height: f32,
}

pub fn chart(bars: Vec<Bar>, look: Look, height: f32) -> Chart {
    Chart { bars, look, height }
}

struct State {
    key: u64,
    since: Option<Instant>,
    now: Option<Instant>,
    over: Option<usize>,
}

impl Chart {
    fn key(&self) -> u64 {
        let mix = |k: u64, b: &Bar| k.wrapping_mul(31).wrapping_add(b.worth.to_bits() as u64);
        self.bars.iter().fold(self.bars.len() as u64, mix)
    }
    fn at(&self, b: Rectangle, x: f32) -> Option<usize> {
        let i = ((x - b.x) / b.width * self.bars.len() as f32).floor();
        (i >= 0.0 && (i as usize) < self.bars.len()).then_some(i as usize)
    }
}

fn quad(r: &mut Renderer, b: Rectangle, radius: impl Into<Radius>, c: impl Into<Background>) {
    line(r, b, radius, c, 0.0, Color::TRANSPARENT);
}
fn line(
    r: &mut Renderer,
    bounds: Rectangle,
    radius: impl Into<Radius>,
    c: impl Into<Background>,
    width: f32,
    color: Color,
) {
    if bounds.width <= 0.0 || bounds.height <= 0.0 {
        return;
    }
    let border = Border { radius: radius.into(), width, color };
    r.fill_quad(renderer::Quad { bounds, border, shadow: Shadow::default(), snap: false }, c);
}
fn rect(x: f32, y: f32, width: f32, height: f32) -> Rectangle {
    Rectangle { x, y, width, height }
}

impl Look {
    fn bar(&self, r: &mut Renderer, slot: Rectangle, h: f32, i: usize, loud: bool, hot: bool) {
        let c = if loud { self.accent } else { mix(self.paper, self.ink, 0.42) };
        let c = if hot { mix(c, self.ink, 0.35) } else { c };
        let foot = slot.y + slot.height;
        let mid = slot.x + slot.width / 2.0;
        let of = |part: f32, most: f32| (slot.width * part).min(most).max(2.0);
        let up = |w: f32| rect(mid - w / 2.0, foot - h, w, h);
        match face::now() {
            Face::Lithic => {
                let w = of(0.56, 30.0);
                quad(r, up(w), 0.0, alpha(c, 0.88));
                for k in 1..4 {
                    if w > 11.0 && h > 14.0 {
                        let x = mid - w / 2.0 + w * k as f32 / 4.0 - 0.5;
                        quad(r, rect(x, foot - h + 6.0, 1.0, h - 9.0), 0.0, alpha(self.paper, 0.5));
                    }
                }
                let cap = w + (w * 0.3).min(6.0);
                if h > 8.0 {
                    quad(r, rect(mid - cap / 2.0, foot - h, cap, 3.0), 0.0, c);
                    quad(r, rect(mid - cap / 2.0, foot - 2.0, cap, 2.0), 0.0, c);
                }
            }
            Face::Minimal => {
                let w = if hot { 4.0 } else { 2.0 };
                quad(r, up(w), 0.0, c);
                if loud || hot {
                    quad(r, rect(mid - 4.0, foot - h - 4.0, 8.0, 8.0), 4.0, c);
                }
            }
            Face::Material => {
                let w = of(0.72, 44.0);
                let h = h.max(w.min(12.0));
                quad(r, rect(mid - w / 2.0, foot - h, w, h), w / 2.0, c);
            }
            Face::Glass => {
                let w = of(0.66, 36.0);
                let shine = iced::gradient::Linear::new(std::f32::consts::PI)
                    .add_stop(0.0, alpha(c, if loud { 1.0 } else { 0.85 }))
                    .add_stop(1.0, alpha(c, 0.25));
                line(r, up(w), (w / 2.0).min(10.0), shine, 1.0, alpha(self.ink, 0.3));
            }
            Face::Magazine => {
                let solid = if loud || hot { c } else { self.ink };
                quad(r, up(of(0.62, 34.0)), 0.0, solid);
            }
            Face::Arcade => {
                let (w, cell) = (of(0.74, 30.0).round(), 8.0);
                let c = if loud { c } else { mix(self.chord[i % 6], self.paper, 0.5) };
                let n = (h / cell).round().max(1.0) as usize;
                for k in 0..n {
                    let y = foot - (k + 1) as f32 * cell + 2.0;
                    let c = if k + 1 == n { mix(c, Color::WHITE, 0.3) } else { c };
                    quad(r, rect((mid - w / 2.0).round(), y, w, cell - 2.0), 0.0, c);
                }
            }
            Face::Comic => {
                let w = of(0.7, 36.0);
                let black = Color::from_rgb8(17, 17, 17);
                let c = if loud { c } else { mix(self.chord[i % 6], self.paper, 0.5) };
                let edge = if w > 14.0 { 2.5 } else { 1.5 };
                quad(r, up(w) + Vector::new(edge * 1.4, edge * 0.6), 0.0, black);
                line(r, up(w), 0.0, c, edge, black);
            }
            Face::Ink => {
                // A stroke pulled upwards: full at the foot, thin and dry at the end.
                let w = of(0.46, 20.0);
                let lean = ((i * 7919) % 5) as f32 - 2.0;
                quad(r, rect(mid - w / 2.0, foot - h * 0.86, w, h * 0.86), w / 2.0, alpha(c, 0.55));
                let thin = w * 0.62;
                quad(r, rect(mid - thin / 2.0 + lean * 0.4, foot - h, thin, h), thin / 2.0, c);
                let hair = (w * 0.14).max(1.0);
                let x = mid + w * 0.3 + lean * 0.3;
                quad(r, rect(x, foot - h * 0.97, hair, h * 0.4), hair, alpha(c, 0.7));
            }
            Face::Cosmos => {
                // A star over its thread.
                let c = if loud || hot { c } else { mix(self.accent, self.paper, 0.45) };
                let thread = gradient::Linear::new(iced::Radians(0.0))
                    .add_stop(0.0, alpha(c, 0.1))
                    .add_stop(1.0, alpha(c, 0.9));
                quad(r, up(if hot { 2.4 } else { 1.4 }), 0.0, thread);
                let d = (slot.width * 0.8).clamp(7.0, if loud || hot { 26.0 } else { 18.0 });
                let at = rect(mid - d / 2.0, foot - h - d / 2.0, d, d);
                let star = if loud || hot { c } else { self.ink };
                let p = [d * 0.42, 0.0, if loud || hot { 0.45 } else { 0.0 }];
                scene(Kind::Star, &p, &[star, c]).paint(r, at);
            }
            Face::Desktop => {
                // Small blocks piled up, the way a disk was tidied.
                let cell = 9.0;
                let across = ((slot.width * 0.8).min(36.0) / cell).floor().max(1.0);
                let x = (mid - across * cell / 2.0).round();
                let n = (h / cell).round().max(1.0) as usize;
                let strong = crate::theme::deep(c, 3.0);
                for k in 0..n {
                    // The last row is not full, so it reads as a pile.
                    let last = if k + 1 == n { 1 + (i * 5 + n) % across as usize } else { 99 };
                    for q in 0..(across as usize).min(last) {
                        let at = rect(
                            x + q as f32 * cell,
                            foot - (k + 1) as f32 * cell,
                            cell - 1.0,
                            cell - 1.0,
                        );
                        let lit = (q * 7 + k * 3 + i) % 11 == 0;
                        let c = if lit { mix(strong, Color::WHITE, 0.3) } else { strong };
                        quad(r, at, 0.0, c);
                    }
                }
            }
            Face::Summit => {
                // Mountains with snow on them, and the loud ones in the colour of the rope.
                let w = of(0.98, 74.0);
                let g = crate::face::alp(self.paper, self.ink, c);
                let on = loud || hot;
                let rock =
                    if on { g.red } else { mix(g.shade, g.rock, if g.night { 0.0 } else { 0.4 }) };
                let snow = Color { a: if hot { 1.0 } else { 0.94 }, ..g.lit };
                let inks = [rock, mix(rock, Color::BLACK, 0.24), snow];
                let at = rect(mid - w / 2.0, foot - h, w, h);
                scene(Kind::Tops, &[i as f32 * 0.37], &inks).paint(r, at);
            }
            Face::Piano => {
                // White keys, and the loud ones in brass.
                let w = of(0.78, 46.0);
                let g = crate::face::grand(self.paper, self.ink, c);
                let on = loud || hot;
                let key = if on {
                    g.brass
                } else if g.night {
                    mix(g.ivory, g.ebony, 0.16)
                } else {
                    g.ebony
                };
                let inks = [key, Color { a: if hot { 1.0 } else { 0.5 }, ..Color::WHITE }];
                let at = rect(mid - w / 2.0, foot - h, w, h);
                scene(Kind::Chord, &[], &inks).paint(r, at);
            }
            Face::Departures => {
                // Flaps on top of each other, and the loud ones are turned to yellow.
                let w = of(0.6, 40.0);
                let tall = (w * 0.5).clamp(7.0, 15.0);
                let n = (h / tall).round().max(1.0);
                let g = crate::face::airport(self.paper, self.ink, c);
                let on = if loud || hot { Some(g.sign) } else { None };
                let inks = match on {
                    Some(c) => [mix(c, Color::WHITE, 0.1), mix(c, Color::BLACK, 0.08), g.gap],
                    None => [g.upper, g.lower, g.gap],
                };
                let at = rect(mid - w / 2.0, foot - n * tall, w, n * tall);
                scene(Kind::Heap, &[tall], &inks).paint(r, at);
            }
            Face::Pool => {
                // Glasses of water, and the loud ones have the light in them.
                let w = of(0.64, 42.0);
                let h = h.max(6.0);
                let g = crate::face::basin(self.paper, self.ink, c);
                let lit = if loud || hot { 1.0 } else { 0.0 };
                let water = if loud || hot { g.water } else { mix(self.paper, g.water, 0.42) };
                let inks = [water, g.light, g.line];
                let at = rect(mid - w / 2.0, foot - h, w, h);
                scene(Kind::Filled, &[lit, i as f32], &inks).paint(r, at);
            }
            Face::Gallery => {
                // Plinths. The loud ones are painted.
                let w = of(0.62, 46.0);
                let h = h.max(w * 0.22 + 2.0);
                let c = if loud || hot { c } else { mix(self.paper, self.ink, 0.17) };
                let inks = [c, mix(c, Color::BLACK, 0.24), mix(c, Color::WHITE, 0.3)];
                let at = rect(mid - w / 2.0, foot - h, w, h);
                scene(Kind::Plinth, &[], &inks).paint(r, at);
            }
            Face::Mercury => {
                // Glasses filled to the brim: with metal where it is loud, with shade elsewhere.
                let w = of(0.6, 34.0);
                let h = h.max(w.min(8.0));
                let [dark, bright] = face::metal(self.accent);
                if loud || hot {
                    scene(Kind::Column, &[w / 2.0], &[dark, bright]).paint(r, up(w));
                } else {
                    let c = mix(self.paper, self.ink, 0.16);
                    quad(r, rect(mid - w / 2.0, foot - h, w, h), w / 2.0, c);
                }
            }
            Face::Dither => {
                // Dense at its top, and thinner further down.
                let w = of(0.66, 44.0);
                let k = if loud || hot { (1.35, 0.5) } else { (0.85, 0.08) };
                let c = if loud || hot { c } else { mix(self.paper, self.ink, 0.86) };
                scene(Kind::Shade, &[3.0, k.0, k.1, 3.0, 1.0], &[c]).paint(r, up(w));
                quad(r, rect(mid - w / 2.0, foot - h, w, 2.0f32.min(h)), 0.0, c);
            }
            Face::Blueprint => {
                // An outline with hatching. The best one is filled, and its height is marked.
                let w = of(0.62, 40.0);
                let bold = loud || hot;
                let c = if bold { c } else { mix(self.paper, self.ink, 0.72) };
                line(r, up(w), 0.0, alpha(c, if loud { 0.92 } else { 0.08 }), 1.3, c);
                if !loud && w > 7.0 && h > 5.0 {
                    let ink = alpha(c, if hot { 0.8 } else { 0.5 });
                    let p = [if w > 16.0 { 7.0 } else { 5.0 }, 1.0, 1.0];
                    scene(Kind::Section, &p, &[Color::TRANSPARENT, ink]).paint(r, up(w));
                }
                if bold {
                    let out = (slot.width - w).clamp(4.0, 16.0) / 2.0 + 2.0;
                    let top = rect(mid - w / 2.0 - out, foot - h - 0.6, w + 2.0 * out, 1.3);
                    quad(r, top, 0.0, c);
                }
            }
            Face::Cards => {
                // Piles of chips. The best one has another colour on top.
                let w = of(0.62, 46.0);
                let one = (w * 0.2).clamp(4.0, 9.0).min(h);
                let area = rect(mid - w / 2.0, foot - h, w, h);
                let light = Color::from_rgb8(250, 245, 233);
                let top = if loud { light } else { c };
                let p = [one, (i % 97) as f32];
                scene(Kind::Chips, &p, &[c, mix(light, c, 0.1), top]).paint(r, area);
            }
            Face::Prix => {
                // Plates that lean forward. The best one has the flag on top.
                let w = of(0.7, 38.0);
                let lean = (w * 0.34).min(h * 0.4);
                let area = rect(mid - (w + lean) / 2.0, foot - h, w + lean, h);
                scene(Kind::Slant, &[lean], &[c]).paint(r, area);
                let cell = (w / 6.0).max(1.5);
                let top = (cell * 2.0).min(h);
                if loud && w > 8.0 {
                    let part = lean * top / h;
                    let x = area.x + area.width - w - part;
                    let flag = rect(x, area.y, w + part, top);
                    let p = [part, 9999.0, 0.0, 0.0, cell];
                    let dark = Color::from_rgb8(18, 18, 20);
                    scene(Kind::Slant, &p, &[c, c, dark, Color::WHITE]).paint(r, flag);
                }
            }
            Face::Chrono => {
                // A polished baton: one half in the light, one in the shade.
                let w = of(0.44, 18.0);
                quad(r, up(w), 1.0, mix(c, Color::BLACK, 0.16));
                quad(r, rect(mid - w / 2.0, foot - h, w / 2.0, h), 1.0, mix(c, Color::WHITE, 0.3));
            }
            Face::Cinema => {
                // A piece of film, with its holes down both sides.
                let c = if loud || hot { c } else { mix(self.accent, self.paper, 0.4) };
                let w = of(0.66, 38.0);
                quad(r, up(w), 1.5, c);
                if w >= 13.0 {
                    let (hole, pitch) = ((w * 0.12).clamp(2.0, 3.6), (w * 0.24).clamp(5.0, 8.0));
                    let mut y = foot - h + pitch * 0.4;
                    while y + pitch * 0.5 < foot {
                        for x in [mid - w / 2.0 + hole * 0.6, mid + w / 2.0 - hole * 1.6] {
                            quad(r, rect(x, y, hole, pitch * 0.5), 0.8, self.paper);
                        }
                        y += pitch;
                    }
                }
            }
            Face::Deco => {
                // Towers of a skyline.
                let c = if loud || hot { c } else { mix(self.accent, self.paper, 0.42) };
                let w = of(0.72, 40.0);
                let up = (h * 0.16).min(16.0);
                let at = rect(mid - w / 2.0, foot - h - up * 0.4, w, h + up * 0.4);
                let [light, plain, dark] = crate::theme::metal(c);
                let inks = [light, plain, dark, self.paper];
                scene(Kind::Tower, &[f32::from(loud || hot)], &inks).paint(r, at);
            }
            Face::Scrapbook => {
                // Coloured in with a pencil, a little over its edges.
                let c = if loud || hot { c } else { mix(self.chord[i % 6], self.ink, 0.12) };
                let (w, h) = (of(0.68, 38.0), h.max(5.0));
                let at = rect(mid - w / 2.0, foot - h, w, h).expand(3.0);
                let dense = if loud || hot { 1.0 } else { 0.0 };
                scene(Kind::Hatch, &[i as f32 * 3.0, dense], &[c, self.ink]).paint(r, at);
            }
            Face::Metro => {
                // A line with a station at its end.
                let w = of(0.34, 12.0);
                let c = if loud || hot { c } else { self.chord[1] };
                quad(r, up(w), 0.0, c);
                let d = (w * 2.0).min(slot.width * 0.9);
                if h > d * 0.6 {
                    let at = rect(mid - d / 2.0, foot - h - d * 0.3, d, d);
                    line(r, at, d / 2.0, self.paper, (d * 0.18).max(1.0), self.ink);
                }
            }
        }
    }
}

impl<M> Widget<M, Theme, Renderer> for Chart {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State { key: self.key(), since: None, now: None, over: None })
    }
    fn diff(&self, tree: &mut Tree) {
        let (s, key) = (tree.state.downcast_mut::<State>(), self.key());
        if s.key != key {
            *s = State { key, since: None, now: None, over: None };
        }
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(self.height))
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Length::Fill, self.height)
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
        viewport: &Rectangle,
    ) {
        let s = tree.state.downcast_mut::<State>();
        let b = layout.bounds();
        match event {
            Event::Mouse(_) => {
                let over = cursor.position_over(b).and_then(|p| self.at(b, p.x));
                if over != s.over {
                    s.over = over;
                    shell.request_redraw();
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) if b.intersects(viewport) => {
                let since = *s.since.get_or_insert(*now);
                let end = GROW + STEP * self.bars.len() as u32;
                if s.now.is_none_or(|n| n.duration_since(since) < end) {
                    s.now = Some(*now);
                    shell.request_redraw();
                }
            }
            _ => {}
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
        viewport: &Rectangle,
    ) {
        let s = tree.state.downcast_ref::<State>();
        let b = layout.bounds();
        let Some(clip) = b.intersection(viewport).filter(|_| !self.bars.is_empty()) else { return };
        let most = self.bars.iter().map(|b| b.worth).fold(0.0, f32::max).max(f32::EPSILON);
        let slot = b.width / self.bars.len() as f32;
        let tall = b.height - HEAD - FOOT;
        let mut say = |words: &str, x: f32, y: f32, size: f32, font: Font, c: Color| {
            let text = text::Text {
                content: words.to_string(),
                bounds: Size::new(400.0, HEAD),
                size: Pixels(size),
                line_height: text::LineHeight::default(),
                font,
                align_x: text::Alignment::Center,
                align_y: Vertical::Top,
                shaping: text::Shaping::Advanced,
                wrapping: text::Wrapping::None,
            };
            r.fill_text(text, Point::new(x, y), c, clip);
        };
        let ui = crate::theme::ui();
        // The middle of a bar, moved in far enough for the words at both ends of the chart.
        let inside = |words: &str, i: usize, size: f32| {
            let half = words.chars().count() as f32 * crate::theme::letter(ui) * size / 2.0 + 2.0;
            (b.x + (i as f32 + 0.5) * slot).min(b.x + b.width - half).max(b.x + half)
        };
        for (i, bar) in self.bars.iter().enumerate().filter(|b| !b.1.under.is_empty()) {
            let c = if s.over == Some(i) { self.look.ink } else { self.look.quiet };
            let x = inside(&bar.under, i, fs::XS);
            say(&bar.under, x, b.y + b.height - FOOT + 6.0, fs::XS, ui, c);
        }
        if let Some((i, bar)) = s.over.and_then(|i| Some((i, self.bars.get(i)?))) {
            let x = inside(&bar.tip, i, fs::SM);
            say(&bar.tip, x, b.y, fs::SM, ui, self.look.ink);
        }
        for (i, bar) in self.bars.iter().enumerate() {
            let area = rect(b.x + i as f32 * slot, b.y + HEAD, slot, tall);
            if bar.worth <= 0.0 {
                let c = alpha(self.look.quiet, 0.4);
                quad(r, rect(area.x + slot * 0.3, area.y + tall - 2.0, slot * 0.4, 2.0), 0.0, c);
                continue;
            }
            let grown = match (s.since, s.now) {
                (Some(since), Some(now)) => along(since + STEP * i as u32, now, GROW),
                _ => along(Instant::now(), Instant::now(), GROW),
            };
            let h = (bar.worth / most * tall).max(4.0) * grown;
            if h > 0.5 {
                self.look.bar(r, area, h, i, bar.loud, s.over == Some(i));
            }
        }
    }
}

impl<'a, M: 'a> From<Chart> for Element<'a, M> {
    fn from(c: Chart) -> Self {
        Element::new(c)
    }
}
