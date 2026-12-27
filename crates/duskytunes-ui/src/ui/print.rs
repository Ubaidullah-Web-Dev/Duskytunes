//! The lyric cards of the seven other interfaces, each drawn in its own style. `card::paint` draws
//! Lithic's.

use super::card::{blend, slab, Spec};
use crate::face::{self, Face};
use crate::theme::{alpha, mix};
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

#[derive(Clone, Copy, PartialEq)]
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
        let (mut tall, mut wide) = (0.0f32, 0.0f32);
        for r in b.layout_runs() {
            tall = tall.max(r.line_top + r.line_height);
            wide = wide.max(r.line_w);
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

    #[test]
    fn every_interface_has_a_card_of_its_own() {
        let c = |r, g, b| Color::from_rgb8(r, g, b);
        // Set `CARD_OUT` to a folder to look at the pictures, and `CARD_ART` to use a real cover.
        let art = std::env::var("CARD_ART").ok().and_then(|p| image::open(p).ok());
        let art = art
            .map(|a| a.to_rgba8())
            .unwrap_or_else(|| RgbaImage::from_pixel(60, 40, image::Rgba([0, 255, 0, 255])));
        let faces: Vec<Face> = Face::ALL.into_iter().filter(|f| *f != Face::Lithic).collect();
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
