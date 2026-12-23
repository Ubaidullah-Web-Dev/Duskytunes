//! The room behind every page: App.qml's stack of Backdrop (the blurred playing cover, faded
//! towards the paper away from a focus point), a paper veil at 0.88 and ProviderGlow (a radial
//! light in the room colour). QML redrew these on the GPU every frame; here they are composed once
//! per change (size, cover, palette) at a third of the resolution, on a worker thread, and drawn as
//! one stretched image. Gradients and blur hide the lower resolution completely.

use iced::widget::image::Handle;
use iced::Color;
use std::sync::Arc;

const SCALE: f32 = 1.0 / 3.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    pub w: u32,
    pub h: u32,
    pub paper: Color,
    pub glow: Color,
    /// Backdrop strength × the skin's wash.
    pub cover_strength: f32,
    /// Where the cover shows clearest, as fractions of the window.
    pub focus: (f32, f32),
    /// Paper laid over the cover.
    pub veil: f32,
    pub glow_strength: f32,
    pub cover: Option<Arc<(u32, u32, Vec<u8>)>>,
    pub paper_dark: bool,
}

impl Spec {
    /// Sizes are bucketed so a window drag does not recompose on every pixel.
    pub fn bucketed(mut self) -> Self {
        self.w = (self.w / 24 + 1) * 24;
        self.h = (self.h / 24 + 1) * 24;
        self
    }
}

pub async fn compose(spec: Spec) -> (Spec, Handle) {
    let s2 = spec.clone();
    let handle = tokio::task::spawn_blocking(move || render(&s2))
        .await
        .unwrap_or_else(|_| Handle::from_rgba(1, 1, vec![0, 0, 0, 0]));
    (spec, handle)
}

fn render(s: &Spec) -> Handle {
    let w = ((s.w as f32 * SCALE).ceil() as u32).max(2);
    let h = ((s.h as f32 * SCALE).ceil() as u32).max(2);
    // 1. The cover, crop-filled, blurred (blurMax 64 px at full size), slightly scaled (drift 1.03).
    let cover: Option<image::RgbaImage> = s.cover.as_ref().and_then(|c| {
        let src = image::RgbaImage::from_raw(c.0, c.1, c.2.clone())?;
        let side = (w.max(h) as f32 * 1.03) as u32;
        let big = image::imageops::resize(&src, side, side, image::imageops::FilterType::Triangle);
        let ox = (side - w) / 2;
        let oy = (side - h) / 2;
        let crop = image::imageops::crop_imm(&big, ox, oy, w, h).to_image();
        Some(image::imageops::fast_blur(&crop, 64.0 * SCALE))
    });

    let (fx, fy) = (s.focus.0 * w as f32, s.focus.1 * h as f32);
    let fade_r = w.max(h) as f32 * 0.9;
    let (gx, gy) = (0.82 * w as f32, 0.10 * h as f32);
    let glow_r = w.max(h) as f32 * 0.6;
    let p = s.paper;
    let sat = if s.paper_dark { 0.15 } else { -0.1 };
    let bright = if s.paper_dark { 0.05 } else { 0.1 };

    let mut out = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let (xf, yf) = (x as f32 + 0.5, y as f32 + 0.5);
            // Start from the window's paper.
            let mut c = [p.r, p.g, p.b];
            if let Some(img) = &cover {
                let px = img.get_pixel(x, y);
                let mut rgb = [px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0];
                // MultiEffect saturation/brightness.
                let l = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2];
                for v in &mut rgb {
                    *v = (l + (*v - l) * (1.0 + sat) + bright).clamp(0.0, 1.0);
                }
                // Fade towards the paper away from the focus point.
                let d = ((xf - fx).hypot(yf - fy) / fade_r).min(1.0);
                let fade_a =
                    if d < 0.55 { d / 0.55 * 0.55 } else { 0.55 + (d - 0.55) / 0.45 * 0.40 };
                for i in 0..3 {
                    rgb[i] = rgb[i] * (1.0 - fade_a) + [p.r, p.g, p.b][i] * fade_a;
                }
                let a = s.cover_strength;
                for i in 0..3 {
                    c[i] = c[i] * (1.0 - a) + rgb[i] * a;
                }
            }
            // The paper veil.
            for i in 0..3 {
                c[i] = c[i] * (1.0 - s.veil) + [p.r, p.g, p.b][i] * s.veil;
            }
            // ProviderGlow, stops 0 -> 1, 0.35 -> 0.4, 1 -> 0.
            let d = ((xf - gx).hypot(yf - gy) / glow_r).min(1.0);
            let k = if d < 0.35 { 1.0 - d / 0.35 * 0.6 } else { 0.4 * (1.0 - (d - 0.35) / 0.65) };
            let a = s.glow_strength * k;
            let g = [s.glow.r, s.glow.g, s.glow.b];
            for i in 0..3 {
                c[i] = c[i] * (1.0 - a) + g[i] * a;
            }
            let o = ((y * w + x) * 4) as usize;
            out[o] = (c[0] * 255.0).round() as u8;
            out[o + 1] = (c[1] * 255.0).round() as u8;
            out[o + 2] = (c[2] * 255.0).round() as u8;
            out[o + 3] = 255;
        }
    }
    Handle::from_rgba(w, h, out)
}
