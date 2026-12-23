//! The mark in the tray: the framed D of `assets/tray.svg` in one colour. Few bars recolour a themed
//! icon, so on Dusky it is drawn here in the text colour of the wallpaper's palette and drawn again
//! when that changes. Without a palette the tray shows the application's icon.

use serde_json::Value;
use std::path::PathBuf;
use std::time::SystemTime;

pub type Rgb = [u8; 3];

/// How much of each pixel the mark covers, by size (`rsvg-convert` of the drawing, alpha only).
const SIZES: [(i32, &[u8]); 5] = [
    (22, include_bytes!("../assets/tray-22.a8")),
    (24, include_bytes!("../assets/tray-24.a8")),
    (32, include_bytes!("../assets/tray-32.a8")),
    (48, include_bytes!("../assets/tray-48.a8")),
    (64, include_bytes!("../assets/tray-64.a8")),
];

pub fn draw([r, g, b]: Rgb) -> Vec<ksni::Icon> {
    SIZES
        .iter()
        .map(|(size, cover)| ksni::Icon {
            width: *size,
            height: *size,
            data: cover.iter().flat_map(|a| [*a, r, g, b]).collect(),
        })
        .collect()
}

/// Dusky's palettes, the one it prefers first, as the window reads them.
fn palettes() -> Vec<PathBuf> {
    let dir = |var: &str, home: &str| {
        let set = std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from);
        set.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(home)))
    };
    [
        dir("XDG_CACHE_HOME", ".cache").map(|d| d.join("dusky/colors.json")),
        dir("XDG_CONFIG_HOME", ".config").map(|d| d.join("matugen/generated/dusky.json")),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn ink(palette: &Value) -> Option<Rgb> {
    let hex =
        palette.get("onSurface").or_else(|| palette.get("fg"))?.as_str()?.strip_prefix('#')?;
    let all = u32::from_str_radix(hex.get(..6)?, 16).ok()?;
    let [_, r, g, b] = all.to_be_bytes();
    Some([r, g, b])
}

pub fn colour() -> Option<Rgb> {
    palettes()
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .filter_map(|t| serde_json::from_str(&t).ok())
        .find_map(|v| ink(&v))
}

/// When the palettes were last written, to see a change without reading them.
pub fn written() -> Vec<Option<SystemTime>> {
    palettes().iter().map(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_size_is_whole_and_in_the_colour() {
        for icon in draw([1, 2, 3]) {
            assert_eq!(icon.data.len(), (icon.width * icon.height * 4) as usize);
            assert!(icon.data.chunks(4).all(|p| p[1..] == [1, 2, 3]));
            assert!(icon.data.chunks(4).any(|p| p[0] == 255) && icon.data[0] == 0);
        }
    }

    #[test]
    fn the_colour_is_the_palettes_text() {
        assert_eq!(ink(&json!({ "fg": "#f7dcde" })), Some([0xf7, 0xdc, 0xde]));
        assert_eq!(ink(&json!({ "onSurface": "#102030ff", "fg": "#ffffff" })), Some([16, 32, 48]));
        assert_eq!(ink(&json!({ "fg": "red" })), None);
        assert_eq!(ink(&json!({ "fg": "#\u{e9}\u{e9}\u{e9}" })), None);
    }
}
