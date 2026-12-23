//! The statues on Home: Terpsichore with her lyre where it is dark, a goddess's marble head where it
//! is light. Each is one engraving, its lines and its body apart, so it is inked in the wallpaper's
//! own colours, cut to the exact pixels it will cover, once, on a worker thread.

use iced::widget::image::Handle;
use iced::Color;
use image::imageops::{resize, FilterType};

const MUSE: &[u8] = include_bytes!("../assets/stone/muse.webp");
const GODDESS: &[u8] = include_bytes!("../assets/stone/goddess.webp");

#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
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

fn render(spec: Spec) -> Option<Statue> {
    let raw = image::load_from_memory(if spec.light { GODDESS } else { MUSE }).ok()?.to_rgba8();
    let aspect = raw.width() as f32 / raw.height() as f32;
    let h = spec.height.clamp(64, raw.height());
    let mut img = resize(&raw, ((h as f32 * aspect) as u32).max(1), h, FilterType::CatmullRom);
    drop(raw);
    let part = |a: f32, b: f32, k: f32| ((a + (b - a) * k) * 255.0).round() as u8;
    for (_, y, px) in img.enumerate_pixels_mut() {
        let line = px[0] as f32 / 255.0;
        // It sinks into the ground at its foot.
        let left = (h - y) as f32 / (h as f32 * 0.24);
        let a = px[3] as f32 * left.min(1.0).powi(2) * spec.ink.a;
        let (i, b) = (spec.ink, spec.body);
        px.0 = [part(b.r, i.r, line), part(b.g, i.g, line), part(b.b, i.b, line), a as u8];
    }
    let (w, h) = img.dimensions();
    Some(Statue { spec, handle: Handle::from_rgba(w, h, img.into_raw()), aspect })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_statues_are_inked_in_the_colours_asked_for() {
        for light in [false, true] {
            let (ink, body) = (Color::from_rgb8(255, 0, 0), Color::from_rgb8(0, 0, 255));
            let s = render(Spec { light, ink, body, height: 300 }).unwrap();
            let Handle::Rgba { width, height, pixels, .. } = &s.handle else { panic!() };
            assert_eq!(*height, 300);
            assert!((*width as f32 / 300.0 - s.aspect).abs() < 0.01);
            let has = |f: fn(&[u8]) -> bool| pixels.chunks_exact(4).any(f);
            assert!(has(|p| p[0] > 240 && p[3] > 250) && has(|p| p[2] > 240 && p[3] > 250));
            assert!(pixels.chunks_exact(4).all(|p| p[1] == 0), "no colour of its own");
            assert_eq!(pixels[3], 0, "clear around it");
        }
    }
}
