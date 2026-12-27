//! The statues on Home. Each is an engraving with lines and body stored apart, so it can be drawn
//! in the wallpaper's colours at the exact size needed.

use iced::widget::image::Handle;
use iced::Color;
use image::imageops::{resize, FilterType};

/// The lines show where light falls, or with `light` where the shadows are. On the opposite
/// background the two are swapped.
pub struct Figure {
    pub key: &'static str,
    pub name: &'static str,
    light: bool,
    webp: &'static [u8],
}

macro_rules! figures {
    ($($key:literal $name:literal $light:literal),+ $(,)?) => {
        pub const FIGURES: &[Figure] = &[$(Figure {
            key: $key,
            name: $name,
            light: $light,
            webp: include_bytes!(concat!("../assets/stone/", $key, ".webp")),
        }),+];
    };
}
figures! {
    "muse" "Terpsichore" false,
    "goddess" "Goddess" true,
    "orpheus" "Orpheus" false,
    "viol" "Orpheus and Cerberus" false,
    "harpist" "Harp player" false,
    "apollo" "Apollo" false,
    "aphrodite" "Aphrodite" false,
    "kore" "Kore" false,
    "gorgon" "Gorgon" false,
    "emperor" "Vespasian" false,
    "lion" "Lion" false,
}

pub fn figure(choice: &str, song: &str, light: bool) -> usize {
    if let Some(i) = FIGURES.iter().position(|f| f.key == choice) {
        return i;
    }
    if choice == "each" && !song.is_empty() {
        let n = song.bytes().fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32);
        return (n >> 3) as usize % FIGURES.len();
    }
    usize::from(light)
}

/// By itself, one for each song, every statue, the cover, and round again.
pub fn next(now: &str, back: bool) -> &'static str {
    let mut all = vec!["", "each"];
    all.extend(FIGURES.iter().map(|f| f.key));
    all.push("cover");
    let at = all.iter().position(|k| *k == now).unwrap_or(0);
    all[(at + if back { all.len() - 1 } else { 1 }) % all.len()]
}
pub fn name(choice: &str) -> &'static str {
    match FIGURES.iter().find(|f| f.key == choice) {
        Some(f) => f.name,
        None if choice == "each" => "One for each song",
        None if choice == "cover" => "Album cover and video",
        None => "By itself",
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    pub who: usize,
    pub light: bool,
    pub ink: Color,
    pub body: Color,
    pub height: u32,
}

#[derive(Debug, Clone)]
pub struct Statue {
    pub spec: Spec,
    pub handle: Handle,
    pub aspect: f32,
}

pub async fn carve(spec: Spec) -> Option<Statue> {
    tokio::task::spawn_blocking(move || render(spec)).await.ok().flatten()
}

pub fn render(spec: Spec) -> Option<Statue> {
    let (w, h, px, aspect) = ink(&spec)?;
    Some(Statue { spec, handle: Handle::from_rgba(w, h, px), aspect })
}

pub fn ink(spec: &Spec) -> Option<(u32, u32, Vec<u8>, f32)> {
    let f = FIGURES.get(spec.who)?;
    let raw = image::load_from_memory(f.webp).ok()?.to_rgba8();
    let aspect = raw.width() as f32 / raw.height() as f32;
    let h = spec.height.clamp(64, raw.height());
    let mut img = resize(&raw, ((h as f32 * aspect) as u32).max(1), h, FilterType::CatmullRom);
    drop(raw);
    let part = |a: f32, b: f32, k: f32| ((a + (b - a) * k) * 255.0).round() as u8;
    for (_, y, px) in img.enumerate_pixels_mut() {
        let line = px[0] as f32 / 255.0;
        let line = if f.light == spec.light { line } else { 1.0 - line };
        let left = (h - y) as f32 / (h as f32 * 0.24);
        let a = px[3] as f32 * left.min(1.0).powi(2) * spec.ink.a;
        let (i, b) = (spec.ink, spec.body);
        px.0 = [part(b.r, i.r, line), part(b.g, i.g, line), part(b.b, i.b, line), a as u8];
    }
    let (w, h) = img.dimensions();
    Some((w, h, img.into_raw(), aspect))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_statue_is_inked_in_the_colours_asked_for() {
        let check = |who: usize, f: &Figure| {
            for light in [false, true] {
                let (ink, body) = (Color::from_rgb8(255, 0, 0), Color::from_rgb8(0, 0, 255));
                let s = render(Spec { who, light, ink, body, height: 200 }).unwrap();
                let Handle::Rgba { width, height, pixels, .. } = &s.handle else { panic!() };
                assert_eq!(*height, 200, "{}", f.key);
                assert!((*width as f32 / 200.0 - s.aspect).abs() < 0.01);
                let has = |f: fn(&[u8]) -> bool| pixels.chunks_exact(4).any(f);
                let both = has(|p| p[0] > 215 && p[3] > 230) && has(|p| p[2] > 215 && p[3] > 230);
                assert!(both, "{} has lines and what is between them", f.key);
                assert!(pixels.chunks_exact(4).all(|p| p[1] == 0), "no colour of its own");
                assert_eq!(pixels[3], 0, "clear around it");
            }
        };
        let all: Vec<_> = FIGURES.iter().enumerate().collect();
        std::thread::scope(|s| {
            for some in all.chunks(all.len().div_ceil(3)) {
                s.spawn(|| some.iter().for_each(|(who, f)| check(*who, f)));
            }
        });
    }

    #[test]
    fn choices_go_round_and_songs_have_their_own() {
        let mut seen = vec![""];
        while seen.len() < 40 {
            match next(seen.last().unwrap(), false) {
                "" => break,
                k => seen.push(k),
            }
        }
        assert_eq!(seen.len(), FIGURES.len() + 3);
        for (i, k) in seen.iter().enumerate().skip(1) {
            assert_eq!(next(k, true), seen[i - 1]);
        }
        assert_eq!((figure("", "a", false), figure("nobody", "a", true)), (0, 1));
        assert_eq!(FIGURES[figure("lion", "a", false)].key, "lion");
        assert_eq!(figure("each", "abc", false), figure("each", "abc", true));
        let songs = ["dQw4w9WgXcQ", "aaa", "bbb", "c1", "d2", "e3", "f4"];
        let some: std::collections::HashSet<_> =
            songs.iter().map(|s| figure("each", s, false)).collect();
        assert!(some.len() > 3);
    }
}
