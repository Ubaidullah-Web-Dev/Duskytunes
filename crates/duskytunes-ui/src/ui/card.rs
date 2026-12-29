//! The lyric card dialog: pick a few lines and save or copy them as a picture. `paint` draws the
//! picture on a worker thread.

use super::kit::*;
use crate::app::{text, App, Dialog, Message};
use crate::face::{self, Face};
use crate::playback::ToastKind;
use crate::stone;
use crate::theme::{self, alpha, fs, mix};
use crate::widgets::{icon, label};
use iced::advanced::graphics::text::{cosmic_text as ct, font_system};
use iced::widget::image::Handle;
use iced::widget::{column, container, image as picture, row};
use iced::{Color, ContentFit, Fill, Task};
use image::RgbaImage;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;

const MOST: usize = 5;
pub const SIZES: [(&str, &str, (u32, u32)); 3] = [
    ("portrait", "Portrait", (1080, 1350)),
    ("square", "Square", (1080, 1080)),
    ("story", "Story", (1080, 1920)),
];

#[derive(Debug, Clone)]
pub enum C {
    Open,
    Line(usize),
    Size(&'static str),
    Statue,
    Painted(u64, Option<Arc<RgbaImage>>),
    Save,
    Copy,
    Done(Result<String, String>),
    /// A card about the recap that is open.
    Recap,
    /// Which of its pages.
    Page(usize),
}

#[derive(Default)]
pub struct Card {
    pub from: usize,
    pub n: usize,
    /// The card keeps its own song, even when the next one starts.
    song: Value,
    lines: Vec<(usize, String)>,
    look: Option<(Face, [Color; 3])>,
    pub size: usize,
    pub statue: Option<usize>,
    turn: u64,
    pub shown: Option<Handle>,
    done: Option<Arc<RgbaImage>>,
    /// What the recap holds, if the card is about that and not about a song.
    recap: Option<Value>,
    page: usize,
}

#[derive(Debug, Clone)]
pub struct Spec {
    pub size: (u32, u32),
    pub lines: Vec<String>,
    pub title: String,
    pub artists: String,
    pub cover: Option<(u32, u32, Vec<u8>)>,
    pub who: usize,
    pub light: bool,
    pub paper: Color,
    pub ink: Color,
    pub accent: Color,
    pub face: Face,
    pub chord: [Color; 6],
    pub tones: [Color; 4],
    pub sky: [Color; 8],
    pub wood: (Color, Color),
    /// The words of a recap. Its pictures come after they were loaded.
    pub sum: Option<super::sheet::Sum>,
}

/// A line next to the selection is added, one at either end is removed, and any other starts a new
/// selection.
fn choose(from: usize, n: usize, hit: usize) -> (usize, usize) {
    let end = from + n;
    if n > 0 && hit + 1 == from && n < MOST {
        (hit, n + 1)
    } else if n > 0 && hit == end && n < MOST {
        (from, n + 1)
    } else if n > 1 && hit == from {
        (from + 1, n - 1)
    } else if n > 1 && hit + 1 == end {
        (from, n - 1)
    } else {
        (hit, 1)
    }
}

impl App {
    pub fn card_lines(&self) -> Vec<(usize, String)> {
        let all = self.lyrics.song.lines.iter().map(|l| l.text()).enumerate();
        all.filter(|(_, t)| !t.is_empty()).collect()
    }

    pub fn card(&mut self, c: C) -> Task<Message> {
        match c {
            C::Open => {
                if self.pb.now.is_none() || self.card_lines().is_empty() {
                    return self.say("This song has no lyrics to put on a card", ToastKind::Info);
                }
                let ms = self.lyric_pos_ms();
                let lines = &self.lyrics.song.lines;
                let now = lines
                    .iter()
                    .rposition(|l| !l.text().is_empty() && l.starts().is_some_and(|t| t <= ms));
                let first = self.card_lines()[0].0;
                self.card = Card {
                    from: now.unwrap_or(first),
                    n: 1,
                    song: self.pb.now.clone().unwrap_or_default(),
                    lines: self.card_lines(),
                    turn: self.card.turn,
                    ..Card::default()
                };
                self.dialog = Some(Dialog::Card);
            }
            C::Line(i) => {
                // Only count lines with words, so an empty line does not split the selection.
                let at: Vec<usize> = self.card.lines.iter().map(|l| l.0).collect();
                let place = |i: usize| at.iter().position(|a| *a == i);
                let (Some(from), Some(hit)) = (place(self.card.from), place(i)) else {
                    return Task::none();
                };
                let (from, n) = choose(from, self.card.n, hit);
                (self.card.from, self.card.n) = (at[from], n);
            }
            C::Recap => {
                let Some(d) = self.recap.data.clone() else { return Task::none() };
                self.card = Card {
                    recap: Some(d),
                    size: self.card.size,
                    turn: self.card.turn,
                    ..Card::default()
                };
                self.dialog = Some(Dialog::Card);
            }
            C::Page(n) => self.card.page = n,
            C::Size(k) => {
                self.card.size = SIZES.iter().position(|s| s.0 == k).unwrap_or(0);
            }
            C::Statue => {
                let now = self.card.statue.unwrap_or(self.statue_now());
                self.card.statue = Some((now + 1) % stone::FIGURES.len());
            }
            C::Painted(turn, img) => {
                if let Some(i) = img.filter(|_| turn == self.card.turn) {
                    let small = image::imageops::thumbnail(&*i, i.width() / 2, i.height() / 2);
                    let (w, h) = small.dimensions();
                    self.card.shown = Some(Handle::from_rgba(w, h, small.into_raw()));
                    self.card.done = Some(i);
                }
                return Task::none();
            }
            C::Save | C::Copy => {
                let Some(img) = self.card.done.clone() else { return Task::none() };
                let name = match &self.card.recap {
                    Some(d) => format!("Recap {}", super::recap::name(text(d, "period"))),
                    None => text(&self.card.song, "title").to_string(),
                };
                let name = file_name(&name);
                let copy = matches!(c, C::Copy);
                let work = async move {
                    if copy {
                        copied(img).await
                    } else {
                        saved(img, name).await
                    }
                };
                return Task::perform(work, |r| Message::Card(C::Done(r)));
            }
            C::Done(r) => {
                return match r {
                    Ok(s) => self.say(s, ToastKind::Success),
                    Err(e) => self.say(e, ToastKind::Error),
                }
            }
        }
        self.paint_card()
    }

    pub fn card_follow(&mut self) -> Task<Message> {
        let open = matches!(self.dialog, Some(Dialog::Card));
        if !open || self.recolouring() || self.card.look == Some(self.card_look()) {
            return Task::none();
        }
        self.paint_card()
    }
    fn card_look(&self) -> (Face, [Color; 3]) {
        (face::now(), [self.look.p.paper, self.look.p.ink, self.look.accent])
    }

    fn paint_card(&mut self) -> Task<Message> {
        self.card.look = Some(self.card_look());
        let now = &self.card.song;
        let lines = self.card.lines.clone();
        let first = lines.iter().position(|l| l.0 == self.card.from).unwrap_or(0);
        let chosen = lines.into_iter().skip(first).take(self.card.n).map(|l| l.1).collect();
        let p = &self.look.p;
        let mut spec = Spec {
            size: SIZES[self.card.size].2,
            lines: chosen,
            title: text(now, "title").to_string(),
            artists: text(now, "artists").to_string(),
            cover: None,
            who: self.card.statue.unwrap_or(self.statue_now()),
            light: !self.look.paper_dark(),
            paper: p.paper,
            ink: p.ink,
            accent: self.look.accent,
            face: face::now(),
            chord: face::chord(&self.look.t, self.look.accent),
            tones: face::containers(&self.look.t, self.look.accent),
            sky: super::faces::sky(self, 0),
            wood: super::faces::wood(self),
            sum: self.card.recap.as_ref().map(|d| super::sheet::Sum::from(d, self.card.page)),
        };
        self.card.turn += 1;
        let turn = self.card.turn;
        let url = crate::art::thumb(
            text(now, "thumbnail"),
            if spec.face == Face::Lithic { 240.0 } else { 720.0 },
        );
        let work = async move {
            match &mut spec.sum {
                Some(sum) => sum.load().await,
                None => spec.cover = crate::art::picture(url).await,
            }
            tokio::task::spawn_blocking(move || match spec.face {
                _ if spec.sum.is_some() => super::sheet::paint(&spec),
                Face::Lithic => paint(&spec),
                _ => super::print::paint(&spec),
            })
            .await
            .ok()
            .flatten()
            .map(Arc::new)
        };
        Task::perform(work, move |i| Message::Card(C::Painted(turn, i)))
    }
}

fn file_name(title: &str) -> String {
    let safe: String = title
        .chars()
        .map(|c| if c.is_alphanumeric() || " -_'".contains(c) { c } else { ' ' })
        .take(60)
        .collect();
    let safe = safe.split_whitespace().collect::<Vec<_>>().join(" ");
    format!("{} {}", if safe.is_empty() { "Lyrics" } else { &safe }, crate::clock::now_ms() as u64)
}

fn png(img: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

/// The Pictures folder, whatever it is called in the user's language.
fn pictures() -> PathBuf {
    let dirs = std::fs::read_to_string(theme::config_home().join("user-dirs.dirs"));
    let own = dirs.ok().and_then(|t| {
        let line = t.lines().find_map(|l| l.trim().strip_prefix("XDG_PICTURES_DIR="))?;
        let path = line.trim_matches('"');
        Some(match path.strip_prefix("$HOME/") {
            Some(rest) => theme::home().join(rest),
            None => PathBuf::from(path),
        })
    });
    own.filter(|p| p.is_absolute()).unwrap_or_else(|| theme::home().join("Pictures"))
}

async fn saved(img: Arc<RgbaImage>, name: String) -> Result<String, String> {
    let work = move || {
        let dir = pictures().join("Duskytunes");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        std::fs::write(dir.join(format!("{name}.png")), png(&img)?).map_err(|e| e.to_string())?;
        let home = theme::home();
        let short = dir.strip_prefix(&home).map_or(dir.clone(), |d| PathBuf::from("~").join(d));
        Ok(format!("Card saved in {}", short.display()))
    };
    tokio::task::spawn_blocking(work).await.map_err(|e| e.to_string())?
}

async fn copied(img: Arc<RgbaImage>) -> Result<String, String> {
    use tokio::io::AsyncWriteExt;
    let bytes =
        tokio::task::spawn_blocking(move || png(&img)).await.map_err(|e| e.to_string())??;
    let tools: [(&str, &[&str]); 2] = [
        ("wl-copy", &["--type", "image/png"]),
        ("xclip", &["-selection", "clipboard", "-t", "image/png"]),
    ];
    for (tool, args) in tools {
        let mut cmd = tokio::process::Command::new(tool);
        cmd.args(args).stdin(std::process::Stdio::piped());
        cmd.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        let Ok(mut child) = cmd.spawn() else { continue };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(&bytes).await;
        }
        // wl-copy keeps running in the background to hand the picture over when it is pasted.
        if child.wait().await.is_ok_and(|s| s.success()) {
            return Ok("Card copied".into());
        }
    }
    Err("Copying a picture needs wl-clipboard".into())
}

pub fn blend(img: &mut RgbaImage, x: i32, y: i32, c: Color, a: f32) {
    if a <= 0.0 || x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    let p = img.get_pixel_mut(x as u32, y as u32);
    for (v, to) in p.0.iter_mut().zip([c.r, c.g, c.b]) {
        *v = (*v as f32 + (to * 255.0 - *v as f32) * a.min(1.0)).round() as u8;
    }
}

pub fn slab(img: &mut RgbaImage, (x, y, w, h): (f32, f32, f32, f32), c: Color, a: f32) {
    for py in y.floor() as i32..(y + h).ceil() as i32 {
        let down = ((y + h).min(py as f32 + 1.0) - y.max(py as f32)).clamp(0.0, 1.0);
        for px in x.floor() as i32..(x + w).ceil() as i32 {
            let along = ((x + w).min(px as f32 + 1.0) - x.max(px as f32)).clamp(0.0, 1.0);
            blend(img, px, py, c, a * down * along);
        }
    }
}

fn set(
    fonts: &mut ct::FontSystem,
    s: &str,
    font: iced::Font,
    size: f32,
    line: f32,
    w: f32,
) -> (ct::Buffer, f32, f32) {
    let mut b = ct::Buffer::new(fonts, ct::Metrics::new(size, size * line));
    b.set_size(fonts, Some(w), None);
    let family = match font.family {
        iced::font::Family::Name(n) => ct::Family::Name(n),
        _ => ct::Family::SansSerif,
    };
    let weight = if font.weight == iced::font::Weight::Semibold { 600 } else { 400 };
    let attrs = ct::Attrs::new().family(family).weight(ct::Weight(weight));
    b.set_text(fonts, s, &attrs, ct::Shaping::Advanced, None);
    b.shape_until_scroll(fonts, false);
    let (mut tall, mut wide) = (0.0f32, 0.0f32);
    for r in b.layout_runs() {
        tall = tall.max(r.line_top + r.line_height);
        wide = wide.max(r.line_w);
    }
    (b, tall, wide)
}

/// The sun, the statue in front of it and the carved frame.
pub fn ground(s: &Spec) -> Option<RgbaImage> {
    let (w, h) = s.size;
    let (wf, hf) = (w as f32, h as f32);
    let ground = image::Rgba([
        (s.paper.r * 255.0) as u8,
        (s.paper.g * 255.0) as u8,
        (s.paper.b * 255.0) as u8,
        255,
    ]);
    let mut img = RgbaImage::from_pixel(w, h, ground);

    let (sx, sy, r) = (wf * 0.62, hf * 0.36, wf * 0.31);
    for y in 0..h {
        for x in 0..w {
            let d = ((x as f32 - sx).powi(2) + (y as f32 - sy).powi(2)).sqrt() / (wf * 0.95);
            blend(&mut img, x as i32, y as i32, s.accent, 0.2 * (1.0 - d).max(0.0).powi(2));
        }
    }
    const LEVELS: usize = 34;
    let pitch = 2.0 * r / LEVELS as f32;
    for i in 0..LEVELS {
        let y = (i as f32 + 0.5) * pitch - r;
        let half = (r * r - y * y).max(0.0).sqrt();
        let thick = pitch * (0.84 - 0.6 * i as f32 / LEVELS as f32);
        slab(&mut img, (sx - half, sy + y - thick / 2.0, half * 2.0, thick), s.accent, 0.9);
    }

    let body = if s.light {
        mix(s.paper, Color::WHITE, 0.35)
    } else {
        Color::from_rgb(s.paper.r * 0.3, s.paper.g * 0.3, s.paper.b * 0.3)
    };
    let ink = if s.light { s.ink } else { mix(s.ink, Color::WHITE, 0.15) };
    let mut fig = stone::Spec { who: s.who, light: s.light, ink, body, height: (hf * 0.8) as u32 };
    let (mut fw, mut fh, mut px, aspect) = stone::ink(&fig)?;
    if fw as f32 > wf * 0.86 {
        fig.height = (wf * 0.86 / aspect) as u32;
        (fw, fh, px, _) = stone::ink(&fig)?;
    }
    let left = (sx + wf * 0.05 - fw as f32 / 2.0).min(wf - fw as f32 * 0.94) as i32;
    let top = h as i32 - fh as i32 - (hf * 0.1) as i32;
    for (i, p) in px.chunks_exact(4).enumerate() {
        let (x, y) = ((i as u32 % fw) as i32, (i as u32 / fw) as i32);
        let c = Color::from_rgb8(p[0], p[1], p[2]);
        blend(&mut img, left + x, top + y, c, p[3] as f32 / 255.0);
    }

    for y in 0..h {
        let v = (y as f32 / hf - 0.34).max(0.0) / 0.4;
        for x in 0..w {
            let side = (1.0 - x as f32 / (wf * 0.95)).clamp(0.0, 1.0);
            let a = (v.min(1.0) * (0.5 + 0.5 * side)).max(0.0) * 0.93;
            blend(&mut img, x as i32, y as i32, s.paper, a);
        }
    }
    for (d, t, a) in [(30.0, 3.0, 0.55), (42.0, 1.5, 0.3)] {
        let cut = 26.0;
        let (x0, y0, x1, y1) = (d, d, wf - d, hf - d);
        slab(&mut img, (x0 + cut, y0, x1 - x0 - cut * 2.0, t), s.ink, a);
        slab(&mut img, (x0 + cut, y1 - t, x1 - x0 - cut * 2.0, t), s.ink, a);
        slab(&mut img, (x0, y0 + cut, t, y1 - y0 - cut * 2.0), s.ink, a);
        slab(&mut img, (x1 - t, y0 + cut, t, y1 - y0 - cut * 2.0), s.ink, a);
        for k in 0..(cut as i32 * 2) {
            let k = k as f32 / 2.0;
            for (x, y) in [
                (x0 + k, y0 + cut - k),
                (x1 - t - k, y0 + cut - k),
                (x0 + k, y1 - t - cut + k),
                (x1 - t - k, y1 - t - cut + k),
            ] {
                slab(&mut img, (x, y, t, t), s.ink, a * 0.6);
            }
        }
    }
    Some(img)
}

pub fn paint(s: &Spec) -> Option<RgbaImage> {
    let mut img = ground(s)?;
    let (wf, hf) = (s.size.0 as f32, s.size.1 as f32);
    let margin = wf * 0.085;
    let mut lock = font_system().write().ok()?;
    let fonts = lock.raw();
    let mut cache = ct::SwashCache::new();
    let mut write = |img: &mut RgbaImage,
                     fonts: &mut ct::FontSystem,
                     b: &ct::Buffer,
                     x: f32,
                     y: f32,
                     c: Color| {
        let ink = ct::Color::rgb((c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8);
        b.draw(fonts, &mut cache, ink, |px, py, pw, ph, col| {
            let c = Color::from_rgb8(col.r(), col.g(), col.b());
            for dy in 0..ph as i32 {
                for dx in 0..pw as i32 {
                    blend(img, x as i32 + px + dx, y as i32 + py + dy, c, col.a() as f32 / 255.0);
                }
            }
        });
    };
    let titles = theme::display();
    let line = if s.light { 1.12 } else { 0.98 };

    let cover = 124.0;
    let foot = hf - margin - cover;
    let mut x = margin;
    if let Some((cw, ch, px)) = &s.cover {
        if let Some(c) = RgbaImage::from_raw(*cw, *ch, px.clone()) {
            let n = c.width().min(c.height());
            let sq = image::imageops::crop_imm(&c, (c.width() - n) / 2, (c.height() - n) / 2, n, n);
            let to = cover as u32;
            let c = image::imageops::resize(
                &sq.to_image(),
                to,
                to,
                image::imageops::FilterType::CatmullRom,
            );
            for (px, py, p) in c.enumerate_pixels() {
                let (a, b) = (px.min(to - 1 - px), py.min(to - 1 - py));
                if a + b >= 12 {
                    let col = Color::from_rgb8(p[0], p[1], p[2]);
                    blend(
                        &mut img,
                        (margin + px as f32) as i32,
                        (foot + py as f32) as i32,
                        col,
                        1.0,
                    );
                }
            }
            x += cover + 28.0;
        }
    }
    let room = wf - margin - x;
    let one = |s: &str, em: f32| -> String {
        let n = (room / em) as usize;
        if s.chars().count() <= n {
            return s.to_string();
        }
        format!("{}\u{2026}", s.chars().take(n.saturating_sub(1)).collect::<String>().trim_end())
    };
    let (name, th, _) = set(fonts, &one(&s.title, 22.0), titles, 50.0, 1.1, room);
    let (by, bh, _) = set(fonts, &one(&s.artists, 17.0), theme::ui(), 30.0, 1.25, room);
    let y = foot + (cover - th - bh - 6.0) / 2.0;
    write(&mut img, fonts, &name, x, y, s.ink);
    write(&mut img, fonts, &by, x, y + th + 6.0, mix(s.ink, s.paper, 0.3));

    let words = s.lines.join("\n");
    let wide = wf - margin * 2.0;
    let tall = hf * 0.5;
    let mut size = 136.0;
    let (b, t) = loop {
        let (b, t, w) = set(fonts, &words, titles, size, line, wide);
        if (t <= tall && w <= wide) || size < 34.0 {
            break (b, t);
        }
        size *= 0.94;
    };
    let y = foot - 52.0 - t;
    slab(&mut img, (margin, y - 34.0, 92.0, 6.0), s.accent, 1.0);
    write(&mut img, fonts, &b, margin, y, s.ink);

    let (brand, _, _) = set(fonts, "Duskytunes", titles, 34.0, 1.1, wide);
    write(&mut img, fonts, &brand, margin, margin - 14.0, alpha(mix(s.ink, s.paper, 0.35), 1.0));
    Some(img)
}

pub const SHEET_W: f32 = 940.0;

pub fn view(app: &App) -> El<'_> {
    let l = &app.look;
    let c = &app.card;
    let name = if c.recap.is_some() { "Share your recap" } else { "Lyric card" };
    let head = super::float::head(l, name, Message::CloseOverlay);
    let room = SHEET_W.min(app.size.width - 48.0) - 48.0;
    let all = (app.size.height - 190.0).max(260.0);
    let (_, _, (cw, ch)) = SIZES[c.size];
    let aspect = cw as f32 / ch as f32;
    let side_by_side = room >= 600.0;
    let tall = if side_by_side { all.min(620.0) } else { (all * 0.5).clamp(170.0, 420.0) };
    let most = if side_by_side { (room - 24.0 - 330.0).min(room * 0.54) } else { room };
    let wide = (tall * aspect).min(most).floor();
    let shown: El = match &c.shown {
        Some(h) => picture(h.clone())
            .width(wide)
            .height(wide / aspect)
            .content_fit(ContentFit::Contain)
            .into(),
        None => container(icon("loading", 44.0).color(l.accent))
            .center_x(wide)
            .center_y(wide / aspect)
            .into(),
    };
    let chosen: Vec<usize> = {
        let all = &c.lines;
        let first = all.iter().position(|a| a.0 == c.from).unwrap_or(0);
        all.iter().skip(first).take(c.n).map(|a| a.0).collect()
    };
    let rows = c.lines.iter().map(|(i, t)| {
        let i = *i;
        let on = chosen.contains(&i);
        let (ground, on_it) = filled(l);
        let ink = if on { on_it } else { l.p.ink };
        let t = label(t).size(fs::MD).color(ink).fill();
        let r = container(t).padding([0, 12]);
        row_btn(l, r, 36.0, on.then_some(ground), None, Message::Card(C::Line(i)))
    });
    let list = super::frame::vscroll(l, "dialog-list", column(rows).spacing(2));
    let sizes: Vec<El<'static>> = SIZES
        .iter()
        .map(|(k, name, _)| chip(l, name, SIZES[c.size].0 == *k, Message::Card(C::Size(k))))
        .collect();
    let mut tools: Vec<El<'static>> = Vec::new();
    if face::now() == Face::Lithic {
        let who = stone::FIGURES[c.statue.unwrap_or(app.statue_now())].name;
        tools.push(btn(l, Some("statue"), who, false, Message::Card(C::Statue)));
    }
    tools.push(btn(l, Some("queue"), "Copy", false, Message::Card(C::Copy)));
    tools.push(btn(l, Some("download"), "Save", true, Message::Card(C::Save)));
    let line = |of: Vec<El<'static>>| row(of).spacing(8).wrap().vertical_spacing(8);
    let tools = column![line(sizes), line(tools)].spacing(12);
    let hint =
        label("Up to five lines, next to each other").size(fs::SM).color(l.ink_muted()).fill();
    let side = match &c.recap {
        Some(_) => {
            let pages = super::sheet::PAGES.iter().enumerate().map(|(i, (name, words))| {
                let on = c.page == i;
                let (ground, on_it) = filled(l);
                let (ink, quiet) = match on {
                    true => (on_it, alpha(on_it, 0.8)),
                    false => (l.p.ink, l.ink_muted()),
                };
                let words = column![
                    label(*name).size(fs::MD).color(ink).fill(),
                    label(*words).size(fs::SM).color(quiet).fill()
                ];
                let words = container(words.spacing(2)).padding([0, 14]);
                let ground = on.then_some(ground);
                row_btn(l, words, 58.0, ground, Some(l.line_soft()), Message::Card(C::Page(i)))
            });
            let list = super::frame::vscroll(l, "dialog-list", column(pages).spacing(8));
            column![container(list).height(Fill), tools].spacing(12)
        }
        None => column![hint, container(list).height(Fill), tools].spacing(12),
    };
    let body: El = if side_by_side {
        let shown = container(shown).center_x(wide).center_y(tall);
        row![shown, side.width(Fill).height(tall)].spacing(24).into()
    } else {
        let under = (all - wide / aspect - 16.0).max(190.0);
        column![container(shown).center_x(Fill), side.height(under)].spacing(16).into()
    };
    column![head, body].spacing(16).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines_join_and_leave_at_the_ends() {
        assert_eq!(choose(4, 1, 5), (4, 2));
        assert_eq!(choose(4, 2, 3), (3, 3));
        assert_eq!(choose(3, 3, 3), (4, 2));
        assert_eq!(choose(3, 3, 5), (3, 2));
        assert_eq!(choose(3, 3, 4), (4, 1), "from the middle a new choice begins");
        assert_eq!(choose(3, 1, 9), (9, 1));
        assert_eq!(choose(3, MOST, 3 + MOST), (3 + MOST, 1));
    }

    #[test]
    fn a_card_holds_the_words_the_cover_and_the_statue() {
        {
            let mut f = font_system().write().unwrap();
            for b in theme::FONT_BYTES {
                f.load_font(std::borrow::Cow::Borrowed(b));
            }
        }
        let spec = |lines: &[&str], light: bool, size| Spec {
            size,
            lines: lines.iter().map(|s| s.to_string()).collect(),
            title: "A song with a rather long name that goes on".into(),
            artists: "Somebody".into(),
            cover: Some((60, 40, [0u8, 255, 0, 255].repeat(2400))),
            who: 0,
            light,
            paper: if light { Color::WHITE } else { Color::BLACK },
            ink: if light { Color::BLACK } else { Color::WHITE },
            accent: Color::from_rgb8(200, 30, 30),
            face: Face::Lithic,
            chord: [Color::WHITE; 6],
            tones: [Color::WHITE; 4],
            sky: [Color::WHITE; 8],
            wood: (Color::WHITE, Color::BLACK),
            sum: None,
        };
        for (light, size) in [(false, SIZES[0].2), (true, SIZES[1].2)] {
            let img =
                paint(&spec(&["Do I wanna know", "If this feeling flows both ways"], light, size))
                    .unwrap();
            assert_eq!(img.dimensions(), size);
            let green = img.pixels().filter(|p| p[1] > 200 && p[0] < 40).count();
            assert!(green > 14_000, "the cover is there: {green}");
            let bare = paint(&spec(&[], light, size)).unwrap();
            let words = img.pixels().zip(bare.pixels()).filter(|(a, b)| a != b).count();
            assert!(words > 20_000, "so are the words: {words}");
            if let Ok(dir) = std::env::var("CARD_OUT") {
                img.save(format!("{dir}/card-{light}.png")).unwrap();
            }
            for page in 0..3 {
                let sum = Some(crate::ui::sheet::tests::sum(page));
                let img = crate::ui::sheet::paint(&Spec { sum, ..spec(&[], light, size) }).unwrap();
                if let Ok(dir) = std::env::var("CARD_OUT") {
                    img.save(format!("{dir}/recap-lithic-{}-{page}.png", size.1)).unwrap();
                }
            }
        }
        assert!(file_name("AC/DC: \"T.N.T.\"").starts_with("AC DC T N T "));
    }
}
