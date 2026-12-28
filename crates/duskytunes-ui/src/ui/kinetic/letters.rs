//! The words of the moving lyrics as pictures: sharp, out of focus, and the light around them. They
//! are drawn by a thread of their own ahead of time.

use super::ROOM;
use crate::face::{self, Face};
use crate::theme::mix;
use crate::ui::print::{self, Side};
use iced::advanced::image::Handle;
use iced::{Color, Font, Rectangle, Renderer, Size};
use iced_wgpu::pictures::Pixels;
use image::RgbaImage;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};

/// What a word lies on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ground {
    None,
    /// Letters cut into stone, with a dark and a light edge.
    Carved,
    /// A thick line around them and a hard shadow.
    Outlined,
    /// A hard shadow in steps.
    Stepped,
    Pill,
    /// A cut piece of paper, and which one.
    Paper(u8),
    /// In a window of its own.
    Window,
}

#[derive(Debug, Clone)]
pub struct Job {
    pub text: String,
    pub font: Font,
    /// In real pixels.
    pub size: f32,
    /// Letters, what is around them, and the shadow.
    pub inks: [Color; 3],
    /// The letters go from the first ink to this one.
    pub down: Option<Color>,
    pub ground: Ground,
}

pub struct Pic {
    pub sharp: Print,
    /// The same, out of focus.
    pub ghost: Print,
    /// The light around it, white.
    pub halo: Print,
}
/// A small white picture that is there as long as the program runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sprite {
    /// A spot of light without an edge.
    Soft,
    /// Out of focus: a disc with a brighter edge.
    Disc,
    Square,
    Plus,
    /// Long and thin, pointed at both ends.
    Streak,
    Sheet,
    /// Four rays.
    Star,
    /// A drop of metal.
    Drop,
    Petal,
    Suit(u8),
    /// A ring, for what spreads.
    Ring,
}
pub struct Print {
    pub handle: Handle,
    pub key: PathBuf,
    /// The part of the word's place that it covers. What is empty around the letters is cut off.
    part: Rectangle,
}
impl Print {
    pub fn within(&self, all: Rectangle) -> Rectangle {
        Rectangle {
            x: all.x + self.part.x * all.width,
            y: all.y + self.part.y * all.height,
            width: self.part.width * all.width,
            height: self.part.height * all.height,
        }
    }
}
impl Drop for Print {
    fn drop(&mut self) {
        known().remove(&self.key);
        iced_wgpu::pictures::forget(&self.handle);
    }
}

/// Every word there is a picture of. The renderer takes the pixels once and nobody else keeps
/// them. Should it need them again, the word is drawn again.
struct Known {
    made: Made,
    px: Option<Pixels>,
}
#[derive(Clone)]
enum Made {
    /// 0 sharp, 1 out of focus, 2 the light.
    Word(Arc<Job>, usize),
    Sprite(Sprite),
}
fn known() -> MutexGuard<'static, HashMap<PathBuf, Known>> {
    static ALL: LazyLock<Mutex<HashMap<PathBuf, Known>>> = LazyLock::new(Mutex::default);
    ALL.lock().unwrap_or_else(|e| e.into_inner())
}
pub fn fresh(key: &Path) -> Option<Pixels> {
    known().get_mut(key)?.px.take()
}
pub fn again(key: &Path) -> Option<Pixels> {
    let made = known().get(key).map(|k| k.made.clone())?;
    match made {
        Made::Word(job, which) => {
            let all = bake(&job)?;
            all.into_iter().nth(which).map(|px| cropped(px).0)
        }
        Made::Sprite(s) => Some(stamped(s)),
    }
}

/// How large a sprite is stored.
const STAMP: usize = 72;
pub fn sprite(s: Sprite) -> Handle {
    static ALL: LazyLock<Mutex<HashMap<Sprite, Handle>>> = LazyLock::new(Mutex::default);
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    all.entry(s)
        .or_insert_with(|| {
            let key = PathBuf::from(format!("duskytunes sprite {s:?}"));
            known().insert(key.clone(), Known { made: Made::Sprite(s), px: None });
            Handle::from_path(&key)
        })
        .clone()
}
fn stamped(s: Sprite) -> Pixels {
    let n = STAMP as f32;
    let soft = |d: f32| (0.5 - d * n / 2.0).clamp(0.0, 1.0);
    let mut px = Vec::with_capacity(STAMP * STAMP * 4);
    for i in 0..STAMP * STAMP {
        // From -1 to 1, with a little room at the edge.
        let at = |v: usize| ((v as f32 + 0.5) / n * 2.0 - 1.0) * 1.06;
        let (x, y) = (at(i % STAMP), at(i / STAMP));
        let r = x.hypot(y);
        let a: f32;
        let mut c = 1.0f32;
        match s {
            Sprite::Soft => a = (1.0 - r).clamp(0.0, 1.0).powi(2) * (1.0 + r),
            Sprite::Disc => a = soft(r - 0.94) * (0.45 + 0.55 * ((r - 0.6) / 0.34).clamp(0.0, 1.0)),
            Sprite::Square => a = soft(x.abs().max(y.abs()) - 0.96),
            Sprite::Plus => {
                let bar = |u: f32, v: f32| (u.abs() - 0.09).max(v.abs() - 0.94);
                a = soft(bar(x, y).min(bar(y, x)));
            }
            Sprite::Streak => {
                let thin = 0.07 * (1.0 - x * x).max(0.0).sqrt();
                a = (1.0 - (y.abs() / thin.max(0.001)).min(4.0) / 4.0).powi(2)
                    * (1.0 - x.abs()).clamp(0.0, 1.0);
            }
            Sprite::Sheet => a = soft((x.abs() - 0.94).max(y.abs() - 0.62)),
            Sprite::Star => {
                let ray = |u: f32, v: f32| {
                    (1.0 - v.abs()).max(0.0).powi(2) * (-(u / 0.045).powi(2)).exp()
                };
                let heart = (1.0 - r / 0.4).max(0.0).powi(2);
                a = (ray(x, y) + ray(y, x) + heart).min(1.0);
            }
            Sprite::Drop => {
                a = soft(r - 0.94);
                let z = (1.0 - (r / 0.94).powi(2)).max(0.0).sqrt();
                let q = 2.0 * z * y / 0.94;
                let up = 1.0 + 0.3 * q;
                let low = 0.16 + 0.8 * (q - 0.12).max(0.0);
                let k = super::soft((q + 0.14) / 0.28);
                let sky = up + (low - up) * k;
                let spot = (-((x + 0.34).powi(2) + (y + 0.42).powi(2)) / 0.02).exp();
                c = (sky + spot).clamp(0.0, 1.0);
            }
            Sprite::Petal => {
                let half = 0.52 * (1.0 - y * y).max(0.0).sqrt() * (1.0 - 0.35 * y);
                let nick = (0.16 - x.abs() * 1.2).max(0.0) * f32::from(y < 0.0);
                a = soft((x.abs() - half).max(-(y + 0.95) + nick));
            }
            Sprite::Suit(k) => a = soft(suit(x / 0.95, y / 0.95, k)),
            Sprite::Ring => a = soft((r - 0.9).abs() - 0.05),
        }
        let one = |v: f32| (v * 255.0).round() as u8;
        px.extend([one(c), one(c), one(c), one(a.clamp(0.0, 1.0))]);
    }
    (STAMP as u32, STAMP as u32, px)
}
/// The suits of `common.wgsl`: spade, heart, club, diamond.
fn suit(x: f32, y: f32, n: u8) -> f32 {
    let x = x.abs();
    let lobes = |x: f32, y: f32| {
        if x + y > 1.0 {
            return (x - 0.25).hypot(y - 0.75) - 0.35355;
        }
        let half = 0.5 * (x + y).max(0.0);
        let near = x.hypot(y - 1.0).min((x - half).hypot(y - half));
        near * (x - y).signum()
    };
    if n == 3 {
        let a = x / 0.74;
        return (a + y.abs() - 1.0 + 0.62 * a * y.abs()) * 0.56;
    }
    if n == 1 {
        return lobes(x * 0.57, (0.96 - y) * 0.57) / 0.57;
    }
    let t = ((y - 0.2) / 0.78).clamp(0.0, 1.0);
    let foot = ((x - 0.055 - 0.36 * t.powi(3)) * 0.8).max(y - 0.97).max(0.1 - y);
    if n == 0 {
        return (lobes(x * 0.71, (y + 0.98) * 0.71) / 0.71).min(foot);
    }
    let balls = (x.hypot(y + 0.5) - 0.46).min((x - 0.5).hypot(y - 0.18) - 0.46);
    balls.min(x.hypot(y) - 0.2).min(foot)
}

/// Without the empty edges, and which part of the whole that is.
fn cropped((w, h, px): Pixels) -> (Pixels, Rectangle) {
    let (wide, tall) = (w as usize, h as usize);
    let row = |y: usize| &px[y * wide * 4..(y + 1) * wide * 4];
    let full = |y: &usize| row(*y).chunks(4).any(|p| p[3] > 0);
    let (Some(top), Some(foot)) = ((0..tall).find(full), (0..tall).rev().find(full)) else {
        return ((w, h, px), Rectangle::with_size(Size::new(1.0, 1.0)));
    };
    let inside = |x: &usize| (top..=foot).any(|y| px[(y * wide + x) * 4 + 3] > 0);
    let left = (0..wide).find(inside).unwrap_or(0).saturating_sub(1);
    let right = ((0..wide).rev().find(inside).unwrap_or(wide - 1) + 2).min(wide);
    let (top, foot) = (top.saturating_sub(1), (foot + 2).min(tall));
    let small: Vec<u8> = (top..foot).flat_map(|y| &row(y)[left * 4..right * 4]).copied().collect();
    let part = Rectangle {
        x: left as f32 / w as f32,
        y: top as f32 / h as f32,
        width: (right - left) as f32 / w as f32,
        height: (foot - top) as f32 / h as f32,
    };
    (((right - left) as u32, (foot - top) as u32, small), part)
}

pub fn printed(job: Job) -> Option<Pic> {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let all = bake(&job)?;
    let job = Arc::new(job);
    let name = COUNT.fetch_add(1, Ordering::Relaxed);
    let mut which = 0;
    let [sharp, ghost, halo] = all.map(|px| {
        let (px, part) = cropped(px);
        let key = PathBuf::from(format!("duskytunes word {name} {which}"));
        let made = Made::Word(job.clone(), which);
        known().insert(key.clone(), Known { made, px: Some(px) });
        which += 1;
        Print { handle: Handle::from_path(&key), key, part }
    });
    Some(Pic { sharp, ghost, halo })
}

/// How wide a word is at size 1.
fn wide_of(text: &str, font: Font) -> f32 {
    measured(text, font).0
}
/// The same, and where its letters begin and end.
pub fn measured(text: &str, font: Font) -> (f32, Vec<f32>) {
    use iced::advanced::text::{self, Paragraph as _};
    const AT: f32 = 100.0;
    let p = <Renderer as text::Renderer>::Paragraph::with_text(text::Text {
        content: text,
        bounds: Size::INFINITE,
        size: AT.into(),
        line_height: text::LineHeight::Relative(1.0),
        font,
        align_x: text::Alignment::Default,
        align_y: iced::alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    });
    let wide = p.min_bounds().width / AT;
    // Letters that hold hands are not pulled apart.
    let joined = |c: char| matches!(u32::from(c), 0x0590..=0x10ff | 0x1780..=0x18af);
    if text.chars().any(joined) {
        return (wide, vec![0.0, wide]);
    }
    let mut edges: Vec<f32> = Vec::new();
    for run in p.buffer().layout_runs() {
        let mut was = usize::MAX;
        for g in run.glyphs.iter().filter(|g| g.w > 0.0) {
            if g.start != was {
                edges.push(g.x / AT);
            }
            was = g.start;
        }
    }
    edges.push(wide);
    (wide, edges)
}
/// How far the letters lean to the right.
pub fn slant(font: Font) -> f32 {
    match font {
        face::DIDONE_LARGE_IT => 0.227,
        face::RACE_LOUD => 0.122,
        _ => 0.0,
    }
}

const RED: Color = Color::from_rgb(1.0, 0.0, 0.0);
const GREEN: Color = Color::from_rgb(0.0, 1.0, 0.0);
const BLUE: Color = Color::from_rgb(0.0, 0.0, 1.0);

/// First every ink gets a colour channel of its own, then the channels become the real colours.
fn bake(job: &Job) -> Option<[Pixels; 3]> {
    let s = job.size;
    let m = (s * ROOM).ceil();
    let wide = (wide_of(&job.text, job.font) * s + 2.0 * m).ceil().max(2.0);
    let tall = (s + 2.0 * m).ceil();
    let black = RgbaImage::from_pixel(wide as u32, tall as u32, image::Rgba([0, 0, 0, 255]));
    let mut mask = print::draw(black, |p| {
        let (b, _) = p.set(&job.text, job.font, s, 1.0, f32::MAX, Side::Left);
        // Low enough for the tails of letters.
        let area = (m * 0.5, m - s * 0.06, wide - m, s * 1.24);
        match job.ground {
            Ground::Pill if face::now() == Face::Cards => p.plate(area, area.3 * 0.11, GREEN),
            Ground::Pill => p.plate(area, area.3 / 2.0, GREEN),
            Ground::Paper(n) => {
                let k = f32::from(n);
                let shade = (area.0 + s * 0.02, area.1 + s * 0.05, area.2, area.3);
                let soft = s * 0.07;
                let d = print::boxed(shade, 0.0);
                p.all(|x, y| (BLUE, (0.5 - d(x, y) / soft).clamp(0.0, 1.0) * 0.7));
                // Scissors never cut quite straight.
                let slant = [0.03, -0.024, 0.018, -0.034][usize::from(n) % 4];
                let edge = move |x: f32, y: f32| {
                    let (u, v) = (x - area.0 - area.2 / 2.0, y - area.1 - area.3 / 2.0);
                    let top = -area.3 / 2.0 + u * slant + (u * 0.013 + k).sin() * s * 0.008;
                    let foot = area.3 / 2.0 - u * slant * 0.7;
                    let side = area.2 / 2.0 - v * slant * 1.5;
                    (top - v).max(v - foot).max(u.abs() - side)
                };
                p.fill((0.0, 0.0, wide, tall), edge, GREEN);
            }
            Ground::Window => {
                let (x, w) = (m * 0.35, wide - m * 0.7);
                let line = (s * 0.02).round().max(1.0);
                let bar = (s * 0.17).round();
                let (top, foot) = (m - s * 0.3, m + s * 1.24);
                p.rect((x, top, w, foot - top), BLUE);
                p.rect((x + line, top + bar, w - 2.0 * line, foot - top - bar - line), GREEN);
                let d = (bar * 0.56).round();
                for i in 0..3 {
                    let x = x + w - (i + 1) as f32 * (d + line * 2.0) - line;
                    p.rect((x, top + ((bar - d) / 2.0).round(), d, d), GREEN);
                }
            }
            Ground::Stepped => {
                let by = (s * 0.0625).round().max(1.0);
                p.put(&b, m + by, m + by, BLUE);
            }
            Ground::Carved => {
                let by = (s * 0.014).max(1.0);
                p.put(&b, m - by, m - by, BLUE);
                p.put(&b, m + by, m + by, GREEN);
            }
            Ground::Outlined | Ground::None => {}
        }
        p.put(&b, m, m, RED);
    })?;
    if job.ground == Ground::Outlined {
        outline(&mut mask, s * 0.05, (s * 0.045, s * 0.07));
    }
    let sharp = in_colour(&mask, job, m);
    // Out of focus nobody sees that they are small.
    use image::imageops::{blur, resize, FilterType::Triangle};
    let less = |k: u32| {
        let (w, h) = ((mask.width() / k).max(2), (mask.height() / k).max(2));
        resize(&mask, w, h, Triangle)
    };
    let ghost = in_colour(&blur(&less(5), s * 0.012), job, m / 5.0);
    let light = blur(&less(8), (s * 0.0125).max(0.5));
    let (w, h) = light.dimensions();
    let bright = |x: u32, y: u32, p: &image::Rgba<u8>| {
        // Letters and what they lie on, but not their shadow. It fades before the picture ends.
        let a = p.0[0].saturating_add(if job.inks[1].a > 0.5 { p.0[1] } else { 0 });
        let near = x.min(w - 1 - x).min(y).min(h - 1 - y) as f32;
        let k = super::soft(near / (s * 0.017).max(2.0));
        ((f32::from(a) * 1.35 - 5.0) * k).clamp(0.0, 255.0) as u8
    };
    let light =
        light.enumerate_pixels().flat_map(|(x, y, p)| [255, 255, 255, bright(x, y, p)]).collect();
    Some([sharp, ghost, (w, h, light)])
}

fn in_colour(mask: &RgbaImage, job: &Job, m: f32) -> Pixels {
    let (w, h) = mask.dimensions();
    let tall = (h as f32 - 2.0 * m).max(1.0);
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for (_, y, p) in mask.enumerate_pixels() {
        let main = match job.down {
            Some(to) => mix(job.inks[0], to, ((y as f32 - m) / tall).clamp(0.0, 1.0)),
            None => job.inks[0],
        };
        let inks = [main, job.inks[1], job.inks[2]];
        let (mut c, mut a) = ([0.0f32; 3], 0.0f32);
        for (ink, k) in inks.iter().zip(p.0) {
            let k = f32::from(k) / 255.0 * ink.a;
            for (to, v) in c.iter_mut().zip([ink.r, ink.g, ink.b]) {
                *to += v * k;
            }
            a += k;
        }
        let one = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
        let c = if a > 0.001 { c.map(|v| v / a) } else { [main.r, main.g, main.b] };
        px.extend([one(c[0]), one(c[1]), one(c[2]), one(a)]);
    }
    (w, h, px)
}

/// Draws a line this thick around the red letters, and the same shape again as a shadow.
fn outline(mask: &mut RgbaImage, thick: f32, by: (f32, f32)) {
    let (w, h) = (mask.width() as usize, mask.height() as usize);
    let far = distance(&mask.pixels().map(|p| p.0[0] > 127).collect::<Vec<_>>(), w, h);
    let line = |x: f32, y: f32| {
        if x < 0.0 || y < 0.0 || x >= w as f32 || y >= h as f32 {
            return 0.0;
        }
        (thick + 0.5 - far[y as usize * w + x as usize]).clamp(0.0, 1.0)
    };
    for (x, y, p) in mask.enumerate_pixels_mut() {
        let (x, y) = (x as f32, y as f32);
        let red = f32::from(p.0[0]) / 255.0;
        let green = line(x, y) * (1.0 - red);
        let blue = line(x - by.0.round(), y - by.1.round()) * (1.0 - red - green).max(0.0);
        p.0 = [p.0[0], (green * 255.0) as u8, (blue * 255.0) as u8, 255];
    }
}

/// How far every pixel is from the next one that is set.
fn distance(on: &[bool], w: usize, h: usize) -> Vec<f32> {
    const FAR: f32 = 1e9;
    let mut d: Vec<f32> = on.iter().map(|o| if *o { 0.0 } else { FAR }).collect();
    let line = |f: &[f32]| -> Vec<f32> {
        let n = f.len();
        let (mut v, mut z) = (vec![0usize; n], vec![0.0f32; n + 1]);
        let mut k = 0;
        (z[0], z[1]) = (-FAR, FAR);
        for q in 1..n {
            loop {
                let p = v[k];
                let s = ((f[q] + (q * q) as f32) - (f[p] + (p * p) as f32)) / (2 * (q - p)) as f32;
                if s <= z[k] && k > 0 {
                    k -= 1;
                    continue;
                }
                if s > z[k] {
                    k += 1;
                }
                (v[k], z[k], z[k + 1]) = (q, if k == 0 { -FAR } else { s }, FAR);
                break;
            }
        }
        k = 0;
        (0..n)
            .map(|q| {
                while z[k + 1] < q as f32 {
                    k += 1;
                }
                (q as f32 - v[k] as f32).powi(2) + f[v[k]]
            })
            .collect()
    };
    for x in 0..w {
        let col: Vec<f32> = (0..h).map(|y| d[y * w + x]).collect();
        for (y, v) in line(&col).into_iter().enumerate() {
            d[y * w + x] = v;
        }
    }
    for y in 0..h {
        let row = line(&d[y * w..(y + 1) * w]);
        d[y * w..(y + 1) * w].copy_from_slice(&row);
    }
    d.iter().map(|v| v.sqrt()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_are_right() {
        let mut on = vec![false; 25];
        on[12] = true;
        let d = distance(&on, 5, 5);
        assert_eq!((d[12], d[13], d[2]), (0.0, 1.0, 2.0));
        assert!((d[0] - 8f32.sqrt()).abs() < 0.01);
    }

    #[test]
    fn a_word_becomes_three_pictures() {
        let job = Job {
            text: "Hello".into(),
            font: Font::DEFAULT,
            size: 60.0,
            inks: [Color::WHITE, Color::BLACK, Color::BLACK],
            down: None,
            ground: Ground::Outlined,
        };
        let [whole, ghost, halo] = bake(&job).unwrap();
        assert!(ghost.0 < whole.0 / 4 && halo.0 < whole.0 / 7);
        let pic = printed(job).unwrap();
        let key = pic.sharp.key.clone();
        let (w, h, pixels) = fresh(&key).unwrap();
        assert!(w < whole.0 && h < whole.1, "nothing empty is kept");
        assert!(fresh(&key).is_none(), "the pixels are given away");
        assert_eq!(again(&key).unwrap(), (w, h, pixels.clone()), "and can be made again");
        let light = fresh(&pic.halo.key).unwrap();
        assert!(light.2.chunks(4).all(|p| p[..3] == [255; 3]), "light has no colour of its own");
        assert_eq!(light.2[3], 0, "and ends before the picture does");
        drop(pic);
        assert!(again(&key).is_none());
        assert!(pixels.chunks(4).any(|p| p[3] == 255), "something is drawn");
        assert!(pixels.chunks(4).any(|p| p[3] == 0), "and the rest is clear");
    }

    #[test]
    fn sprites_are_white_and_fill_their_picture() {
        use Sprite::*;
        let all = [Soft, Disc, Square, Plus, Streak, Sheet, Star, Drop, Petal, Suit(0), Suit(1)];
        for s in all.into_iter().chain([Suit(2), Suit(3), Ring]) {
            let px = stamped(s).2;
            assert!(px.chunks(4).any(|p| p[3] > 200), "{s:?}");
            assert!(px[3] < 40, "{s:?} has a corner");
        }
        let handle = sprite(Soft);
        let Handle::Path(_, key) = &handle else { panic!() };
        assert!(fresh(key).is_none() && again(key).is_some());
    }
}
