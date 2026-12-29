//! The lyric cards of all other interfaces, each drawn in its own style. `card::paint` draws
//! Lithic's.

use super::card::{blend, slab, Spec};
use crate::face::{self, Face};
use crate::theme::{alpha, deep, hex, mix};
use crate::widgets::slope::Slope;
use iced::advanced::graphics::text::{cosmic_text as ct, font_system};
use iced::font::{Family, Style, Weight};
use iced::{Color, Font};
use image::RgbaImage;
use std::f32::consts::{PI, TAU};

const M: f32 = 84.0;

pub struct Print<'a> {
    pub img: RgbaImage,
    fonts: &'a mut ct::FontSystem,
    cache: ct::SwashCache,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side {
    Left,
    Middle,
    Right,
}

pub struct Block {
    buffer: ct::Buffer,
    pub tall: f32,
}

fn lonely(b: &Block) -> bool {
    let mut last = None;
    let mut found = false;
    let mut runs = b.buffer.layout_runs().peekable();
    while let Some(r) = runs.next() {
        let ends = runs.peek().is_none_or(|n| n.line_i != r.line_i);
        found |= ends && last == Some(r.line_i) && r.glyphs.len() < 6;
        last = Some(r.line_i);
    }
    found
}

fn weight(w: Weight) -> u16 {
    match w {
        Weight::Thin => 100,
        Weight::ExtraLight => 200,
        Weight::Light => 300,
        Weight::Normal => 400,
        Weight::Medium => 500,
        Weight::Semibold => 600,
        Weight::Bold => 700,
        Weight::ExtraBold => 800,
        Weight::Black => 900,
    }
}

pub type Rect = (f32, f32, f32, f32);

/// Signed distances: negative means inside the shape.
pub fn boxed((x, y, w, h): Rect, r: f32) -> impl Fn(f32, f32) -> f32 {
    move |px, py| {
        let qx = (px - x - w / 2.0).abs() - w / 2.0 + r;
        let qy = (py - y - h / 2.0).abs() - h / 2.0 + r;
        qx.max(qy).min(0.0) + qx.max(0.0).hypot(qy.max(0.0)) - r
    }
}
pub fn disc(cx: f32, cy: f32, r: f32) -> impl Fn(f32, f32) -> f32 {
    move |x, y| (x - cx).hypot(y - cy) - r
}
pub fn cookie(cx: f32, cy: f32, r: f32) -> impl Fn(f32, f32) -> f32 {
    move |x, y| {
        let (dx, dy) = (x - cx, y - cy);
        dx.hypot(dy) - r * (0.956 + 0.044 * (12.0 * dy.atan2(dx)).cos())
    }
}
/// The same place always gives the same number between 0 and 1.
fn chance(x: i32, y: i32) -> f32 {
    let n = (x.wrapping_mul(374_761_393)).wrapping_add(y.wrapping_mul(668_265_263));
    let n = (n ^ ((n as u32) >> 13) as i32).wrapping_mul(1_274_126_177);
    ((n as u32) >> 8) as f32 / (1u32 << 24) as f32
}
fn ridge(x: f32, seed: f32) -> f32 {
    let mut v = 0.0;
    for (f, a) in [(1.0, 0.5), (2.3, 0.26), (5.1, 0.14), (11.7, 0.07), (27.0, 0.03)] {
        v += (x * f + seed * (3.1 + f)).sin() * a;
    }
    v
}

impl Print<'_> {
    pub fn all(&mut self, c: impl Fn(f32, f32) -> (Color, f32)) {
        for y in 0..self.h as i32 {
            for x in 0..self.w as i32 {
                let (c, a) = c(x as f32 + 0.5, y as f32 + 0.5);
                blend(&mut self.img, x, y, c, a);
            }
        }
    }
    pub fn fill(&mut self, (x, y, w, h): Rect, shape: impl Fn(f32, f32) -> f32, c: Color) {
        for py in (y - 1.0) as i32..(y + h + 2.0) as i32 {
            for px in (x - 1.0) as i32..(x + w + 2.0) as i32 {
                let d = shape(px as f32 + 0.5, py as f32 + 0.5);
                blend(&mut self.img, px, py, c, (0.5 - d).clamp(0.0, 1.0) * c.a);
            }
        }
    }
    pub fn plate(&mut self, r: Rect, round: f32, c: Color) {
        self.fill(r, boxed(r, round), c);
    }
    pub fn rect(&mut self, r: Rect, c: Color) {
        slab(&mut self.img, r, c, c.a);
    }
    pub fn cover(&mut self, s: &Spec, at: Rect, shape: impl Fn(f32, f32) -> f32, coarse: u32) {
        self.picture(s.cover.as_ref(), mix(s.paper, s.ink, 0.12), at, shape, coarse);
    }
    /// `empty` stands there when there is no picture. With `coarse` it has pixels that large.
    pub fn picture(
        &mut self,
        pic: Option<&(u32, u32, Vec<u8>)>,
        empty: Color,
        at: Rect,
        shape: impl Fn(f32, f32) -> f32,
        coarse: u32,
    ) {
        let (x0, y0, w, h) = at;
        let art = pic.and_then(|(w, h, px)| RgbaImage::from_raw(*w, *h, px.clone()));
        let Some(art) = art.filter(|a| a.width() > 0 && a.height() > 0) else {
            return self.fill(at, shape, empty);
        };
        let k = (w / art.width() as f32).max(h / art.height() as f32);
        let (cw, ch) = ((w / k).max(1.0) as u32, (h / k).max(1.0) as u32);
        let (cx, cy) =
            ((art.width() - cw.min(art.width())) / 2, (art.height() - ch.min(art.height())) / 2);
        let part = image::imageops::crop_imm(&art, cx, cy, cw, ch).to_image();
        use image::imageops::{resize, FilterType::*};
        let (tw, th) = (w.round().max(1.0) as u32, h.round().max(1.0) as u32);
        let pic = if coarse > 0 {
            let small = resize(&part, (tw / coarse).max(1), (th / coarse).max(1), Triangle);
            resize(&small, tw, th, Nearest)
        } else {
            resize(&part, tw, th, CatmullRom)
        };
        for (px, py, p) in pic.enumerate_pixels() {
            let (x, y) = (x0 + px as f32, y0 + py as f32);
            let a = (0.5 - shape(x + 0.5, y + 0.5)).clamp(0.0, 1.0);
            blend(&mut self.img, x as i32, y as i32, Color::from_rgb8(p[0], p[1], p[2]), a);
        }
    }

    pub fn set(
        &mut self,
        s: &str,
        font: Font,
        size: f32,
        line: f32,
        w: f32,
        side: Side,
    ) -> (Block, f32) {
        let mut b = ct::Buffer::new(self.fonts, ct::Metrics::new(size, size * line));
        b.set_size(self.fonts, Some(w), None);
        b.set_wrap(self.fonts, ct::Wrap::Word);
        let family = match font.family {
            Family::Name(n) => ct::Family::Name(n),
            _ => ct::Family::SansSerif,
        };
        let style = if font.style == Style::Italic { ct::Style::Italic } else { ct::Style::Normal };
        let attrs = ct::Attrs::new().family(family).weight(ct::Weight(weight(font.weight)));
        let align = match side {
            Side::Left => None,
            Side::Middle => Some(ct::Align::Center),
            Side::Right => Some(ct::Align::Right),
        };
        b.set_text(self.fonts, s, &attrs.style(style), ct::Shaping::Advanced, align);
        b.shape_until_scroll(self.fonts, false);
        let (mut tall, mut wide, mut rtl) = (0.0f32, 0.0f32, false);
        for r in b.layout_runs() {
            tall = tall.max(r.line_top + r.line_height);
            wide = wide.max(r.line_w);
            rtl |= r.rtl;
        }
        // Words from right to left begin at the right edge, so there has to be one.
        if rtl && w > 1.0e6 {
            b.set_size(self.fonts, Some(wide.ceil() + 1.0), None);
            b.shape_until_scroll(self.fonts, false);
        }
        (Block { buffer: b, tall }, wide)
    }
    pub fn fit(
        &mut self,
        s: &str,
        font: Font,
        (w, h): (f32, f32),
        most: f32,
        line: f32,
        side: Side,
    ) -> (Block, f32) {
        let mut size = most;
        loop {
            let (b, wide) = self.set(s, font, size, line, w, side);
            if (b.tall <= h && wide <= w) || size < 20.0 {
                // Go a little smaller if that avoids a single short word on its own line.
                for k in [0.95, 0.9, 0.85, 0.8] {
                    if !lonely(&b) {
                        break;
                    }
                    let (less, wide) = self.set(s, font, size * k, line, w, side);
                    if !lonely(&less) && wide <= w {
                        return (less, size * k);
                    }
                }
                return (b, size);
            }
            size *= 0.94;
        }
    }
    pub fn put(&mut self, b: &Block, x: f32, y: f32, c: Color) {
        let ink = ct::Color::rgb((c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8);
        let (img, fonts) = (&mut self.img, &mut *self.fonts);
        b.buffer.draw(fonts, &mut self.cache, ink, |px, py, pw, ph, col| {
            let own = Color::from_rgb8(col.r(), col.g(), col.b());
            for dy in 0..ph as i32 {
                for dx in 0..pw as i32 {
                    let a = col.a() as f32 / 255.0 * c.a;
                    blend(img, x as i32 + px + dx, y as i32 + py + dy, own, a);
                }
            }
        });
    }
    pub fn shout(&mut self, b: &Block, x: f32, y: f32, c: Color, line: Color, thick: f32) {
        self.put(b, x + thick, y + thick * 1.4, line);
        for i in 0..20 {
            let a = i as f32 / 20.0 * TAU;
            self.put(b, x + a.cos() * thick, y + a.sin() * thick, line);
            self.put(b, x + a.cos() * thick * 0.5, y + a.sin() * thick * 0.5, line);
        }
        self.put(b, x, y, c);
    }
    pub fn one(&mut self, s: &str, font: Font, size: f32, w: f32, side: Side) -> Block {
        let mut all: Vec<char> = s.chars().collect();
        let mut words = s.to_string();
        loop {
            let (b, wide) = self.set(&words, font, size, 1.2, f32::MAX, Side::Left);
            if wide <= w || all.len() < 4 {
                if side == Side::Left {
                    return b;
                }
                return self.set(&words, font, size, 1.2, w.max(wide + 1.0), side).0;
            }
            let keep = ((all.len() as f32 * w / wide) as usize).clamp(3, all.len() - 1);
            all.truncate(keep);
            words = format!("{}\u{2026}", all.iter().collect::<String>().trim_end());
        }
    }
}

pub fn paint(s: &Spec) -> Option<RgbaImage> {
    let c = |v: f32| (v * 255.0).round() as u8;
    let ground = image::Rgba([c(s.paper.r), c(s.paper.g), c(s.paper.b), 255]);
    draw(RgbaImage::from_pixel(s.size.0, s.size.1, ground), |p| match s.face {
        Face::Minimal => minimal(p, s),
        Face::Material => material(p, s),
        Face::Glass => glass(p, s),
        Face::Magazine => magazine(p, s),
        Face::Arcade => arcade(p, s),
        Face::Comic => comic(p, s),
        Face::Metro => metro(p, s),
        Face::Cosmos => cosmos(p, s),
        Face::Scrapbook => scrapbook(p, s),
        Face::Deco => deco(p, s),
        Face::Desktop => desktop(p, s),
        Face::Cinema => cinema(p, s),
        Face::Summit => summit(p, s),
        Face::Piano => piano(p, s),
        Face::Departures => departures(p, s),
        Face::Pool => pool(p, s),
        Face::Gallery => gallery(p, s),
        Face::Mercury => mercury(p, s),
        Face::Dither => dither(p, s),
        Face::Blueprint => drawing(p, s),
        Face::Cards => playing_card(p, s),
        Face::Prix => prix(p, s),
        Face::Chrono => chrono(p, s),
        _ => ink(p, s),
    })
}

pub fn draw(img: RgbaImage, on: impl FnOnce(&mut Print<'_>)) -> Option<RgbaImage> {
    let mut lock = font_system().write().ok()?;
    let (w, h) = (img.width() as f32, img.height() as f32);
    let mut p = Print { img, fonts: lock.raw(), cache: ct::SwashCache::new(), w, h };
    on(&mut p);
    Some(p.img)
}

fn words(s: &Spec) -> String {
    s.lines.join("\n")
}

fn minimal(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    let cover = if h > 1500.0 { 320.0 } else { 168.0 };
    let foot = h - M - cover;
    let quiet = mix(s.ink, s.paper, 0.45);
    let room = (w - 2.0 * M, foot - 72.0 - M);
    let (b, _) = p.fit(
        &words(s),
        face::TIGHT,
        room,
        if h > 1500.0 { 150.0 } else { 124.0 },
        1.02,
        Side::Left,
    );
    p.put(&b, M, M - 14.0, s.ink);
    p.rect((M, foot - 36.0, w - 2.0 * M, 3.0), s.ink);
    let at = (M, foot, cover, cover);
    p.cover(s, at, boxed(at, 0.0), 0);
    let x = M + cover + 30.0;
    let t = p.one(&s.title, face::TIGHT, 46.0, w - M - x, Side::Left);
    p.put(&t, x, foot - 8.0, s.ink);
    let t = p.one(&s.artists, face::GROTESK, 32.0, w - M - x, Side::Left);
    p.put(&t, x, foot + 50.0, quiet);
    let t = p.one("Duskytunes", face::GROTESK, 26.0, 400.0, Side::Left);
    p.put(&t, x, foot + cover - 32.0, quiet);
}

fn material(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    let [pc, opc, tc, otc] = s.tones;
    p.all(|_, _| (pc, 1.0));
    let d = (h * 0.4).min(w * 0.56);
    let (cx, cy) = (w / 2.0, M * 0.8 + d / 2.0);
    let r = d / 2.0;
    p.fill(
        (cx - r - 40.0, cy - r - 40.0, d + 80.0, d + 80.0),
        cookie(cx, cy, r + 32.0),
        alpha(s.accent, 0.3),
    );
    p.cover(s, (cx - r, cy - r, d, d), cookie(cx, cy, r), 0);
    let pill = (M, h - M * 0.8 - 124.0, w - 2.0 * M, 124.0);
    p.plate(pill, 62.0, tc);
    p.fill(
        (pill.0 + 16.0, pill.1 + 16.0, 92.0, 92.0),
        cookie(pill.0 + 62.0, pill.1 + 62.0, 46.0),
        s.accent,
    );
    let on = face::on(s.accent);
    for (i, tall) in [34.0, 54.0, 42.0, 24.0].into_iter().enumerate() {
        let x = pill.0 + 62.0 - 27.0 + i as f32 * 15.0;
        p.plate((x, pill.1 + 62.0 - tall / 2.0, 9.0, tall), 4.5, on);
    }
    let room = pill.2 - 130.0 - 44.0;
    let t = p.one(&s.title, face::FLEX_BOLD, 38.0, room, Side::Left);
    p.put(&t, pill.0 + 130.0, pill.1 + 18.0, otc);
    let t = p.one(&format!("{}, on Duskytunes", s.artists), face::FLEX, 27.0, room, Side::Left);
    p.put(&t, pill.0 + 130.0, pill.1 + 66.0, otc);
    let top = cy + r + 60.0;
    let room = (w - 2.0 * M, pill.1 - 40.0 - top);
    let (b, _) = p.fit(&words(s), face::FLEX_BOLD, room, 96.0, 1.06, Side::Middle);
    p.put(&b, M, top + (room.1 - b.tall) / 2.0, opc);
}

/// Coloured light and the clear sheet over it.
pub fn lamps(p: &mut Print<'_>, s: &Spec) -> Rect {
    let (w, h) = (p.w, p.h);
    let c = s.chord;
    let day = s.light;
    let lamps = [
        (0.1, 0.06, 0.62),
        (0.95, 0.2, 0.6),
        (0.2, 0.55, 0.6),
        (0.9, 0.7, 0.66),
        (0.1, 0.98, 0.6),
        (0.65, 1.0, 0.5),
    ];
    for (i, (x, y, r)) in lamps.into_iter().enumerate() {
        let c = if day { mix(c[i], Color::WHITE, 0.45) } else { c[i] };
        let (x, y, r) = (x * w, y * h, r * w);
        p.all(|px, py| (c, (1.0 - (px - x).hypot(py - y) / r).max(0.0).powf(1.4) * 0.92));
    }
    let pane = (M * 0.75, M * 0.75, w - M * 1.5, h - M * 1.5);
    let shape = boxed(pane, 64.0);
    let light = if day { 0.42 } else { 0.13 };
    p.fill(pane, &shape, alpha(Color::WHITE, light));
    p.fill(
        pane,
        |x, y| (shape(x, y) + 1.5).abs() - 1.5,
        alpha(Color::WHITE, if day { 0.8 } else { 0.38 }),
    );
    pane
}

fn glass(p: &mut Print<'_>, s: &Spec) {
    let h = p.h;
    let pane = lamps(p, s);
    let x = pane.0 + 52.0;
    let y = pane.1 + 52.0;
    let cover = if h < 1200.0 { 210.0 } else { 270.0 };
    let at = (x, y, cover, cover);
    p.cover(s, at, boxed(at, 48.0), 0);
    let quiet = alpha(s.ink, 0.72);
    let tx = x + cover + 36.0;
    let room = pane.0 + pane.2 - 44.0 - tx;
    let (t, _) = p.fit(&s.title, face::ROUND_BOLD, (room, cover * 0.56), 54.0, 1.08, Side::Left);
    let by = p.one(&s.artists, face::ROUND, 32.0, room, Side::Left);
    let top = y + (cover - t.tall - by.tall - 6.0) / 2.0;
    p.put(&t, tx, top, s.ink);
    p.put(&by, tx, top + t.tall + 6.0, quiet);
    let from = y + cover + 56.0;
    let foot = pane.1 + pane.3 - 84.0;
    let room = (pane.2 - 104.0, foot - 24.0 - from);
    let (b, _) = p.fit(&words(s), face::ROUND_BOLD, room, 108.0, 1.1, Side::Left);
    p.put(&b, x, from + (room.1 - b.tall) / 2.0, s.ink);
    let t = p.one("Duskytunes", face::ROUND, 27.0, 400.0, Side::Left);
    p.put(&t, x, foot, quiet);
}

fn magazine(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    let m = 64.0;
    let wide = w - 2.0 * m;
    let quiet = mix(s.ink, s.paper, 0.4);
    let (mast, size) =
        p.fit("DUSKYTUNES", face::DIDONE_LARGE, (wide, 260.0), 210.0, 1.0, Side::Middle);
    p.put(&mast, m, 34.0, s.ink);
    let y = 34.0 + size * 1.08;
    p.rect((m, y, wide, 7.0), s.ink);
    p.rect((m, y + 56.0, wide, 2.0), s.ink);
    let t = p.one("The lyrics issue", face::DIDONE_IT, 30.0, wide * 0.4, Side::Left);
    p.put(&t, m, y + 13.0, s.ink);
    let t = p.one(&s.artists, face::DIDONE_IT, 30.0, wide * 0.55, Side::Right);
    p.put(&t, m + wide * 0.45, y + 13.0, s.accent);
    let top = y + 56.0 + 26.0;
    let pic_h = (h * 0.34).min(h - top - 560.0).max(200.0);
    let at = (m, top, wide, pic_h);
    p.cover(s, at, boxed(at, 0.0), 0);
    let foot = h - 116.0;
    p.rect((m, foot, wide, 2.0), s.ink);
    let t = p.one(&s.title, face::DIDONE_LARGE, 42.0, wide * 0.72, Side::Left);
    p.put(&t, m, foot + 18.0, s.ink);
    let t = p.one("Duskytunes", face::DIDONE_IT, 30.0, wide * 0.25, Side::Right);
    p.put(&t, m + wide * 0.75, foot + 26.0, quiet);
    let from = top + pic_h + 30.0;
    let mark = p.set("\u{201c}", face::DIDONE_LARGE, 210.0, 1.0, 200.0, Side::Left).0;
    p.put(&mark, m - 8.0, from - 6.0, s.accent);
    let x = m + 128.0;
    let room = (w - m - x, foot - 26.0 - from);
    let (b, _) = p.fit(&words(s), face::DIDONE_LARGE, room, 118.0, 1.0, Side::Left);
    p.put(&b, x, from + (room.1 - b.tall) / 2.0, s.ink);
}

const U: f32 = 6.0;

/// The hills of a game under its sky. `ground` is how far down they stand.
pub fn land(p: &mut Print<'_>, s: &Spec, ground: f32) {
    let w = p.w;
    let night = !s.light;
    let own = s.sky;
    let gold = s.chord[0];
    let (sun_x, sun_y, sun_r) = (w * 0.76, ground * 0.7, 110.0);
    p.all(|x, y| {
        let (cx, cy) = ((x / U).floor(), (y / U).floor());
        let (x, y) = (cx * U, cy * U);
        let along = (y / ground * 6.0).clamp(0.0, 5.99);
        let step = along.fract() > 0.8 && (cx + cy) as i32 % 2 == 0;
        let mut c = own[(along as usize + step as usize).min(5)];
        if night && y < ground * 0.5 && chance(cx as i32, cy as i32) > 0.9965 {
            c = Color::WHITE;
        }
        if (x - sun_x).hypot(y - sun_y) < sun_r && (y < sun_y || (cy as i32) % 6 != 0) {
            c = if night { gold } else { Color::WHITE };
        }
        for (n, high) in [(0usize, 190.0), (1, 96.0)] {
            let top = ground
                - high * (0.62 + 0.5 * ridge(x / w * (3.0 + n as f32 * 3.0), 2.0 + n as f32 * 5.0));
            if y > (top / U).floor() * U {
                c = own[6 + n];
            }
        }
        (c, 1.0)
    });
}

fn arcade(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    let night = !s.light;
    let own = s.sky;
    let gold = s.chord[0];
    let box_h = h * 0.4;
    land(p, s, h - box_h * 0.62);
    let white = Color::WHITE;
    let head = p.one("NOW PLAYING", face::PRESS, 26.0, w, Side::Middle);
    let dark = mix(own[0], Color::BLACK, if night { 0.5 } else { 0.75 });
    p.put(&head, 4.0, 60.0, dark);
    p.put(&head, 0.0, 56.0, gold);
    let (box_x, box_w) = (48.0, w - 96.0);
    let box_y = h - 48.0 - box_h;
    let px = (box_y - 230.0).min(w * 0.5) / U;
    let px = px.floor() * U;
    let (x, y) = (((w - px) / 2.0 / U).floor() * U, 118.0);
    p.rect((x - 24.0, y - 24.0 + 10.0, px + 48.0, px + 48.0), Color { a: 0.35, ..Color::BLACK });
    p.rect((x - 24.0, y - 24.0, px + 48.0, px + 48.0), s.wood.1);
    p.rect((x - 18.0, y - 18.0, px + 36.0, px + 36.0), s.wood.0);
    let at = (x, y, px, px);
    p.cover(s, at, boxed(at, 0.0), 9);
    let title = p.one(&s.title.to_uppercase(), face::PRESS, 28.0, w - 120.0, Side::Middle);
    let ty = (y + px + 24.0 + box_y - 34.0) / 2.0;
    for d in [(3.0, 3.0), (-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0)] {
        p.put(&title, 60.0 + d.0, ty + d.1, dark);
    }
    p.put(&title, 60.0, ty, white);
    let (back, ink) = (s.paper, s.ink);
    p.rect((box_x, box_y + 12.0, box_w, box_h), Color { a: 0.45, ..Color::BLACK });
    p.rect((box_x, box_y, box_w, box_h), ink);
    p.rect((box_x + 8.0, box_y + 8.0, box_w - 16.0, box_h - 16.0), back);
    p.rect((box_x + 16.0, box_y + 16.0, box_w - 32.0, box_h - 32.0), alpha(ink, 0.18));
    p.rect((box_x + 20.0, box_y + 20.0, box_w - 40.0, box_h - 40.0), back);
    let (x, y) = (box_x + 54.0, box_y + 46.0);
    let by = p.one(&s.artists.to_uppercase(), face::PRESS, 22.0, box_w - 108.0, Side::Left);
    p.put(&by, x, y, if night { gold } else { s.accent });
    let room = (box_w - 108.0, box_h - 46.0 - 52.0 - 70.0);
    let (b, _) = p.fit(&words(s).to_uppercase(), face::PRESS, room, 52.0, 1.5, Side::Left);
    p.put(&b, x, y + 52.0 + (room.1 - b.tall) / 2.0, ink);
    let brand = p.one("DUSKYTUNES", face::PRESS, 16.0, 400.0, Side::Right);
    p.put(&brand, box_x + box_w - 54.0 - 400.0, box_y + box_h - 48.0, alpha(ink, 0.5));
}
/// Rays and printed dots.
pub fn rays(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    let c = s.chord;
    let (cx, cy) = (w * 0.5, h * 0.34);
    let (one, two) = (c[0], mix(c[0], Color::WHITE, 0.3));
    let dot = alpha(mix(c[0], Color::BLACK, 0.45), 0.34);
    p.all(|x, y| {
        let turn = (x - cx).atan2(cy - y) / TAU * 24.0;
        (if turn.rem_euclid(1.0) < 0.5 { one } else { two }, 1.0)
    });
    p.all(|x, y| {
        let (gx, gy) = ((x + y) / 15.0, (x - y) / 15.0);
        let near = ((gx.fract() - 0.5).abs()).hypot((gy.rem_euclid(1.0) - 0.5).abs());
        let r = 0.12 + 0.26 * ((x - cx).hypot(y - cy) / h);
        (dot, ((r - near) * 15.0 + 0.5).clamp(0.0, 1.0) * dot.a)
    });
}

fn comic(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    let c = s.chord;
    let black = Color::from_rgb8(17, 17, 17);
    let white = Color::from_rgb8(255, 253, 244);
    rays(p, s);
    let px = (h * 0.36).min(w * if h > 1500.0 { 0.6 } else { 0.52 });
    let (x, y) = (w - 74.0 - px, 118.0);
    p.rect((x - 24.0 + 16.0, y - 24.0 + 18.0, px + 48.0, px + 48.0), black);
    p.rect((x - 24.0, y - 24.0, px + 48.0, px + 48.0), black);
    p.rect((x - 16.0, y - 16.0, px + 32.0, px + 32.0), white);
    let at = (x, y, px, px);
    p.cover(s, at, boxed(at, 0.0), 0);
    let room = w - px - 74.0 - 48.0 - 60.0 - 60.0;
    let (b, _) = p.fit(
        &format!("Meanwhile, with {}...", s.artists),
        face::COMIC,
        (room, px * 0.5),
        34.0,
        1.2,
        Side::Left,
    );
    p.rect((56.0, 84.0, room + 44.0, b.tall + 40.0), black);
    p.rect((62.0, 90.0, room + 32.0, b.tall + 28.0), c[2]);
    p.put(&b, 78.0, 102.0, black);
    let title_h = 150.0;
    let top = y + px + 86.0;
    let room = (w - 120.0 - 130.0, h - title_h - 60.0 - top - 66.0);
    let most = if h > 1500.0 { 150.0 } else { 118.0 };
    let (said, _) = p.fit(&words(s).to_uppercase(), face::BANG, room, most, 1.02, Side::Middle);
    let bubble = (60.0, top, w - 120.0, (said.tall + 130.0).clamp(240.0, room.1 + 66.0));
    let body = boxed(bubble, (bubble.3 / 2.0).min(120.0));
    let (tx, ty) = (x + px * 0.42, top - 62.0);
    let tail = move |px: f32, py: f32| {
        let t = ((py - ty) / (top + 40.0 - ty)).clamp(0.0, 1.0);
        let mid = tx - 46.0 * t * t;
        let side = (px - mid).abs() - 44.0 * t;
        side.max(ty - py).max(py - top - 60.0)
    };
    let shape = move |x: f32, y: f32| body(x, y).min(tail(x, y));
    let area = (bubble.0 - 14.0, top - 80.0, bubble.2 + 44.0, bubble.3 + 120.0);
    p.fill(area, |x, y| shape(x - 12.0, y - 16.0) - 8.0, black);
    p.fill(area, |x, y| shape(x, y) - 8.0, black);
    p.fill(area, &shape, white);
    p.put(&said, bubble.0 + 65.0, top + (bubble.3 - said.tall) / 2.0, black);
    let title = format!("{}!", s.title.to_uppercase().trim_end_matches(['!', '.']));
    let (b, _) = p.fit(&title, face::BANG, (w - 330.0, title_h - 30.0), 92.0, 1.0, Side::Left);
    p.shout(&b, 66.0, h - title_h + (title_h - 40.0 - b.tall) / 2.0, c[2], black, 8.0);
    let b = p.one("DUSKYTUNES!", face::BANG, 34.0, 220.0, Side::Right);
    p.shout(&b, w - 60.0 - 220.0, h - 88.0, white, black, 4.0);
}

/// Lines that run down the left side, one of them with stations. Returns where they end.
pub fn lines(p: &mut Print<'_>, s: &Spec, stations: &[f32]) -> f32 {
    let h = p.h;
    for (i, x) in [44.0, 78.0, 112.0].into_iter().enumerate() {
        p.rect((x, 0.0, 22.0, h), s.chord[[3, 1, 0][i]]);
    }
    let x = 123.0;
    for y in stations {
        p.fill((x - 40.0, y - 40.0, 80.0, 80.0), disc(x, *y, 32.0), s.ink);
        p.fill((x - 40.0, y - 40.0, 80.0, 80.0), disc(x, *y, 20.0), s.paper);
    }
    182.0
}

fn metro(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    let quiet = mix(s.ink, s.paper, 0.4);
    let cover = if h > 1500.0 { 420.0 } else { h * 0.27 };
    let foot = h - 96.0;
    let x = lines(p, s, &[M + 32.0, foot]);
    let at = (x, M, cover, cover);
    p.cover(s, at, boxed(at, 0.0), 0);
    let from = M + cover + 40.0;
    let room = (w - M - x, foot - 130.0 - from);
    let most = if h > 1500.0 { 158.0 } else { 128.0 };
    let (b, _) = p.fit(&words(s), face::SIGNS_BOLD, room, most, 1.0, Side::Left);
    p.put(&b, x, from + (room.1 - b.tall) / 2.0, s.ink);
    // The sign of the station.
    let d = 78.0;
    let (cx, cy) = (x + cover + 40.0 + d / 2.0, M + d / 2.0);
    p.fill((cx - d, cy - d, 2.0 * d, 2.0 * d), disc(cx, cy, d / 2.0), s.accent);
    let one = p.one("1", face::SIGNS_BOLD, 46.0, d, Side::Middle);
    p.put(&one, cx - d / 2.0, cy - one.tall / 2.0 + 2.0, face::on(s.accent));
    let t = p.one(&s.title, face::SIGNS_BOLD, 46.0, w - M - x, Side::Left);
    p.put(&t, x, foot - 50.0, s.ink);
    let t = p.one(&s.artists, face::SIGNS, 31.0, w - M - x - 220.0, Side::Left);
    p.put(&t, x, foot + 6.0, quiet);
    let t = p.one("Duskytunes", face::SIGNS_BOLD, 28.0, 210.0, Side::Right);
    p.put(&t, w - M - 210.0, foot + 8.0, s.ink);
}

/// A star with four points.
pub fn star(cx: f32, cy: f32, r: f32) -> impl Fn(f32, f32) -> f32 {
    move |x, y| {
        let (a, b) = ((x - cx).abs(), (y - cy).abs());
        let (a, b) = (a.max(b), a.min(b));
        let m = r * 0.165;
        let long = m.hypot(r - m);
        (((a - r) * m + b * (r - m)) / long).max(a - r)
    }
}
pub fn hoop(cx: f32, cy: f32, r: f32, wide: f32) -> impl Fn(f32, f32) -> f32 {
    move |x, y| ((x - cx).hypot(y - cy) - r).abs() - wide / 2.0
}
fn around(cx: f32, cy: f32, r: f32) -> Rect {
    (cx - r, cy - r, 2.0 * r, 2.0 * r)
}
/// The sky at night, or a pale one by day, with its stars.
pub fn night(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    let band = if s.light { Color::WHITE } else { s.chord[1] };
    let strong = if s.light { 0.7 } else { 0.27 };
    p.all(|x, y| {
        let off = (x / w - y / h) * 1.7 + ridge(x / w * 3.0 + y / h, 2.0) * 0.16;
        let grain = 0.03 * (chance(x as i32, y as i32) - 0.5);
        (band, ((-off * off * 1.9).exp() * strong + grain).clamp(0.0, 1.0))
    });
    let many = (w * h / 3400.0) as i32;
    for i in 0..many {
        let (x, y) = (chance(i, 3) * w, chance(i, 11) * h);
        let r = 0.6 + chance(i, 17).powi(4) * 2.6;
        let c = alpha(s.ink, 0.2 + 0.6 * chance(i, 23));
        p.fill(around(x, y, r + 1.0), disc(x, y, r), c);
    }
    for i in 0..many / 24 {
        let (x, y, r) = (chance(i, 31) * w, chance(i, 37) * h, 6.0 + 7.0 * chance(i, 41));
        p.fill(around(x, y, r + 1.0), star(x, y, r), alpha(s.ink, 0.6));
    }
}
/// Rings and marks around something round of radius `r`. Returns how far they reach.
pub fn dial(p: &mut Print<'_>, s: &Spec, (cx, cy, r): (f32, f32, f32), far: f32) -> f32 {
    let c = s.accent;
    let reach = r * far;
    for (at, wide, a) in [(r + 11.0, 2.4, 0.9), (reach, 1.4, 0.55), (reach + 20.0, 1.4, 0.55)] {
        p.fill(around(cx, cy, at + 3.0), hoop(cx, cy, at, wide), alpha(c, a));
    }
    const MANY: f32 = 120.0;
    let marks = |x: f32, y: f32| {
        let (dx, dy) = (x - cx, y - cy);
        let turn = dx.atan2(-dy).rem_euclid(TAU) / TAU * MANY;
        let i = turn.round();
        let long = if i % 10.0 == 0.0 { 20.0 } else { 9.0 };
        let d = dx.hypot(dy);
        let side = (turn - i).abs() / MANY * TAU * d - 0.9;
        side.max((d - reach - 20.0 + long / 2.0).abs() - long / 2.0)
    };
    p.fill(around(cx, cy, reach + 24.0), marks, alpha(c, 0.75));
    // The way of the song, a good third of it.
    let end = TAU * 0.38;
    let way = move |x: f32, y: f32| {
        let (dx, dy) = (x - cx, y - cy);
        let turn = dx.atan2(-dy).rem_euclid(TAU);
        if turn <= end {
            (dx.hypot(dy) - reach).abs() - 3.6
        } else {
            9.0
        }
    };
    p.fill(around(cx, cy, reach + 6.0), way, c);
    let (x, y) = (cx + reach * end.sin(), cy - reach * end.cos());
    for i in 0..5 {
        let r = 14.0 + 6.0 * i as f32;
        p.fill(around(x, y, r + 1.0), disc(x, y, r), alpha(c, 0.13));
    }
    p.fill(around(x, y, 12.0), disc(x, y, 11.0), s.ink);
    p.fill(around(cx, cy - reach - 40.0, 16.0), star(cx, cy - reach - 40.0, 15.0), c);
    reach + 20.0
}

fn cosmos(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    night(p, s);
    let tall = h > 1500.0;
    let r = if tall { 215.0 } else { h * 0.112 };
    let far = 1.48;
    let (cx, cy) = (w / 2.0, if tall { 470.0 } else { M + r * far + 30.0 });
    let reach = dial(p, s, (cx, cy, r), far);
    let at = around(cx, cy, r);
    p.cover(s, at, disc(cx, cy, r), 0);
    let foot = h - M - if tall { 60.0 } else { 0.0 };
    let from = cy + reach + if tall { 90.0 } else { 34.0 };
    // The constellation of the words lies below them.
    let below = foot - 112.0;
    let sky = if tall { 150.0 } else { 78.0 };
    let room = (w - 2.0 * M, below - sky - from);
    let most = if tall { 150.0 } else { 112.0 };
    let (b, _) = p.fit(&words(s), face::STARS, room, most, 1.02, Side::Middle);
    let gap = (room.1 - b.tall).max(0.0) / 2.0;
    p.put(&b, M, from + gap, s.ink);
    let n = words(s).split_whitespace().count().clamp(3, 10);
    let pitch = ((w - 2.0 * M - 60.0) / (n - 1) as f32).min(136.0);
    let x0 = cx - pitch * (n - 1) as f32 / 2.0;
    let mid = from + gap + b.tall + sky * 0.5;
    let places: Vec<(f32, f32)> = (0..n)
        .map(|i| {
            let k = i as f32;
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let y = mid + side * sky * 0.17 + (k * 2.3).sin() * sky * 0.14;
            (x0 + (k + (k * 1.7).sin() * 0.16) * pitch, y)
        })
        .collect();
    for two in places.windows(2) {
        let ((ax, ay), (bx, by)) = (two[0], two[1]);
        let (ex, ey) = (bx - ax, by - ay);
        let line = move |x: f32, y: f32| {
            let k = (((x - ax) * ex + (y - ay) * ey) / (ex * ex + ey * ey)).clamp(0.0, 1.0);
            (x - ax - ex * k).hypot(y - ay - ey * k) - 1.1
        };
        let top = ay.min(by) - 3.0;
        p.fill((ax - 3.0, top, ex + 6.0, ey.abs() + 6.0), line, alpha(s.accent, 0.85));
    }
    for (i, (x, y)) in places.into_iter().enumerate() {
        let last = i + 1 == n;
        let (r, c) = if last { (24.0, s.accent) } else { (13.0, s.ink) };
        p.fill(around(x, y, r + 1.0), star(x, y, r), c);
    }
    let t = p.one(&s.title, face::STARS, 48.0, w - 2.0 * M, Side::Middle);
    p.put(&t, M, foot - 88.0, s.ink);
    let t = p.one("Duskytunes", face::STARS, 32.0, 240.0, Side::Left);
    p.fill(around(M + 11.0, M - 8.0, 14.0), star(M + 11.0, M - 8.0, 12.0), s.accent);
    p.put(&t, M + 32.0, M - 8.0 - t.tall / 2.0, s.ink);
    let t = p.one(&s.artists, face::ORBIT, 28.0, w - 2.0 * M, Side::Middle);
    p.put(&t, M, foot - 28.0, mix(s.ink, s.paper, 0.32));
}

/// A box with a square taken out of every corner.
pub fn notched((x, y, w, h): Rect, cut: f32) -> impl Fn(f32, f32) -> f32 {
    move |px, py| {
        let qx = (px - x - w / 2.0).abs() - w / 2.0;
        let qy = (py - y - h / 2.0).abs() - h / 2.0;
        qx.max(qy).max(qx.min(qy) + cut)
    }
}
/// The double frame of Deco. Its gold is lighter where the light falls.
pub fn gilt(p: &mut Print<'_>, s: &Spec, at: Rect, cut: f32, thick: f32, gap: f32) {
    let (x, y, w, h) = at;
    let inner = (x + gap, y + gap, w - 2.0 * gap, h - 2.0 * gap);
    let (one, two) = (notched(at, cut), notched(inner, cut));
    let [light, _, dark] = crate::theme::metal(s.accent);
    for py in (y - 2.0) as i32..(y + h + 3.0) as i32 {
        for px in (x - 2.0) as i32..(x + w + 3.0) as i32 {
            let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
            let line =
                |d: f32, wide: f32| (0.5 - (d + wide / 2.0).abs() + wide / 2.0).clamp(0.0, 1.0);
            let a = line(one(fx, fy), thick).max(line(two(fx, fy), (thick * 0.3).max(1.4)));
            if a > 0.0 {
                let t = ((fx - x) / w + (fy - y) / h) / 2.0;
                let c = if t < 0.34 {
                    mix(dark, light, t / 0.34)
                } else {
                    mix(light, dark, (t - 0.34) / 0.66)
                };
                blend(&mut p.img, px, py, c, a);
            }
        }
    }
}
/// The ground of the house, with rays that rise from `foot`.
pub fn stage(p: &mut Print<'_>, s: &Spec, foot: f32) {
    let ground = mix(s.paper, s.chord[1], if s.light { 0.16 } else { 0.34 });
    let (w, ray) = (p.w, alpha(s.accent, if s.light { 0.3 } else { 0.4 }));
    p.all(|_, _| (ground, 1.0));
    p.all(|x, y| {
        let (dx, dy) = (x - w / 2.0, foot - y);
        if dy <= 0.0 {
            return (ray, 0.0);
        }
        let (r, turn) = (dx.hypot(dy), dy.atan2(dx) / PI * 40.0);
        let d = ((turn.rem_euclid(1.0) - 0.3).abs() - 0.2) * PI / 40.0 * r;
        let far = 1.0 - 0.8 * (r / (w * 1.1)).min(1.0);
        (ray, (0.5 - d).clamp(0.0, 1.0) * ray.a * far * (r / 60.0).min(1.0))
    });
}
fn gems(p: &mut Print<'_>, c: Color, y: f32, half: f32, u: f32) {
    let mid = p.w / 2.0;
    for (x, r) in [(-25.0, 8.0), (0.0, 13.0), (25.0, 8.0)] {
        let (x, r) = (mid + x * u, r * u);
        let gem = move |px: f32, py: f32| ((px - x).abs() * 1.39 + (py - y).abs() - r) * 0.584;
        p.fill(around(x, y, r + 1.0), gem, c);
    }
    for x in [mid - half, mid + 40.0 * u] {
        p.rect((x, y - 1.0, half - 40.0 * u, 2.0), c);
    }
}

fn deco(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    let tall = h > 1500.0;
    let px = if tall { 440.0 } else { 236.0 };
    let top = if tall { 210.0 } else { 104.0 };
    let foot = top + px * 0.98;
    stage(p, s, foot);
    let (cx, e) = (w / 2.0, 40.0);
    for (r, wide) in [(px * 0.98, 5.0), (px * 0.98 + 18.0, 2.0), (px * 0.98 + 34.0, 2.0)] {
        let ring = hoop(cx, foot, r, wide);
        let at = (cx - r - 4.0, foot - r - 4.0, 2.0 * r + 8.0, r + 4.0);
        p.fill(at, move |x, y| ring(x, y).max(y - foot), alpha(s.accent, 0.8));
    }
    // Paler where the words stand.
    let ground = mix(s.paper, s.chord[1], if s.light { 0.16 } else { 0.34 });
    p.all(|_, y| (mix(ground, s.paper, 0.6), ((y - foot) / (h - foot) * 1.6).clamp(0.0, 1.0)));
    gilt(p, s, (e, e, w - 2.0 * e, h - 2.0 * e), 34.0, 6.0, 15.0);
    let pad = px * 0.05;
    let at = (cx - px / 2.0, top, px, px);
    let inside = (at.0 + pad, at.1 + pad, px - 2.0 * pad, px - 2.0 * pad);
    p.fill(at, notched(at, px * 0.065), ground);
    p.cover(s, inside, notched(inside, px * 0.065), 0);
    gilt(p, s, at, px * 0.065, (px * 0.014).max(3.5), pad - 3.0);
    let foot = h - 96.0 - if tall { 50.0 } else { 0.0 };
    let under = foot - if tall { 200.0 } else { 152.0 };
    let from = top + px + if tall { 90.0 } else { 40.0 };
    let half = w / 2.0 - 120.0;
    let u = if tall { 1.5 } else { 1.1 };
    gems(p, s.accent, from, half, u);
    gems(p, s.accent, under, half, u);
    let gap = if tall { 60.0 } else { 30.0 };
    let room = (w - 2.0 * 116.0, under - from - 2.0 * gap);
    let most = if tall { 132.0 } else { 104.0 };
    let (b, _) = p.fit(&words(s), face::MARQUEE, room, most, 1.12, Side::Middle);
    let c = if s.light { s.ink } else { mix(s.accent, Color::WHITE, 0.22) };
    p.put(&b, 116.0, from + gap + (room.1 - b.tall).max(0.0) / 2.0, c);
    let wide = w - 2.0 * 116.0;
    let t = p.one(&s.title, face::MARQUEE, 44.0, wide, Side::Middle);
    p.put(&t, 116.0, under + if tall { 40.0 } else { 26.0 }, s.ink);
    let line = format!("{}, on Duskytunes", s.artists);
    let t = p.one(&line, face::DECO, 29.0, wide, Side::Middle);
    p.put(&t, 116.0, under + if tall { 104.0 } else { 86.0 }, mix(s.ink, s.paper, 0.28));
}

/// Light on metal or on a dial that was brushed around `mid`.
fn brushed((cx, cy): (f32, f32), dark: Color, bright: Color) -> impl Fn(f32, f32) -> Color {
    move |x, y| {
        let a = (y - cy).atan2(x - cx);
        let k = 0.5 + 0.30 * (4.0 * a + 0.9).cos() + 0.20 * (6.0 * a - 1.7).cos();
        mix(dark, bright, k.clamp(0.0, 1.0))
    }
}
/// The hand of a watch from `(cx, cy)` to `long`, thickest in its last third.
fn hand((cx, cy): (f32, f32), turn: f32, long: f32, wide: f32) -> impl Fn(f32, f32) -> f32 {
    let (sin, cos) = (turn * TAU).sin_cos();
    move |x, y| {
        let (dx, dy) = (x - cx, y - cy);
        let (across, along) = (dx * cos + dy * sin, (dx * sin - dy * cos) / long);
        let half = if along > 0.62 {
            1.0 - (along - 0.62) / 0.38
        } else {
            0.35 + 0.65 * ((along + 0.16) / 0.78).clamp(0.0, 1.0)
        };
        (across.abs() - wide * half).max((-along - 0.16).max(along - 1.0) * long)
    }
}
/// `n` marks around the middle between two radii.
fn marks((cx, cy): (f32, f32), n: f32, near: f32, far: f32, wide: f32) -> impl Fn(f32, f32) -> f32 {
    move |x, y| {
        let (dx, dy) = (x - cx, y - cy);
        let d = dx.hypot(dy);
        let turn = dx.atan2(-dy).rem_euclid(TAU) / TAU * n;
        let side = (turn - turn.round()).abs() / n * TAU * d - wide / 2.0;
        side.max((d - (near + far) / 2.0).abs() - (far - near) / 2.0)
    }
}
/// Fine waves around a middle, as they are cut into the back of a dial.
pub fn waves(p: &mut Print<'_>, s: &Spec, (cx, cy): (f32, f32), k: f32) {
    let far = p.w.max(p.h) * 0.8;
    let light = if s.light { mix(s.paper, Color::WHITE, 0.6) } else { mix(s.paper, s.ink, 0.12) };
    p.all(|x, y| (light, (1.0 - (x - cx).hypot(y - cy) / far).clamp(0.0, 1.0)));
    let ink = s.ink;
    p.all(|x, y| {
        let (d, a) = ((x - cx).hypot(y - cy), (y - cy).atan2(x - cx));
        let w = d + 7.0 * (a * 24.0).sin() * ((d - 30.0) / 300.0).clamp(0.0, 1.0);
        let line = ((w / 17.0).rem_euclid(1.0) - 0.5).abs() * 17.0 - 0.7;
        let lit = 0.35 + 0.65 * (0.5 + 0.5 * (2.0 * a + 0.8).cos());
        (ink, (0.5 - line).clamp(0.0, 1.0) * k * lit)
    });
}
/// A whole watch with the cover in its middle. `at`: how far its large hand has gone.
fn watch(p: &mut Print<'_>, s: &Spec, (cx, cy): (f32, f32), r: f32, at: f32) {
    let mid = (cx, cy);
    let night = !s.light;
    let steel = ["#6c737b", "#f2f5f8"].map(|c| mix(hex(c), s.accent, 0.09));
    let ring =
        mix(if night { s.paper } else { s.ink }, Color::BLACK, if night { 0.34 } else { 0.1 });
    let white = if night { s.ink } else { mix(s.paper, Color::WHITE, 0.5) };
    let gold = if night { s.accent } else { mix(s.accent, Color::WHITE, 0.52) };
    let print = if night { mix(s.paper, Color::BLACK, 0.25) } else { s.ink };
    let dial = if night {
        [mix(s.ink, s.paper, 0.17), mix(s.ink, Color::WHITE, 0.45)]
    } else {
        [mix(s.paper, s.ink, 0.1), Color::WHITE]
    };
    let blue = deep(if night { s.chord[1] } else { s.accent }, 6.4);
    let clear = |d: f32| (0.5 - d).clamp(0.0, 1.0);
    let low = cy + r * 0.05;
    p.all(|x, y| {
        let d = (x - cx).hypot(y - low) - r;
        (Color::BLACK, 0.5 * (1.0 - ((d + r * 0.03) / (r * 0.15)).clamp(0.0, 1.0)).powi(2))
    });
    let metal = brushed(mid, steel[0], steel[1]);
    p.all(|x, y| (metal(x, y), clear((x - cx).hypot(y - cy) - r)));
    p.fill(around(cx, cy, r), disc(cx, cy, r * 0.965), ring);
    let every = marks(mid, 60.0, r * 0.880, r * 0.918, 2.4);
    let bold = marks(mid, 12.0, r * 0.858, r * 0.918, 5.0);
    p.all(|x, y| {
        let turn = (x - cx).atan2(cy - y).rem_euclid(TAU) / TAU;
        (if turn <= at + 0.004 { gold } else { white }, clear(every(x, y).min(bold(x, y))))
    });
    p.all(|x, y| (metal(x, y), clear((x - cx).hypot(y - cy) - r * 0.845)));
    let face = brushed(mid, dial[0], dial[1]);
    p.all(|x, y| (face(y, x), clear((x - cx).hypot(y - cy) - r * 0.828)));
    p.fill(around(cx, cy, r), marks(mid, 60.0, r * 0.79, r * 0.815, 1.8), print);
    for i in 0..12 {
        let a = i as f32 / 12.0;
        let wide = r * if i % 3 == 0 { 0.021 } else { 0.013 };
        let (sin, cos) = (a * TAU).sin_cos();
        let (bx, by) = (cx + r * 0.700 * sin, cy - r * 0.700 * cos);
        let long = r * 0.075;
        let baton = move |x: f32, y: f32| {
            let (dx, dy) = (x - bx, y - by);
            ((dx * cos + dy * sin).abs() - wide).max((dx * sin - dy * cos).abs() - long)
        };
        let half = move |x: f32, y: f32| baton(x, y).max((x - bx) * cos + (y - by) * sin);
        p.fill(around(bx, by, long + wide + 2.0), baton, mix(steel[0], Color::BLACK, 0.2));
        p.fill(around(bx, by, long + wide + 2.0), half, steel[1]);
    }
    let seat = r * 0.5;
    p.all(|x, y| (metal(x, y), clear((x - cx).hypot(y - cy) - seat - r * 0.02)));
    p.cover(s, around(cx, cy, seat), disc(cx, cy, seat), 0);
    let wide = r * 0.017;
    p.fill(
        around(cx, cy, r),
        hand((cx, cy + r * 0.014), at, r * 0.86, wide),
        alpha(Color::BLACK, 0.4),
    );
    p.fill(around(cx, cy, r), hand(mid, at, r * 0.86, wide), blue);
    p.fill(around(cx, cy, r * 0.04), disc(cx, cy, r * 0.034), steel[1]);
    p.fill(around(cx, cy, r * 0.04), disc(cx, cy, r * 0.014), blue);
}
/// The marks of a ring so large that only its sides fit on the page.
pub fn scale(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    let r = w.hypot(h) * 0.5 - 24.0;
    let mid = (w / 2.0, h / 2.0);
    let (fine, bold) = (marks(mid, 240.0, r - 46.0, r, 2.0), marks(mid, 48.0, r - 70.0, r, 4.4));
    let at = 0.37;
    p.all(|x, y| {
        let turn = (x - mid.0).atan2(mid.1 - y).rem_euclid(TAU) / TAU;
        let c = if turn <= at { s.accent } else { s.ink };
        let a = (0.5 - fine(x, y).min(bold(x, y))).clamp(0.0, 1.0);
        (c, a * if turn <= at { 0.9 } else { 0.4 })
    });
}
fn chrono(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    let tall = h > 1500.0;
    // It is so large that the page only has room for a part of it.
    let r = if tall { w * 0.46 } else { (h * 0.42).min(w * 0.45) };
    let mid = (w / 2.0, if tall { r + 90.0 } else { r * 0.66 });
    waves(p, s, mid, 0.09);
    watch(p, s, mid, r, 0.37);
    let foot = h - M + 10.0 - if tall { 60.0 } else { 0.0 };
    let across = w - 2.0 * M;
    let by =
        p.one(&format!("{}, on Duskytunes", s.artists), face::DIAL, 30.0, across, Side::Middle);
    let y = foot - by.tall;
    p.put(&by, M, y, mix(s.ink, s.paper, 0.32));
    let title = p.one(&s.title, face::DIAL, 46.0, across, Side::Middle);
    let y = y - title.tall - 2.0;
    p.put(&title, M, y, s.accent);
    let from = mid.1 + r + if tall { 70.0 } else { 26.0 };
    let room = (across, y - 26.0 - from);
    let most = if tall { 150.0 } else { 104.0 };
    let (b, _) = p.fit(&words(s), face::DIAL, room, most, 1.1, Side::Middle);
    p.put(&b, M, from + (room.1 - b.tall).max(0.0) / 2.0, s.ink);
}

/// From 0 to 1, when the dot at this place comes.
fn order(x: i32, y: i32) -> f32 {
    let (x, y) = ((x & 7) as u32, (y & 7) as u32);
    let a = x ^ y;
    let v = ((a & 1) << 5)
        | ((y & 1) << 4)
        | ((a & 2) << 2)
        | ((y & 2) << 1)
        | ((a & 4) >> 1)
        | ((y & 4) >> 2);
    (v as f32 + 0.5) / 64.0
}
/// Square dots of `c`, as many as `much` says there are at a place.
pub fn dotted(
    p: &mut Print<'_>,
    (x, y, w, h): Rect,
    cell: i32,
    c: Color,
    much: impl Fn(f32, f32) -> f32,
) {
    for j in 0..(h as i32 / cell) {
        for i in 0..(w as i32 / cell) {
            let (px, py) = (x + (i * cell) as f32, y + (j * cell) as f32);
            let half = cell as f32 / 2.0;
            if much(px + half, py + half) > order(i, j) {
                p.rect((px, py, cell as f32, cell as f32), c);
            }
        }
    }
}
/// The cover in dots, thinner towards its lower edge from `fades` of its height on.
pub fn halftone(
    p: &mut Print<'_>,
    s: &Spec,
    pic: Option<&(u32, u32, Vec<u8>)>,
    at: Rect,
    cell: i32,
    fades: f32,
) {
    let (n, m) = ((at.2 as i32 / cell).max(1) as u32, (at.3 as i32 / cell).max(1) as u32);
    let pic = pic.and_then(|(w, h, px)| RgbaImage::from_raw(*w, *h, px.clone()));
    let Some(pic) = pic.filter(|a| a.width() > 0 && a.height() > 0) else {
        return dotted(p, at, cell, s.ink, |_, y| 0.34 * (y - at.1) / at.3);
    };
    let k = (n as f32 / pic.width() as f32).max(m as f32 / pic.height() as f32);
    let (cw, ch) = ((n as f32 / k) as u32, (m as f32 / k) as u32);
    let from = ((pic.width() - cw.min(pic.width())) / 2, (pic.height() - ch.min(pic.height())) / 2);
    let part = image::imageops::crop_imm(&pic, from.0, from.1, cw.max(1), ch.max(1)).to_image();
    let part = image::imageops::resize(&part, n, m, image::imageops::FilterType::Triangle);
    let grey = |q: &image::Rgba<u8>| {
        crate::theme::luma(Color::from_rgb8(q[0], q[1], q[2])).powf(1.0 / 2.2)
    };
    let mut all: Vec<f32> = part.pixels().map(grey).collect();
    let sorted = {
        let mut v = all.clone();
        v.sort_by(f32::total_cmp);
        v
    };
    // From its darkest to its brightest part.
    let (lo, hi) = (sorted[sorted.len() / 50], sorted[sorted.len() * 49 / 50]);
    for v in &mut all {
        *v = ((*v - lo) / (hi - lo).max(0.1)).clamp(0.0, 1.0);
        if s.light {
            *v = 1.0 - *v;
        }
    }
    let much = |x: f32, y: f32| {
        let i = (((x - at.0) / cell as f32) as usize).min(n as usize - 1);
        let j = (((y - at.1) / cell as f32) as usize).min(m as usize - 1);
        let down = ((y - at.1) / at.3 - fades) / (1.0 - fades).max(0.01);
        all[j * n as usize + i] * (1.0 - down.clamp(0.0, 1.0)).powf(0.8)
    };
    dotted(p, at, cell, s.ink, much);
}
/// A poster: the cover in large dots runs out into the paper, and the words stand below it.
fn dither(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    let tall = h > 1500.0;
    let high = if tall { h * 0.5 } else { h * 0.46 };
    halftone(p, s, s.cover.as_ref(), (0.0, 0.0, w, high), 9, 0.4);
    let foot = h - M - 84.0;
    let long = w - 2.0 * M;
    dotted(p, (M, foot - 26.0, long, 12.0), 4, s.accent, |x, _| 1.5 * (1.0 - (x - M) / long));
    let own = p.one("Duskytunes", face::SHADE, 28.0, 240.0, Side::Right);
    p.put(&own, w - M - 240.0, foot + 40.0, mix(s.ink, s.paper, 0.35));
    let title = p.one(&s.title, face::GRAIN, 50.0, long - 270.0, Side::Left);
    p.put(&title, M, foot - 8.0, s.ink);
    let by = p.one(&s.artists, face::SHADE, 28.0, long - 270.0, Side::Left);
    p.put(&by, M, foot + 48.0, mix(s.ink, s.paper, 0.35));
    let top = high * if tall { 0.86 } else { 0.92 };
    let room = (long, foot - 56.0 - top);
    let (b, _) =
        p.fit(&words(s), face::GRAIN, room, if tall { 190.0 } else { 150.0 }, 0.98, Side::Left);
    p.put(&b, M, top + (room.1 - b.tall).max(0.0) / 2.0, s.ink);
}

/// The net of light on the ground of a pool, as in `scenes/pool.wgsl`.
fn caustic(x: f32, y: f32, time: f32) -> f32 {
    let q = (x * 0.0125 - 236.0, y * 0.0125 - 243.0);
    let t = time * 0.42 + 21.0;
    let (mut i, mut c) = (q, 1.0);
    for n in 1..5 {
        let a = t * (1.0 - 3.5 / n as f32);
        i = (q.0 + (a - i.0).cos() + (a + i.1).sin(), q.1 + (a - i.1).sin() + (a + i.0).cos());
        c += 1.0 / (q.0 * 0.005 / (i.0 + a).sin()).hypot(q.1 * 0.005 / (i.1 + a).cos());
    }
    let c = 1.17 - (c / 4.0f32).powf(1.4);
    c.powi(8).min(1.0)
}
/// Water down to `high`, and stone below it. `calm`: how much less light there is, at a place.
pub fn water(p: &mut Print<'_>, s: &Spec, high: f32, calm: impl Fn(f32, f32) -> f32) {
    let g = face::basin(s.paper, s.ink, s.accent);
    let edge = 26.0;
    let u = 1.5;
    p.all(|x, y| {
        if y < high {
            let (a, b) = (x / u, y / u);
            let ox = (b * 0.021 + 1.7 * (a * 0.0087).sin()).sin() * 3.4 + (b * 0.052).sin() * 1.5;
            let oy = (a * 0.019 + 1.9 * (b * 0.0093).sin()).sin() * 3.2 + (a * 0.047).sin() * 1.5;
            let (vx, vy) = (x + ox * u, y + oy * u);
            let quiet = calm(x, y);
            let mut c = mix(g.water, g.deep, 0.16 * (1.0 - y / high) + 0.34 * quiet);
            let tile = 84.0;
            let gap = |v: f32| (0.5 - ((v / tile).rem_euclid(1.0) - 0.5).abs()) * tile;
            let joint = (1.6 - gap(vx).min(gap(vy))).clamp(0.0, 1.0);
            c = mix(c, g.light, joint * 0.13);
            let net = caustic(a + ox * 0.3, b + oy * 0.3, 3.0);
            c = mix(
                c,
                g.light,
                (net * (if g.night { 0.5 } else { 0.7 }) * (1.0 - 0.7 * quiet)).min(1.0),
            );
            return (c, 1.0);
        }
        if y < high + edge {
            let gap = (x / 144.0).rem_euclid(1.0) * 144.0;
            let line = f32::from(gap < 2.0 || y > high + edge - 2.5);
            let dark = (1.0 - (y - high) / 10.0).max(0.0) * 0.12;
            return (mix(mix(g.edge, g.joint, line * 0.8), Color::BLACK, dark), 1.0);
        }
        let (wide, tall) = (230.0, 142.0);
        let row = ((y - high - edge) / tall).floor();
        let along = x + wide * 0.5 * row.rem_euclid(2.0);
        let i = (along / wide).floor();
        let (fx, fy) = (along - i * wide, y - high - edge - row * tall);
        let near = fx.min(wide - fx).min(fy.min(tall - fy));
        let tone = (chance(i as i32 + 7, row as i32) - 0.5) * 0.05
            + (chance(x as i32, y as i32) - 0.5) * 0.03;
        let to = if tone > 0.0 { Color::WHITE } else { Color::BLACK };
        (mix(mix(s.paper, to, tone.abs()), g.joint, f32::from(near < 1.5)), 1.0)
    });
}
/// A lane rope from edge to edge, with the balls in two colours up to `x`, and in two others after it.
pub fn rope(p: &mut Print<'_>, s: &Spec, y: f32, to: f32) {
    let g = face::basin(s.paper, s.ink, s.accent);
    let one = 21.0;
    let n = (p.w / one).ceil() as usize + 1;
    p.rect((0.0, y - 1.0, p.w, 2.0), g.line);
    for i in 0..n {
        let x = i as f32 * one;
        let sway = (x * 0.012).sin() * 3.0;
        p.plate((x + 1.0, y + sway + 20.0, one - 2.0, 9.0), 4.0, alpha(g.shade, 0.22));
    }
    for i in 0..n {
        let x = i as f32 * one;
        let sway = (x * 0.012).sin() * 3.0;
        let first = i % 4 < 2;
        let c = match (x < to, first) {
            (true, true) => g.red,
            (false, true) => g.line,
            _ => g.white,
        };
        let at = (x + 1.0, y + sway - 8.5, one - 2.0, 17.0);
        p.plate(at, 7.0, Color { a: 1.0, ..mix(c, Color::BLACK, 0.12) });
        p.plate((at.0, at.1, at.2, 13.5), 6.5, Color { a: 1.0, ..c });
        p.plate((at.0 + 4.0, at.1 + 2.5, at.2 - 9.0, 3.0), 1.5, alpha(Color::WHITE, 0.5));
    }
}
/// Somebody who swims to the right, with one arm ahead. `k`: how many pixels one unit has.
fn swimmer(p: &mut Print<'_>, s: &Spec, (x, y): (f32, f32), k: f32) {
    let g = face::basin(s.paper, s.ink, s.accent);
    let limb = |u: f32, v: f32, a: (f32, f32), b: (f32, f32), ra: f32, rb: f32| {
        let (ex, ey) = (b.0 - a.0, b.1 - a.1);
        let t = (((u - a.0) * ex + (v - a.1) * ey) / (ex * ex + ey * ey).max(0.01)).clamp(0.0, 1.0);
        (u - a.0 - ex * t).hypot(v - a.1 - ey * t) - ra - (rb - ra) * t
    };
    let all = (x - 70.0 * k, y - 34.0 * k, 125.0 * k, 90.0 * k);
    let legs = move |u: f32, v: f32| {
        limb(u, v, (-24.0, -3.9), (-61.0, -5.0), 4.4, 1.9).min(limb(
            u,
            v,
            (-24.0, 3.9),
            (-61.0, 4.4),
            4.4,
            1.9,
        ))
    };
    let chest = move |u: f32, v: f32| {
        limb(u, v, (8.0, -5.0), (8.0, 5.0), 5.0, 5.0).min(limb(
            u,
            v,
            (8.0, 0.0),
            (-24.0, 0.0),
            9.4,
            6.8,
        ))
    };
    let arms = move |u: f32, v: f32| {
        let ahead = limb(u, v, (12.0, -8.0), (27.0, -14.0), 3.7, 3.0).min(limb(
            u,
            v,
            (27.0, -14.0),
            (43.0, -13.0),
            3.0,
            2.2,
        ));
        let back = limb(u, v, (6.0, 9.0), (-6.0, 17.0), 3.7, 3.0).min(limb(
            u,
            v,
            (-6.0, 17.0),
            (-20.0, 16.0),
            3.0,
            2.2,
        ));
        ahead.min(back)
    };
    let skin = move |u: f32, v: f32| legs(u, v).min(chest(u, v)).min(arms(u, v));
    let on = move |px: f32, py: f32| ((px - x) / k, (py - y) / k);
    for i in 0..5 {
        let grow = 3.0 - 1.5 * i as f32;
        let low = move |px: f32, py: f32| {
            let (u, v) = on(px, py);
            (skin(u - 6.0, v - 24.0) - grow) * k
        };
        p.fill(all, low, alpha(g.shade, 0.09));
    }
    for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let wake = move |px: f32, py: f32| {
            let (u, v) = on(px, py);
            let far = -u - 6.0;
            let line = (v * side - 14.0 - far * 0.2 - (far * 0.13 + i as f32).sin() * 1.8).abs();
            (line - 1.2).max(-far).max(far - 62.0) * k
        };
        p.fill((x - 90.0 * k, all.1, 120.0 * k, all.3), wake, alpha(g.white, 0.45));
    }
    p.fill(
        all,
        move |px, py| {
            let (u, v) = on(px, py);
            skin(u, v) * k
        },
        g.skin,
    );
    let suit = move |px: f32, py: f32| {
        let (u, v) = on(px, py);
        chest(u, v).min(legs(u, v)).max((u + 23.5).abs() - 9.5) * k
    };
    p.fill(all, suit, g.suit);
    let cap = move |px: f32, py: f32| {
        let (u, v) = on(px, py);
        (((u - 20.0) / 8.4).hypot(v / 6.9) - 1.0) * 7.0 * k
    };
    p.fill(all, cap, g.red);
    let shine = move |px: f32, py: f32| {
        let (u, v) = on(px, py);
        (limb(u, v, (15.6, -2.4), (23.0, -2.6), 0.8, 0.8)) * k
    };
    p.fill(all, shine, alpha(Color::WHITE, 0.55));
}
/// The cover on a raft, turned a little. `n`: how wide the raft is.
fn afloat(p: &mut Print<'_>, s: &Spec, at: (f32, f32), n: f32, turn: f32) {
    let g = face::basin(s.paper, s.ink, s.accent);
    let rim = (n * 0.045).round();
    let air = if g.night { mix(g.white, g.deep, 0.1) } else { Color::from_rgb8(253, 251, 246) };
    laid(p, (n, n), at, turn, air, |p| {
        let r = (rim, rim, n - 2.0 * rim, n - 2.0 * rim);
        p.rect((rim * 0.45, rim * 0.45, n - rim * 0.9, n - rim * 0.9), mix(air, Color::BLACK, 0.1));
        p.rect((rim * 0.55, rim * 0.55, n - rim * 1.1, n - rim * 1.1), air);
        p.cover(s, r, boxed(r, 0.0), 0);
    });
}
/// A pool from above: the cover floats, the line of the song is on the water, and somebody swims.
fn pool(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    let g = face::basin(s.paper, s.ink, s.accent);
    let tall = h > 1500.0;
    let high = h - if tall { 330.0 } else { 176.0 };
    let n = if tall { 600.0 } else { (h * 0.36).min(440.0) };
    let top = if tall { 150.0 } else { M * 0.86 };
    let from = top + n + if tall { 100.0 } else { 52.0 };
    let lane = if tall { 190.0 } else { 118.0 };
    let foot = high - lane;
    water(p, s, high, |x, y| {
        let near = ((y - from + 90.0) / 120.0).clamp(0.0, 1.0);
        near * (1.0 - ((x - w * 0.8) / 260.0).clamp(0.0, 1.0))
            * (1.0 - ((y - foot) / 50.0).clamp(0.0, 1.0))
    });
    afloat(p, s, (w - M - n / 2.0 - 10.0, top + n / 2.0), n, 4.0);
    let left = w - 2.0 * M - n - 40.0;
    let own = p.one("Duskytunes", face::LANE_BOLD, 32.0, left, Side::Left);
    p.put(&own, M, top, g.white);
    let room = (w - 2.0 * M, foot - from);
    let most = if tall { 170.0 } else { 118.0 };
    let (b, size) = p.fit(&words(s), face::SWIM, room, most, 1.04, Side::Left);
    let y = from + (room.1 - b.tall).max(0.0) * 0.4;
    p.put(&b, M + size * 0.05, y + size * 0.1, alpha(g.shade, 0.3));
    p.put(&b, M, y, g.white);
    let to = w * 0.6;
    let k = if tall { 2.1 } else { 1.35 };
    rope(p, s, high - 42.0, to);
    swimmer(p, s, (to - 26.0 * k, high - lane * 0.62 - 8.0), k);
    let across = w - 2.0 * M;
    let title = p.one(&s.title, face::LANE_BOLD, 40.0, across, Side::Left);
    let by = p.one(&s.artists, face::LANE, 33.0, across, Side::Left);
    let y = high + 26.0 + (h - high - 26.0 - title.tall - by.tall) / 2.0;
    p.put(&title, M, y, s.ink);
    p.put(&by, M, y + title.tall, mix(s.ink, s.paper, 0.2));
}

/// The wall of an airport down to `high`, and asphalt with a white line below it.
pub fn apron(p: &mut Print<'_>, s: &Spec, high: f32) {
    let g = face::airport(s.paper, s.ink, s.accent);
    let (wide, tall) = (440.0, 264.0);
    p.all(|x, y| {
        let grain = chance(x as i32, y as i32) - 0.5;
        let shade =
            |c: Color, k: f32| mix(c, if k > 0.0 { Color::WHITE } else { Color::BLACK }, k.abs());
        if y < high {
            let row = (y / tall).floor();
            let along = x + wide * 0.5 * row.rem_euclid(2.0) + 90.0;
            let i = (along / wide).floor();
            let (fx, fy) = (along - i * wide, y - row * tall);
            let near = fx.min(wide - fx).min(fy.min(tall - fy));
            let tone = (chance(i as i32 + 5, row as i32) - 0.5) * 0.024 + grain * 0.012;
            let c = mix(shade(s.paper, tone), g.day, g.day.a * (-y / 520.0).exp());
            return (mix(c, g.joint, f32::from(near < 1.5) * g.joint.a), 1.0);
        }
        if y < high + 11.0 {
            return (shade(g.line, grain * 0.05), 1.0);
        }
        let joint = f32::from(((x + 180.0) % 620.0) < 2.5) * 0.3;
        (mix(shade(g.asphalt, grain * 0.06), Color::BLACK, joint), 1.0)
    });
}
/// Flaps in rows, with the words of each. `hot`: which rows are in the colour of the signs.
#[derive(Clone, Copy)]
struct Grid {
    at: (f32, f32),
    cells: (usize, usize),
    one: (f32, f32),
    gap: f32,
}
impl Grid {
    /// As large as fits into this width.
    fn over(at: (f32, f32), w: f32, cells: (usize, usize)) -> Grid {
        let n = cells.0 as f32;
        // The gaps are a twentieth of the height.
        let tall = w / (n * 0.63 + (n - 1.0) * 0.05);
        let gap = (tall * 0.05).round().max(1.5);
        Grid { at, cells, one: ((w - (n - 1.0) * gap) / n, tall.round()), gap }
    }
    fn tall(&self) -> f32 {
        self.cells.1 as f32 * (self.one.1 + self.gap) - self.gap
    }
}
fn flapped(p: &mut Print<'_>, s: &Spec, g: Grid, rows: &[(String, bool)]) {
    let c = face::airport(s.paper, s.ink, s.accent);
    let (w, h) = g.one;
    for j in 0..g.cells.1 {
        let text: Vec<char> = rows.get(j).map(|r| r.0.chars().collect()).unwrap_or_default();
        let ink = if rows.get(j).is_some_and(|r| r.1) { c.bright } else { c.letter };
        for i in 0..g.cells.0 {
            let x = g.at.0 + i as f32 * (w + g.gap);
            let y = g.at.1 + j as f32 * (h + g.gap);
            let round = h * 0.055;
            p.plate((x, y + 2.0, w, h), round, alpha(Color::BLACK, 0.5));
            p.plate((x, y, w, h), round, c.lower);
            p.plate((x, y, w, h / 2.0), round, c.upper);
            p.rect((x, y + h * 0.3, w, h * 0.2), c.upper);
            p.rect((x + w * 0.04, y + 1.0, w * 0.92, 1.4), alpha(Color::WHITE, 0.12));
            if let Some(l) = text.get(i).filter(|l| **l != ' ') {
                let size = h * 0.86;
                let (b, long) = p.set(&l.to_string(), face::FLAP, size, 1.0, f32::MAX, Side::Left);
                p.put(&b, x + (w - long) / 2.0, y + h / 2.0 - size * 0.4725, ink);
            }
            p.rect((x, y + h / 2.0 - h * 0.012, w, (h * 0.024).max(1.5)), c.gap);
            for x in [x, x + w - w * 0.07] {
                p.rect((x, y + h * 0.42, w * 0.07, h * 0.16), c.gap);
            }
        }
    }
}
/// One row of flaps with a word in the loud colour, and how high it is.
pub fn on_flaps(p: &mut Print<'_>, s: &Spec, word: &str, at: (f32, f32), room: (f32, f32)) -> f32 {
    let grid = one_row(word, at, room);
    let tall = grid.tall();
    flapped(p, s, grid, &[(word.to_uppercase(), true)]);
    tall
}
pub fn flap_tall(word: &str, room: (f32, f32)) -> f32 {
    one_row(word, (0.0, 0.0), room).tall()
}
fn one_row(word: &str, at: (f32, f32), (w, most): (f32, f32)) -> Grid {
    let cells = (word.chars().count().max(1), 1);
    let k = most / Grid::over(at, w, cells).one.1;
    Grid::over(at, w * k.min(1.0), cells)
}
/// Words in rows of so many letters, whole words where that goes.
fn in_rows(s: &str, n: usize, most: usize) -> Option<Vec<String>> {
    let mut rows = vec![String::new()];
    for w in s.to_uppercase().split_whitespace() {
        let long = w.chars().count();
        if long > n {
            return None;
        }
        let last = rows.last_mut()?;
        if last.is_empty() {
            last.push_str(w);
        } else if last.chars().count() + 1 + long <= n {
            last.push(' ');
            last.push_str(w);
        } else {
            rows.push(w.to_string());
        }
    }
    (rows.len() <= most).then_some(rows)
}
fn cut_to(s: &str, n: usize) -> String {
    let s = s.to_uppercase();
    if s.chars().count() <= n {
        return s;
    }
    s.chars().take(n.saturating_sub(1)).chain(['\u{2026}']).collect()
}
/// Letters that can stand alone on a flap.
fn letters(s: &str) -> bool {
    s.chars().all(|c| u32::from(c) < 0x0590)
}
/// The board: its frame and its face.
pub fn panel(p: &mut Print<'_>, s: &Spec, (x, y, w, h): Rect) {
    let g = face::airport(s.paper, s.ink, s.accent);
    for i in 0..9 {
        let k = 5.0 * i as f32;
        p.plate(
            (x - k, y - k + 16.0, w + 2.0 * k, h + 2.0 * k),
            22.0 + k,
            alpha(Color::BLACK, 0.035),
        );
    }
    p.plate((x, y, w, h), 22.0, g.frame);
    p.plate((x + 2.0, y + 2.0, w - 4.0, 30.0), 20.0, alpha(Color::WHITE, 0.1));
    p.plate((x + 5.0, y + 6.0, w - 10.0, h - 11.0), 18.0, g.frame);
    p.plate((x + 15.0, y + 15.0, w - 30.0, h - 30.0), 9.0, g.board);
}
/// The line of the song, painted on the ground, up to the plane at `to`.
fn runway(p: &mut Print<'_>, s: &Spec, y: f32, to: f32, long: f32) {
    let g = face::airport(s.paper, s.ink, s.accent);
    let thick = long * 0.036;
    p.rect((0.0, y - thick, to - long * 0.42, 2.0 * thick), g.sign);
    let pitch = long * 0.74;
    let mut x = p.w - M * 0.4;
    while x > to + long * 0.6 {
        let from = (x - pitch * 0.6).max(to + long * 0.6);
        p.rect((from, y - thick, x - from, 2.0 * thick), alpha(g.line, 0.66));
        x -= pitch;
    }
    let k = long / 100.0;
    let limb = |u: f32, v: f32, a: (f32, f32), b: (f32, f32), ra: f32, rb: f32| {
        let (ex, ey) = (b.0 - a.0, b.1 - a.1);
        let t = (((u - a.0) * ex + (v - a.1) * ey) / (ex * ex + ey * ey).max(0.01)).clamp(0.0, 1.0);
        (u - a.0 - ex * t).hypot(v - a.1 - ey * t) - ra - (rb - ra) * t
    };
    // Outside of the wing that lies between these two edges.
    let swept = |u: f32, v: f32, root: (f32, f32), tip: (f32, f32), near: f32, far: f32| {
        let t = (v - near) / (far - near);
        let (back, front) = (root.0 + (tip.0 - root.0) * t, root.1 + (tip.1 - root.1) * t);
        ((back - u).max(u - front) * 0.86).max(near - v).max(v - far)
    };
    let hull = move |u: f32, v: f32| {
        limb(u, v, (24.0, 0.0), (46.0, 0.0), 5.4, 2.6).min(limb(
            u,
            v,
            (24.0, 0.0),
            (-46.0, 0.0),
            5.4,
            1.6,
        ))
    };
    let wings = move |u: f32, v: f32| {
        let v = v.abs();
        swept(u, v, (-11.0, 15.5), (-19.5, -12.0), 1.5, 45.5).min(swept(
            u,
            v,
            (-43.6, -31.6),
            (-50.0, -44.5),
            1.0,
            17.5,
        ))
    };
    let motors = move |u: f32, v: f32| limb(u, v.abs(), (9.5, 17.0), (-1.0, 17.0), 2.9, 2.1);
    let on = move |px: f32, py: f32| ((px - to) / k, (py - y) / k);
    let all = (to - 62.0 * k, y - 60.0 * k, 126.0 * k, 126.0 * k);
    for i in 0..6 {
        let grow = 4.0 - 1.4 * i as f32;
        let low = move |px: f32, py: f32| {
            let (u, v) = on(px - 2.0 * k, py - 6.0 * k);
            (hull(u, v).min(wings(u, v)).min(motors(u, v)) - grow) * k
        };
        p.fill(all, low, alpha(Color::BLACK, 0.1));
    }
    let dark = |c: Color, t: f32| Color { a: 1.0, ..mix(c, Color::BLACK, t) };
    p.fill(
        all,
        move |px, py| {
            let (u, v) = on(px, py);
            motors(u, v) * k
        },
        dark(g.plane, 0.4),
    );
    p.fill(
        all,
        move |px, py| {
            let (u, v) = on(px, py);
            wings(u, v) * k
        },
        dark(g.plane, 0.12),
    );
    let upper = move |px: f32, py: f32| {
        let (u, v) = on(px, py);
        wings(u, v).max(v) * k
    };
    p.fill(all, upper, dark(g.plane, 0.04));
    p.fill(
        all,
        move |px, py| {
            let (u, v) = on(px, py);
            hull(u, v) * k
        },
        dark(g.plane, 0.0),
    );
    let belly = move |px: f32, py: f32| {
        let (u, v) = on(px, py);
        hull(u, v).max(1.6 - v) * k
    };
    p.fill(all, belly, alpha(Color::BLACK, 0.12));
    let pane = move |px: f32, py: f32| {
        let (u, v) = on(px, py);
        (((u - 38.0).hypot(v) - 4.6).abs() - 0.9).max(39.6 - u).max(hull(u, v) + 0.7) * k
    };
    p.fill(all, pane, Color::from_rgb8(26, 30, 38));
    p.fill(
        all,
        move |px, py| {
            let (u, v) = on(px, py);
            limb(u, v, (-33.0, 0.0), (-49.0, 0.0), 0.5, 1.25) * k
        },
        g.sign,
    );
}
/// The words stand on a split-flap board, and below it a plane taxis away.
fn departures(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    let g = face::airport(s.paper, s.ink, s.accent);
    let tall = h > 1500.0;
    let deep = if tall { 340.0 } else { 216.0 };
    let high = h - deep;
    apron(p, s, high);
    // The sign over the hall.
    let bar = if tall { 150.0 } else { 104.0 };
    let (ground, ink) = if g.night { (g.frame, g.bright) } else { (g.sign, g.on_sign) };
    p.rect((0.0, 0.0, w, bar), ground);
    let foot = if tall { 34.0 } else { 0.0 };
    let own = p.one("Duskytunes", face::FLAP, 58.0, w * 0.6, Side::Left);
    p.put(&own, M, foot + (bar - foot - own.tall) / 2.0, ink);
    let out = 26.0;
    let top = bar + if tall { 70.0 } else { 40.0 };
    let at = (M - out, top, w - 2.0 * (M - out), high - top - if tall { 70.0 } else { 40.0 });
    panel(p, s, at);
    let inner = 44.0;
    let (x, y) = (at.0 + inner, at.1 + inner);
    let (iw, ih) = (at.2 - 2.0 * inner, at.3 - 2.0 * inner);
    // The cover and the song.
    let n = if tall { 300.0 } else { (ih * 0.27).clamp(150.0, 250.0) };
    p.rect((x - 5.0, y - 5.0, n + 10.0, n + 10.0), g.gap);
    let r = (x, y, n, n);
    p.cover(s, r, boxed(r, 1.0), 0);
    let left = x + n + 34.0;
    let room = x + iw - left;
    let head = p.one("Now departing", face::GATE_BOLD, 33.0, room, Side::Left);
    p.put(&head, left, y - 4.0, g.bright);
    let from = y + head.tall + 12.0;
    if letters(&s.title) && letters(&s.artists) {
        let one = Grid::over((left, from), room, (if tall { 17 } else { 19 }, 1));
        let rows = in_rows(&s.title, one.cells.0, 2)
            .unwrap_or_else(|| vec![cut_to(&s.title, one.cells.0)]);
        let more = rows.len() == 2 && from + 3.0 * (one.one.1 + 8.0) < y + n + 14.0;
        let mut set: Vec<(String, bool)> = if more {
            rows.into_iter().map(|r| (r, false)).collect()
        } else {
            vec![(cut_to(&s.title, one.cells.0), false)]
        };
        set.push((cut_to(&s.artists, one.cells.0), true));
        let grid = Grid { cells: (one.cells.0, set.len()), ..one };
        flapped(p, s, grid, &set);
    } else {
        let title = p.one(&s.title, face::GATE_BOLD, 44.0, room, Side::Left);
        let by = p.one(&s.artists, face::GATE, 35.0, room, Side::Left);
        p.put(&title, left, from, g.letter);
        p.put(&by, left, from + title.tall + 4.0, mix(g.letter, g.board, 0.3));
    }
    let y = y + n + if tall { 56.0 } else { 38.0 };
    let room = (iw, at.1 + at.3 - inner - y);
    let said = words(s);
    // The fewest letters next to each other that still fit, so that they are as large as they can be.
    let grid = letters(&said).then(|| {
        (9..=34).find_map(|n| {
            let one = Grid::over((x, y), room.0, (n, 1));
            let most = ((room.1 + one.gap) / (one.one.1 + one.gap)).floor() as usize;
            let mut rows: Vec<String> = Vec::new();
            for line in said.lines() {
                rows.extend(in_rows(line, n, 40)?);
            }
            let least = if tall { 3 } else { 2 };
            (most > 0 && rows.len() <= most)
                .then(|| (Grid { cells: (n, most.min(rows.len().max(least))), ..one }, rows))
        })
    });
    match grid.flatten() {
        Some((mut grid, rows)) => {
            grid.at.1 = y + (room.1 - grid.tall()).max(0.0) / 2.0;
            let rows: Vec<_> = rows.into_iter().map(|r| (r, false)).collect();
            flapped(p, s, grid, &rows);
        }
        None => {
            let most = if tall { 150.0 } else { 104.0 };
            let (b, _) = p.fit(&said, face::GATE_BOLD, room, most, 1.12, Side::Left);
            p.put(&b, x, y + (room.1 - b.tall).max(0.0) / 2.0, g.letter);
        }
    }
    let mid = high + 11.0 + (deep - 11.0) / 2.0;
    runway(p, s, mid, w * 0.62, if tall { 260.0 } else { 172.0 });
}

/// A mountain as large as the card. Returns its ridge.
pub fn mountain(p: &mut Print<'_>, s: &Spec, high: f32, foot: f32, lost: f32) -> Slope {
    use crate::widgets::slope;
    let g = face::alp(s.paper, s.ink, s.accent);
    let m = Slope { peak: 0.8, high, foot };
    let of = |c: Color| [c.r, c.g, c.b];
    let paints = slope::Paints {
        sky: of(g.sky),
        low: of(g.low),
        lit: of(g.lit),
        shade: of(g.shade),
        rock: of(g.rock),
        mist: of(s.paper),
        night: g.night,
    };
    let at = slope::picture((p.w, p.h), m, paints);
    p.all(|x, y| {
        let [r, g, b] = at(x, y);
        let c = mix(Color::from_rgb(r, g, b), s.paper, lost);
        let grain = (chance(x as i32, y as i32) - 0.5) * 0.012;
        (mix(c, if grain > 0.0 { Color::WHITE } else { Color::BLACK }, grain.abs()), 1.0)
    });
    m
}
/// The way along the ridge up to `to`, who climbs there, and the flag on the top. `k`: how large.
pub fn climbs(p: &mut Print<'_>, s: &Spec, m: Slope, to: f32, k: f32) {
    let g = face::alp(s.paper, s.ink, s.accent);
    let w = p.w;
    let line = |a: (f32, f32), b: (f32, f32), ra: f32, rb: f32| {
        move |x: f32, y: f32| {
            let (ex, ey) = (b.0 - a.0, b.1 - a.1);
            let t = ((x - a.0) * ex + (y - a.1) * ey) / (ex * ex + ey * ey).max(0.001);
            let t = t.clamp(0.0, 1.0);
            (x - a.0 - ex * t).hypot(y - a.1 - ey * t) - ra - (rb - ra) * t
        }
    };
    let limb = |p: &mut Print<'_>, a: (f32, f32), b: (f32, f32), ra: f32, rb: f32, c: Color| {
        let r = ra.max(rb) + 1.0;
        let (x, y) = (a.0.min(b.0) - r, a.1.min(b.1) - r);
        let size = ((a.0 - b.0).abs() + 2.0 * r, (a.1 - b.1).abs() + 2.0 * r);
        p.fill((x, y, size.0, size.1), line(a, b, ra, rb), c);
    };
    let (top, here) = (w * m.peak, w * m.peak * to);
    let ridge = |x: f32| (x, m.at(x, w) - 2.0);
    for (wide, c) in [(5.4 * k, alpha(g.halo, 0.8)), (2.8 * k, g.red)] {
        let mut x = 0.0;
        while x < here {
            limb(p, ridge(x), ridge((x + 4.0).min(here)), wide / 1.6, wide / 1.6, c);
            x += 4.0;
        }
    }
    let (mut x, mut last) = (here + 10.0 * k, ridge(here));
    while x < top {
        let at = ridge(x);
        if (at.0 - last.0).hypot(at.1 - last.1) >= 13.0 * k {
            p.fill((at.0 - 4.0, at.1 - 4.0, 8.0, 8.0), disc(at.0, at.1, 1.8 * k), g.track);
            last = at;
        }
        x += 1.0;
    }
    // The flag.
    let (fx, fy) = ridge(top);
    limb(p, (fx, fy + 2.0), (fx, fy - 60.0 * k), 1.6 * k, 1.3 * k, g.cloth);
    p.fill(
        (fx, fy - 66.0 * k, 54.0 * k, 40.0 * k),
        move |x: f32, y: f32| {
            let u = ((x - fx) / (47.0 * k)).clamp(0.0, 1.0);
            let up = fy - (59.0 - 4.0 * (u * 5.4).sin() * u - 2.0 * u * u) * k;
            let tall = (27.0 - 3.0 * u) * k;
            let mid = (y - up - tall / 2.0).abs() / (tall / 2.0);
            (up - y).max(y - up - tall).max(fx + k - x).max(x - fx - (47.0 - 9.0 * (1.0 - mid)) * k)
        },
        g.red,
    );
    // Who climbs.
    let (ox, oy) = ridge(here);
    let lean = ((m.at(here - 8.0, w) - m.at(here + 8.0, w)) / 16.0).clamp(-0.7, 1.0);
    let v = move |x: f32, y: f32| (ox + x * k, oy + y * k);
    let hip = (-0.5 + lean * 3.0, -21.5);
    let neck = (hip.0 + 4.6 + lean * 4.0, hip.1 - 16.5);
    for (fore, c) in [(-7.5f32, mix(g.cloth, Color::BLACK, 0.2)), (7.5, g.cloth)] {
        let foot = (fore, -fore * lean * 1.1 - 1.4);
        let knee = ((hip.0 + foot.0) / 2.0 + 3.4, (hip.1 + foot.1) / 2.0 - 1.0);
        limb(p, v(hip.0, hip.1), v(knee.0, knee.1), 3.0 * k, 2.5 * k, c);
        limb(p, v(knee.0, knee.1), v(foot.0, foot.1), 2.4 * k, 1.9 * k, c);
        limb(
            p,
            v(foot.0 - 0.8, foot.1),
            v(foot.0 + 3.0, foot.1 - 0.4 - lean * 2.0),
            1.9 * k,
            1.5 * k,
            c,
        );
    }
    limb(p, v(hip.0 - 5.6, hip.1 - 4.0), v(neck.0 - 7.2, neck.1 + 1.0), 4.4 * k, 3.8 * k, g.warm);
    limb(p, v(hip.0 + 0.4, hip.1 - 1.4), v(neck.0, neck.1), 5.4 * k, 4.6 * k, g.red);
    let hand = (neck.0 + 11.5, neck.1 + 6.6 - lean * 3.0);
    let elbow = (neck.0 + 4.4, neck.1 + 8.0);
    let tip = (hand.0 + 1.5, -(hand.0 + 1.5) * lean * 1.1);
    limb(p, v(hand.0 + 0.6, hand.1 - 4.0), v(tip.0, tip.1), 0.8 * k, 0.6 * k, g.cloth);
    let sleeve = mix(g.red, Color::BLACK, 0.16);
    limb(p, v(neck.0 + 0.4, neck.1 + 2.6), v(elbow.0, elbow.1), 2.5 * k, 2.2 * k, sleeve);
    limb(p, v(elbow.0, elbow.1), v(hand.0, hand.1), 2.2 * k, 1.7 * k, sleeve);
    let (hx, hy) = v(neck.0 + 3.0, neck.1 - 8.6);
    let around = (hx - 7.0 * k, hy - 7.0 * k, 14.0 * k, 14.0 * k);
    p.fill(around, disc(hx, hy, 4.8 * k), g.cloth);
    p.fill(
        around,
        move |x: f32, y: f32| ((x - hx).hypot(y - hy + 0.6 * k) - 5.7 * k).max(y - hy + 0.4 * k),
        g.warm,
    );
}
/// The words stand in the sky, and the song has climbed most of the way below them.
fn summit(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    let tall = h > 1500.0;
    let (high, foot) = if tall { (h * 0.68, h * 0.89) } else { (h * 0.665, h * 0.92) };
    let m = mountain(p, s, high, foot, 0.0);
    let n = if tall { 330.0 } else { (h * 0.2).min(250.0) };
    let top = if tall { 150.0 } else { M * 0.8 };
    let at = (M, top, n, n);
    p.plate((M + 6.0, top + 12.0, n, n), 4.0, alpha(Color::BLACK, 0.2));
    p.cover(s, at, boxed(at, 3.0), 0);
    let left = M + n + 38.0;
    let room = w - M - left;
    let (title, _) = p.fit(&s.title, face::PEAK, (room, n * 0.6), 66.0, 1.04, Side::Left);
    let by = p.one(&s.artists, face::TRAIL, 34.0, room, Side::Left);
    let own = p.one("Duskytunes", face::PEAK, 29.0, room, Side::Left);
    p.put(&own, left, top - 2.0, s.ink);
    p.put(&title, left, top + n - by.tall - title.tall - 10.0, s.ink);
    p.put(&by, left, top + n - by.tall - 2.0, s.ink);
    let under = top + n + if tall { 90.0 } else { 34.0 };
    // The flag stays clear.
    let k = if tall { 2.0 } else { 1.5 };
    let end = high - 66.0 * k - 14.0;
    let most = if tall { 150.0 } else { 104.0 };
    let (b, _) = p.fit(&words(s), face::PEAK, (w - 2.0 * M, end - under), most, 1.06, Side::Left);
    p.put(&b, M, under + (end - under - b.tall).max(0.0) / 2.0, s.ink);
    climbs(p, s, m, 0.72, k);
}

/// Lacquer with a band of light, down to the felt and the keys of a piano. Returns where they begin.
pub fn lacquered(p: &mut Print<'_>, s: &Spec, deep: f32) -> f32 {
    let g = face::grand(s.paper, s.ink, s.accent);
    let (w, h) = (p.w, p.h);
    let high = h - deep;
    let much = if g.night { 0.17 } else { 0.8 };
    p.all(|x, y| {
        let u = x / w;
        let e = h * 0.4 + 150.0 * (u * 3.7 - 0.7).sin() + 52.0 * (u * 9.4).sin();
        let d = y - e;
        let band = (-((d + 30.0) / 58.0).powi(2)).exp() * (0.35 + 0.65 * u);
        let second = (-((d - 260.0) / 120.0).powi(2)).exp() * (1.0 - u) * 0.4;
        let sheen = (d / 280.0).clamp(0.0, 1.0) * 0.16;
        let c = mix(s.paper, g.gloss, (band + 0.5 * second + sheen) * much);
        let c = mix(c, g.brass, (band + second) * 0.1);
        let grain = (chance(x as i32, y as i32) - 0.5) * 0.012;
        (mix(c, if grain > 0.0 { Color::WHITE } else { Color::BLACK }, grain.abs()), 1.0)
    });
    // The line of the song, the felt, and the keys.
    let felt = 15.0;
    p.rect((0.0, high, w, felt), g.felt);
    p.rect((0.0, high, w, 3.0), mix(g.felt, Color::BLACK, 0.35));
    let top = high + felt;
    let n = (w / (deep * 0.36)).round().max(10.0);
    let one = w / n;
    let pressed = |i: usize| matches!(i % 11, 2 | 6 | 9);
    for i in 0..n as usize {
        let x = i as f32 * one;
        let drop = if pressed(i) { 7.0 } else { 0.0 };
        p.rect((x, top, one, deep), Color::BLACK);
        for y in (top + drop) as i32..h as i32 {
            let v = (y as f32 - top) / deep;
            let mut c = mix(g.ivory, Color::BLACK, 0.16 * (-v * 7.0).exp());
            if pressed(i) {
                c = mix(c, g.brass, 0.85 * v.min(1.0));
            }
            p.rect((x + 1.5, y as f32, one - 3.0, 1.0), c);
        }
        p.rect((x + 2.0, top + drop, 2.0, deep), alpha(Color::WHITE, 0.7));
    }
    for i in 0..n as usize {
        if matches!(i % 7, 1 | 4) || i + 1 >= n as usize {
            continue;
        }
        let (x, half, long) = ((i + 1) as f32 * one, one * 0.31, deep * 0.6);
        p.plate(
            (x - half + 6.0, top - 8.0, 2.0 * half, long + 14.0),
            6.0,
            alpha(Color::BLACK, 0.3),
        );
        p.plate((x - half, top - 8.0, 2.0 * half, long + 8.0), 6.0, g.ebony);
        let inner = (x - half * 0.68, top - 8.0, half * 1.36, long - half * 0.9 + 8.0);
        p.plate(inner, 4.0, mix(g.ebony, Color::WHITE, 0.13));
        p.rect((x - half, top - 8.0, 2.0, long), alpha(Color::WHITE, 0.22));
    }
    for i in 0..18 {
        let a = 0.3 * (1.0 - i as f32 / 18.0).powi(2);
        p.rect((0.0, top + i as f32, w, 1.0), alpha(Color::BLACK, a));
    }
    // What was above the keys is covered again.
    p.rect((0.0, high, w, felt), g.felt);
    p.rect((0.0, high, w, 3.0), mix(g.felt, Color::BLACK, 0.35));
    high
}
/// Up to `to` the line is brass, and there its round knob is.
fn brass_line(p: &mut Print<'_>, s: &Spec, y: f32, to: f32) {
    let g = face::grand(s.paper, s.ink, s.accent);
    p.rect((M, y - 2.0, p.w - 2.0 * M, 4.0), g.track);
    p.rect((M, y - 3.0, to - M, 6.0), g.brass);
    p.rect((M, y - 3.0, to - M, 2.0), mix(g.brass, Color::WHITE, 0.4));
    p.fill((to - 16.0, y - 14.0, 34.0, 34.0), disc(to, y + 3.0, 14.0), alpha(Color::BLACK, 0.3));
    p.fill((to - 16.0, y - 16.0, 34.0, 34.0), disc(to, y, 13.0), g.brass);
    p.fill(
        (to - 16.0, y - 16.0, 34.0, 34.0),
        disc(to - 3.0, y - 4.0, 5.0),
        mix(g.brass, Color::WHITE, 0.6),
    );
}
/// The words stand above the keys of a piano, with the cover on the music stand.
fn piano(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    let g = face::grand(s.paper, s.ink, s.accent);
    let tall = h > 1500.0;
    let deep = if tall { 400.0 } else { 236.0 };
    let high = lacquered(p, s, deep);
    brass_line(p, s, high - 30.0, M + (w - 2.0 * M) * 0.62);
    let n = if tall { 520.0 } else { (h * 0.32).min(400.0) };
    let top = if tall { 150.0 } else { M * 0.8 };
    // Its mirror image fades below the ledge.
    let r = (M + 22.0, top, n, n);
    let thick = 16.0;
    p.cover(s, r, boxed(r, 3.0), 0);
    let see = if g.night { 0.34 } else { 0.28 };
    let deep_ = (n * 0.22) as i32;
    for j in 0..deep_ {
        let k = 1.0 - j as f32 / deep_ as f32;
        for x in r.0 as i32..(r.0 + n) as i32 {
            let from = p.img.get_pixel(x as u32, (top + n) as u32 - 1 - j as u32).0;
            let c = Color::from_rgb8(from[0], from[1], from[2]);
            blend(&mut p.img, x, (top + n + thick) as i32 + j, c, see * k * k);
        }
    }
    let wood = mix(g.wood, if g.night { Color::WHITE } else { Color::BLACK }, 0.07);
    p.plate((M, top + n + 8.0, n + 44.0, thick), 4.0, alpha(Color::BLACK, 0.35));
    p.plate((M, top + n, n + 44.0, thick), 4.0, wood);
    p.rect((M + 3.0, top + n, n + 38.0, 2.0), alpha(Color::WHITE, 0.5));
    for x in [r.0 + n * 0.14, r.0 + n * 0.86] {
        p.plate((x - 7.0, top + n - 9.0, 14.0, 17.0), 4.0, g.brass);
    }
    let left = M + n + 44.0 + 40.0;
    let room = w - M - left;
    let (title, _) = p.fit(&s.title, face::GRAND, (room, n * 0.52), 74.0, 1.1, Side::Left);
    let by = p.one(&s.artists, face::SCORE, 36.0, room, Side::Left);
    let own = p.one("Duskytunes", face::GRAND, 33.0, room, Side::Left);
    p.put(&own, left, top - 4.0, s.accent);
    p.put(&title, left, top + n - by.tall - title.tall - 14.0, s.ink);
    p.put(&by, left, top + n - by.tall - 2.0, mix(s.ink, s.paper, 0.2));
    let under = top + n * 1.22 + thick + if tall { 60.0 } else { 18.0 };
    let foot = high - if tall { 110.0 } else { 74.0 };
    let long = w - 2.0 * M;
    let most = if tall { 160.0 } else { 108.0 };
    let (b, _) = p.fit(&words(s), face::GRAND, (long, foot - under), most, 1.14, Side::Left);
    p.put(&b, M, under + (foot - under - b.tall).max(0.0) / 2.0, s.ink);
}

/// A wall in the light of three lamps, with a board and a floor below it. Gives the height of the wall.
pub fn museum(p: &mut Print<'_>, s: &Spec, deep: f32, lamps: [f32; 3]) -> f32 {
    let g = face::hall(s.paper, s.ink, s.accent);
    let (w, h) = (p.w, p.h);
    let high = h - deep;
    let board = if deep > 0.0 { 20.0 } else { 0.0 };
    let (dark, much) = if s.light { (0.06, 0.62) } else { (0.0, 0.24) };
    p.all(|x, y| {
        let grain = (chance(x as i32, y as i32) - 0.5) * 0.02;
        if y < high {
            let lit: f32 = lamps
                .iter()
                .map(|l| {
                    let d = (x - l * w) / (w * 0.13 + y * 0.2);
                    let t = (1.0 - ((y - high * 0.36) / (high * 0.86)).abs()).max(0.0);
                    (-d * d * 1.3).exp() * t
                })
                .sum();
            let wall = mix(s.paper, Color::BLACK, dark + grain.max(0.0));
            return (mix(wall, g.light, (lit * much).min(0.8)), 1.0);
        }
        if y < high + board {
            let edge = if y < high + 2.0 || y > high + board - 3.0 { 0.18 } else { 0.0 };
            return (mix(g.board, Color::BLACK, edge), 1.0);
        }
        // Boards that get larger on their way to us.
        let v = (y - high - board) / (deep - board).max(1.0);
        let z = 1.0 / (v * 0.9 + 0.3);
        let row = (z * 5.0).floor();
        let along = (x - w / 2.0) * z / (w * 0.13) + chance(row as i32, 3) * 7.0;
        let tone = chance(along.floor() as i32, row as i32);
        let f = along - along.floor();
        let gap = f32::from((z * 5.0).fract() < 0.05 || f < 0.02);
        (mix(g.floor, Color::BLACK, 0.05 + 0.2 * tone + 0.14 * gap + 0.1 * (1.0 - v)), 1.0)
    });
    high
}
/// The cover in its frame, with paper around it and a shadow on the wall.
fn hung(p: &mut Print<'_>, s: &Spec, (x, y, n): (f32, f32, f32)) {
    let g = face::hall(s.paper, s.ink, s.accent);
    let (thick, mat) = (n * 0.026, n * 0.092);
    for i in 0..9 {
        let k = i as f32 * n * 0.007;
        p.plate(
            (x + 8.0 - k, y + n * 0.05 - k * 0.6, n - 16.0 + 2.0 * k, n + 1.6 * k),
            6.0 + k,
            alpha(Color::BLACK, 0.035),
        );
    }
    p.rect((x, y, n, n), g.frame);
    p.rect((x, y, n, 2.0), mix(g.frame, Color::WHITE, 0.2));
    let inside = (x + thick, y + thick, n - 2.0 * thick, n - 2.0 * thick);
    p.rect(inside, g.mat);
    for i in 0..5 {
        let a = 0.09 - 0.018 * i as f32;
        p.rect((inside.0, inside.1 + 3.0 * i as f32, inside.2, 3.0), alpha(Color::BLACK, a));
    }
    let m = thick + mat;
    let at = (x + m, y + m, n - 2.0 * m, n - 2.0 * m);
    p.cover(s, at, boxed(at, 0.0), 0);
}
/// Somebody with a scarf who looks at the pictures. `y`: where the feet are.
fn visitor(p: &mut Print<'_>, (x, y, tall): (f32, f32, f32), coat: Color, scarf: Color) {
    let k = 100.0 / tall;
    let reach = |px: f32, py: f32, (ax, ay): (f32, f32), (bx, by): (f32, f32)| {
        let (ex, ey) = (bx - ax, by - ay);
        let t = (((px - ax) * ex + (py - ay) * ey) / (ex * ex + ey * ey)).clamp(0.0, 1.0);
        (px - ax - ex * t).hypot(py - ay - ey * t)
    };
    let all = (x - tall * 0.3, y - tall * 1.05, tall * 0.6, tall * 1.1);
    let body = |px: f32, py: f32| {
        let (u, v) = ((px - x) * k, (py - y) * k);
        let head = ((u - 1.8) * 1.12).hypot((v + 95.0) * 0.94) - 6.1;
        let wide = 6.6 + 4.2 * ((v + 80.0) / 49.0).clamp(0.0, 1.0);
        let coat = (u.abs() - wide).max((v + 55.5).abs() - 26.0);
        let legs = (reach(u, v, (0.0, -47.0), (9.0, -3.0)) - 3.4)
            .min(reach(u, v, (0.0, -47.0), (-9.0, -3.0)) - 3.4)
            .min(reach(u, v, (9.0, -2.0), (15.0, -1.4)) - 2.0)
            .min(reach(u, v, (-9.0, -2.0), (-3.0, -1.4)) - 2.0);
        let arm = reach(u, v, (0.0, -76.0), (-8.0, -46.0)) - 3.4;
        head.min(coat).min(legs).min(arm) / k
    };
    p.fill(all, body, coat);
    let wool = |px: f32, py: f32| {
        let (u, v) = ((px - x) * k, (py - y) * k);
        let round = reach(u, v, (-4.6, -83.2), (5.6, -82.0)) - 2.9;
        round.min(reach(u, v, (-4.6, -82.6), (-14.0, -73.0)) - 2.3) / k
    };
    p.fill(all, wool, scarf);
}
/// The cover on a wall, the line of the song on the wall below it, and somebody who walks past.
fn gallery(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    let tall = h > 1500.0;
    let deep = if tall { 210.0 } else { 118.0 };
    let high = museum(p, s, deep, [0.2, 0.55, 0.96]);
    let g = face::hall(s.paper, s.ink, s.accent);
    let n = if tall { 560.0 } else { (h * 0.36).min(440.0) };
    let top = if tall { 150.0 } else { M * 0.8 };
    hung(p, s, (M, top, n));
    // The little card beside it.
    let x = M + n + 40.0;
    let room = w - M - x;
    let dark = face::on(g.mat);
    let title = p.one(&s.title, face::LABEL_BOLD, 28.0, room - 44.0, Side::Left);
    let by = p.one(&s.artists, face::LABEL, 27.0, room - 44.0, Side::Left);
    let own = p.one("Duskytunes", face::LABEL, 25.0, room - 44.0, Side::Left);
    let card = title.tall + by.tall + own.tall + 40.0;
    let y = top + n - card;
    p.plate((x + 2.0, y + 6.0, room - 4.0, card), 4.0, alpha(Color::BLACK, 0.14));
    p.rect((x, y, room, card), g.mat);
    p.put(&title, x + 22.0, y + 18.0, dark);
    p.put(&by, x + 22.0, y + 20.0 + title.tall, dark);
    p.put(&own, x + 22.0, y + 22.0 + title.tall + by.tall, mix(dark, g.mat, 0.36));
    let under = top + n + if tall { 90.0 } else { 44.0 };
    let foot = high - if tall { 200.0 } else { 40.0 };
    let long = w - 2.0 * M;
    let most = if tall { 168.0 } else { 116.0 };
    let (b, _) = p.fit(&words(s), face::WALL, (long, foot - under), most, 1.02, Side::Left);
    p.put(&b, M, under + (foot - under - b.tall).max(0.0) * 0.4, s.ink);
    let to = M + long * if tall { 0.64 } else { 0.8 };
    p.rect((M, high + 8.0, to - M, 5.0), s.accent);
    let size = if tall { 230.0 } else { 104.0 };
    visitor(p, (to, high + 20.0 + deep * 0.22, size), g_coat(s), s.accent);
}
fn g_coat(s: &Spec) -> Color {
    if s.light {
        mix(s.ink, Color::BLACK, 0.1)
    } else {
        // Lit by the lamps, as in the window.
        mix(s.paper, s.ink, 0.66)
    }
}

/// Metal in any shape, as in `scenes/mercury.wgsl`. `round`: how far from its edge it is bent.
fn poured(
    p: &mut Print<'_>,
    (x, y, w, h): Rect,
    round: f32,
    accent: Color,
    d: impl Fn(f32, f32) -> f32,
) {
    let [dark, bright] = face::metal(accent);
    for j in 0..h as i32 {
        for i in 0..w as i32 {
            let (px, py) = (x + i as f32 + 0.5, y + j as f32 + 0.5);
            let far = d(px, py);
            if far >= 0.5 {
                continue;
            }
            let (gx, gy) = (d(px + 1.0, py) - far, d(px, py + 1.0) - far);
            let l = gx.hypot(gy).max(0.001);
            let u = (1.0 + far / round).clamp(0.0, 1.0);
            let (nx, ny, nz) = (gx / l * u, gy / l * u, (1.0 - u * u).max(0.0).sqrt());
            let (rx, ry) = (2.0 * nz * nx, 2.0 * nz * ny);
            let waves = 0.07 * (px * 0.008 + py * 0.011 + nx * 2.5).sin()
                + 0.05 * (px * 0.02 - py * 0.014 + ny * 2.0).sin();
            let q = ry + 0.22 * rx + waves;
            let step = |a: f32, b: f32| {
                let t = ((q - a) / (b - a)).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            };
            let v = match q {
                q if q < -0.55 => 0.97 - 0.25 * (q + 1.0).powi(2),
                q if q < -0.02 => 0.74 + 0.26 * ((-0.02 - q) / 0.53).powf(0.6),
                q if q < 0.16 => 0.74 - 0.62 * step(-0.02, 0.05) + 0.25 * q.max(0.0),
                q if q < 0.6 => 0.17 + 0.8 * ((q - 0.16) / 0.44).powf(1.3),
                q => 0.97 - 0.7 * (q - 0.6),
            };
            let v = v + 0.9 * (nz * 0.66 - nx * 0.42 - ny * 0.62).max(0.0).powi(46);
            let oil = 0.05 * (q * 7.0 + rx * 3.0).sin();
            let c = |a: f32, b: f32, k: f32| a + (b - a) * k.clamp(0.0, 1.0);
            let ink = Color::from_rgb(
                c(dark.r, bright.r, v + 0.7 * oil),
                c(dark.g, bright.g, v + 0.1 * oil + 0.006),
                c(dark.b, bright.b, v - oil + 0.03),
            );
            blend(&mut p.img, px as i32, py as i32, ink, (0.5 - far).clamp(0.0, 1.0));
        }
    }
}
fn melt(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}
/// A line of metal with its head at `at` (0 to 1), and drops behind it.
pub fn stream(p: &mut Print<'_>, (x, y, w): (f32, f32, f32), at: f32, accent: Color) {
    let head = x + w * at;
    let shape = move |px: f32, py: f32| {
        let near = px.clamp(x, head);
        let line = (px - near).hypot(py - y) - 4.6 - 1.2 * (near * 0.024).sin();
        let mut d = melt(line, ((px - head) * 0.9).hypot(py - y) - 15.0, 30.0);
        let i = ((px - x) / 30.0).round();
        let m = x + i * 30.0;
        if m > head + 26.0 && m <= x + w {
            d = d.min((px - m).hypot(py - y) - (6.4 - 3.8 * (m - x) / w));
        }
        d
    };
    poured(p, (x - 20.0, y - 22.0, w + 40.0, 44.0), 11.0, accent, shape);
}
/// The cover with metal running around it.
fn ringed(p: &mut Print<'_>, s: &Spec, (cx, cy, c): (f32, f32, f32)) {
    p.cover(s, (cx - c, cy - c, 2.0 * c, 2.0 * c), disc(cx, cy, c), 0);
    let shape = move |px: f32, py: f32| {
        let (vx, vy) = (px - cx, py - cy);
        let a = vy.atan2(vx);
        let w = 0.45 * (a + 1.1).sin() + 0.35 * (a * 2.0 - 0.7).sin() + 0.2 * (a * 3.0 + 2.0).sin();
        let w = 0.5 + 0.5 * w;
        let th = c * (0.1 + 0.2 * w * w);
        let mut d = (vx.hypot(vy) - (c * 1.05 + th * 0.55)).abs() - th;
        for i in 0..4 {
            let n = i as f32;
            let (sin, cos) = (n * 1.62 + 0.5).sin_cos();
            let far = c * (1.52 + 0.12 * (n * 2.1).sin());
            let r = c * (0.06 + 0.02 * n);
            d = melt(d, (vx - cos * far).hypot(vy - sin * far) - r, c * 0.24);
        }
        d
    };
    let far = c * 1.75;
    poured(p, (cx - far, cy - far, 2.0 * far, 2.0 * far), c * 0.13, s.accent, shape);
}
/// A cover in liquid metal, and the words below it.
fn mercury(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    let tall = h > 1500.0;
    let c = if tall { 250.0 } else { h * 0.145 };
    let high = if tall { 560.0 } else { h * 0.262 };
    ringed(p, s, (w - M - c * 1.5, high, c));
    let foot = h - M - 84.0;
    let long = w - 2.0 * M;
    stream(p, (M, foot - 34.0, long), 0.42, s.accent);
    let own = p.one("Duskytunes", face::CHROME_LIGHT, 26.0, 240.0, Side::Right);
    p.put(&own, w - M - 240.0, foot + 42.0, mix(s.ink, s.paper, 0.35));
    let title = p.one(&s.title, face::CHROME_LIGHT, 38.0, long - 270.0, Side::Left);
    p.put(&title, M, foot, s.ink);
    let by = p.one(&s.artists, face::SHADE, 28.0, long - 270.0, Side::Left);
    p.put(&by, M, foot + 50.0, mix(s.ink, s.paper, 0.35));
    let top = high + c * 1.75;
    let room = (long, foot - 90.0 - top);
    let most = if tall { 124.0 } else { 96.0 };
    let (b, _) = p.fit(&words(s), face::CHROME, room, most, 1.04, Side::Left);
    p.put(&b, M, top + (room.1 - b.tall).max(0.0), s.ink);
}

/// Paper with squares, and the double edge of a drawing. Gives the room inside it.
pub fn squared(p: &mut Print<'_>, s: &Spec) -> Rect {
    let (w, h) = (p.w, p.h);
    let line = alpha(s.ink, if s.light { 0.11 } else { 0.13 });
    let near = |v: f32, cell: f32| ((v / cell + 0.5).rem_euclid(1.0) - 0.5).abs() * cell;
    p.all(|x, y| {
        let fine = near(x - w / 2.0, 27.0).min(near(y - h / 2.0, 27.0)) < 0.7;
        let wide = near(x - w / 2.0, 135.0).min(near(y - h / 2.0, 135.0)) < 1.2;
        (s.ink, line.a * if wide { 1.5 } else { 0.62 * f32::from(fine) })
    });
    let edge = |p: &mut Print<'_>, m: f32, thick: f32, c: Color| {
        let d = boxed((m, m, w - 2.0 * m, h - 2.0 * m), 0.0);
        p.fill((0.0, 0.0, w, h), move |x, y| d(x, y).abs() - thick / 2.0, c);
    };
    edge(p, 40.0, 4.0, s.ink);
    edge(p, 54.0, 1.6, alpha(s.ink, 0.7));
    // The marks in the middle of every side.
    for (x, y, a, b) in [
        (w / 2.0, 47.0, 1.5, 22.0),
        (w / 2.0, h - 47.0, 1.5, 22.0),
        (47.0, h / 2.0, 22.0, 1.5),
        (w - 47.0, h / 2.0, 22.0, 1.5),
    ] {
        p.rect((x - a, y - b, 2.0 * a, 2.0 * b), s.ink);
    }
    (54.0, 54.0, w - 108.0, h - 108.0)
}
/// A measure from `x` to `x + long`, or down from `y`, with its word in the middle.
fn measured(p: &mut Print<'_>, s: &Spec, (x, y, long): (f32, f32, f32), down: bool, word: &str) {
    let t = p.one(word, face::PLAN, 26.0, 300.0, Side::Left);
    let half = if down {
        24.0
    } else {
        p.set(word, face::PLAN, 26.0, 1.2, 1e4, Side::Left).1 / 2.0 + 14.0
    };
    let shape = move |px: f32, py: f32| {
        let (a, b) = if down { (py - y, px - x) } else { (px - x, py - y) };
        let far = (a - long / 2.0).abs();
        let line = (b.abs() - 1.1).max(half - far).max(far - long / 2.0);
        let tip = long / 2.0 - far;
        let head = (b.abs() - tip * 0.3).max(tip - 22.0).max(-tip);
        let stop = ((far - long / 2.0).abs() - 1.1).max(b.abs() - 13.0);
        line.min(head).min(stop)
    };
    let area = if down {
        (x - 16.0, y - 4.0, 32.0, long + 8.0)
    } else {
        (x - 4.0, y - 16.0, long + 8.0, 32.0)
    };
    p.fill(area, shape, s.ink);
    let (cx, cy) = if down { (x, y + long / 2.0) } else { (x + long / 2.0, y) };
    let wide = p.set(word, face::PLAN, 26.0, 1.2, 1e4, Side::Left).1;
    p.put(&t, cx - wide / 2.0, cy - t.tall / 2.0, s.ink);
}
/// The cover with its frame and measures, and the record behind it, half pulled out.
fn drawing(p: &mut Print<'_>, s: &Spec) {
    let (x, y, w, h) = squared(p, s);
    let tall = p.h > 1500.0;
    let (cx, cy) = (x + 46.0, y + 46.0);
    let block = 132.0;
    let top = y + h - block;
    let most = if tall { 112.0 } else { 80.0 };
    // A few words leave more room for the cover, but the record beside it has to fit too.
    let room = |px: f32| {
        let from = cy + px + 88.0;
        (from, (w - 92.0, top - 34.0 - from))
    };
    let (mut px, mut said) = (0.0, None);
    for size in [570.0f32, 510.0, 440.0, 366.0] {
        let (from, room) = room(size);
        if room.1 < 90.0 {
            continue;
        }
        let (b, em) = p.fit(&words(s), face::PLAN_BOLD, room, most, 1.16, Side::Left);
        let fine = em >= most * 0.8;
        (px, said) = (size, Some((b, from, room.1)));
        if fine {
            break;
        }
    }
    let at = (cx, cy, px, px);
    // The record, drawn in rings.
    let (mx, my, r) = (cx + px, cy + px / 2.0, px * 0.475);
    let right = move |x: f32| cx + px + 3.0 - x;
    for (k, thick, a) in [
        (1.0, 3.0, 1.0),
        (0.93, 1.2, 0.6),
        (0.84, 1.2, 0.6),
        (0.75, 1.2, 0.6),
        (0.66, 1.2, 0.6),
        (0.57, 1.2, 0.6),
        (0.36, 3.0, 1.0),
        (0.05, 3.0, 1.0),
    ] {
        let ring = move |x: f32, y: f32| {
            (((x - mx).hypot(y - my) - r * k).abs() - thick / 2.0).max(right(x))
        };
        p.fill((mx, my - r - 4.0, r + 6.0, 2.0 * r + 8.0), ring, alpha(s.ink, a));
    }
    let dash = |v: f32| {
        let t = v.rem_euclid(44.0);
        t < 26.0 || (32.0..38.0).contains(&t)
    };
    let long = r + 34.0;
    let axis =
        move |x: f32, y: f32| if dash(x) { ((y - my).abs() - 0.8).max(right(x)) } else { 9.0 };
    p.fill((mx, my - 3.0, long, 6.0), axis, alpha(s.ink, 0.8));
    p.cover(s, at, boxed(at, 0.0), 0);
    let line = boxed((cx - 9.0, cy - 9.0, px + 18.0, px + 18.0), 0.0);
    let all = (cx - 14.0, cy - 14.0, px + 28.0, px + 28.0);
    p.fill(all, move |x, y| line(x, y).abs() - 1.6, s.ink);
    measured(p, s, (cx, cy + px + 44.0, px), false, "12 in");
    // What belongs to the song stands in the block at the lower edge.
    p.rect((x, top, w, 3.0), s.ink);
    let part = (w * 0.3).round();
    p.rect((x + w - part, top, 3.0, block), s.ink);
    let title = p.one(&s.title, face::PLAN_BOLD, 40.0, w - part - 60.0, Side::Left);
    p.put(&title, x + 30.0, top + 20.0, s.ink);
    let by = p.one(&s.artists, face::PLAN, 28.0, w - part - 60.0, Side::Left);
    p.put(&by, x + 30.0, top + 74.0, mix(s.ink, s.paper, 0.24));
    let own = p.one("Duskytunes", face::PLAN, 28.0, part - 40.0, Side::Left);
    p.put(&own, x + w - part + 28.0, top + 22.0, s.ink);
    let n = s.lines.len();
    let what = format!("{n} line{}", if n == 1 { "" } else { "s" });
    let what = p.one(&what, face::PLAN, 28.0, part - 40.0, Side::Left);
    p.put(&what, x + w - part + 28.0, top + 74.0, mix(s.ink, s.paper, 0.24));
    if let Some((b, from, high)) = said {
        p.put(&b, cx, from + (high - b.tall).max(0.0) / 2.0, s.accent);
    }
}

/// One of the four suits, as far from its edge as in the shader. `r`: half its height.
fn suit(x: f32, y: f32, n: usize, r: f32) -> f32 {
    let (x, y) = (x.abs() / r, y / r);
    let lobes = |x: f32, y: f32| {
        if x + y > 1.0 {
            return (x - 0.25).hypot(y - 0.75) - 0.35355;
        }
        let k = 0.5 * (x + y).max(0.0);
        let d = x.hypot(y - 1.0).min((x - k).hypot(y - k));
        if x > y {
            d
        } else {
            -d
        }
    };
    if n == 3 {
        let (a, b) = (x / 0.74, y.abs());
        return (a + b - 1.0 + 0.62 * a * b) * 0.56 * r;
    }
    if n == 1 {
        return lobes(x * 0.57, (0.96 - y) * 0.57) / 0.57 * r;
    }
    let t = ((y - 0.2) / 0.78).clamp(0.0, 1.0);
    let foot = ((x - 0.055 - 0.36 * t * t * t) * 0.8).max(y - 0.97).max(0.1 - y);
    if n == 0 {
        return (lobes(x * 0.71, (y + 0.98) * 0.71) / 0.71).min(foot) * r;
    }
    let balls = (x.hypot(y + 0.5) - 0.46).min((x - 0.5).hypot(y - 0.18) - 0.46);
    balls.min(x.hypot(y) - 0.2).min(foot) * r
}
/// What a card is printed with: paper, its two colours, the back and the lines on it.
fn deck(s: &Spec) -> [Color; 5] {
    let paper = if s.light { Color::WHITE } else { mix(s.ink, Color::WHITE, 0.32) };
    let black = mix(if s.light { s.ink } else { s.paper }, Color::BLACK, 0.5);
    let rich = super::faces::cards::rich;
    [paper, black, rich(s.accent, 5.2), rich(s.accent, 7.4), alpha(paper, 0.8)]
}
/// A large card on the cloth, with its rank and suit in two corners. Gives the room in its frame.
pub fn card_on_cloth(p: &mut Print<'_>, s: &Spec, rank: &str, n: usize) -> Rect {
    let (w, h) = (p.w, p.h);
    let [paper, black, red, back, lines] = deck(s);
    let dark = mix(s.paper, Color::BLACK, if s.light { 0.05 } else { 0.3 });
    p.all(|x, y| {
        (dark, (((x - w * 0.6) / w).hypot((y - h * 0.3) / h) * 1.1 - 0.1).clamp(0.0, 1.0))
    });
    let m = 42.0;
    let at = (m, m, w - 2.0 * m, h - 2.0 * m);
    let round = 34.0;
    // The back of the next one looks out behind it.
    let (sin, cos) = 0.035f32.sin_cos();
    let turned = move |x: f32, y: f32| {
        let (dx, dy) = (x - w / 2.0, y - h / 2.0);
        (w / 2.0 + dx * cos - dy * sin, h / 2.0 + dy * cos + dx * sin)
    };
    let whole = (0.0, 0.0, w, h);
    let below = boxed(at, round);
    p.fill(
        whole,
        |x, y| {
            let q = turned(x, y - 10.0);
            below(q.0, q.1) / 18.0
        },
        alpha(Color::BLACK, 0.4),
    );
    p.fill(
        whole,
        |x, y| {
            let q = turned(x, y);
            below(q.0, q.1)
        },
        paper,
    );
    let inner = boxed((m + 16.0, m + 16.0, w - 2.0 * m - 32.0, h - 2.0 * m - 32.0), 20.0);
    p.fill(
        whole,
        |x, y| {
            let q = turned(x, y);
            inner(q.0, q.1)
        },
        back,
    );
    let cell = 46.0;
    let net = |x: f32, y: f32| {
        let q = turned(x, y);
        let near = |v: f32| ((v / cell).rem_euclid(1.0) - 0.5).abs() * cell * 0.707;
        (near(q.0 + q.1).min(near(q.0 - q.1)) - 1.0).max(inner(q.0, q.1) + 8.0)
    };
    p.fill(whole, net, lines);
    let top = boxed(at, round);
    p.fill(whole, |x, y| top(x, y - 12.0) / 26.0, alpha(Color::BLACK, 0.42));
    p.fill(whole, &top, paper);
    let ink = if n % 2 == 1 { red } else { black };
    let index = p.one(rank, face::CARD, 92.0, 160.0, Side::Middle);
    let (cx, y) = (m + 56.0, m + 24.0);
    p.put(&index, cx - 80.0, y, ink);
    let foot = y + index.tall + 34.0;
    p.fill(around(cx, foot, 40.0), |x, y| suit(x - cx, y - foot, n, 31.0), ink);
    // The other end is the same, turned around.
    let (iw, ih) = (98, (foot + 46.0 - m) as u32);
    for y in 0..ih {
        for x in 0..iw {
            let from = *p.img.get_pixel(m as u32 + 8 + x, m as u32 + 8 + y);
            let (tx, ty) = ((w - m) as u32 - 9 - x, (h - m) as u32 - 9 - y);
            p.img.put_pixel(tx, ty, from);
        }
    }
    // The frame leaves room for both corners.
    let (fx, fy) = (m + 110.0, m + 52.0);
    let frame = (fx, fy, w - 2.0 * fx, h - 2.0 * fy);
    let line = boxed(frame, 6.0);
    p.fill(whole, move |x, y| (line(x, y) + 1.2).abs() - 1.2, ink);
    frame
}
fn playing_card(p: &mut Print<'_>, s: &Spec) {
    let tall = p.h > 1500.0;
    let n = s.title.bytes().map(usize::from).sum::<usize>();
    let rank = ["A", "K", "Q", "J", "10", "9", "8", "7"][n / 4 % 8];
    let (x, y, w, h) = card_on_cloth(p, s, rank, n % 4);
    let [_, black, red, ..] = deck(s);
    let quiet = mix(black, Color::WHITE, 0.36);
    // The picture is as wide as the frame, or as high as there is room.
    let px = if tall { w } else { (h * 0.44).min(w) }.round();
    let at = (x + (w - px) / 2.0, y, px, px);
    p.cover(s, at, boxed(at, 0.0), 0);
    let ink = if n % 2 == 1 { red } else { black };
    if px < w - 4.0 {
        let line = boxed(at, 0.0);
        p.fill(at, move |x, y| (line(x, y) + 1.0).abs() - 1.0, ink);
    }
    let inside = w - 56.0;
    let title = p.one(&s.title, face::CARD, 46.0, inside, Side::Middle);
    let by = p.one(&s.artists, face::TABLE, 30.0, inside, Side::Middle);
    let foot = y + h - 26.0 - by.tall;
    p.put(&by, x + 28.0, foot, quiet);
    p.put(&title, x + 28.0, foot - title.tall - 2.0, black);
    let from = y + px + 24.0;
    let room = (inside, foot - title.tall - 44.0 - from);
    let most = if tall { 104.0 } else { 74.0 };
    let (b, _) = p.fit(&words(s), face::CARD, room, most, 1.12, Side::Middle);
    p.put(&b, x + 28.0, from + (room.1 - b.tall).max(0.0) / 2.0, ink);
}
/// A circuit in `at`: for every pixel how far it is from the middle of the road, and which part of
/// the lap that is.
struct Lap {
    at: Rect,
    wide: usize,
    near: Vec<(f32, f32)>,
}
impl Lap {
    fn of(song: &str, at: Rect, room: f32, half: f32) -> Lap {
        use crate::widgets::circuit::{Track, BOX};
        let track = Track::of(song);
        let unit = lap_unit(at, room);
        let from = ((at.2 - BOX.width * unit) / 2.0, (at.3 - BOX.height * unit) / 2.0);
        let (wide, high) = (at.2.ceil() as usize + 1, at.3.ceil() as usize + 1);
        let mut near = vec![(f32::MAX, 0.0); wide * high];
        const N: usize = 900;
        let place = |i: usize| {
            let p = track.at(i as f32 / N as f32).0;
            (from.0 + p.x * unit, from.1 + p.y * unit)
        };
        for i in 0..N {
            let ((ax, ay), (bx, by)) = (place(i), place(i + 1));
            let (ex, ey) = (bx - ax, by - ay);
            let span = |a: f32, b: f32, most: usize| {
                let from = (a.min(b) - half).max(0.0) as usize;
                from..((a.max(b) + half) as usize + 1).min(most)
            };
            for y in span(ay, by, high) {
                for x in span(ax, bx, wide) {
                    let (px, py) = (x as f32 + 0.5 - ax, y as f32 + 0.5 - ay);
                    let k = ((px * ex + py * ey) / (ex * ex + ey * ey).max(1e-6)).clamp(0.0, 1.0);
                    let far = (px - ex * k).hypot(py - ey * k);
                    let slot = &mut near[y * wide + x];
                    if far < slot.0 {
                        *slot = (far, (i as f32 + k) / N as f32);
                    }
                }
            }
        }
        Lap { at, wide, near }
    }
    fn far(&self, x: f32, y: f32) -> (f32, f32) {
        let (x, y) = (x - self.at.0.floor(), y - self.at.1.floor());
        if x < 0.0 || y < 0.0 || x as usize >= self.wide {
            return (f32::MAX, 0.0);
        }
        self.near.get(y as usize * self.wide + x as usize).copied().unwrap_or((f32::MAX, 0.0))
    }
}
/// How large the circuit is drawn, with `room` all around it.
fn lap_unit(at: Rect, room: f32) -> f32 {
    use crate::widgets::circuit::BOX;
    ((at.2 - 2.0 * room) / BOX.width).min((at.3 - 2.0 * room) / BOX.height)
}
/// The circuit of a song, driven as far as `done`.
fn circuit(p: &mut Print<'_>, s: &Spec, at: Rect, thick: f32, done: f32) {
    let half = thick / 2.0;
    // The road is wider than its middle line.
    let room = thick * 0.75;
    let lap = Lap::of(&s.title, at, room, thick * 1.6);
    let road = if s.light { mix(s.ink, s.paper, 0.1) } else { mix(s.paper, s.ink, 0.24) };
    let white = if s.light { Color::WHITE } else { s.ink };
    p.fill(
        at,
        |x, y| (lap.far(x, y - thick * 0.22).0 - half) / (thick * 0.5),
        alpha(Color::BLACK, 0.2),
    );
    p.fill(at, |x, y| lap.far(x, y).0 - half - thick * 0.1, white);
    p.fill(at, |x, y| lap.far(x, y).0 - half, road);
    p.fill(
        at,
        |x, y| {
            let (d, part) = lap.far(x, y);
            if part <= done {
                d - half
            } else {
                1.0
            }
        },
        s.accent,
    );
    // Where every lap ends.
    let cell = thick / 5.0;
    let track = crate::widgets::circuit::Track::of(&s.title);
    let (q, turn) = track.at(0.0);
    let unit = lap_unit(at, room);
    let mid = (
        at.0 + (at.2 - 100.0 * unit) / 2.0 + q.x * unit,
        at.1 + (at.3 - 58.0 * unit) / 2.0 + q.y * unit,
    );
    let (sin, cos) = turn.sin_cos();
    let square = move |x: f32, y: f32| {
        let (dx, dy) = (x - mid.0, y - mid.1);
        (dx * cos + dy * sin, dy * cos - dx * sin)
    };
    let line = move |x: f32, y: f32| {
        let (u, v) = square(x, y);
        (u.abs() - cell).max(v.abs() - half)
    };
    let near = around(mid.0, mid.1, thick);
    p.fill(near, line, Color::WHITE);
    let dark = move |x: f32, y: f32| {
        let (u, v) = square(x, y);
        let odd = ((u / cell).floor() + ((v + half) / cell).floor()) as i32 % 2 == 0;
        if odd {
            line(x, y)
        } else {
            1.0
        }
    };
    p.fill(near, dark, Color::from_rgb8(18, 18, 20));
}
/// Black and white squares in two rows.
pub fn flags(p: &mut Print<'_>, (x, y, w, h): Rect, dark: Color, light: Color) {
    let cell = h / 2.0;
    let n = (w / cell).round().max(1.0);
    p.rect((x, y, w, h), light);
    for i in 0..n as usize {
        let row = (i % 2) as f32;
        p.rect((x + i as f32 * w / n, y + row * cell, w / n, cell), dark);
    }
}
/// The strip along the top of a programme.
pub fn programme(p: &mut Print<'_>, s: &Spec) -> f32 {
    let dark = if s.light { mix(s.ink, Color::BLACK, 0.12) } else { mix(s.paper, s.ink, 0.1) };
    p.rect((0.0, 0.0, p.w, 86.0), dark);
    p.rect((0.0, 86.0, p.w * 0.63, 10.0), s.accent);
    let light = if s.light { mix(s.paper, Color::WHITE, 0.3) } else { s.ink };
    let name = p.one("Duskytunes", face::RACE_LOUD, 46.0, 400.0, Side::Left);
    p.put(&name, M, 43.0 - name.tall / 2.0, light);
    let cell = 15.0;
    flags(p, (p.w - M - cell * 10.0, 28.0, cell * 10.0, 30.0), dark, light);
    96.0
}
fn prix(p: &mut Print<'_>, s: &Spec) {
    let top = programme(p, s);
    let (w, h) = (p.w, p.h);
    let tall = h > 1500.0;
    let quiet = mix(s.ink, s.paper, 0.4);
    let across = w - 2.0 * M;
    // Below: the cover with the colour of the team, and who drives.
    let px = if tall { 190.0 } else { 146.0 };
    let foot = h - M + 14.0 - if tall { 70.0 } else { 0.0 };
    let at = (M, foot - px, px, px);
    p.cover(s, at, boxed(at, 0.0), 0);
    p.rect((M, foot, px, 9.0), s.accent);
    let x = M + px + 32.0;
    let title = p.one(&s.title, face::RACE_LOUD, 60.0, w - M - x, Side::Left);
    let by = p.one(&s.artists, face::RACE_BOLD, 36.0, w - M - x, Side::Left);
    let y = foot - px / 2.0 - (title.tall + by.tall) / 2.0 + 4.0;
    p.put(&title, x, y, s.ink);
    p.put(&by, x, y + title.tall, quiet);
    // The circuit of the song.
    let high = if tall { 560.0 } else { h * 0.33 };
    let from = top + if tall { 80.0 } else { 34.0 };
    let wide = (high * 1.72).min(across);
    circuit(p, s, (w - M - wide + 20.0, from, wide, high), high * 0.075, 0.63);
    let from = from + high + if tall { 50.0 } else { 22.0 };
    let room = (across, foot - px - 44.0 - from);
    let most = if tall { 170.0 } else { 124.0 };
    let (b, _) = p.fit(&words(s), face::RACE_LOUD, room, most, 0.98, Side::Left);
    p.put(&b, M, from + (room.1 - b.tall).max(0.0) / 2.0, s.ink);
}

/// White as on a screen, the dark of the hall, and the accent on it.
pub fn hall(s: &Spec) -> (Color, Color, Color) {
    if s.light {
        let white = mix(s.paper, Color::WHITE, 0.4);
        (white, mix(s.ink, Color::BLACK, 0.45), mix(s.accent, white, 0.45))
    } else {
        (s.ink, mix(s.paper, Color::BLACK, 0.35), s.accent)
    }
}
/// The cover over everything with the dark coming up from below, between the edges of a film `rim`
/// high. `k`: how dark it is at the top.
pub fn picture_house(
    p: &mut Print<'_>,
    s: &Spec,
    pic: Option<&(u32, u32, Vec<u8>)>,
    rim: f32,
    k: f32,
) {
    let (w, h) = (p.w, p.h);
    let (white, dark, _) = hall(s);
    p.all(|_, _| (dark, 1.0));
    let at = (0.0, rim, w, h - 2.0 * rim);
    p.picture(pic, mix(dark, white, 0.1), at, boxed(at, 0.0), 0);
    p.all(|x, y| {
        let t = ((y / h - 0.18) / 0.6).clamp(0.0, 1.0);
        let side = (x / w - 0.5).hypot((y / h - 0.45) * 0.8);
        let grain = 0.07 * (chance(x as i32 / 2, y as i32 / 2) - 0.5);
        let a = k + (0.93 - k) * t * t * (3.0 - 2.0 * t) + 0.35 * (side - 0.35).max(0.0) + grain;
        let inside = y > rim && y < h - rim;
        (dark, if inside { a.clamp(0.0, 1.0) } else { 0.0 })
    });
    let n = (w / (rim * 0.92)).round();
    let step = w / n;
    for i in 0..n as i32 {
        for y in [rim * 0.26, h - rim * 0.74] {
            let hole = ((i as f32 + 0.24) * step, y, step * 0.52, rim * 0.48);
            p.plate(hole, rim * 0.11, alpha(white, 0.86));
        }
    }
}
fn cinema(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    let tall = h > 1500.0;
    let rim = if tall { 74.0 } else { 60.0 };
    picture_house(p, s, s.cover.as_ref(), rim, 0.12);
    let (white, dark, lamp) = hall(s);
    let across = w - 2.0 * M;
    let foot = h - rim - if tall { 150.0 } else { 52.0 };
    let by =
        p.one(&format!("{}, on Duskytunes", s.artists), face::ORBIT, 29.0, across, Side::Middle);
    p.put(&by, M, foot - by.tall, mix(white, dark, 0.28));
    let title = p.one(&s.title.to_uppercase(), face::TITLE, 58.0, across, Side::Middle);
    let y = foot - by.tall - title.tall - 2.0;
    p.put(&title, M, y, lamp);
    let line = 120.0;
    let under = y - 26.0;
    p.rect(((w - line) / 2.0, under, line, 3.0), alpha(white, 0.5));
    let room = (across, (h - 2.0 * rim) * if tall { 0.44 } else { 0.5 });
    let most = if tall { 250.0 } else { 196.0 };
    let (b, _) = p.fit(&words(s).to_uppercase(), face::TITLE, room, most, 1.02, Side::Middle);
    p.put(&b, M, under - 30.0 - b.tall, white);
}

/// The grey of the windows, the wall behind them and the bar on top.
pub fn system(s: &Spec) -> (Color, Color, Color) {
    let grey = if s.light {
        mix(mix(s.paper, s.ink, 0.2), Color::WHITE, 0.1)
    } else {
        mix(s.paper, s.ink, 0.2)
    };
    let wall = crate::theme::deep(s.chord[1], 4.6);
    let wall = if s.light { wall } else { mix(wall, Color::BLACK, 0.4) };
    (grey, wall, crate::theme::deep(s.accent, 6.5))
}
/// Light above and dark below, or the other way round for something that is let in.
pub fn bevelled(p: &mut Print<'_>, (x, y, w, h): Rect, ground: Color, out: bool, u: f32) {
    let (light, dark) = (mix(ground, Color::WHITE, 0.7), mix(ground, Color::BLACK, 0.7));
    let (one, two) = if out { (light, dark) } else { (dark, light) };
    p.rect((x, y, w, h), two);
    p.rect((x, y, w - u, h - u), one);
    p.rect((x + u, y + u, w - 2.0 * u, h - 2.0 * u), ground);
}
/// The wall with its small squares, and the taskbar. Returns how high the wall is.
pub fn wall(p: &mut Print<'_>, s: &Spec) -> f32 {
    let (grey, wall, _) = system(s);
    p.all(|_, _| (wall, 1.0));
    let g = 16;
    for j in 0..(p.h as i32 / g) {
        for i in 0..(p.w as i32 / (2 * g) + 1) {
            let x = (i * 2 * g + if j % 2 == 0 { g } else { 0 }) as f32;
            p.rect((x, (j * g) as f32, 7.0, 7.0), alpha(Color::WHITE, 0.09));
        }
    }
    let y = p.h - 86.0;
    bevelled(p, (-4.0, y, p.w + 8.0, 96.0), grey, true, 4.0);
    let (key, _) = p.set("Duskytunes", face::SYSTEM_BOLD, 32.0, 1.2, f32::MAX, Side::Left);
    bevelled(p, (16.0, y + 14.0, 268.0, 60.0), grey, true, 3.0);
    for (i, c) in [3, 5, 4, 2].into_iter().enumerate() {
        let (cx, cy) = (40.0 + (i % 2) as f32 * 17.0, y + 36.0 + (i / 2) as f32 * 17.0);
        p.fill((cx - 7.0, cy - 7.0, 14.0, 14.0), disc(cx, cy, 6.5), s.chord[c]);
    }
    p.put(&key, 78.0, y + 25.0, s.ink);
    y
}
/// A window with its name and keys. Returns the place inside.
pub fn window(p: &mut Print<'_>, s: &Spec, at: Rect, name: &str) -> Rect {
    let (grey, _, bar) = system(s);
    let (x, y, w, h) = at;
    bevelled(p, at, grey, true, 4.0);
    let (bx, by, bw, bh) = (x + 10.0, y + 10.0, w - 20.0, 58.0);
    let far = mix(bar, s.chord[5], 0.46);
    for i in 0..bw as i32 {
        let c = mix(bar, far, i as f32 / bw);
        p.rect((bx + i as f32, by, 1.0, bh), c);
    }
    let t = p.one(name, face::SYSTEM_BOLD, 31.0, bw - 190.0, Side::Left);
    p.put(&t, bx + 18.0, by + (bh - t.tall) / 2.0, Color::WHITE);
    for i in 0..3 {
        let kx = bx + bw - 54.0 - (2 - i) as f32 * 52.0;
        bevelled(p, (kx, by + 9.0, 46.0, 40.0), grey, true, 3.0);
        let mut dot = |x: f32, y: f32, w: f32, h: f32| p.rect((kx + x, by + 9.0 + y, w, h), s.ink);
        match i {
            0 => dot(13.0, 26.0, 16.0, 4.0),
            1 => {
                dot(12.0, 9.0, 22.0, 4.0);
                dot(12.0, 28.0, 22.0, 2.0);
                dot(12.0, 9.0, 2.0, 21.0);
                dot(32.0, 9.0, 2.0, 21.0);
            }
            _ => {
                for k in 0..10 {
                    let k = k as f32 * 2.0;
                    dot(12.0 + k, 10.0 + k, 5.0, 2.0);
                    dot(30.0 - k, 10.0 + k, 5.0, 2.0);
                }
            }
        }
    }
    (x + 14.0, by + bh + 8.0, w - 28.0, h - bh - 32.0)
}

fn desktop(p: &mut Print<'_>, s: &Spec) {
    let foot = wall(p, s);
    let w = p.w;
    let tall = p.h > 1500.0;
    let (grey, _, bar) = system(s);
    let low = if tall { 420.0 } else { 270.0 };
    let top = if tall { 130.0 } else { 54.0 };
    // The words are in front, the player looks out below them.
    let player = (150.0, foot - low - 40.0, w - 204.0, low);
    let sheet = (54.0, top, w - 204.0, foot - top - low - 40.0 + 6.0);
    let inside = window(p, s, player, &format!("{}, {}", s.title, s.artists));
    let (x, y, iw, ih) = inside;
    let px = ih - 46.0;
    let at = (x + 14.0, y + 34.0, px, px);
    bevelled(p, (at.0 - 4.0, at.1 - 4.0, px + 8.0, px + 8.0), s.paper, false, 4.0);
    p.cover(s, at, boxed(at, 0.0), 0);
    // The display of the player.
    let lamp = s.chord[4];
    let lamp = if crate::theme::luma(lamp) < 0.55 { mix(lamp, Color::WHITE, 0.4) } else { lamp };
    let show = (at.0 + px + 26.0, at.1 - 4.0, iw - px - 54.0, px + 8.0);
    bevelled(p, show, mix(Color::BLACK, lamp, 0.09), false, 4.0);
    let wide = show.2 - 44.0;
    let size = if tall { 34.0 } else { 26.0 };
    let t = p.one(&s.title, face::PRESS, size, wide, Side::Left);
    p.put(&t, show.0 + 22.0, show.1 + show.3 * 0.2, lamp);
    let t = p.one(&s.artists, face::PRESS, size * 0.72, wide, Side::Left);
    p.put(&t, show.0 + 22.0, show.1 + show.3 * 0.2 + size * 1.7, alpha(lamp, 0.62));
    let n = (wide / 24.0) as i32;
    let rows = if tall { 5 } else { 2 };
    for i in 0..n {
        let on = 1 + (chance(i, 7) * rows as f32) as i32;
        for r in 0..rows {
            let c = if r + 1 == rows { s.chord[3] } else { lamp };
            let y = show.1 + show.3 - 30.0 - r as f32 * 14.0;
            p.rect(
                (show.0 + 22.0 + i as f32 * 24.0, y, 18.0, 9.0),
                alpha(c, if r < on { 1.0 } else { 0.14 }),
            );
        }
    }

    let name = format!("{}, lyrics", s.title);
    let (x, y, iw, ih) = window(p, s, sheet, &name);
    let field = if s.light { mix(s.paper, Color::WHITE, 0.6) } else { s.paper };
    bevelled(p, (x, y, iw, ih - 58.0), field, false, 4.0);
    let room = (iw - 96.0, ih - 58.0 - 88.0);
    let most = if tall { 128.0 } else { 100.0 };
    let (b, size) = p.fit(&words(s), face::SYSTEM_BOLD, room, most, 1.16, Side::Left);
    let from = y + 44.0 + (room.1 - b.tall).max(0.0) / 2.0;
    p.put(&b, x + 48.0, from, s.ink);
    // The mark of the text field stands before the first word.
    p.rect((x + 32.0, from + size * 0.06, 6.0, size * 1.04), bar);
    let t = p.one("Shared from Duskytunes", face::SYSTEM, 28.0, iw - 20.0, Side::Left);
    p.put(&t, x + 8.0, y + ih - 44.0, mix(s.ink, grey, 0.12));
}

/// The same shaky line for the same seed, between -1 and 1.
fn shaky(x: f32, seed: f32) -> f32 {
    (x + seed * 1.7).sin() * 0.55
        + (x * 2.3 + seed * 3.1).sin() * 0.3
        + (x * 5.1 + seed).sin() * 0.15
}
/// A line of a pen through these places, a little thinner where the hand is fast.
fn pen(p: &mut Print<'_>, places: &[(f32, f32)], thick: f32, c: Color) {
    let of = |f: fn(f32, f32) -> f32, from: f32, x: bool| {
        places.iter().fold(from, |m, q| f(m, if x { q.0 } else { q.1 }))
    };
    let (x0, y0) = (of(f32::min, f32::MAX, true), of(f32::min, f32::MAX, false));
    let (x1, y1) = (of(f32::max, f32::MIN, true), of(f32::max, f32::MIN, false));
    let line = |x: f32, y: f32| {
        let mut d = f32::MAX;
        for (i, two) in places.windows(2).enumerate() {
            let ((ax, ay), (bx, by)) = (two[0], two[1]);
            let (ex, ey) = (bx - ax, by - ay);
            let k =
                (((x - ax) * ex + (y - ay) * ey) / (ex * ex + ey * ey).max(0.001)).clamp(0.0, 1.0);
            let half = thick * (0.44 + 0.1 * shaky(i as f32 * 0.35, 2.0));
            d = d.min((x - ax - ex * k).hypot(y - ay - ey * k) - half);
        }
        d
    };
    let t = thick;
    p.fill((x0 - t, y0 - t, x1 - x0 + 2.0 * t, y1 - y0 + 2.0 * t), line, c);
}
/// Two quick lines under a word.
pub fn underline(p: &mut Print<'_>, x: f32, y: f32, w: f32, thick: f32, c: Color) {
    let at = |k: f32, seed: f32| y - k * w * 0.012 + shaky(k * 5.0, seed) * thick * 0.7;
    let mut all: Vec<(f32, f32)> =
        (0..=24).map(|i| i as f32 / 24.0).map(|k| (x + w * k, at(k, 1.0))).collect();
    all.extend(
        (0..=24)
            .map(|i| 1.0 - i as f32 / 24.0)
            .map(|k| (x + w * (0.12 + 0.86 * k), at(k, 4.0) + thick * (1.2 + 2.6 * (1.0 - k)))),
    );
    pen(p, &all, thick, c);
}
fn pen_star(p: &mut Print<'_>, (x, y): (f32, f32), r: f32, thick: f32, c: Color) {
    let tip = |i: usize| {
        let a = -PI / 2.0 + 0.12 + i as f32 * TAU * 2.0 / 5.0;
        (x + a.cos() * r, y + a.sin() * r)
    };
    let mut all: Vec<_> = (0..5).map(tip).collect();
    all.push((x + r * 0.16, y - r * 1.06));
    pen(p, &all, thick, c);
}
fn pen_heart(p: &mut Print<'_>, (x, y): (f32, f32), r: f32, thick: f32, c: Color) {
    let all: Vec<_> = (0..=44)
        .map(|i| {
            let t = i as f32 / 44.0 * TAU * 1.03;
            let side = 16.0 * t.sin().powi(3);
            let up =
                13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
            (x + side * r / 16.0 + shaky(t, 2.0) * r * 0.05, y - up * r / 16.0)
        })
        .collect();
    pen(p, &all, thick, c);
}
/// A stroke of a text marker with frayed ends.
pub fn marker(p: &mut Print<'_>, (x, y, w, h): Rect, seed: f32, c: Color) {
    let shape = move |px: f32, py: f32| {
        let end = |s: f32| {
            let hair = chance((py / 3.0) as i32, (seed * 31.0 + s) as i32) * 9.0;
            hair + shaky(py * 0.09, seed + s) * 5.0
        };
        let from = x + end(1.0);
        let to = x + w - end(5.0);
        let lift = shaky(px * 0.008, seed) * 3.5;
        let deep = (y + lift - py).max(py - y - h - shaky(px * 0.011, seed + 3.0) * 3.5);
        deep.max(from - px).max(px - to)
    };
    p.fill((x - 8.0, y - 8.0, w + 16.0, h + 16.0), shape, c);
}
/// Squared paper.
pub fn squares(p: &mut Print<'_>, s: &Spec) {
    let line = mix(s.ink, s.chord[1], 0.6);
    let a = if s.light { 0.16 } else { 0.13 };
    let step = 40.0;
    p.all(|x, y| {
        let on = |v: f32| (1.1 - ((v + step / 2.0) % step - step / 2.0).abs()).clamp(0.0, 1.0);
        (line, on(x).max(on(y)) * a)
    });
    p.all(|x, y| (s.ink, chance(x as i32 / 2, y as i32 / 2) * 0.022));
}
/// Photo paper, and what is written on it. It stays white at night.
fn photo(s: &Spec) -> (Color, Color) {
    if s.light {
        (mix(s.paper, Color::WHITE, 0.75), s.ink)
    } else {
        (mix(s.ink, s.paper, 0.07), s.paper)
    }
}
/// Draws something flat and lays it on the page, turned and with a shadow. `size` is its own size,
/// `(cx, cy)` where its middle goes.
fn laid(
    p: &mut Print<'_>,
    size: (f32, f32),
    (cx, cy): (f32, f32),
    turn: f32,
    ground: Color,
    draw: impl FnOnce(&mut Print<'_>),
) {
    let (w, h) = (size.0.round(), size.1.round());
    let c = |v: f32| (v * 255.0).round() as u8;
    let blank = image::Rgba([c(ground.r), c(ground.g), c(ground.b), 255]);
    let page = std::mem::replace(&mut p.img, RgbaImage::from_pixel(w as u32, h as u32, blank));
    let whole = std::mem::replace(&mut (p.w, p.h), (w, h));
    draw(p);
    (p.w, p.h) = whole;
    let sheet = std::mem::replace(&mut p.img, page);
    let (sin, cos) = turn.to_radians().sin_cos();
    let back = move |x: f32, y: f32| {
        let (dx, dy) = (x - cx, y - cy);
        (dx * cos + dy * sin + w / 2.0, dy * cos - dx * sin + h / 2.0)
    };
    let edge = boxed((0.0, 0.0, w, h), 2.0);
    let far = (w + h) / 2.0 + 40.0;
    let deep = (h * 0.035).clamp(6.0, 20.0);
    for y in (cy - far) as i32..(cy + far) as i32 {
        for x in (cx - far) as i32..(cx + far) as i32 {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let (sx, sy) = back(fx - deep * 0.2, fy - deep * 0.7);
            let near = (1.0 - (edge(sx, sy) + deep * 0.6) / (deep * 2.0)).clamp(0.0, 1.0);
            blend(&mut p.img, x, y, Color::BLACK, near * near * 0.34);
            let (u, v) = back(fx, fy);
            let a = (0.5 - edge(u, v)).clamp(0.0, 1.0);
            if a > 0.0 {
                let (u, v) = ((u - 0.5).clamp(0.0, w - 1.0), (v - 0.5).clamp(0.0, h - 1.0));
                if let Some(c) = image::imageops::interpolate_bilinear(&sheet, u, v) {
                    blend(&mut p.img, x, y, Color::from_rgb8(c[0], c[1], c[2]), a);
                }
            }
        }
    }
}
/// A strip of tape with torn ends.
pub fn tape(p: &mut Print<'_>, (cx, cy): (f32, f32), (w, h): (f32, f32), turn: f32, c: Color) {
    let (sin, cos) = turn.to_radians().sin_cos();
    let shape = move |x: f32, y: f32| {
        let (dx, dy) = (x - cx, y - cy);
        let (u, v) = (dx * cos + dy * sin, dy * cos - dx * sin);
        let teeth = ((v / h * 7.0).fract().abs() - 0.5).abs() * h * 0.12;
        (u.abs() - w / 2.0 + teeth).max(v.abs() - h / 2.0)
    };
    let far = (w + h) / 2.0;
    p.fill((cx - far, cy - far, 2.0 * far, 2.0 * far), shape, Color { a: 0.86, ..c });
}
/// A polaroid whose picture is `n` wide, its middle at `at`, with a word on it.
pub fn polaroid(
    p: &mut Print<'_>,
    s: &Spec,
    pic: Option<&(u32, u32, Vec<u8>)>,
    n: f32,
    at: (f32, f32),
    turn: f32,
    caption: Option<&str>,
) {
    let (white, dark) = photo(s);
    let rim = (n * 0.055).max(4.0);
    let foot = if caption.is_some() { n * 0.2 } else { rim * 1.9 };
    let size = (n + 2.0 * rim, n + rim + foot);
    laid(p, size, at, turn, white, |p| {
        let at = (rim, rim, n, n);
        p.picture(pic, mix(dark, white, 0.3), at, boxed(at, 0.0), 0);
        if let Some(words) = caption {
            let b = p.one(words, face::PEN, n * 0.125, n, Side::Middle);
            p.put(&b, rim, rim + n + (foot - b.tall) / 2.0, dark);
        }
    });
}

fn scrapbook(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    squares(p, s);
    let tall = h > 1500.0;
    let n = if tall { 530.0 } else { h * 0.3 };
    let rim = n * 0.055;
    let (cx, cy) = if tall { (M + 325.0, 540.0) } else { (M + n * 0.62, M + n * 0.6) };
    let caption = (!s.title.is_empty()).then_some(s.title.as_str());
    polaroid(p, s, s.cover.as_ref(), n, (cx, cy), -4.0, caption);
    let up = n * 0.6 + rim;
    tape(p, (cx - up * 0.07, cy - up), (n * 0.36, n * 0.09), -7.0, s.chord[4]);

    // Drawn beside the picture.
    let right = cx + n * 0.62;
    let (sx, sy) = ((right + w - M) / 2.0, cy - n * 0.12);
    let k = if tall { 0.9 } else { h / 1350.0 };
    pen_star(p, (sx - 60.0 * k, sy - 30.0 * k), 62.0 * k, 5.5 * k, s.chord[0]);
    pen_star(p, (sx + 62.0 * k, sy - 96.0 * k), 30.0 * k, 4.5 * k, s.chord[1]);
    pen_heart(p, (sx + 78.0 * k, sy + 56.0 * k), 40.0 * k, 5.0 * k, s.chord[0]);

    let foot = h - M - if tall { 60.0 } else { 0.0 };
    let from = cy + n * 0.66 + if tall { 70.0 } else { 26.0 };
    let below = foot - 84.0;
    let (most, line) = (if tall { 220.0 } else { 178.0 }, 0.86);
    let room = (w - 2.0 * M - 20.0, below - from - 20.0);
    let (b, size) = p.fit(&words(s), face::PEN, room, most, line, Side::Left);
    let y = from + (room.1 - b.tall).max(0.0) / 2.0;
    // The last line is the one that was marked.
    let rows: Vec<(f32, f32)> = b.buffer.layout_runs().map(|r| (r.line_top, r.line_w)).collect();
    if let Some((top, wide)) = rows.last().filter(|r| r.1 > 0.0) {
        let c = Color { a: if s.light { 0.85 } else { 0.36 }, ..s.chord[2] };
        let at = (M - 14.0, y + top + size * 0.12, wide + 34.0, size * 0.68);
        marker(p, at, 3.0, c);
    }
    p.put(&b, M, y, s.ink);
    let brand = p.one("Duskytunes", face::PEN, 58.0, 260.0, Side::Right);
    p.put(&brand, w - M - 260.0, foot - 56.0, s.ink);
    underline(p, w - M - 176.0, foot + 6.0, 174.0, 4.0, s.chord[1]);
    let by =
        p.one(&format!("by {}", s.artists), face::TYPED, 31.0, w - 2.0 * M - 290.0, Side::Left);
    p.put(&by, M, foot - 40.0, mix(s.ink, s.paper, 0.2));
}

/// Washed mountains and the red sun.
pub fn hills(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    p.all(|x, y| (s.ink, chance(x as i32 / 2, y as i32) * 0.028));
    let (sun_x, sun_y, r) = (w * 0.79, h * 0.2, 104.0);
    p.fill((sun_x - r, sun_y - r, 2.0 * r, 2.0 * r), disc(sun_x, sun_y, r), s.accent);
    for n in 0..4 {
        let k = n as f32;
        let base = h * (0.72 + 0.075 * k);
        let high = h * (0.11 - 0.012 * k);
        let strong = 0.15 + 0.17 * k;
        p.all(|x, y| {
            let top = base - high * (0.5 + ridge(x / w * (3.2 + k), 4.0 + k * 7.0));
            let down = y - top;
            if down < 0.0 {
                return (s.ink, 0.0);
            }
            let edge = (down / 2.0).min(1.0);
            let grain = 0.85 + 0.3 * chance(x as i32 / 5, y as i32);
            (s.ink, edge * strong * (1.0 - down / (h * 0.16)).clamp(0.06, 1.0) * grain)
        });
    }
    p.all(|_, y| (s.paper, ((y / h - 0.8) / 0.09).clamp(0.0, 1.0) * 0.86));
}

fn ink(p: &mut Print<'_>, s: &Spec) {
    let (w, h) = (p.w, p.h);
    hills(p, s);
    let d = (h * 0.25).min(330.0);
    let (cx, cy) = (M + d / 2.0 + 26.0, M + d / 2.0 + 26.0);
    let at = (cx - d / 2.0, cy - d / 2.0, d, d);
    p.cover(s, at, disc(cx, cy, d / 2.0), 0);
    let ring = d / 2.0 + 24.0;
    let stroke = |x: f32, y: f32| {
        let (dx, dy) = (x - cx, y - cy);
        let t = (dy.atan2(dx) + PI * 0.28).rem_euclid(TAU) / TAU;
        let wide = if t > 0.93 { -4.0 } else { 15.0 * (1.0 - t * 0.72) };
        let hair = (((dx.hypot(dy) * 0.9) as i32, (t * 90.0) as i32), t);
        let dry = if chance(hair.0 .0, 3 + hair.0 .1 / 9) < hair.1 * 0.75 { 6.0 } else { 0.0 };
        (dx.hypot(dy) - ring).abs() - wide + dry
    };
    p.fill(
        (cx - ring - 24.0, cy - ring - 24.0, 2.0 * ring + 48.0, 2.0 * ring + 48.0),
        stroke,
        s.ink,
    );
    let top = cy + ring + 56.0;
    let foot = h - M - 96.0;
    let room = (w - 2.0 * M, foot - 30.0 - top);
    let (b, _) = p.fit(&words(s), face::MINCHO_BOLD, room, 112.0, 1.14, Side::Left);
    let y = top + (room.1 - b.tall) * 0.35;
    p.put(&b, M, y, s.ink);
    let q = 96.0;
    let at = (w - M - q, foot, q, q);
    p.plate(at, 16.0, s.accent);
    let sign = p.set("\u{6b4c}", face::BRUSH, 66.0, 1.0, q, Side::Middle).0;
    p.put(&sign, at.0, at.1 + (q - 66.0) / 2.0, face::on(s.accent));
    let room = w - 2.0 * M - q - 40.0;
    let t = p.one(&s.title, face::MINCHO_BOLD, 46.0, room, Side::Left);
    p.put(&t, M, foot - 6.0, s.ink);
    let t = p.one(&format!("{}, on Duskytunes", s.artists), face::MINCHO, 30.0, room, Side::Left);
    p.put(&t, M, foot + 54.0, s.ink);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The interfaces' own fonts have Latin letters only. For all others an installed font steps in,
    /// for bold ones too, and words from right to left do not end up outside.
    #[test]
    fn songs_in_every_script_can_be_read() {
        if let Ok(mut fonts) = font_system().write() {
            for b in Face::ALL.iter().flat_map(|f| f.fonts()) {
                fonts.load_font(std::borrow::Cow::Borrowed(b));
            }
        }
        let ink = |text: &str, font: Font| {
            let img = RgbaImage::from_pixel(900, 160, image::Rgba([0, 0, 0, 255]));
            let img = draw(img, |p| {
                let (b, _) = p.set(text, font, 80.0, 1.0, f32::MAX, Side::Left);
                p.put(&b, 20.0, 20.0, Color::WHITE);
            });
            img.unwrap().pixels().filter(|p| p.0[0] > 60).count()
        };
        for text in ["نسّم علينا", "हवाएं", "夜に駆ける", "שלום", "사랑", "Привет"]
        {
            // Not every machine that runs this has a font for it.
            if ink(text, Font::DEFAULT) == 0 {
                continue;
            }
            for font in [face::BANG, face::MARQUEE, face::SIGNS_BOLD, face::SYSTEM_BOLD] {
                assert!(ink(text, font) > 500, "{text} {font:?}");
            }
        }
    }

    #[test]
    fn every_interface_has_a_card_of_its_own() {
        let c = |r, g, b| Color::from_rgb8(r, g, b);
        // Set `CARD_OUT` to a folder to look at the pictures, and `CARD_ART` to use a real cover.
        let art = std::env::var("CARD_ART").ok().and_then(|p| image::open(p).ok());
        let art = art
            .map(|a| a.to_rgba8())
            .unwrap_or_else(|| RgbaImage::from_pixel(60, 40, image::Rgba([0, 255, 0, 255])));
        // `CARD_ONLY` draws a single interface.
        let only = std::env::var("CARD_ONLY").ok();
        let asked = |f: &Face| only.as_ref().is_none_or(|o| format!("{f:?}").to_lowercase() == *o);
        let faces: Vec<Face> =
            Face::ALL.into_iter().filter(|f| *f != Face::Lithic && asked(f)).collect();
        if let Ok(mut fonts) = font_system().write() {
            for b in faces.iter().flat_map(|f| f.fonts()) {
                fonts.load_font(std::borrow::Cow::Borrowed(b));
            }
        }
        let cards = |f: Face| {
            for (light, size) in [(true, (1080, 1350)), (false, (1080, 1080)), (true, (1080, 1920))]
            {
                let (paper, ink) = match (f, light) {
                    (Face::Ink, true) => (c(242, 235, 222), c(24, 20, 16)),
                    (Face::Comic, true) => (c(255, 244, 214), c(17, 17, 17)),
                    (Face::Gallery, true) => (c(211, 205, 194), c(36, 33, 29)),
                    (Face::Summit, true) => (c(238, 241, 245), c(19, 35, 58)),
                    (Face::Piano, true) => (c(239, 236, 230), c(27, 24, 21)),
                    (Face::Departures, true) => (c(222, 219, 211), c(28, 29, 32)),
                    (Face::Pool, true) => (c(233, 223, 203), c(31, 42, 46)),
                    (_, true) => (c(248, 248, 246), c(17, 17, 17)),
                    _ => (c(20, 18, 24), c(240, 238, 232)),
                };
                let spec = |lines: &[&str]| Spec {
                    size,
                    face: f,
                    lines: lines.iter().map(|s| s.to_string()).collect(),
                    title: "Do I Wanna Know?".into(),
                    artists: "Arctic Monkeys".into(),
                    cover: Some((art.width(), art.height(), art.as_raw().clone())),
                    who: 0,
                    light,
                    paper,
                    ink,
                    accent: match f {
                        Face::Summit => c(191, 47, 28),
                        Face::Piano => c(133, 88, 23),
                        Face::Departures => c(125, 90, 0),
                        Face::Pool => c(10, 100, 136),
                        Face::Material => c(107, 63, 160),
                        Face::Magazine => c(255, 38, 100),
                        Face::Glass => c(44, 20, 80),
                        Face::Minimal => ink,
                        _ => c(200, 45, 30),
                    },
                    chord: match f {
                        Face::Glass => {
                            ["#ff3d81", "#7b3cff", "#ff9a3d", "#2f5bff", "#e23b9c", "#7b3cff"]
                        }
                        Face::Arcade => {
                            ["#ffd23f", "#4be08a", "#6fd3ff", "#ff6b6b", "#ff9f5a", "#ff7ac8"]
                        }
                        _ => ["#17aef5", "#ff3b2f", "#ffd60a", "#1fc36a", "#ff8a1f", "#b06bff"],
                    }
                    .map(crate::theme::hex),
                    sky: if light {
                        [
                            "#5bb8f0", "#7fcbf4", "#a4dcf6", "#c9ebf5", "#fbe9c0", "#ffd79a",
                            "#6fae7a", "#3f8a5e",
                        ]
                    } else {
                        [
                            "#120b3a", "#23135c", "#43207c", "#7c2c8c", "#cf4a86", "#ff8a6b",
                            "#4a2a86", "#2b1a5e",
                        ]
                    }
                    .map(crate::theme::hex),
                    wood: (c(165, 107, 66), c(92, 54, 34)),
                    sum: None,
                    tones: ["#ecdcff", "#270058", "#ffd8e6", "#3b0720"].map(crate::theme::hex),
                };
                // One page per size is enough, unless somebody wants to look at them all.
                let all = std::env::var("CARD_OUT").is_ok();
                let sized = (size.1 as usize / 400) % 3;
                for page in (0..3).filter(|p| all || *p == sized) {
                    let recap = Spec { sum: Some(crate::ui::sheet::tests::sum(page)), ..spec(&[]) };
                    let img = crate::ui::sheet::paint(&recap).unwrap();
                    assert_eq!(img.dimensions(), size);
                    if let Ok(dir) = std::env::var("CARD_OUT") {
                        img.save(format!("{dir}/recap-{}-{}-{page}.png", f.key(), size.1)).unwrap();
                    }
                }
                let img = paint(&spec(&["If this feeling flows both ways", "Sad to see you go"]))
                    .unwrap();
                assert_eq!(img.dimensions(), size);
                let bare = paint(&spec(&[])).unwrap();
                let words = img.pixels().zip(bare.pixels()).filter(|(a, b)| a != b).count();
                assert!(words > 6_000, "{f:?} {size:?}: the words are there: {words}");
                if let Ok(dir) = std::env::var("CARD_OUT") {
                    img.save(format!("{dir}/card-{}-{}.png", f.key(), size.1)).unwrap();
                }
            }
        };
        // Four at a time, or this would take minutes.
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    while let Some(f) =
                        faces.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                    {
                        cards(*f);
                    }
                });
            }
        });
    }
}
