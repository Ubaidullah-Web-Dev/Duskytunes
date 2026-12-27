//! The interfaces. An interface decides layout, fonts and shapes, a skin decides colours. Lithic is
//! the default. The others live in `ui/faces`.

use crate::theme::{from_hsl, hex, luma, mix, to_hsl, AccentPolicy, Palette, Shape, Theme};
use iced::font::{Style, Weight};
use iced::{Color, Font};
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Face {
    #[default]
    Lithic,
    Minimal,
    Material,
    Glass,
    Magazine,
    Arcade,
    Comic,
    Ink,
    Metro,
}
use Face::*;

static NOW: AtomicU8 = AtomicU8::new(0);

pub fn now() -> Face {
    // Per thread in tests, so they cannot disturb each other.
    #[cfg(test)]
    return tests::WORN.with(|w| w.get());
    #[cfg(not(test))]
    Face::ALL[NOW.load(Ordering::Relaxed) as usize]
}
pub fn put_on(f: Face) {
    #[cfg(test)]
    tests::WORN.with(|w| w.set(f));
    NOW.store(f as u8, Ordering::Relaxed);
    iced_wgpu::wear_font(f.text());
}

const fn face(name: &'static str, weight: Weight) -> Font {
    Font { weight, ..Font::with_name(name) }
}
const fn italic(name: &'static str) -> Font {
    Font { style: Style::Italic, ..Font::with_name(name) }
}

pub const GROTESK: Font = Font::with_name("Dt Grotesk");
pub const TIGHT: Font = Font::with_name("Dt Grotesk Tight");
pub const FLEX: Font = face("Dt Flex", Weight::Medium);
pub const FLEX_BOLD: Font = face("Dt Flex", Weight::ExtraBold);
pub const ROUND: Font = face("Dt Round", Weight::Medium);
pub const ROUND_BOLD: Font = face("Dt Round", Weight::Bold);
pub const DIDONE: Font = Font::with_name("Dt Didone");
pub const DIDONE_IT: Font = italic("Dt Didone");
pub const DIDONE_LARGE: Font = face("Dt Didone Large", Weight::Medium);
pub const DIDONE_LARGE_IT: Font = italic("Dt Didone Large");
pub const PIXEL: Font = face("Dt Pixel", Weight::Semibold);
pub const PRESS: Font = Font::with_name("Dt Press");
pub const BANG: Font = Font::with_name("Dt Bang");
pub const COMIC: Font = face("Dt Comic", Weight::Bold);
pub const MINCHO: Font = Font::with_name("Dt Mincho");
pub const MINCHO_BOLD: Font = face("Dt Mincho", Weight::ExtraBold);
pub const BRUSH: Font = Font::with_name("Dt Brush");
pub const SIGNS: Font = face("Dt Signs", Weight::Medium);
pub const SIGNS_BOLD: Font = face("Dt Signs", Weight::ExtraBold);

macro_rules! cut {
    ($($f:literal),+) => { &[$(include_bytes!(concat!("../../../fonts/faces/", $f, ".ttf")) as &[u8]),+] };
}

impl Face {
    pub const ALL: [Face; 9] =
        [Lithic, Minimal, Material, Glass, Magazine, Arcade, Comic, Ink, Metro];

    pub fn key(self) -> &'static str {
        match self {
            Lithic => "lithic",
            Minimal => "minimal",
            Material => "material",
            Glass => "glass",
            Magazine => "magazine",
            Arcade => "arcade",
            Comic => "comic",
            Ink => "ink",
            Metro => "metro",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Material => "Material You",
            Lithic => "Lithic",
            Minimal => "Minimal",
            Glass => "Glass",
            Magazine => "Magazine",
            Arcade => "Arcade",
            Comic => "Comic",
            Ink => "Ink",
            Metro => "Metro",
        }
    }
    /// What it draws to the sound on its home page.
    pub fn picture(self) -> &'static str {
        match self {
            Lithic => "",
            Minimal => "the thread",
            Material => "soft pillars",
            Glass => "glass bars",
            Magazine => "letter stems",
            Arcade => "the level",
            Comic => "the big bang",
            Ink => "the brush circle",
            Metro => "the network",
        }
    }
    pub fn step(self, back: bool) -> Face {
        let n = Face::ALL.len();
        Face::ALL[(self as usize + if back { n - 1 } else { 1 }) % n]
    }
    pub fn words(self) -> &'static str {
        match self {
            Lithic => "Cut stone and statues",
            Minimal => "Type, space and one thin line",
            Material => "Soft shapes and big colour",
            Glass => "Clear sheets over coloured light",
            Magazine => "Large serif headlines, set like print",
            Arcade => "A game from the cartridge days",
            Comic => "Panels, bubbles and loud lettering",
            Ink => "Brush, washed mountains and a red sun",
            Metro => "A subway map, and your song is the train",
        }
    }
    pub fn parse(s: &str) -> Face {
        Face::ALL.into_iter().find(|f| f.key() == s).unwrap_or_default()
    }

    pub fn fonts(self) -> &'static [&'static [u8]] {
        match self {
            Lithic => &[],
            Minimal => cut!("DtGrotesk-Regular", "DtGrotesk-SemiBold", "DtGroteskTight-Regular"),
            Material => cut!("DtFlex-Medium", "DtFlex-ExtraBold"),
            Glass => cut!("DtRound-Medium", "DtRound-Bold"),
            Magazine => cut!(
                "DtDidone-Regular",
                "DtDidone-RegularItalic",
                "DtDidoneLarge-Medium",
                "DtDidoneLarge-RegularItalic"
            ),
            Arcade => cut!("DtPixel-SemiBold", "DtPress-Regular"),
            Comic => cut!("DtBang-Regular", "DtComic-Bold"),
            Ink => cut!("DtMincho-Regular", "DtMincho-ExtraBold", "DtBrush-Regular"),
            Metro => cut!("DtSigns-Medium", "DtSigns-ExtraBold"),
        }
    }
    pub fn text(self) -> Option<Font> {
        Some(match self {
            Lithic => return None,
            Minimal => GROTESK,
            Material => FLEX,
            Glass => ROUND,
            Magazine => DIDONE,
            Arcade => PIXEL,
            Comic => COMIC,
            Ink => MINCHO,
            Metro => SIGNS,
        })
    }
    pub fn strong(self) -> Option<Font> {
        Some(match self {
            Lithic => return None,
            Minimal => face("Dt Grotesk", Weight::Semibold),
            Material => FLEX_BOLD,
            Glass => ROUND_BOLD,
            Magazine => DIDONE_LARGE,
            Arcade => PIXEL,
            Comic => BANG,
            Ink => MINCHO_BOLD,
            Metro => SIGNS_BOLD,
        })
    }
    pub fn title(self) -> Option<Font> {
        Some(match self {
            Lithic => return None,
            Minimal => TIGHT,
            Material => FLEX_BOLD,
            Glass => ROUND_BOLD,
            Magazine => DIDONE_LARGE,
            Arcade => PRESS,
            Comic => BANG,
            Ink => MINCHO_BOLD,
            Metro => SIGNS_BOLD,
        })
    }

    /// Corner radius for buttons and covers, then for large boxes. Negative means the corner is
    /// cut.
    pub fn corners(self) -> Option<(f32, f32)> {
        Some(match self {
            Lithic => return None,
            Minimal | Magazine | Arcade | Comic => (0.0, 0.0),
            Material => (17.0, 40.0),
            Glass => (17.0, 34.0),
            Ink => (5.0, 8.0),
            Metro => (4.0, 6.0),
        })
    }
    pub fn line(self) -> f32 {
        match self {
            Comic => 3.0,
            Arcade => 3.0,
            _ => 1.0,
        }
    }

    pub fn drawn_dark(self) -> bool {
        matches!(self, Lithic | Glass | Arcade)
    }
    pub fn colours(self, dark: bool) -> Option<Palette> {
        // In order: background, raised background, text, quiet text, buttons, text on buttons,
        // accent.
        let (day, night) = match self {
            // Limestone and terracotta by day, basalt and bronze by night.
            Lithic => (
                ["#e8e3d8", "#f4f0e7", "#24201a", "#665e52", "#3a342b", "#f4f0e7", "#9c4f28"],
                ["#131315", "#1d1d20", "#ebe6da", "#a39c8e", "#ebe6da", "#131315", "#cfa66a"],
            ),
            Minimal => (
                ["#f6f6f4", "#ededea", "#111111", "#6f6f6b", "#111111", "#f6f6f4", "#111111"],
                ["#0f0f0f", "#1b1b1a", "#f3f3f0", "#9b9b96", "#f3f3f0", "#0f0f0f", "#f3f3f0"],
            ),
            Material => (
                ["#fdf7ff", "#f3ebf8", "#1d1a20", "#4b454f", "#6b3fa0", "#ffffff", "#6b3fa0"],
                ["#141218", "#221f28", "#e9e1ee", "#cac2d0", "#d5bcff", "#3a1a6c", "#d5bcff"],
            ),
            Glass => (
                ["#f1e6f7", "#faf4fd", "#24103a", "#543f6b", "#2a1145", "#ffffff", "#2a1145"],
                ["#51306b", "#5f3d7c", "#ffffff", "#ece4f5", "#ffffff", "#2a1145", "#ffffff"],
            ),
            Magazine => (
                ["#ffffff", "#f5f5f3", "#0c0c0c", "#636363", "#ff2f6d", "#ffffff", "#ff2f6d"],
                ["#0d0c0c", "#1b1918", "#f8f4ee", "#a59f97", "#ff4a81", "#160409", "#ff4a81"],
            ),
            Arcade => (
                ["#e9f5ff", "#ffffff", "#1b1147", "#4b4279", "#c4281c", "#ffffff", "#c4281c"],
                ["#120b3a", "#1c1252", "#ffffff", "#bdb3ee", "#ffd23f", "#120b3a", "#ffd23f"],
            ),
            Comic => (
                ["#fff4d6", "#ffffff", "#111111", "#3a352b", "#ff3b2f", "#ffffff", "#ff3b2f"],
                ["#17132b", "#262043", "#ffffff", "#c9c2e2", "#ff5a4a", "#17132b", "#ff5a4a"],
            ),
            Ink => (
                ["#f2ebdd", "#fbf7ee", "#1b1917", "#6f675d", "#c5301c", "#f2ebdd", "#c5301c"],
                ["#131318", "#1e1e25", "#ece5d6", "#a49c8f", "#dc4a33", "#fff7ea", "#dc4a33"],
            ),
            Metro => (
                ["#f6f5f0", "#ffffff", "#15171a", "#666a70", "#15171a", "#f6f5f0", "#e1251b"],
                ["#0f1114", "#1b1e23", "#f4f3ee", "#a3a7ad", "#f4f3ee", "#0f1114", "#ff4a3d"],
            ),
        };
        let [paper, paper_lift, ink, ink_dim, bone, ink_on_bone, sun] =
            if dark { night } else { day }.map(hex);
        let alert = hex(if dark { "#ff6b61" } else { "#c62f27" });
        Some(Palette { paper, paper_lift, ink, ink_dim, bone, ink_on_bone, sun, alert })
    }

    pub fn dress(self, t: Theme, wear: Wear) -> Theme {
        let dark = match wear {
            Wear::Skin => return t,
            Wear::Own { dark } => dark,
        };
        let Some(p) = self.colours(dark) else { return t };
        Theme {
            p,
            accent_policy: AccentPolicy::Fixed(p.sun),
            wallpaper_theme: false,
            shape: if self == Lithic { t.shape } else { Shape { radius: 8.0, radius_card: 12.0 } },
            skin_id: format!("own:{}", self.key()),
            ..t
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wear {
    Skin,
    Own { dark: bool },
}

pub fn chord(t: &Theme, accent: Color) -> [Color; 6] {
    if t.skin_id.starts_with("own:") && now() != Lithic {
        return match now() {
            Glass => ["#ff3d81", "#7b3cff", "#ff9a3d", "#2f5bff", "#e23b9c", "#7b3cff"],
            Material => ["#6b3fa0", "#a03f6b", "#3f6ba0", "#a0703f", "#3f8f7a", "#8a4fc0"],
            // Red, blue, yellow, green, orange and violet line.
            Metro if t.paper_dark() => {
                ["#ff4a3d", "#4a90ff", "#ffc62e", "#22b573", "#ff8a2b", "#b678dc"]
            }
            Metro => ["#e1251b", "#0a59c4", "#f7b500", "#008a4b", "#ef6c00", "#8b3fae"],
            Arcade => ["#ffd23f", "#4be08a", "#6fd3ff", "#ff6b6b", "#ff9f5a", "#ff7ac8"],
            _ => ["#17aef5", "#ff3b2f", "#ffd60a", "#1fc36a", "#ff8a1f", "#b06bff"],
        }
        .map(hex);
    }
    let (h, s, l) = to_hsl(accent);
    let s = if s < 0.08 { s } else { s.clamp(0.42, 0.92) };
    let l = l.clamp(0.46, 0.66);
    [0.0, 0.09, 0.42, 0.55, 0.92, 0.75].map(|by| {
        from_hsl((h + by).rem_euclid(1.0), s, if by == 0.42 { (l + 0.1).min(0.72) } else { l })
    })
}

pub fn containers(t: &Theme, accent: Color) -> [Color; 4] {
    if t.skin_id == "own:material" {
        if t.paper_dark() {
            return ["#46316b", "#eedfff", "#61354a", "#ffd8e6"].map(hex);
        }
        return ["#ecdcff", "#270058", "#ffd8e6", "#3b0720"].map(hex);
    }
    let (h, s, _) = to_hsl(accent);
    let beside = from_hsl((h + 0.12).rem_euclid(1.0), s, to_hsl(accent).2);
    let k = if t.paper_dark() { 0.26 } else { 0.24 };
    [
        mix(t.p.paper, accent, k),
        mix(t.p.ink, accent, 0.18),
        mix(t.p.paper, beside, k),
        mix(t.p.ink, beside, 0.18),
    ]
}

pub fn on(c: Color) -> Color {
    if luma(c) > 0.46 {
        hex("#111111")
    } else {
        Color::WHITE
    }
}

/// A radius our box shader draws as a scalloped circle with `n` waves, `deep` percent deep. See
/// `rounded_box_sdf` in vendor/iced_wgpu.
pub fn lobes(n: f32, deep: f32) -> iced::border::Radius {
    const FLAG: f32 = 1.0e6;
    iced::border::Radius {
        top_left: FLAG,
        top_right: FLAG * n / 100.0,
        bottom_right: FLAG * deep / 100.0,
        bottom_left: FLAG,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::contrast;
    use std::cell::Cell;
    thread_local!(pub static WORN: Cell<Face> = const { Cell::new(Face::Lithic) });

    #[test]
    fn every_interface_is_complete() {
        for f in Face::ALL {
            assert_eq!(Face::parse(f.key()), f);
            assert_eq!(f as usize, Face::ALL.iter().position(|x| *x == f).unwrap());
            assert_eq!(f.text().is_none(), f == Lithic);
            for b in f.fonts() {
                assert_eq!(&b[..4], &[0, 1, 0, 0], "{} has a font that is none", f.key());
            }
        }
        assert_eq!(Face::parse("something else"), Lithic);
    }

    #[test]
    fn its_own_colours_can_be_read() {
        for f in Face::ALL {
            for dark in [false, true] {
                let Some(p) = f.colours(dark) else { continue };
                assert_eq!(luma(p.paper) < luma(p.ink), dark, "{} is the wrong way round", f.key());
                for back in [p.paper, p.paper_lift] {
                    assert!(contrast(p.ink, back) >= 7.0, "{} {dark} ink", f.key());
                    assert!(contrast(p.ink_dim, back) >= 4.0, "{} {dark} quiet ink", f.key());
                }
                assert!(contrast(p.ink_on_bone, p.bone) >= 3.0, "{} {dark} buttons", f.key());
            }
        }
    }

    #[test]
    fn a_skin_gives_every_interface_its_colours() {
        let t = Theme::default();
        let own = |dark| Wear::Own { dark };
        assert_eq!(Lithic.dress(t.clone(), Wear::Skin), t);
        let stone = Lithic.dress(t.clone(), own(true));
        assert!(stone.paper_dark() && stone.shape == t.shape, "new colours, the same cut");
        assert_eq!(Comic.dress(t.clone(), Wear::Skin).p, t.p);
        assert_eq!(Comic.dress(t.clone(), own(false)).p.sun, hex("#ff3b2f"));
        assert!(Ink.dress(t.clone(), own(true)).paper_dark());
        assert!(!Ink.dress(t, own(false)).paper_dark());
    }
}
