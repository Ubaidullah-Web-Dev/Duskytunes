//! The interfaces. An interface decides layout, fonts and shapes, a skin decides colours. Lithic is
//! the default. The others live in `ui/faces`.

use crate::theme::{from_hsl, hex, luma, mix, to_hsl, AccentPolicy, Palette, Shape, Theme};
use iced::font::{Style, Weight};
use iced::{Color, Font};
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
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
    Cosmos,
    Scrapbook,
    Deco,
    Desktop,
    Cinema,
    Chrono,
    Prix,
    Cards,
    Blueprint,
    Dither,
    Mercury,
    Gallery,
    Pool,
    Departures,
    Piano,
    Summit,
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
/// Forum. Lithic has it too, so it is always there.
pub const STARS: Font = Font::with_name("Forum");
/// Handwriting and an old typewriter. Neither has a bold weight.
pub const PEN: Font = Font::with_name("Dt Pen");
pub const TYPED: Font = Font::with_name("Dt Typed");
/// The letters over a theatre, and the ones on its programme.
pub const MARQUEE: Font = Font::with_name("Dt Marquee");
pub const DECO: Font = Font::with_name("Dt Deco");
pub const DECO_BOLD: Font = face("Dt Deco", Weight::Semibold);
/// Cut like the letters on old dials.
pub const DIAL: Font = Font::with_name("Dt Dial");
/// Fine hairlines and heavy stems, for titles and the ranks of cards, and what is read below them.
pub const CARD: Font = face("Dt Card", Weight::Normal);
pub const TABLE: Font = face("Dt Table", Weight::Normal);
/// Written with a stencil, as on technical drawings.
pub const PLAN: Font = Font::with_name("Dt Plan");
pub const PLAN_BOLD: Font = Font::with_name("Dt Plan Bold");
/// The words on the wall, and the ones on the little cards beside the pictures.
pub const WALL: Font = face("Dt Wall", Weight::Normal);
pub const LABEL: Font = face("Dt Label", Weight::Medium);
pub const LABEL_BOLD: Font = face("Dt Label", Weight::Bold);
/// Painted on the wall of a pool, and what is read beside it.
pub const SWIM: Font = face("Dt Swim", Weight::Normal);
pub const LANE: Font = face("Dt Lane", Weight::Medium);
pub const LANE_BOLD: Font = face("Dt Lane", Weight::Bold);
/// The letters of a split-flap board, and those on the signs below it.
pub const FLAP: Font = face("Dt Flap", Weight::Bold);
pub const GATE: Font = face("Dt Gate", Weight::Medium);
pub const GATE_BOLD: Font = face("Dt Gate", Weight::Bold);
/// Names over the mountain, and the words around them.
pub const PEAK: Font = face("Dt Peak", Weight::ExtraBold);
pub const TRAIL: Font = face("Dt Trail", Weight::Medium);
pub const TRAIL_BOLD: Font = face("Dt Trail", Weight::Bold);
/// What a mountain is painted with. Rope, jacket and flag have the colour of the accent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Alp {
    pub sky: Color,
    /// The sky at the horizon.
    pub low: Color,
    /// Snow in the light and in the shade.
    pub lit: Color,
    pub shade: Color,
    pub rock: Color,
    /// Snow on a page, and its lower side.
    pub snow: Color,
    pub snow_shade: Color,
    pub red: Color,
    /// Clothes and poles, which are seen before the sky.
    pub cloth: Color,
    /// Words on boards.
    pub dark: Color,
    /// The helmet and the pack.
    pub warm: Color,
    /// A line around the way, so that it is seen on snow and rock.
    pub halo: Color,
    pub track: Color,
    pub metal: Color,
    pub wood: Color,
    pub board: Color,
    /// Maps, and the lines on them.
    pub map: Color,
    pub contour: Color,
    pub night: bool,
}
pub fn alp(paper: Color, ink: Color, accent: Color) -> Alp {
    use crate::theme::{alpha, from_hsl, to_hsl};
    let night = luma(paper) < luma(ink);
    let (one, other) = if night { (paper, ink) } else { (ink, paper) };
    let tint = |c: Color| Some(to_hsl(c)).filter(|c| c.1 > 0.07);
    let (h, s) = tint(one).or_else(|| tint(other)).map_or((0.6, 0.04), |c| (c.0, c.1.min(0.52)));
    let of = |k: f32, l: f32| from_hsl(h, s * k, l);
    let (ah, as_, _) = to_hsl(accent);
    // Beside red it is yellow, and otherwise a colour from the other side.
    let away = if (0.09..0.92).contains(&ah) { 0.5 } else { 0.105 };
    let warm = match as_ < 0.12 {
        true => hex("#f0a62e"),
        _ => from_hsl((ah + away).fract(), as_.clamp(0.55, 0.86), 0.58),
    };
    let dark = of(1.0, 0.13);
    if night {
        Alp {
            sky: of(0.95, 0.075),
            low: mix(of(0.85, 0.3), accent, 0.13),
            lit: of(0.72, 0.68),
            shade: of(0.95, 0.2),
            rock: of(0.8, 0.09),
            snow: of(0.6, 0.76),
            snow_shade: of(0.75, 0.42),
            red: accent,
            cloth: of(0.5, 0.88),
            dark,
            warm,
            halo: of(0.9, 0.08),
            track: alpha(Color::WHITE, 0.8),
            metal: of(0.3, 0.74),
            wood: from_hsl(0.075, 0.24, 0.32),
            board: of(0.5, 0.86),
            map: of(0.4, 0.86),
            contour: alpha(of(0.9, 0.42), 0.62),
            night,
        }
    } else {
        Alp {
            sky: of(0.8, 0.7),
            low: mix(paper, mix(accent, Color::WHITE, 0.72), 0.55),
            lit: mix(Color::WHITE, accent, 0.03),
            shade: of(0.72, 0.52),
            rock: of(0.6, 0.28),
            snow: Color::WHITE,
            snow_shade: of(0.72, 0.76),
            red: accent,
            cloth: dark,
            dark,
            warm,
            halo: Color::WHITE,
            track: alpha(dark, 0.68),
            metal: of(0.3, 0.6),
            wood: from_hsl(0.075, 0.27, 0.42),
            board: Color::WHITE,
            map: mix(Color::WHITE, paper, 0.2),
            contour: alpha(of(0.8, 0.5), 0.6),
            night,
        }
    }
}
/// The name on the fallboard, and the words around it.
pub const GRAND: Font = face("Dt Grand", Weight::Normal);
pub const SCORE: Font = face("Dt Score", Weight::Medium);
pub const SCORE_BOLD: Font = face("Dt Score", Weight::Bold);
/// What a grand piano is made of. Its brass has the colour of the accent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grand {
    pub lacquer: Color,
    /// The light in it.
    pub gloss: Color,
    /// The fallboard and the music stand.
    pub wood: Color,
    pub brass: Color,
    pub on_brass: Color,
    /// The same colour, to be read on lacquer.
    pub bright: Color,
    pub felt: Color,
    pub ivory: Color,
    pub ebony: Color,
    /// The part of the line that is still to come.
    pub track: Color,
    /// Sheets of music, and what is printed on them.
    pub paper: Color,
    pub print: Color,
    pub night: bool,
}
pub fn grand(paper: Color, ink: Color, accent: Color) -> Grand {
    use crate::theme::{from_hsl, to_hsl};
    let night = luma(paper) < luma(ink);
    let (h, s, _) = to_hsl(accent);
    // Without a colour it is silver.
    let brass = if s < 0.12 {
        hex("#b9b6b0")
    } else {
        // Yellow and green look bright much sooner than blue does.
        let light = if (0.07..0.5).contains(&h) { 0.6 } else { 0.68 };
        from_hsl(h, s.clamp(0.42, 0.7), if night { light } else { light - 0.06 })
    };
    // Felt is red below brass, and otherwise a deep tone of the same colour.
    let felt = if s < 0.12 || (0.05..0.17).contains(&h) {
        hex("#8e1626")
    } else {
        from_hsl(h, s.clamp(0.45, 0.72), 0.29)
    };
    let mut bright = accent;
    let far = if night { Color::WHITE } else { Color::BLACK };
    for _ in 0..12 {
        if crate::theme::contrast(bright, paper) >= 4.6 {
            break;
        }
        bright = mix(bright, far, 0.09);
    }
    Grand {
        lacquer: paper,
        gloss: if night { mix(ink, Color::WHITE, 0.5) } else { Color::WHITE },
        wood: if night { mix(paper, Color::WHITE, 0.035) } else { mix(paper, Color::WHITE, 0.42) },
        brass,
        on_brass: on(brass),
        bright,
        felt,
        ivory: hex(if night { "#f4eee1" } else { "#fffdf7" }),
        ebony: hex("#17151a"),
        track: Color { a: if night { 0.24 } else { 0.22 }, ..ink },
        paper: hex(if night { "#e9e2d2" } else { "#fdfaf2" }),
        print: hex("#221e1a"),
        night,
    }
}
/// What an airport is made of. Its signs have the colour of the accent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Airport {
    pub sign: Color,
    pub on_sign: Color,
    /// The same colour, to be read on what is dark.
    pub bright: Color,
    /// The board, its frame, its flaps, and what is between them.
    pub board: Color,
    pub frame: Color,
    pub upper: Color,
    pub lower: Color,
    pub gap: Color,
    pub letter: Color,
    pub asphalt: Color,
    /// What is painted on it.
    pub line: Color,
    pub plane: Color,
    /// The gaps in the wall, and the daylight on it.
    pub joint: Color,
    pub day: Color,
    pub steel: Color,
    pub rubber: Color,
    pub cabin: Color,
    /// Boarding passes, and what is printed on them.
    pub paper: Color,
    pub print: Color,
    pub night: bool,
}
pub fn airport(paper: Color, ink: Color, accent: Color) -> Airport {
    use crate::theme::{from_hsl, to_hsl};
    let night = luma(paper) < luma(ink);
    let (h, s, _) = to_hsl(accent);
    // Signs are yellow, unless the accent says otherwise.
    let sign = if s < 0.12 {
        hex("#f5c518")
    } else {
        // Yellow and green look bright much sooner than blue does.
        let light = if (0.1..0.5).contains(&h) { 0.53 } else { 0.62 };
        from_hsl(h, s.clamp(0.72, 0.92), light)
    };
    let hue = |c: Color, k: f32| mix(c, paper, k);
    let (board, upper, lower) = (hex("#1d1f22"), hex("#34373c"), hex("#26282c"));
    let letter = hex("#f4f1e8");
    let mut bright = sign;
    while crate::theme::contrast(bright, upper) < 5.2 {
        bright = mix(bright, Color::WHITE, 0.08);
    }
    let low = |c: Color| if night { mix(c, Color::BLACK, 0.18) } else { c };
    let asphalt = if night { hue(hex("#2a2c2f"), 0.16) } else { hex("#46484b") };
    Airport {
        sign,
        on_sign: on(sign),
        bright,
        board: low(board),
        frame: hex("#0f1012"),
        upper: low(upper),
        lower: low(lower),
        gap: hex("#0b0c0d"),
        letter,
        asphalt,
        line: hex(if night { "#e4e2db" } else { "#f6f4ee" }),
        plane: hex(if night { "#dcdfe3" } else { "#f7f8f9" }),
        joint: Color { a: if night { 0.5 } else { 0.15 }, ..mix(ink, Color::BLACK, 0.8) },
        day: Color { a: if night { 0.05 } else { 0.5 }, ..mix(sign, Color::WHITE, 0.82) },
        steel: hex(if night { "#8b9096" } else { "#b9bdc2" }),
        rubber: hex(if night { "#1b1c1e" } else { "#2f3134" }),
        cabin: if night { mix(paper, hex("#e9ebee"), 0.32) } else { hex("#eff0f1") },
        paper: if night { hex("#e2dfd6") } else { hex("#fdfcf8") },
        print: hex("#1c1d20"),
        night,
    }
}
/// What a swimming pool is made of. The water has the colour of the accent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Basin {
    pub water: Color,
    pub deep: Color,
    /// The lines on its ground, and the light on them.
    pub line: Color,
    pub light: Color,
    /// The gaps between the stones beside it, and the white ones at its edge.
    pub joint: Color,
    pub edge: Color,
    pub red: Color,
    pub white: Color,
    /// What is loud on the water.
    pub sun: Color,
    pub shade: Color,
    pub skin: Color,
    pub suit: Color,
    pub night: bool,
}
pub fn basin(paper: Color, ink: Color, accent: Color) -> Basin {
    use crate::theme::{deep, from_hsl, to_hsl};
    let night = luma(paper) < luma(ink);
    let turquoise = hex("#1298bf");
    let (h, s, _) = to_hsl(accent);
    // Nobody swims in brown or red water. Such an accent goes into the rope instead.
    let warm = !(0.23..0.94).contains(&h);
    let own = if s < 0.12 || warm { turquoise } else { from_hsl(h, s.clamp(0.5, 0.86), 0.42) };
    let own = mix(own, turquoise, 0.18);
    let red = match (warm && s >= 0.12, night) {
        (true, _) => from_hsl(h, s.clamp(0.7, 0.9), if night { 0.6 } else { 0.52 }),
        (false, false) => hex("#d8402a"),
        (false, true) => hex("#ef5b40"),
    };
    let (hue, _, _) = to_hsl(own);
    let light = mix(from_hsl(hue, 0.7, 0.86), Color::WHITE, 0.45);
    let sun = hex("#ffe08a");
    let (water, low, line) = if night {
        (deep(own, 4.6), deep(mix(own, Color::BLACK, 0.4), 11.5), deep(own, 14.5))
    } else {
        (deep(own, 3.2), deep(own, 6.2), deep(own, 9.0))
    };
    Basin {
        water,
        deep: low,
        line: Color { a: if night { 0.8 } else { 0.86 }, ..line },
        light,
        joint: mix(paper, if night { Color::BLACK } else { ink }, if night { 0.45 } else { 0.2 }),
        edge: if night { mix(paper, ink, 0.34) } else { mix(paper, Color::WHITE, 0.82) },
        red,
        white: if night { mix(ink, Color::WHITE, 0.2) } else { Color::WHITE },
        sun,
        shade: Color { a: if night { 0.5 } else { 0.3 }, ..mix(line, Color::BLACK, 0.5) },
        skin: hex(if night { "#a06544" } else { "#b9764f" }),
        suit: mix(line, Color::BLACK, 0.35),
        night,
    }
}
/// The little card beside a picture.
pub fn label_card(paper: Color, ink: Color, accent: Color) -> Color {
    if luma(paper) < luma(ink) {
        mix(paper, ink, 0.13)
    } else {
        hall(paper, ink, accent).mat
    }
}
/// How bright a lamp is that is switched on at 0 and burns at 1.
pub fn flicker(t: f32) -> f32 {
    let on = |from: f32, over: f32| {
        let u = ((t - from) / over).clamp(0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    };
    (0.62 * on(0.0, 0.16) - 0.4 * on(0.18, 0.1) + 0.78 * on(0.3, 0.5)).clamp(0.0, 1.0)
}
/// What a museum is made of, out of the colours of the page.
#[derive(Debug, Clone, Copy)]
pub struct Hall {
    /// The wood of the frames, and the paper around the pictures in them.
    pub frame: Color,
    pub mat: Color,
    /// The boards of the floor, and the white one along the wall.
    pub floor: Color,
    pub board: Color,
    pub light: Color,
    /// The dark and the bright side of brass.
    pub brass: [Color; 2],
    pub shade: Color,
}
pub fn hall(paper: Color, ink: Color, accent: Color) -> Hall {
    let dark = luma(paper) < luma(ink);
    let (oak, walnut) = (hex("#b98a58"), hex("#6b4a30"));
    let oak = mix(oak, accent, 0.08);
    let brass = mix(hex("#a87f3e"), accent, 0.18);
    let brass = [mix(brass, Color::BLACK, 0.42), mix(brass, Color::WHITE, 0.52)];
    let warm = mix(hex("#fff1d6"), accent, 0.06);
    if dark {
        Hall {
            frame: mix(mix(paper, ink, 0.2), walnut, 0.6),
            mat: mix(ink, paper, 0.13),
            floor: mix(paper, oak, 0.4),
            board: mix(paper, ink, 0.24),
            light: warm,
            brass,
            shade: Color { a: 0.62, ..Color::BLACK },
        }
    } else {
        Hall {
            frame: mix(ink, Color::BLACK, 0.1),
            mat: mix(paper, Color::WHITE, 0.86),
            // Pale, so that keys and small words on it are easy to see.
            floor: mix(mix(paper, oak, 0.74), Color::WHITE, 0.3),
            board: mix(paper, Color::WHITE, 0.72),
            light: mix(warm, Color::WHITE, 0.3),
            brass,
            shade: Color { a: 0.34, ..mix(ink, Color::BLACK, 0.5) },
        }
    }
}
/// Wide and heavy, for names, and a little lighter for headings.
pub const CHROME: Font = face("Dt Chrome", Weight::ExtraBold);
pub const CHROME_LIGHT: Font = face("Dt Chrome", Weight::Bold);
/// The dark and the bright side of polished metal. It takes on a little of the colour around it.
pub fn metal(accent: Color) -> [Color; 2] {
    let (r, g, b) = (accent.r, accent.g, accent.b);
    let strong = r.max(g).max(b) - r.min(g).min(b);
    let dark = crate::theme::mix(Color::from_rgb8(8, 9, 14), accent, 0.42 * strong);
    [dark, crate::theme::mix(Color::WHITE, accent, 0.3 * strong)]
}
/// Large titles with fine ends, and quiet words beside them.
pub const GRAIN: Font = Font::with_name("Dt Grain");
pub const SHADE: Font = face("Dt Shade", Weight::Medium);
pub const SHADE_BOLD: Font = face("Dt Shade", Weight::Semibold);
/// The narrow letters of start numbers and timing screens.
pub const RACE: Font = face("Dt Race", Weight::Medium);
pub const RACE_BOLD: Font = face("Dt Race", Weight::Semibold);
pub const RACE_LOUD: Font =
    Font { weight: Weight::ExtraBold, style: Style::Italic, ..Font::with_name("Dt Race") };
/// Tall and narrow, as on film posters.
pub const TITLE: Font = Font::with_name("Dt Title");
/// The plain letters every old computer had. The clock of the player has those of the arcade.
pub const SYSTEM: Font = Font::with_name("Dt System");
pub const SYSTEM_BOLD: Font = face("Dt System", Weight::Bold);
pub const ORBIT: Font = Font::with_name("Dt Orbit");
pub const ORBIT_BOLD: Font = face("Dt Orbit", Weight::Semibold);
pub const SIGNS_BOLD: Font = face("Dt Signs", Weight::ExtraBold);

macro_rules! cut {
    ($($f:literal),+) => { &[$(include_bytes!(concat!("../../../fonts/faces/", $f, ".ttf")) as &[u8]),+] };
}

impl Face {
    pub const ALL: [Face; 25] = [
        Lithic, Minimal, Material, Glass, Magazine, Arcade, Comic, Ink, Metro, Cosmos, Scrapbook,
        Deco, Desktop, Cinema, Chrono, Prix, Cards, Blueprint, Dither, Mercury, Gallery, Pool,
        Departures, Piano, Summit,
    ];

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
            Cosmos => "cosmos",
            Scrapbook => "scrapbook",
            Deco => "deco",
            Desktop => "desktop",
            Cinema => "cinema",
            Chrono => "chrono",
            Prix => "prix",
            Cards => "cards",
            Blueprint => "blueprint",
            Dither => "dither",
            Mercury => "mercury",
            Gallery => "gallery",
            Pool => "pool",
            Departures => "departures",
            Piano => "piano",
            Summit => "summit",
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
            Cosmos => "Cosmos",
            Scrapbook => "Scrapbook",
            Deco => "Deco",
            Desktop => "Desktop",
            Cinema => "Cinema",
            Chrono => "Chrono",
            Prix => "Grand Prix",
            Cards => "Cards",
            Blueprint => "Blueprint",
            Dither => "Dither",
            Mercury => "Mercury",
            Gallery => "Gallery",
            Pool => "Pool",
            Departures => "Departures",
            Piano => "Piano",
            Summit => "Summit",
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
            Cosmos => "the dial",
            Scrapbook => "the coloured pencils",
            Deco => "the rays of the stage",
            Desktop => "the lamps of the player",
            Cinema => "the light of the projector",
            Chrono => "the marks of the watch",
            Prix => "the speed of the car",
            Cards => "the pattern of the deck",
            Blueprint => "the plotted sound",
            Dither => "the dots",
            Mercury => "the liquid metal",
            Gallery => "the lamps",
            Pool => "the water",
            Departures => "the signs",
            Piano => "the brass",
            Summit => "the rope",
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
            Cosmos => "A star atlas, and your songs are planets",
            Scrapbook => "Polaroids, tape and handwritten lyrics",
            Deco => "A theatre in gold and emerald",
            Desktop => "Windows, folders and a taskbar, as in 1995",
            Cinema => "Your song as a film on the wide screen",
            Chrono => "A fine watch, and its large hand is your song",
            Prix => "A race, and your song is one lap of it",
            Cards => "A deck on a blue table, and your queue is the hand",
            Blueprint => "Your music as a technical drawing",
            Dither => "Covers in two colours, until you point at them",
            Mercury => "Liquid metal that flows around your music",
            Gallery => "A museum, and every cover hangs in a frame",
            Pool => "Covers float, and a swimmer follows the song",
            Departures => "An airport, and your song is a taxiing plane",
            Piano => "A grand piano, and its keys go down with the music",
            Summit => "A snowy mountain, and your song climbs it",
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
            Cosmos => cut!("DtOrbit-Regular", "DtOrbit-SemiBold"),
            Scrapbook => cut!("DtPen-Regular", "DtTyped-Regular"),
            Deco => cut!("DtMarquee-Regular", "DtDeco-Regular", "DtDeco-SemiBold"),
            Desktop => cut!("DtSystem-Regular", "DtSystem-Bold", "DtPress-Regular"),
            Cinema => cut!("DtTitle-Regular", "DtOrbit-Regular", "DtOrbit-SemiBold"),
            Chrono => cut!("DtDial-Regular"),
            Prix => cut!("DtRace-Medium", "DtRace-SemiBold", "DtRace-ExtraBoldItalic"),
            Cards => cut!("DtCard-Regular", "DtTable-Regular"),
            Blueprint => cut!("DtPlan-Regular", "DtPlan-Bold"),
            Dither => cut!("DtGrain-Regular", "DtShade-Medium", "DtShade-SemiBold"),
            Gallery => cut!("DtWall-Regular", "DtLabel-Medium", "DtLabel-Bold"),
            Pool => cut!("DtSwim-Regular", "DtLane-Medium", "DtLane-Bold"),
            Departures => cut!("DtFlap-Bold", "DtGate-Medium", "DtGate-Bold"),
            Piano => cut!("DtGrand-Regular", "DtScore-Medium", "DtScore-Bold"),
            Summit => cut!("DtPeak-ExtraBold", "DtTrail-Medium", "DtTrail-Bold"),
            Mercury => {
                cut!("DtChrome-ExtraBold", "DtChrome-Bold", "DtShade-Medium", "DtShade-SemiBold")
            }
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
            Cosmos => ORBIT,
            Scrapbook => TYPED,
            Deco => DECO,
            Desktop => SYSTEM,
            Cinema => ORBIT,
            Chrono => DIAL,
            Prix => RACE,
            Cards => TABLE,
            Blueprint => PLAN,
            Dither => SHADE,
            Mercury => SHADE,
            Gallery => LABEL,
            Pool => LANE,
            Departures => GATE,
            Piano => SCORE,
            Summit => TRAIL,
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
            Cosmos => ORBIT_BOLD,
            Scrapbook => TYPED,
            Deco => DECO_BOLD,
            Desktop => SYSTEM_BOLD,
            Cinema => ORBIT_BOLD,
            Chrono => DIAL,
            Prix => RACE_BOLD,
            Cards => CARD,
            Blueprint => PLAN_BOLD,
            Dither => SHADE_BOLD,
            Mercury => SHADE_BOLD,
            Gallery => LABEL_BOLD,
            Pool => LANE_BOLD,
            Departures => GATE_BOLD,
            Piano => SCORE_BOLD,
            Summit => TRAIL_BOLD,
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
            Cosmos => STARS,
            Scrapbook => PEN,
            Deco => MARQUEE,
            Desktop => SYSTEM_BOLD,
            Cinema => TITLE,
            Chrono => DIAL,
            Prix => RACE_LOUD,
            Cards => CARD,
            Blueprint => PLAN_BOLD,
            Dither => GRAIN,
            Mercury => CHROME,
            Gallery => WALL,
            Pool => SWIM,
            Departures => FLAP,
            Piano => GRAND,
            Summit => PEAK,
        })
    }

    /// Corner radius for buttons and covers, then for large boxes. Negative means the corner is
    /// cut.
    pub fn corners(self) -> Option<(f32, f32)> {
        Some(match self {
            Lithic => return None,
            Mercury => (14.0, 26.0),
            Gallery => (2.0, 3.0),
            Pool => (8.0, 14.0),
            Departures => (4.0, 9.0),
            Piano => (3.0, 6.0),
            Summit => (3.0, 6.0),
            Minimal | Magazine | Arcade | Comic | Blueprint | Dither => (0.0, 0.0),
            Material => (17.0, 40.0),
            Glass => (17.0, 34.0),
            Ink => (5.0, 8.0),
            Metro => (4.0, 6.0),
            Cosmos => (3.0, 4.0),
            Scrapbook => (2.0, 2.0),
            Deco => (steps(5.0), steps(12.0)),
            Desktop => (RAISED, RAISED),
            Cinema => (2.0, 4.0),
            Chrono => (6.0, 10.0),
            Prix => (2.0, 2.0),
            Cards => (6.0, 12.0),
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
        matches!(self, Lithic | Glass | Arcade | Cosmos | Deco | Cinema | Chrono)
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
            // An old atlas by day.
            Cosmos => (
                ["#e6ebf4", "#f5f8fc", "#141c3a", "#56608a", "#8c5f16", "#ffffff", "#8c5f16"],
                ["#0a1024", "#121a38", "#f4ead4", "#9aa2c0", "#d8b46c", "#0a1024", "#d8b46c"],
            ),
            // Squared paper by day, by night an album with black pages and white pencil.
            Scrapbook => (
                ["#f3ecdc", "#fffdf7", "#2b2724", "#6f665b", "#d8402f", "#ffffff", "#d8402f"],
                ["#1e1b19", "#2b2724", "#f4ecdb", "#b0a698", "#ee6a55", "#1e1b19", "#ee6a55"],
            ),
            // The house by day, and with the lights out.
            Deco => (
                ["#f3ead4", "#fcf6e8", "#14241e", "#5f5f4c", "#8a6116", "#ffffff", "#8a6116"],
                ["#0c1210", "#15211c", "#f5ecd6", "#a5a38d", "#d9b562", "#0c1210", "#d9b562"],
            ),
            // White fields in grey windows, and the same with the lamp switched off.
            Desktop => (
                ["#ffffff", "#c6c4be", "#111111", "#4b4945", "#122a7c", "#ffffff", "#122a7c"],
                ["#1a1b1e", "#3b3d42", "#efede7", "#b3b1ab", "#8fb0ff", "#10131c", "#8fb0ff"],
            ),
            // The foyer by day, and the hall when the lights are out.
            Cinema => (
                ["#ece6da", "#f8f4eb", "#17130f", "#655b4f", "#17130f", "#f8f4eb", "#ab4517"],
                ["#0a0908", "#191613", "#f3ead8", "#a89d8b", "#f3ead8", "#0a0908", "#f0935a"],
            ),
            // Blued steel on a silver dial by day, rose gold on slate by night.
            Chrono => (
                ["#e9e7e2", "#f6f4ef", "#1d242c", "#5a626b", "#1d4a8c", "#ffffff", "#1d4a8c"],
                ["#1a2027", "#252d37", "#f2ede2", "#a3a9ae", "#e0b983", "#1a2027", "#e0b983"],
            ),
            // The programme of a race, and the track under lamps.
            Prix => (
                ["#f1efe9", "#fbfaf6", "#15161a", "#5d5f66", "#d8430a", "#ffffff", "#d8430a"],
                ["#121317", "#1e2026", "#f3f1eb", "#a2a4ab", "#ff6a24", "#14151a", "#ff6a24"],
            ),
            // A pale cloth, and a blue one in the evening.
            Cards => (
                ["#dde4ef", "#f8fafd", "#17203a", "#56607a", "#b51f2e", "#ffffff", "#b51f2e"],
                ["#1a2a56", "#243870", "#f6f0e3", "#b4bacb", "#f25d68", "#1c0b14", "#f25d68"],
            ),
            // Drawing paper and a red pencil, and white lines on blue in the evening.
            Blueprint => (
                ["#f1f5fb", "#ffffff", "#143c86", "#51699a", "#c8401c", "#ffffff", "#c8401c"],
                ["#17479e", "#123c89", "#f2f7ff", "#a9c4ee", "#ffd84d", "#10244a", "#ffd84d"],
            ),
            // A clear morning in the snow, and the hour after the sun has gone.
            Summit => (
                ["#eef1f5", "#fbfcfe", "#13233a", "#4a5a72", "#bf2f1c", "#ffffff", "#bf2f1c"],
                ["#0b1424", "#162238", "#e9eff7", "#a2b0c5", "#ff7b5c", "#230b06", "#ff7b5c"],
            ),
            // White lacquer by day, and black lacquer in the evening.
            Piano => (
                ["#efece6", "#fbf9f5", "#1b1815", "#5e564d", "#855817", "#ffffff", "#855817"],
                ["#0b0a0b", "#1a1719", "#f3ecdf", "#aca395", "#d8b06a", "#17130c", "#d8b06a"],
            ),
            // The hall of an airport by day, and at night when only the signs are lit.
            Departures => (
                ["#dedbd3", "#f3f1ec", "#1c1d20", "#56575a", "#785c00", "#ffffff", "#785c00"],
                ["#17191c", "#22252a", "#f1efe9", "#a7a9ab", "#f5c518", "#17181a", "#f5c518"],
            ),
            // Warm stone around the water, and the same place in the evening.
            Pool => (
                ["#e9dfcb", "#f8f3e8", "#1f2a2e", "#5a6062", "#0a6488", "#ffffff", "#0a6488"],
                ["#141d23", "#1f2b33", "#eef4f5", "#a3b3ba", "#5cc8e6", "#05222e", "#5cc8e6"],
            ),
            // A plastered wall by day, and after closing time when only the lamps are on.
            Gallery => (
                ["#d3cdc2", "#f7f5f0", "#24211d", "#544e45", "#8f3220", "#ffffff", "#8f3220"],
                ["#211e1b", "#302b27", "#f1ece1", "#aca499", "#e87b60", "#1c0d08", "#e87b60"],
            ),
            // A bright studio, and the same one with its lamps off.
            Mercury => (
                ["#e4e6ea", "#f1f2f5", "#14161b", "#5a5e69", "#34437a", "#ffffff", "#34437a"],
                ["#0c0d11", "#181a20", "#eceef3", "#9a9fab", "#b9c6f0", "#0c0f1c", "#b9c6f0"],
            ),
            // Newsprint, and a dark screen with warm dots.
            Dither => (
                ["#ece8dd", "#f7f4ec", "#16130f", "#5c564c", "#b83a1b", "#ffffff", "#b83a1b"],
                ["#0e0d0f", "#1a191b", "#ece6d8", "#a39d92", "#ef6a4c", "#150a07", "#ef6a4c"],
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

/// All colours of an interface besides its palette.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tones {
    pub chord: [Color; 6],
    pub holds: [Color; 4],
}

impl Tones {
    pub fn usual(t: &Theme, accent: Color) -> Tones {
        Tones { chord: usual_chord(t, accent), holds: usual_containers(t, accent) }
    }
    /// The same colours turned until they match a cover. How bright each is stays as it was, but
    /// they come closer together, or half of them would have nothing to do with the cover.
    pub fn of_cover(t: &Theme, accent: Color, second: Option<Color>) -> Tones {
        let (h, s, _) = to_hsl(accent);
        let own = usual_chord(t, accent);
        let first = to_hsl(own[0]).0;
        // The lines of a map must be told apart.
        let near = if now() == Metro { 0.75 } else { 0.2 };
        let mut chord = own.map(|c| {
            let (own_h, own_s, l) = to_hsl(c);
            let off = (own_h - first + 1.5).rem_euclid(1.0) - 0.5;
            from_hsl((h + off * near).rem_euclid(1.0), own_s.min(0.88), l)
        });
        let beside = second.map_or((h + 0.05).rem_euclid(1.0), |c| to_hsl(c).0);
        let strong = to_hsl(second.unwrap_or(accent)).1.clamp(0.45, 0.85);
        chord[1] = from_hsl(beside, strong, to_hsl(own[1]).2);
        if now() == Comic {
            // Its loudest colour stands on the first one, in titles too.
            chord[1] = from_hsl(h, 0.88, to_hsl(own[1]).2);
            chord[2] = from_hsl(beside, 0.92, 0.66);
        }
        let hold = |h: f32, l: f32| from_hsl(h, s.clamp(0.3, 0.8) * 0.72, l);
        let on = |h: f32, l: f32| from_hsl(h, 0.85, l);
        let holds = if t.paper_dark() {
            [hold(h, 0.27), on(h, 0.93), hold(beside, 0.28), on(beside, 0.92)]
        } else {
            [on(h, 0.89), on(h, 0.15), on(beside, 0.9), on(beside, 0.15)]
        };
        Tones { chord, holds }
    }
    pub fn toward(&self, to: &Tones, k: f32) -> Tones {
        let f = |i: usize| mix(self.chord[i], to.chord[i], k);
        let g = |i: usize| mix(self.holds[i], to.holds[i], k);
        Tones { chord: std::array::from_fn(f), holds: std::array::from_fn(g) }
    }
}

pub fn chord(t: &Theme, accent: Color) -> [Color; 6] {
    t.tones.map_or_else(|| usual_chord(t, accent), |(tones, _)| tones.chord)
}
fn usual_chord(t: &Theme, accent: Color) -> [Color; 6] {
    if t.skin_id.starts_with("own:") && now() != Lithic {
        return match now() {
            Glass => ["#ff3d81", "#7b3cff", "#ff9a3d", "#2f5bff", "#e23b9c", "#7b3cff"],
            Material => ["#6b3fa0", "#a03f6b", "#3f6ba0", "#a0703f", "#3f8f7a", "#8a4fc0"],
            // Red, blue, yellow, green, orange and violet line.
            Metro if t.paper_dark() => {
                ["#ff4a3d", "#4a90ff", "#ffc62e", "#22b573", "#ff8a2b", "#b678dc"]
            }
            Metro => ["#e1251b", "#0a59c4", "#f7b500", "#008a4b", "#ef6c00", "#8b3fae"],
            Cosmos if t.paper_dark() => {
                ["#d8b46c", "#6f88dc", "#e8d3a0", "#7fc0b4", "#e09a80", "#b49ae0"]
            }
            Cosmos => ["#8c5f16", "#4a63b8", "#b98a3c", "#2f7f74", "#b0573c", "#6f55a8"],
            // Red pen, blue pen, yellow marker, and tape in mint, pink and sky blue.
            Scrapbook if t.paper_dark() => {
                ["#ee6a55", "#86a2ff", "#f6cf4a", "#8fd3b6", "#f3a0b2", "#9cc2ee"]
            }
            Scrapbook => ["#d8402f", "#2747c8", "#f6cf4a", "#8fcfb4", "#f3a0b2", "#9cc2ee"],
            // Gold, emerald, burgundy, sapphire, copper and ivory.
            Deco if t.paper_dark() => {
                ["#d9b562", "#2f9a7c", "#c25466", "#4f86c6", "#d98a55", "#f0e3bd"]
            }
            Deco => ["#8a6116", "#1d6b55", "#8c2f3f", "#2a5488", "#a5552c", "#6d6a3a"],
            // The bars of the windows, the wall, folders, red, the lamps and glass.
            Desktop if t.paper_dark() => {
                ["#8fb0ff", "#1f7a78", "#f2c44f", "#e0664c", "#5fe08a", "#9cc7ea"]
            }
            Desktop => ["#122a7c", "#1f7a78", "#f7ce57", "#c8553d", "#46e07a", "#9fc9ea"],
            // Orange and teal as films are graded, then the inks of posters.
            Cinema if t.paper_dark() => {
                ["#f0935a", "#4fa6a4", "#dcae4b", "#7288c4", "#cf5a4a", "#8f9aa3"]
            }
            Cinema => ["#ab4517", "#1f6e6d", "#a8761a", "#2c3f74", "#93261c", "#4c565e"],
            // Rose gold, then the lacquers dials are made in, and silver.
            Chrono if t.paper_dark() => {
                ["#e0b983", "#6f9be0", "#cf6a68", "#6fae8c", "#d98f62", "#c5ccd4"]
            }
            Chrono => ["#1d4a8c", "#9a6a24", "#8f2f35", "#2f6650", "#a4552c", "#56606b"],
            // The chips on the table.
            Cards if t.paper_dark() => {
                ["#f25d68", "#e8c57c", "#8fb4f6", "#7fcfae", "#d7a2e8", "#c9cedb"]
            }
            Cards => ["#b51f2e", "#8a6414", "#2a55ab", "#1f7355", "#7a3c94", "#4d566e"],
            // Coloured pencils that can be seen on blue, and those for white paper.
            Blueprint if t.paper_dark() => {
                ["#ffd84d", "#8fd3ff", "#ff9d7a", "#a5e6b4", "#f0b3e6", "#dfe8f7"]
            }
            Blueprint => ["#c8401c", "#143c86", "#a8650b", "#1d7550", "#8a3a86", "#4c6284"],
            // Jackets, tents and ropes.
            Summit if t.paper_dark() => {
                ["#ff7b5c", "#7fb8e6", "#f0bd5c", "#8ccf9a", "#c3a3e0", "#a9b9cb"]
            }
            Summit => ["#bf2f1c", "#1f5f8f", "#8a6210", "#35683f", "#6b4a86", "#52637a"],
            // Brass, felt, and the covers of old scores.
            Piano if t.paper_dark() => {
                ["#d8b06a", "#d0705f", "#93adc8", "#a3bb8e", "#caa0b6", "#c2a68c"]
            }
            Piano => ["#855817", "#8e1626", "#33536f", "#4b683b", "#7a3f5c", "#6a4a2f"],
            // What people travel with.
            Departures if t.paper_dark() => {
                ["#f5c518", "#7fb4d9", "#e8836a", "#8fc09a", "#d9a86c", "#b9b3d6"]
            }
            Departures => ["#785c00", "#24557a", "#a63d28", "#2f6a4a", "#8a5227", "#554c82"],
            // Towels in the sun.
            Pool if t.paper_dark() => {
                ["#5cc8e6", "#ff7a5e", "#f3c862", "#7fd0ae", "#ffa27a", "#9db4f0"]
            }
            Pool => ["#0a6488", "#c93a24", "#b07a12", "#2c7a62", "#c2603a", "#3a4f8f"],
            // The paints of an old master.
            Gallery if t.paper_dark() => {
                ["#e87b60", "#d9b36a", "#8fb3c7", "#a9ba86", "#cf9db0", "#c9b79c"]
            }
            Gallery => ["#8f3220", "#7a5716", "#2c566e", "#4a5f2c", "#7a3f58", "#5f5140"],
            // What thin oil shines like.
            Mercury if t.paper_dark() => {
                ["#b9c6f0", "#9fd3d6", "#e3c49a", "#d5a9c8", "#a9b6c9", "#c4b5ee"]
            }
            Mercury => ["#34437a", "#2c6a70", "#7d5a24", "#82426d", "#4b5970", "#5b4a94"],
            // The inks of a small press.
            Dither if t.paper_dark() => {
                ["#ef6a4c", "#e8c26a", "#7fb3c9", "#9fc08a", "#c79ad0", "#ece6d8"]
            }
            Dither => ["#b83a1b", "#8a6210", "#2a6480", "#44682f", "#7a4488", "#57514a"],
            // The colours of the teams.
            Prix if t.paper_dark() => {
                ["#ff6a24", "#5b93f5", "#2bb8a4", "#f0525e", "#f3b61f", "#a98bf0"]
            }
            Prix => ["#d8430a", "#1d5fd1", "#0d8577", "#c41f2d", "#a87708", "#6b4bb3"],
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
    t.tones.map_or_else(|| usual_containers(t, accent), |(tones, _)| tones.holds)
}
fn usual_containers(t: &Theme, accent: Color) -> [Color; 4] {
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

/// A radius our box shader draws as a corner with a step, a square of `cut` pixels. See
/// `rounded_box_sdf` in vendor/iced_wgpu.
pub const fn steps(cut: f32) -> f32 {
    1.0e6 + cut
}
/// Radii that give a box the edges of an old window: standing out, pressed in, a field to write in, a
/// groove. The border says how thick the lines are (0 for none), its colour does not matter.
/// See `bevelled` in vendor/iced_wgpu.
pub const RAISED: f32 = 3.0e6 + 8.0;
pub const SUNK: f32 = 3.0e6 + 16.0;
pub const FIELD: f32 = 3.0e6 + 24.0;
pub const GROOVE: f32 = 3.0e6 + 32.0;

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

/// Reads fonts where they lie in the program. iced would copy them first.
pub fn read_fonts(all: &[&'static [u8]]) {
    use iced_wgpu::graphics::text::{cosmic_text::fontdb::Source, font_system};
    let mut fonts = font_system().write().expect("nothing fails while it holds the fonts");
    for b in all {
        fonts.raw().db_mut().load_font_source(Source::Binary(std::sync::Arc::new(*b)));
    }
    // Nothing, but it tells iced that there are new ones.
    fonts.load_font(Vec::new().into());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::contrast;
    use std::cell::Cell;
    thread_local!(pub static WORN: Cell<Face> = const { Cell::new(Face::Lithic) });

    #[test]
    fn every_interface_takes_the_colours_of_a_cover() {
        let apart = |a: f32, b: f32| ((a - b + 1.5).rem_euclid(1.0) - 0.5).abs();
        for f in Face::ALL.into_iter().filter(|f| *f != Lithic) {
            put_on(f);
            for dark in [true, false] {
                let t = f.dress(Theme::default(), Wear::Own { dark });
                for h in [0.02, 0.08, 0.33, 0.6, 0.8] {
                    let cover = from_hsl(h, 0.7, 0.5);
                    let tones = Tones::of_cover(&t, cover, None);
                    let hue = |c: Color| to_hsl(c).0;
                    assert!(apart(hue(tones.chord[1]), h) < 0.07, "{f:?} {dark} {h}");
                    assert!(apart(hue(tones.holds[0]), h) < 0.02, "{f:?} {dark} {h}");
                    for (ground, on) in [(0, 1), (2, 3)] {
                        let l = |i: usize| crate::theme::luma(tones.holds[i]);
                        assert!((l(ground) - l(on)).abs() > 0.35, "{f:?} {dark} {h}: readable");
                    }
                }
            }
        }
    }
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
