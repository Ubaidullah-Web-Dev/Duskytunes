//! The line icons as each interface would draw them. All start from the same drawing, but the pen
//! is another one: a chisel, a hairline, a broad nib, a brush, or squares.

use crate::face::Face;
use resvg::{tiny_skia, usvg};
use std::fmt::Write as _;

/// Marks that belong to somebody else stay the way they are.
const THEIRS: [&str; 5] = ["spotify", "soundcloud", "tidal", "youtube-music", "discord"];

struct Pen {
    width: f32,
    cap: &'static str,
    join: &'static str,
    /// The line again, this much further. That makes strokes in one direction thicker.
    nib: Option<(f32, f32)>,
}

fn pen(face: Face) -> Pen {
    let of = |width, cap, join| Pen { width, cap, join, nib: None };
    match face {
        Face::Lithic => of(1.5, "square", "miter"),
        Face::Minimal => of(1.2, "square", "miter"),
        Face::Material => of(2.15, "round", "round"),
        Face::Glass => of(1.5, "round", "round"),
        Face::Magazine => Pen { nib: Some((1.25, 0.0)), ..of(0.8, "square", "miter") },
        Face::Arcade => of(2.0, "square", "miter"),
        Face::Comic => Pen { nib: Some((0.35, 0.45)), ..of(1.85, "round", "miter") },
        Face::Ink => Pen { nib: Some((1.5, -1.3)), ..of(0.75, "round", "round") },
        Face::Metro => of(2.0, "square", "miter"),
        Face::Desktop => of(1.8, "butt", "miter"),
        Face::Cinema => of(1.75, "butt", "round"),
        Face::Summit => Pen { nib: None, ..of(1.75, "round", "round") },
        Face::Piano => Pen { nib: Some((0.6, 0.0)), ..of(1.05, "round", "round") },
        Face::Departures => of(1.1, "round", "round"),
        Face::Pool => of(1.12, "round", "round"),
        Face::Gallery => Pen { nib: Some((0.55, 0.0)), ..of(1.0, "butt", "miter") },
        Face::Mercury => of(1.75, "round", "round"),
        Face::Dither => of(1.5, "butt", "bevel"),
        Face::Blueprint => of(1.3, "round", "miter"),
        Face::Cards => Pen { nib: Some((0.9, 0.0)), ..of(0.95, "butt", "miter") },
        Face::Prix => of(1.9, "butt", "miter"),
        Face::Chrono => of(1.35, "butt", "miter"),
        Face::Cosmos => of(1.2, "round", "round"),
        Face::Deco => Pen { nib: Some((0.0, 0.7)), ..of(1.05, "square", "miter") },
        Face::Scrapbook => Pen { nib: Some((0.7, -0.5)), ..of(1.3, "round", "round") },
    }
}

pub fn drawn(face: Face, name: &str, plain: &'static [u8]) -> Vec<u8> {
    let Ok(text) = std::str::from_utf8(plain) else { return plain.to_vec() };
    if THEIRS.contains(&name) {
        return plain.to_vec();
    }
    let mut p = pen(face);
    if p.cap == "butt" && text.contains("h.01") {
        // Dots are lines without a length, only their ends can be seen.
        p.cap = "square";
    }
    let text = text
        .replace("stroke-width=\"1.5\"", &format!("stroke-width=\"{}\"", p.width))
        .replace("stroke-linecap=\"round\"", &format!("stroke-linecap=\"{}\"", p.cap))
        .replace("stroke-linejoin=\"round\"", &format!("stroke-linejoin=\"{}\"", p.join));
    let Some((from, to)) = text.find('>').map(|i| i + 1).zip(text.rfind("</svg>")) else {
        return text.into_bytes();
    };
    let (head, lines) = (&text[..from], &text[from..to]);
    if face == Face::Arcade {
        return squares(&text).unwrap_or_else(|| text.clone()).into_bytes();
    }
    let mut out = head.to_string();
    match p.nib {
        Some((x, y)) => {
            // Moved to both sides, so it stays in the middle.
            for k in [-0.5, -0.3, -0.1, 0.1, 0.3, 0.5] {
                let _ = write!(out, "<g transform=\"translate({} {})\">{lines}</g>", x * k, y * k);
            }
        }
        None => out.push_str(lines),
    }
    out.push_str("</svg>");
    out.into_bytes()
}

/// How many squares an icon has from side to side.
pub const SQUARES: f32 = 16.0;

/// The icon on a small screen: every square is either on or off.
fn squares(text: &str) -> Option<String> {
    const N: u32 = SQUARES as u32;
    let tree = usvg::Tree::from_str(text, &usvg::Options::default()).ok()?;
    let mut map = tiny_skia::Pixmap::new(N, N)?;
    let k = N as f32 / tree.size().width();
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut map.as_mut());
    let mut d = String::new();
    for (i, p) in map.pixels().iter().enumerate() {
        if p.alpha() > 90 {
            let _ = write!(d, "M{} {}h1v1h-1z", i as u32 % N, i as u32 / N);
        }
    }
    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {N} {N}\">\
         <path d=\"{d}\" fill=\"#ffffff\" shape-rendering=\"crispEdges\"/></svg>"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_icon_can_be_drawn_by_every_hand() {
        for (name, plain) in crate::widgets::icon::ICONS {
            for face in Face::ALL {
                let svg = drawn(face, name, plain);
                let tree = usvg::Tree::from_data(&svg, &usvg::Options::default());
                let tree = tree.ok().filter(|t| t.root().has_children());
                let tree = tree.unwrap_or_else(|| panic!("{name} in {face:?}"));
                // The dots of "more" are lines without a length, which some pens leave out.
                let mut map = tiny_skia::Pixmap::new(48, 48).unwrap();
                let k = tiny_skia::Transform::from_scale(
                    48.0 / tree.size().width(),
                    48.0 / tree.size().width(),
                );
                resvg::render(&tree, k, &mut map.as_mut());
                let seen = map.pixels().iter().filter(|p| p.alpha() > 90).count();
                assert!(seen >= 24, "{name} in {face:?} has {seen} pixels");
            }
        }
    }
}
