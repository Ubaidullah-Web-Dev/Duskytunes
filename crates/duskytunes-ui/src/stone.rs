//! The statues on Home: Terpsichore with her lyre where it is dark, a goddess's marble head where it
//! is light. Each is one engraving, its lines and its body apart, so it is inked in the wallpaper's
//! own colours, cut to the exact pixels it will cover, once, on a worker thread.

use iced::widget::image::Handle;
use iced::Color;
use image::imageops::{resize, FilterType};

/// One engraving. Its lines are where the light falls on the figure, or, `light`, where the
/// shadows do: such a one is meant for a light ground. On the other ground the two change places.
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

/// The figure for a choice: one by name, a new one with each song (`each`), or, not chosen, the
/// Muse in the dark and the goddess where it is light.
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

/// The choice after `now`, round and round: by itself, one with each song, then every figure.
pub fn next(now: &str) -> &'static str {
    match FIGURES.iter().position(|f| f.key == now) {
        Some(i) => FIGURES.get(i + 1).map_or("", |f| f.key),
        None if now == "each" => FIGURES[0].key,
        None => "each",
    }
}
pub fn name(choice: &str) -> &'static str {
    match FIGURES.iter().find(|f| f.key == choice) {
        Some(f) => f.name,
        None if choice == "each" => "One for each song",
        None => "By itself",
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    /// Which of [`FIGURES`].
    pub who: usize,
    pub light: bool,
    /// The lines, and what is between them.
    pub ink: Color,
    pub body: Color,
    /// In the screen's own pixels.
    pub height: u32,
}

#[derive(Debug, Clone)]
pub struct Statue {
    pub spec: Spec,
    pub handle: Handle,
    /// Width over height.
    pub aspect: f32,
}

pub async fn carve(spec: Spec) -> Option<Statue> {
    tokio::task::spawn_blocking(move || render(spec)).await.ok().flatten()
}

pub fn render(spec: Spec) -> Option<Statue> {
    let (w, h, px, aspect) = ink(&spec)?;
    Some(Statue { spec, handle: Handle::from_rgba(w, h, px), aspect })
}

/// The figure in its colours, as pixels, and its width over its height.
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
        // It sinks into the ground at its foot.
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
        for (who, f) in FIGURES.iter().enumerate() {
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
        }
    }

    #[test]
    fn choices_go_round_and_songs_have_their_own() {
        let mut seen = vec![""];
        while seen.len() < 40 {
            match next(seen.last().unwrap()) {
                "" => break,
                k => seen.push(k),
            }
        }
        assert_eq!(seen.len(), FIGURES.len() + 2);
        assert_eq!((figure("", "a", false), figure("nobody", "a", true)), (0, 1));
        assert_eq!(FIGURES[figure("lion", "a", false)].key, "lion");
        assert_eq!(figure("each", "abc", false), figure("each", "abc", true));
        let songs = ["dQw4w9WgXcQ", "aaa", "bbb", "c1", "d2", "e3", "f4"];
        let some: std::collections::HashSet<_> =
            songs.iter().map(|s| figure("each", s, false)).collect();
        assert!(some.len() > 3);
    }
}
