//! What makes the moving lyrics of one interface different from those of the others: its letters,
//! where they stand, how they come and go, how the camera flies, and what is in the air.

use super::air::Air;
use super::forms::Form;
use super::letters::Sprite;
use super::moves::Move;
use super::tricks::{Beat, Hand, Pose, Trick, REST};
use super::{chance, lands, soft, springs};
use crate::face::{self, Face};
use crate::theme;
use crate::ui::print::Side;
use iced::{Font, Vector};
use std::f32::consts::PI;

/// How the words of an interface stand.
#[derive(Debug, Clone, Copy)]
pub struct Way {
    pub leading: f32,
    /// Between two words.
    pub gap: f32,
    /// The largest letters, as a part of the height.
    pub most: f32,
    pub side: Side,
    /// Every row is made as wide as the others.
    pub poster: bool,
    /// How far words stand off their row.
    pub loose: f32,
    /// How long a word needs until it is really there: it hits the ground, or can be read (ms). It
    /// sets off this long before it is sung.
    pub lead: f64,
    pub capitals: bool,
    /// Every row begins further in than the one above it.
    pub stairs: bool,
}

pub fn way() -> Way {
    let base = Way {
        leading: 1.04,
        gap: 0.26,
        most: 0.34,
        side: Side::Middle,
        poster: false,
        loose: 0.0,
        lead: 90.0,
        capitals: false,
        stairs: false,
    };
    match face::now() {
        Face::Lithic => Way { side: Side::Left, most: 0.26, lead: 215.0, ..base },
        Face::Minimal => Way { side: Side::Left, leading: 0.98, lead: 265.0, ..base },
        Face::Material => Way { leading: 1.16, gap: 0.3, lead: 110.0, ..base },
        Face::Glass => Way { leading: 1.12, lead: 290.0, ..base },
        Face::Magazine => Way { side: Side::Left, poster: true, lead: 270.0, ..base },
        Face::Arcade => Way { leading: 1.2, gap: 0.6, most: 0.26, lead: 253.0, ..base },
        Face::Comic => Way {
            poster: true,
            capitals: true,
            loose: 0.05,
            leading: 1.1,
            gap: 0.34,
            lead: 150.0,
            ..base
        },
        Face::Ink => Way { leading: 1.14, gap: 0.3, lead: 270.0, ..base },
        Face::Metro => Way { side: Side::Left, leading: 1.42, most: 0.24, lead: 350.0, ..base },
        Face::Cosmos => Way { leading: 1.34, gap: 0.42, loose: 0.14, lead: 320.0, ..base },
        Face::Scrapbook => Way { leading: 1.32, gap: 0.36, loose: 0.08, lead: 140.0, ..base },
        Face::Deco => Way { leading: 1.16, gap: 0.32, most: 0.3, lead: 270.0, ..base },
        Face::Summit => Way { leading: 1.06, gap: 0.27, most: 0.31, lead: 200.0, ..base },
        Face::Piano => Way { leading: 1.16, gap: 0.28, most: 0.32, lead: 180.0, ..base },
        Face::Departures => {
            Way { leading: 1.12, gap: 0.3, most: 0.34, capitals: true, lead: 240.0, ..base }
        }
        Face::Pool => Way { leading: 1.1, gap: 0.26, most: 0.32, lead: 300.0, ..base },
        Face::Gallery => Way { leading: 1.3, gap: 0.26, most: 0.32, lead: 280.0, ..base },
        Face::Mercury => Way { leading: 1.1, gap: 0.28, most: 0.34, lead: 260.0, ..base },
        Face::Dither => Way { leading: 0.94, gap: 0.22, most: 0.46, lead: 300.0, ..base },
        Face::Blueprint => {
            Way { side: Side::Left, leading: 1.3, gap: 0.32, most: 0.28, lead: 270.0, ..base }
        }
        Face::Cards => Way { leading: 1.32, gap: 0.36, most: 0.32, lead: 300.0, ..base },
        Face::Prix => Way { leading: 1.02, gap: 0.24, most: 0.4, lead: 230.0, ..base },
        Face::Chrono => Way { leading: 1.18, gap: 0.3, most: 0.32, lead: 230.0, ..base },
        Face::Cinema => {
            Way { capitals: true, leading: 0.98, gap: 0.2, most: 0.48, lead: 240.0, ..base }
        }
        Face::Desktop => {
            Way { side: Side::Left, leading: 1.42, gap: 0.52, most: 0.25, lead: 200.0, ..base }
        }
    }
}

/// How the camera of an interface behaves.
#[derive(Debug, Clone, Copy)]
pub struct Lens {
    /// How quickly it follows.
    pub quick: f32,
    /// How close it goes while there are few words.
    pub near: f32,
    /// How far it goes around a line while that is sung, in degrees.
    pub sway: f32,
    /// How far it may roll, in degrees, and how much it leans into a curve.
    pub roll: f32,
    pub bank: f32,
    /// As if somebody held it.
    pub hand: f32,
    /// How hard it jumps at a loud word.
    pub punch: f32,
}

pub struct Style {
    pub way: Way,
    pub lens: Lens,
    pub comes: &'static [Trick],
    pub goes: &'static [Trick],
    pub beats: &'static [Beat],
    pub moves: &'static [Move],
    /// Those for lines that follow each other at once.
    pub short: &'static [Move],
    pub forms: &'static [Form],
    pub air: Option<Air>,
    /// How bright the light around the words is, and the strong word again, huge and faint behind.
    pub glow: f32,
    pub echo: f32,
}

pub fn style() -> Style {
    use Beat::{
        Cut as Slit, Echoes, Flash, Gleam, Jump, Line, None as Quiet, Parts, Rays as Shine, Ring,
        Ripples, Shake, Swell, Throb, Wave as Hop, Whirl,
    };
    use Form::{
        Arc, Big, Carousel, Corner, Crawl, Depth, Fan, Pillar, Rows, Scatter, Stack, Stairs, Steps,
        Trail, Wave,
    };
    use Move::*;
    use Trick::{
        Bleed, Blinds, Burn, Clock, Door, Dots, Dust, Flag, Flare, Focus, Grain, Hinge, Iris,
        Letters, Melt, Own, Pixels, Rays, Ripple, Scan, Shatter, Slash, Smear, Smoke, Stretch,
        Strips, Swirl, Tear, Tiles, Tumble, Weave, Zoom,
    };
    let lens = |quick, near, sway, roll, bank, hand, punch| Lens {
        quick,
        near,
        sway,
        roll,
        bank,
        hand,
        punch,
    };
    let air = |sprites, many, size, drift, see| Some(Air { sprites, many, size, drift, see });
    let way = way();
    match face::now() {
        // Blocks of stone: heavy, slow, and when they break they really break.
        Face::Lithic => Style {
            way,
            lens: lens(4.4, 1.3, 7.0, 0.0, 0.3, 0.0, 0.05),
            comes: &[Own, Letters(Hand::Topple), Shatter, Letters(Hand::Rise), Dust, Hinge, Rays],
            goes: &[Shatter, Own, Dust, Letters(Hand::Drop), Hinge],
            beats: &[Throb, Shine, Quiet, Gleam],
            moves: &[RoomR, Through, DrumUp, Down, CubeL, Climb],
            short: &[Below, Deeper],
            forms: &[Rows, Steps, Depth, Corner, Big],
            air: air(&[Sprite::Soft, Sprite::Soft, Sprite::Square], 44, 5.0, (0.0, 14.0), 0.42),
            glow: 0.3,
            echo: 0.05,
        },
        // Only type, but the camera does everything.
        Face::Minimal => Style {
            way,
            lens: lens(5.4, 1.7, 9.0, 0.0, 0.5, 0.0, 0.05),
            comes: &[
                Own,
                Letters(Hand::Spread),
                Zoom,
                Letters(Hand::Zip),
                Focus,
                Blinds,
                Letters(Hand::Unfold),
            ],
            goes: &[Own, Trick::Through, Focus, Letters(Hand::Zip), Stretch, Blinds],
            beats: &[Quiet, Line, Swell, Jump],
            moves: &[Quarter, Dive, Whip, QuarterBack, Through, Down],
            short: &[Below, Beside, Deeper],
            forms: &[Rows, Stairs, Stack, Big, Depth, Trail],
            air: None,
            glow: 0.22,
            echo: 0.05,
        },
        Face::Material => Style {
            way,
            lens: lens(6.0, 1.5, 9.0, 2.4, 0.9, 0.0, 0.07),
            comes: &[
                Own,
                Letters(Hand::Pop),
                Swirl,
                Iris,
                Letters(Hand::Stretchy),
                Clock,
                Letters(Hand::Spin),
            ],
            goes: &[Own, Iris, Letters(Hand::Pop), Swirl, Letters(Hand::Spin), Clock],
            beats: &[Hop, Throb, Ring, Jump],
            moves: &[BankR, CubeR, Dive, BankL, Helix, Climb],
            short: &[Twist, Beside, Above],
            forms: &[Rows, Wave, Arc, Carousel, Big, Scatter],
            air: air(&[Sprite::Disc, Sprite::Petal, Sprite::Ring], 30, 15.0, (4.0, -16.0), 0.3),
            glow: 0.4,
            echo: 0.0,
        },
        // Lenses, focus, and light behind glass.
        Face::Glass => Style {
            way,
            lens: lens(4.2, 1.5, 10.0, 1.4, 0.8, 0.0, 0.05),
            comes: &[Own, Ripple, Letters(Hand::Focus), Scan, Trick::Through, Flare],
            goes: &[Own, Ripple, Letters(Hand::Focus), Smoke, Trick::Through],
            beats: &[Beat::Lens, Ripples, Gleam, Flash],
            moves: &[Through, BendR, Behind, BendL, Climb],
            short: &[Deeper, Nearer],
            forms: &[Arc, Rows, Depth, Trail, Pillar],
            air: air(&[Sprite::Disc, Sprite::Disc, Sprite::Soft], 40, 26.0, (5.0, -9.0), 0.26),
            glow: 0.55,
            echo: 0.08,
        },
        // Ink on paper: printed, cut and turned over.
        Face::Magazine => Style {
            way,
            lens: lens(5.2, 1.55, 6.0, 0.0, 0.3, 0.0, 0.05),
            comes: &[Own, Dots, Letters(Hand::Unfold), Strips, Smear, Letters(Hand::Rise), Stretch],
            goes: &[Own, Tear, Strips, Dots, Smear, Letters(Hand::Rise)],
            beats: &[Echoes, Quiet, Line, Parts],
            moves: &[Flip, Right, Quarter, RoomL, Whip, Down],
            short: &[Beside, Below],
            forms: &[Stack, Big, Rows, Corner, Stairs],
            air: None,
            glow: 0.16,
            echo: 0.06,
        },
        Face::Arcade => Style {
            way,
            lens: lens(6.6, 1.2, 8.0, 0.0, 0.0, 0.0, 0.06),
            comes: &[
                Own,
                Pixels,
                Letters(Hand::Type),
                Tiles,
                Letters(Hand::Drop),
                Weave,
                Letters(Hand::Land),
            ],
            goes: &[Own, Tiles, Pixels, Letters(Hand::Drop), Grain, Weave],
            beats: &[Hop, Jump, Flash, Shake],
            moves: &[Right, CubeR, Up, Whip, Through, DrumDown],
            short: &[Above, Beside],
            forms: &[Rows, Steps, Wave, Depth, Trail],
            air: air(&[Sprite::Square, Sprite::Plus], 38, 7.0, (-18.0, 0.0), 0.5),
            glow: 0.5,
            echo: 0.0,
        },
        // Loud. Everything is thrown, and the camera is thrown after it.
        Face::Comic => Style {
            way,
            lens: lens(8.6, 1.6, 9.0, 4.0, 1.4, 1.0, 0.13),
            comes: &[
                Own,
                Letters(Hand::Land),
                Trick::Through,
                Slash,
                Letters(Hand::Rush),
                Rays,
                Letters(Hand::Pop),
            ],
            goes: &[Own, Shatter, Letters(Hand::Gather), Slash, Trick::Through, Dots],
            beats: &[Shake, Jump, Slit, Parts, Shine],
            moves: &[Whip, BankR, Behind, RoomR, BankL, Slant],
            short: &[Beside, Twist, Nearer],
            forms: &[Rows, Big, Scatter, Corner, Fan],
            air: air(&[Sprite::Disc, Sprite::Star], 26, 11.0, (0.0, -26.0), 0.4),
            glow: 0.3,
            echo: 0.0,
        },
        // Wet ink, smoke, and one stroke of the sword.
        Face::Ink => Style {
            way,
            lens: lens(3.6, 1.45, 8.0, 0.0, 0.6, 0.0, 0.03),
            comes: &[Own, Bleed, Smoke, Slash, Letters(Hand::Soft), Ripple],
            goes: &[Slash, Smoke, Own, Bleed, Ripple, Dust],
            beats: &[Quiet, Slit, Ripples],
            moves: &[Climb, Through, BendR, Right, Helix],
            short: &[Beside, Deeper],
            forms: &[Rows, Depth, Stairs, Arc, Pillar],
            air: air(&[Sprite::Petal], 26, 13.0, (22.0, 30.0), 0.55),
            glow: 0.26,
            echo: 0.07,
        },
        // Trains: along the line, around the corner, into the tunnel.
        Face::Metro => Style {
            way,
            lens: lens(5.4, 1.4, 7.0, 0.0, 0.8, 0.0, 0.05),
            comes: &[Own, Letters(Hand::Board), Door, Letters(Hand::Rush), Blinds, Smear],
            goes: &[Own, Letters(Hand::Board), Letters(Hand::Rush), Door, Blinds],
            beats: &[Quiet, Hop, Flash],
            moves: &[Whip, RoomR, Right, Through, RoomL, BendR],
            short: &[Beside, Below],
            forms: &[Rows, Corner, Trail, Rows, Steps],
            air: air(&[Sprite::Streak], 26, 40.0, (-60.0, 0.0), 0.32),
            glow: 0.34,
            echo: 0.0,
        },
        Face::Cosmos => Style {
            way,
            lens: lens(3.4, 1.6, 12.0, 3.0, 1.0, 0.0, 0.04),
            comes: &[
                Own,
                Letters(Hand::Fly),
                Flare,
                Letters(Hand::Orbit),
                Letters(Hand::Spark),
                Zoom,
                Dust,
            ],
            goes: &[Own, Dust, Flare, Letters(Hand::Fly), Zoom, Letters(Hand::Spark)],
            beats: &[Shine, Flash, Swell, Ring],
            moves: &[Through, Helix, Spiral, Behind, BendL, Climb],
            short: &[Deeper, Twist],
            forms: &[Depth, Crawl, Trail, Rows, Arc, Pillar],
            air: air(&[Sprite::Soft, Sprite::Soft, Sprite::Star], 150, 9.0, (0.0, -3.0), 1.0),
            glow: 0.7,
            echo: 0.0,
        },
        // Paper that is torn, folded, dropped and blown away.
        Face::Scrapbook => Style {
            way,
            lens: lens(5.6, 1.45, 8.0, 4.0, 0.8, 0.8, 0.06),
            comes: &[
                Own,
                Hinge,
                Tear,
                Letters(Hand::Gather),
                Flag,
                Trick::Flip,
                Letters(Hand::Pop),
            ],
            goes: &[Own, Flag, Tear, Tumble, Letters(Hand::Drop), Hinge],
            beats: &[Quiet, Hop, Throb, Whirl],
            moves: &[Slant, Quarter, Floor, BankL, Flip, BankR],
            short: &[Twist, Below],
            forms: &[Scatter, Rows, Fan, Big, Depth],
            air: air(&[Sprite::Sheet, Sprite::Petal], 24, 13.0, (12.0, 34.0), 0.5),
            glow: 0.0,
            echo: 0.0,
        },
        // A lift, doors, and searchlights.
        Face::Deco => Style {
            way,
            lens: lens(4.6, 1.35, 7.0, 0.0, 0.3, 0.0, 0.05),
            comes: &[Own, Door, Letters(Hand::Unfold), Scan, Rays, Letters(Hand::Rise), Iris],
            goes: &[Own, Door, Rays, Iris, Scan, Letters(Hand::Unfold)],
            beats: &[Gleam, Shine, Echoes, Quiet],
            moves: &[Up, DrumUp, CubeL, Through, CubeR],
            short: &[Above, Nearer],
            forms: &[Rows, Stack, Arc, Steps, Pillar],
            air: air(&[Sprite::Soft, Sprite::Star], 44, 7.0, (0.0, -14.0), 0.7),
            glow: 0.5,
            echo: 0.05,
        },
        // Everything an old slide show could do.
        Face::Desktop => Style {
            way,
            lens: lens(6.4, 1.45, 7.0, 0.0, 0.0, 0.0, 0.05),
            comes: &[
                Own,
                Tiles,
                Letters(Hand::Type),
                Grain,
                Stretch,
                Letters(Hand::Spiral),
                Strips,
            ],
            goes: &[Own, Tiles, Grain, Letters(Hand::Spiral), Strips, Pixels],
            beats: &[Quiet, Throb, Hop, Shake],
            moves: &[Slant, CubeR, Dive, Flip, CubeL],
            short: &[Beside, Below],
            forms: &[Rows, Steps, Depth, Stairs, Wave],
            air: None,
            glow: 0.16,
            echo: 0.0,
        },
        // Titles: slow, wide, and the film burns.
        Face::Cinema => Style {
            way,
            lens: lens(3.9, 1.45, 8.0, 0.0, 0.5, 0.35, 0.05),
            comes: &[Own, Letters(Hand::Spread), Burn, Focus, Rays, Stretch, Letters(Hand::Soft)],
            goes: &[Own, Burn, Letters(Hand::Spread), Smoke, Stretch, Focus],
            beats: &[Quiet, Shine, Gleam, Jump],
            moves: &[Through, BendR, Down, Behind, RoomL, BendL],
            short: &[Deeper, Below],
            forms: &[Rows, Crawl, Big, Arc, Depth, Stack],
            air: air(&[Sprite::Soft, Sprite::Soft, Sprite::Disc], 70, 5.0, (6.0, -5.0), 0.5),
            glow: 0.5,
            echo: 0.05,
        },
        // Hands, wheels and springs.
        Face::Chrono => Style {
            way,
            lens: lens(5.0, 1.45, 8.0, 4.0, 1.0, 0.0, 0.05),
            comes: &[
                Own,
                Clock,
                Letters(Hand::Orbit),
                Letters(Hand::Spin),
                Trick::Flip,
                Letters(Hand::Spiral),
                Hinge,
            ],
            goes: &[Own, Clock, Letters(Hand::Spin), Swirl, Letters(Hand::Orbit), Trick::Flip],
            beats: &[Ring, Whirl, Quiet, Swell],
            moves: &[Spiral, DrumDown, Quarter, CubeR, BankR, DrumUp],
            short: &[Twist, Beside],
            forms: &[Fan, Rows, Carousel, Pillar, Depth],
            air: air(&[Sprite::Ring, Sprite::Soft], 34, 8.0, (0.0, 10.0), 0.4),
            glow: 0.32,
            echo: 0.0,
        },
        // As fast as it goes.
        Face::Prix => Style {
            way,
            lens: lens(8.0, 1.5, 8.0, 3.2, 2.2, 0.7, 0.09),
            comes: &[Own, Smear, Letters(Hand::Zip), Scan, Letters(Hand::Rush), Weave, Tumble],
            goes: &[Own, Smear, Letters(Hand::Rush), Tumble, Weave, Shatter],
            beats: &[Shake, Parts, Flash, Jump],
            moves: &[Whip, BendR, Through, Quarter, BendL],
            short: &[Beside, Deeper],
            forms: &[Rows, Trail, Corner, Arc, Rows],
            air: air(&[Sprite::Streak, Sprite::Streak, Sprite::Soft], 40, 34.0, (-220.0, 0.0), 0.4),
            glow: 0.42,
            echo: 0.0,
        },
        // Dealt, turned over, and seen from every side of the table.
        Face::Cards => Style {
            way,
            lens: lens(5.4, 1.45, 9.0, 3.0, 0.9, 0.0, 0.06),
            comes: &[
                Own,
                Trick::Flip,
                Letters(Hand::Gather),
                Tumble,
                Letters(Hand::Land),
                Door,
                Letters(Hand::Unfold),
            ],
            goes: &[Own, Trick::Flip, Tumble, Letters(Hand::Gather), Letters(Hand::Land)],
            beats: &[Whirl, Quiet, Throb, Gleam],
            moves: &[Flip, BankR, RoomR, CubeL, BankL, Floor],
            short: &[Twist, Beside],
            forms: &[Fan, Rows, Carousel, Scatter, Steps],
            air: air(
                &[Sprite::Suit(0), Sprite::Suit(1), Sprite::Suit(2), Sprite::Suit(3)],
                30,
                11.0,
                (8.0, 24.0),
                0.4,
            ),
            glow: 0.3,
            echo: 0.0,
        },
        // Put up on the walls, the floor and the ceiling of the house that is drawn.
        Face::Blueprint => Style {
            way,
            lens: lens(5.0, 1.5, 9.0, 0.0, 0.0, 0.0, 0.04),
            comes: &[
                Own,
                Letters(Hand::Topple),
                Scan,
                Letters(Hand::Type),
                Tiles,
                Letters(Hand::Zip),
                Blinds,
            ],
            goes: &[Own, Letters(Hand::Topple), Scan, Letters(Hand::Type), Tiles],
            beats: &[Line, Quiet, Gleam, Ring],
            moves: &[RoomR, Floor, Right, CubeR, RoomL, Ceiling],
            short: &[Below, Beside],
            forms: &[Rows, Corner, Steps, Depth, Stairs],
            air: air(&[Sprite::Plus], 60, 8.0, (0.0, 0.0), 0.4),
            glow: 0.26,
            echo: 0.0,
        },
        // Grain that gathers, and light that falls apart again.
        Face::Dither => Style {
            way,
            lens: lens(3.8, 1.55, 9.0, 0.0, 0.4, 0.0, 0.04),
            comes: &[Dots, Own, Grain, Letters(Hand::Focus), Bleed, Letters(Hand::Fly), Dust],
            goes: &[Dust, Grain, Own, Dots, Letters(Hand::Focus), Bleed],
            beats: &[Quiet, Echoes, Flash, Swell],
            moves: &[Through, BendL, Down, Behind, Right],
            short: &[Deeper, Below],
            forms: &[Rows, Big, Depth, Arc, Crawl],
            air: air(&[Sprite::Square], 90, 3.4, (3.0, -7.0), 0.5),
            glow: 0.4,
            echo: 0.07,
        },
        // Up along the ridge and around the top, in the wind and the light of the morning.
        Face::Summit => Style {
            way,
            lens: lens(6.2, 1.9, 8.0, 1.2, 1.0, 0.25, 0.05),
            comes: &[
                Own,
                Zoom,
                Letters(Hand::Rise),
                Letters(Hand::Drop),
                Letters(Hand::Topple),
                Letters(Hand::Land),
                Letters(Hand::Stretchy),
            ],
            goes: &[Own, Zoom, Letters(Hand::Fly), Rays, Letters(Hand::Spread), Clock],
            beats: &[Swell, Gleam, Echoes, Jump, Quiet],
            moves: &[Climb, Up, Behind, BankL, Through, Helix],
            short: &[Above, Deeper],
            forms: &[Steps, Rows, Pillar, Depth, Big, Stairs],
            air: air(&[Sprite::Soft, Sprite::Disc], 110, 3.0, (16.0, 9.0), 0.62),
            glow: 0.5,
            echo: 0.05,
        },
        // Hammers and strings: notes jump, ring and die away, and the camera walks along the keys.
        Face::Piano => Style {
            way,
            lens: lens(4.6, 1.5, 9.0, 1.0, 0.6, 0.2, 0.05),
            comes: &[
                Own,
                Letters(Hand::Drop),
                Flare,
                Letters(Hand::Stretchy),
                Flag,
                Letters(Hand::Pop),
                Letters(Hand::Spark),
            ],
            goes: &[Own, Melt, Letters(Hand::Rise), Flare, Letters(Hand::Soft), Smear],
            beats: &[Jump, Ring, Beat::Wave, Quiet, Gleam],
            moves: &[Right, DrumDown, BankR, Through, Floor, Climb],
            short: &[Beside, Below],
            forms: &[Stairs, Rows, Wave, Steps, Arc, Depth],
            air: air(&[Sprite::Soft, Sprite::Disc], 40, 4.4, (4.0, -7.0), 0.4),
            glow: 0.42,
            echo: 0.03,
        },
        // Everything turns over a hinge, and the camera taxis, turns off and climbs.
        Face::Departures => Style {
            way,
            lens: lens(5.4, 1.7, 7.0, 1.2, 1.2, 0.0, 0.05),
            comes: &[
                Own,
                Letters(Hand::Topple),
                Strips,
                Letters(Hand::Type),
                Trick::Through,
                Letters(Hand::Board),
                Letters(Hand::Fly),
            ],
            goes: &[Own, Strips, Letters(Hand::Topple), Blinds, Letters(Hand::Zip), Trick::Flip],
            beats: &[Flash, Beat::Lens, Line, Jump],
            moves: &[Right, Climb, BankL, Behind, DrumUp, Below],
            short: &[Deeper, Slant],
            forms: &[Rows, Stairs, Depth, Steps, Pillar, Corner],
            air: air(&[Sprite::Streak, Sprite::Soft], 36, 5.0, (-30.0, 0.0), 0.36),
            glow: 0.3,
            echo: 0.0,
        },
        // Everything floats: it comes up, drifts, and goes under again.
        Face::Pool => Style {
            way,
            lens: lens(4.6, 1.6, 9.0, 1.6, 0.9, 0.0, 0.05),
            comes: &[
                Own,
                Ripple,
                Letters(Hand::Drop),
                Swirl,
                Weave,
                Letters(Hand::Soft),
                Letters(Hand::Gather),
            ],
            goes: &[Own, Letters(Hand::Drop), Melt, Swirl, Smoke, Bleed],
            beats: &[Ripples, Ring, Beat::Wave, Swell],
            moves: &[Dive, Slant, BendL, Climb, Floor, Helix],
            short: &[Below, Nearer],
            forms: &[Wave, Rows, Scatter, Arc, Depth, Trail],
            air: air(&[Sprite::Ring, Sprite::Disc], 40, 6.0, (2.0, -14.0), 0.42),
            glow: 0.3,
            echo: 0.0,
        },
        // Walking through the rooms: from wall to wall, and the lamps go on as you come.
        Face::Gallery => Style {
            way,
            lens: lens(3.7, 1.55, 11.0, 0.0, 0.3, 0.3, 0.04),
            comes: &[Own, Hinge, Letters(Hand::Spark), Focus, Door, Letters(Hand::Fly), Iris],
            goes: &[Own, Focus, Hinge, Letters(Hand::Soft), Door, Iris],
            beats: &[Flash, Gleam, Quiet, Beat::Lens, Swell],
            moves: &[Right, RoomR, Through, CubeL, Quarter, RoomL, Behind],
            short: &[Beside, Nearer],
            forms: &[Corner, Rows, Carousel, Depth, Stack, Trail],
            air: air(&[Sprite::Soft], 46, 3.6, (4.0, -5.0), 0.4),
            glow: 0.5,
            echo: 0.0,
        },
        // It runs, drips, and pulls itself together.
        Face::Mercury => Style {
            way,
            lens: lens(4.8, 1.5, 10.0, 2.4, 1.0, 0.0, 0.05),
            comes: &[Own, Melt, Letters(Hand::Stretchy), Ripple, Flag, Letters(Hand::Orbit), Swirl],
            goes: &[Own, Melt, Ripple, Letters(Hand::Stretchy), Flag, Trick::Through],
            beats: &[Ripples, Gleam, Hop, Beat::Lens],
            moves: &[Helix, BendR, Dive, DrumDown, Spiral],
            short: &[Nearer, Twist],
            forms: &[Wave, Rows, Pillar, Depth, Arc],
            air: air(&[Sprite::Drop], 34, 9.0, (0.0, -12.0), 0.8),
            glow: 0.4,
            echo: 0.0,
        },
    }
}

/// What a line does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    pub comes: Trick,
    /// The same for its strong word, which may have an entrance of its own.
    pub loud: Trick,
    pub goes: Trick,
    pub beat: Beat,
    /// How the camera comes to it from the line before.
    pub by: Move,
    pub form: Form,
    pub seed: usize,
}

/// What line `i` of a song does. `time`: how long the camera has for its way (ms). `n`: how many
/// words, and how long they take.
/// `again`: it was sung before, so this is what everybody waits for.
pub fn plan(
    s: &Style,
    song: usize,
    i: usize,
    (n, long): (usize, f64),
    time: f64,
    again: bool,
) -> Plan {
    let seed = song * 31 + face::now() as usize * 577 + 7;
    let own = (seed + i * 13) % 100_003;
    let comes = drawn(s.comes, i, seed);
    let other = drawn(s.comes, i + 2, seed + 5);
    let mut form = if i == 0 { s.forms[0] } else { drawn(s.forms, i, seed + 6) };
    // A path needs a few words and some time, and a word alone has no form.
    let slow = long / n as f64 > 300.0;
    if n == 1 || (form.follows() && !(slow && (3..=7).contains(&n))) {
        form = Form::Rows;
    }
    let by = if time < SHORT { drawn(s.short, i, seed + 7) } else { drawn(s.moves, i, seed + 7) };
    let mut beat = drawn(s.beats, i, seed + 2);
    if again && beat == Beat::None {
        beat = drawn(s.beats, i + 1, seed + 2);
    }
    let loud = if chance(own + 3) > 0.1 { other } else { comes };
    Plan { comes, loud, goes: drawn(s.goes, i, seed + 1), beat, by, form, seed: own }
}
/// With less time than this the camera only makes a small step (ms).
pub const SHORT: f64 = 780.0;

/// Takes all of them in a new order again and again, and never the same twice in a row.
fn drawn<T: Copy + PartialEq>(all: &[T], i: usize, seed: usize) -> T {
    let n = all.len();
    let order = |round: usize| {
        let mut o: Vec<usize> = (0..n).collect();
        let key = |k: &usize| chance((seed * 7 + round * 131 + k * 17) % 100_003);
        o.sort_by(|a, b| key(a).total_cmp(&key(b)));
        o
    };
    let (round, at) = (i / n, i % n);
    let mut now = order(round);
    if round > 0 {
        let mut last = order(round - 1);
        if round > 1 && n > 2 {
            // The one before may have been changed the same way.
            last = settled(last, *order(round - 2).last().unwrap_or(&0), all);
        }
        now = settled(now, *last.last().unwrap_or(&0), all);
    }
    all[now[at]]
}
fn settled<T: Copy + PartialEq>(mut now: Vec<usize>, last: usize, all: &[T]) -> Vec<usize> {
    if now.len() > 2 && all[now[0]] == all[last] {
        // Not with the last one, what follows relies on that.
        if let Some(k) = (1..now.len() - 1).find(|k| all[now[*k]] != all[last]) {
            now.swap(0, k);
        }
    }
    now
}

pub fn font(i: usize, strong: bool) -> Font {
    match face::now() {
        Face::Lithic => theme::display(),
        Face::Minimal => face::TIGHT,
        Face::Material => face::FLEX_BOLD,
        Face::Glass => face::ROUND_BOLD,
        Face::Magazine if strong => face::DIDONE_LARGE_IT,
        Face::Magazine => face::DIDONE_LARGE,
        Face::Arcade => face::PIXEL,
        Face::Comic => face::BANG,
        Face::Ink => face::MINCHO_BOLD,
        Face::Metro => face::SIGNS_BOLD,
        Face::Cosmos => face::STARS,
        // Cut out of different papers.
        Face::Scrapbook => {
            [face::PEN, face::TYPED, face::DIDONE_LARGE, face::PEN, face::SIGNS_BOLD][i % 5]
        }
        Face::Deco => face::MARQUEE,
        Face::Desktop => face::SYSTEM_BOLD,
        Face::Cinema => face::TITLE,
        Face::Summit => face::PEAK,
        Face::Piano => face::GRAND,
        Face::Departures => face::FLAP,
        Face::Pool => face::SWIM,
        Face::Gallery => face::WALL,
        Face::Mercury => face::CHROME,
        Face::Dither => face::GRAIN,
        Face::Blueprint => face::PLAN_BOLD,
        Face::Cards => face::CARD,
        Face::Prix => face::RACE_LOUD,
        Face::Chrono => face::DIAL,
    }
}

/// The room the strong word needs beside it for what is put around it, in parts of its size.
pub fn around() -> f32 {
    if matches!(
        face::now(),
        Face::Gallery | Face::Pool | Face::Departures | Face::Piano | Face::Summit
    ) {
        0.5
    } else {
        0.0
    }
}

/// `ms`: since the word began to come in. `n`: a number of its own.
pub fn comes(ms: f64, n: usize, strong: bool) -> Pose {
    let ms = ms as f32;
    let t = |over: f32| (ms / over).clamp(0.0, 1.0);
    let seen = |over: f32| soft(ms / over);
    let lean = |deg: f32| (chance(n) * deg).to_radians();
    match face::now() {
        // Cut into the stone from left to right.
        Face::Lithic => Pose {
            part: [0.0, 0.0, soft(t(430.0)), 1.0],
            by: Vector::new(0.0, 0.03 * (1.0 - lands(t(600.0)))),
            ..REST
        },
        // Rises from behind its line.
        Face::Minimal => {
            Pose { by: Vector::new(0.0, 1.1 * (1.0 - lands(t(620.0)))), still: true, ..REST }
        }
        Face::Material => Pose {
            grow: 0.4 + 0.6 * springs(t(720.0)),
            turn: lean(9.0) * (1.0 - springs(t(720.0))),
            see: seen(120.0),
            ..REST
        },
        // Comes into focus.
        Face::Glass => Pose {
            grow: 1.0 + 0.26 * (1.0 - lands(t(640.0))),
            see: seen(260.0),
            ghost: 1.0 - soft(t(390.0)),
            by: Vector::new(0.0, 0.12 * (1.0 - lands(t(640.0)))),
            ..REST
        },
        // Set like type: every second word from below, the others from the side.
        Face::Magazine => {
            let far = 1.0 - lands(t(640.0));
            let by = if strong { Vector::new(-0.6 * far, 0.0) } else { Vector::new(0.0, far) };
            let part = if strong { [0.0, 0.0, 1.0 - far, 1.0] } else { REST.part };
            Pose { by, part, still: true, ..REST }
        }
        // Falls in steps and bounces, as in an old game.
        Face::Arcade => {
            let u = t(460.0);
            let drop = if u < 0.55 {
                1.0 - (u / 0.55).powi(2)
            } else {
                0.16 * ((u - 0.55) / 0.45 * PI).sin()
            };
            let step = |v: f32| (v * 8.0).round() / 8.0;
            Pose { by: Vector::new(0.0, -step(drop * 1.5)), see: f32::from(ms > 0.0), ..REST }
        }
        // Thrown onto the page.
        Face::Comic => {
            let u = t(150.0);
            let shake = (-(ms - 150.0).max(0.0) / 110.0).exp() * f32::from(u >= 1.0);
            let k = if strong { 1.9 } else { 1.1 };
            Pose {
                grow: 1.0 + k * (1.0 - u).powi(2) - 0.12 * shake * (ms * 0.04).cos(),
                turn: lean(4.2) + lean(16.0) * (1.0 - u),
                see: seen(70.0),
                ..REST
            }
        }
        // Wet ink that dries.
        Face::Ink => Pose {
            part: [0.0, 0.0, lands(t(420.0)), 1.0],
            ghost: 1.0 - soft((ms - 50.0) / 340.0),
            grow: 1.0 + 0.05 * (1.0 - lands(t(700.0))),
            ..REST
        },
        // Pulls in like a train.
        Face::Metro => {
            let far = (1.0 - t(620.0)).powi(3);
            Pose { by: Vector::new(2.6 * far, 0.0), see: seen(260.0), ..REST }
        }
        Face::Cosmos => Pose {
            see: seen(360.0),
            ghost: 1.0 - soft(t(520.0)),
            grow: 0.9 + 0.1 * lands(t(1200.0)),
            by: Vector::new(chance(n) * 0.18, 0.3) * (1.0 - lands(t(1200.0))),
            ..REST
        },
        // Put down on the page, a little crooked.
        Face::Scrapbook => Pose {
            grow: 1.0 + 0.45 * (1.0 - lands(t(300.0))),
            turn: lean(3.4) + lean(-14.0) * (1.0 - springs(t(560.0))),
            see: seen(110.0),
            by: Vector::new(0.0, -0.3 * (1.0 - lands(t(300.0)))),
            ..REST
        },
        // A window opens in a few steps, the other words are typed.
        Face::Desktop if strong => {
            let k = (t(180.0) * 5.0).ceil() / 5.0;
            Pose { grow: 0.35 + 0.65 * k, see: f32::from(ms > 0.0), ..REST }
        }
        Face::Desktop => Pose { part: [0.0, 0.0, (t(190.0) * 6.0).ceil() / 6.0, 1.0], ..REST },
        // Comes up from below in three steps, as somebody who climbs, and stands.
        Face::Summit => {
            let u = t(230.0);
            let step = (u * 3.0).floor().min(2.0);
            let part = soft(u * 3.0 - step);
            let up = ((step + part) / 3.0).min(1.0);
            Pose {
                by: Vector::new(-0.12 * (1.0 - up), 0.62 * (1.0 - up)),
                grow: 0.86 + 0.14 * up,
                see: seen(110.0),
                ghost: 0.6 * (1.0 - soft(u)),
                ..REST
            }
        }
        // Struck by a hammer: it is there at once, a little too large, and swings like a string.
        Face::Piano => {
            let u = t(130.0);
            let after = (ms - 130.0).max(0.0);
            let swing = (after * 0.052).sin() * (-after / 190.0).exp() * f32::from(u >= 1.0);
            let hit = (-after / 120.0).exp() * f32::from(u >= 1.0);
            Pose {
                by: Vector::new(0.022 * swing, -0.42 * (1.0 - u * u) + 0.05 * hit),
                grow: 1.0 + 0.1 * hit,
                tall: 1.0 - 0.12 * hit,
                see: seen(90.0),
                ..REST
            }
        }
        // The upper half is there first, then the lower one falls over the hinge and knocks once.
        Face::Departures => {
            let u = t(230.0);
            let fall = ((u - 0.3) / 0.7).clamp(0.0, 1.0).powf(1.5);
            let after = ((ms - 230.0) / 260.0).clamp(0.0, 1.0);
            let knock = (after * PI).sin() * (1.0 - after) * 0.16;
            Pose {
                part: [0.0, 0.0, 1.0, 0.5 + 0.5 * (fall - knock).clamp(0.0, 1.0)],
                tip: -0.7 * (1.0 - lands(t(420.0))),
                see: f32::from(ms > 0.0),
                ..REST
            }
        }
        // Comes up from below, a little too far, and bobs.
        Face::Pool => {
            let u = t(780.0);
            let bob = (u * 7.0).sin() * (1.0 - u).powi(2);
            Pose {
                by: Vector::new(0.0, 0.62 * (1.0 - lands(t(420.0))) - 0.09 * bob),
                grow: 0.86 + 0.14 * lands(t(420.0)) + 0.03 * bob,
                turn: lean(2.6) + (bob * 3.0).to_radians(),
                see: seen(200.0),
                ..REST
            }
        }
        // A lamp goes on, and flickers once.
        Face::Gallery => {
            // Lit by the time it is sung.
            let u = t(420.0);
            Pose { see: face::flicker(u), grow: 1.0 + 0.05 * (1.0 - lands(t(1100.0))), ..REST }
        }
        // Falls like a drop: long while it falls, flat when it lands, then it settles.
        Face::Mercury => {
            let u = t(260.0);
            let after = ((ms - 170.0) / 620.0).clamp(0.0, 1.0);
            let shake = (after * 3.0 * PI).cos() * (1.0 - after).powi(2) * f32::from(after > 0.0);
            let k = if strong { 0.24 } else { 0.14 };
            Pose {
                by: Vector::new(0.0, -0.9 * (1.0 - u * u) * f32::from(u < 1.0)),
                tall: 1.0 + 0.5 * (1.0 - u) - k * shake,
                wide: 1.0 - 0.2 * (1.0 - u) + k * 0.8 * shake,
                see: seen(110.0),
                ..REST
            }
        }
        // Comes into focus.
        Face::Dither => Pose {
            see: seen(420.0),
            ghost: 1.0 - soft(t(440.0)),
            grow: 1.0 + if strong { 0.12 } else { 0.05 } * (1.0 - lands(t(900.0))),
            ..REST
        },
        // Pushed into its place along one ruler, then along the other.
        Face::Blueprint => {
            let far = 1.0 - lands(t(330.0));
            let low = 1.0 - lands(((ms - 190.0) / 330.0).clamp(0.0, 1.0));
            let by = Vector::new(if strong { 1.5 } else { -1.1 } * far, 0.42 * low);
            Pose { by, see: seen(130.0), ..REST }
        }
        // Dealt from the corner of the table, spinning until it lies still.
        Face::Cards => {
            let far = 1.0 - lands(t(if strong { 560.0 } else { 480.0 }));
            let by = Vector::new(2.8, -1.7) * far;
            Pose {
                by,
                turn: lean(2.2) - 1.9 * far,
                see: seen(110.0),
                grow: 1.0 + 0.2 * far,
                ..REST
            }
        }
        // Down the straight, and hard on the brakes.
        Face::Prix => {
            let far = 1.0 - lands(t(430.0));
            let dive = (-(ms - 210.0).max(0.0) / 90.0).exp() * f32::from(ms > 210.0);
            let far = if strong { 3.4 } else { 2.2 } * far - 0.05 * dive;
            Pose { by: Vector::new(-far, 0.0), see: seen(110.0), ..REST }
        }
        // Swings in on a hand whose middle lies far below.
        Face::Chrono => {
            let a = -0.4 * (1.0 - springs(t(680.0)));
            let far = if strong { 4.2 } else { 3.0 };
            let by = Vector::new(far * a.sin(), far * (1.0 - a.cos()));
            Pose { by, turn: a, see: seen(130.0), ..REST }
        }
        // The strong word opens like a screen, the others fade in while the camera moves back.
        Face::Cinema if strong => {
            let half = lands(t(560.0)) / 2.0;
            Pose { part: [0.0, 0.5 - half, 1.0, 0.5 + half], see: seen(120.0), ..REST }
        }
        Face::Cinema => {
            Pose { grow: 1.0 + 0.12 * (1.0 - lands(t(1100.0))), see: seen(300.0), ..REST }
        }
        // The doors of the lift open.
        Face::Deco => {
            let half = lands(t(620.0)) / 2.0;
            Pose {
                part: [0.5 - half, 0.0, 0.5 + half, 1.0],
                see: seen(160.0),
                by: Vector::new(0.0, 0.1 * (1.0 - lands(t(620.0)))),
                ..REST
            }
        }
    }
}

/// `t`: 0 to 1 over the whole line. `i` of `n`: which word it is.
pub fn goes(t: f32, i: usize, n: usize, seed: usize) -> Pose {
    // One word a little after the other.
    let late = i as f32 / n.max(1) as f32 * 0.35;
    let u = ((t - late) / 0.65).clamp(0.0, 1.0);
    let heavy = u * u;
    match face::now() {
        Face::Lithic => Pose {
            by: Vector::new(0.0, 0.7 * heavy),
            turn: (chance(seed) * 7.0).to_radians() * heavy,
            see: 1.0 - soft(u * 1.15),
            ..REST
        },
        Face::Minimal | Face::Magazine => {
            Pose { by: Vector::new(0.0, -1.1 * u.powi(3)), still: true, ..REST }
        }
        Face::Material => Pose { grow: 1.0 - 0.6 * heavy, see: 1.0 - soft(u), ..REST },
        Face::Glass => {
            // Past the camera.
            Pose { grow: 1.0 + 0.7 * heavy, see: 1.0 - soft(u), ghost: soft(u * 1.6), ..REST }
        }
        // Blinks away.
        Face::Arcade => Pose { see: f32::from(t < 0.85 && (t * 7.0) as i32 % 2 == 0), ..REST },
        Face::Comic => Pose {
            by: Vector::new(chance(seed) * 3.2, -1.4 + chance(seed + 7)) * heavy,
            turn: (chance(seed) * 70.0).to_radians() * heavy,
            see: 1.0 - soft((u - 0.35) / 0.65),
            ..REST
        },
        Face::Ink => Pose { see: 1.0 - soft((t - 0.45) / 0.55), ghost: soft(t * 0.7), ..REST },
        Face::Metro => Pose { by: Vector::new(-3.0 * u.powi(3), 0.0), see: 1.0 - soft(u), ..REST },
        Face::Cosmos => {
            Pose { grow: 1.0 + 0.5 * heavy, see: 1.0 - soft(u), ghost: soft(u * 1.5), ..REST }
        }
        Face::Scrapbook => Pose {
            by: Vector::new(chance(seed) * 0.5, 2.0) * heavy,
            turn: (chance(seed) * 34.0).to_radians() * heavy,
            see: 1.0 - soft((u - 0.4) / 0.6),
            ..REST
        },
        // The wind takes it away to the right, thinner and thinner.
        Face::Summit => Pose {
            by: Vector::new(0.95 * heavy, -0.16 * heavy + 0.05 * (u * 9.0).sin() * u),
            grow: 1.0 + 0.12 * heavy,
            tall: 1.0 - 0.16 * heavy,
            see: 1.0 - soft((u - 0.1) / 0.8),
            ghost: soft(u * 1.3) * 0.85,
            ..REST
        },
        // Let go: it sinks back, and the sound dies away.
        Face::Piano => Pose {
            by: Vector::new(0.0, 0.34 * heavy),
            tall: 1.0 - 0.3 * heavy,
            see: 1.0 - soft((u - 0.2) / 0.8),
            ghost: soft(u) * 0.7,
            ..REST
        },
        // Turned away, as if the next flight took its place.
        Face::Departures => Pose {
            tip: 1.5 * heavy,
            tall: 1.0 - 0.85 * heavy,
            see: 1.0 - soft((u - 0.6) / 0.4),
            ..REST
        },
        // Goes under.
        Face::Pool => Pose {
            by: Vector::new(chance(seed) * 0.16, 0.5 * heavy),
            grow: 1.0 - 0.24 * heavy,
            turn: (chance(seed) * 7.0).to_radians() * heavy,
            see: 1.0 - soft((u - 0.25) / 0.75),
            ghost: soft(u) * 0.8,
            ..REST
        },
        // The lamp goes out.
        Face::Gallery => {
            let off =
                1.0 - soft(u / 0.34) + 0.5 * soft((u - 0.4) / 0.1) * (1.0 - soft((u - 0.54) / 0.4));
            Pose { see: off.clamp(0.0, 1.0), grow: 1.0 - 0.03 * u, ..REST }
        }
        // Runs off downwards.
        Face::Mercury => Pose {
            by: Vector::new(0.0, 0.9 * heavy),
            tall: 1.0 + 0.7 * heavy,
            wide: 1.0 - 0.3 * heavy,
            see: 1.0 - soft((u - 0.4) / 0.6),
            ..REST
        },
        Face::Dither => Pose { grow: 1.0 - 0.05 * u, see: 1.0 - soft(u), ghost: soft(u), ..REST },
        // Rubbed out from its beginning.
        Face::Blueprint => {
            Pose { part: [soft(u), 0.0, 1.0, 1.0], see: 1.0 - soft((u - 0.8) / 0.2), ..REST }
        }
        // Swept off the table.
        Face::Cards => {
            let by = Vector::new(-3.4 * u.powi(3), 0.5 * heavy);
            Pose { by, turn: -0.5 * heavy, see: 1.0 - soft((u - 0.35) / 0.65), ..REST }
        }
        // Foot down.
        Face::Prix => {
            let by = Vector::new(4.4 * u.powi(3), 0.0);
            Pose { by, see: 1.0 - soft((u - 0.3) / 0.7), ..REST }
        }
        Face::Chrono => {
            let a = 0.5 * heavy;
            let by = Vector::new(3.0 * a.sin(), 3.0 * (1.0 - a.cos()));
            Pose { by, turn: a, see: 1.0 - soft(u), ..REST }
        }
        Face::Cinema => Pose { grow: 1.0 + 0.06 * u, see: 1.0 - soft(u), ..REST },
        // Deleted again from its end.
        Face::Desktop => {
            let left = ((1.0 - u) * 6.0).ceil() / 6.0;
            Pose { part: [0.0, 0.0, left, 1.0], see: f32::from(u < 1.0), ..REST }
        }
        Face::Deco => {
            let half = 0.5 * soft(1.0 - u);
            Pose { part: [0.5 - half, 0.0, 0.5 + half, 1.0], see: 1.0 - soft(u * 0.8), ..REST }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn no_two_lines_in_a_row_do_the_same() {
        for f in Face::ALL {
            face::put_on(f);
            let s = style();
            for song in 0..6 {
                let all: Vec<Plan> =
                    (0..200).map(|i| plan(&s, song, i, (4, 1600.0), 2000.0, false)).collect();
                for two in all.windows(2) {
                    assert_ne!(two[0].comes, two[1].comes, "{f:?}");
                    assert_ne!(two[0].goes, two[1].goes, "{f:?}");
                    assert!(two[0].by != two[1].by, "{f:?} {:?}", two[0].by);
                }
                assert!(s.comes.iter().all(|t| all.iter().any(|p| p.comes == *t)), "{f:?}");
                assert!(s.moves.iter().all(|t| all.iter().any(|p| p.by == *t)), "{f:?}");
            }
            let one = || plan(&s, 9, 4, (5, 900.0), 900.0, false);
            assert_eq!(one(), one());
        }
    }

    /// Whoever changes the interface wants to see something else.
    #[test]
    fn interfaces_do_not_repeat_each_other() {
        let mut used: HashMap<(Trick, bool), Vec<Face>> = HashMap::new();
        for f in Face::ALL {
            face::put_on(f);
            let s = style();
            assert!(s.comes.len() >= 6 && s.goes.len() >= 5, "{f:?} has too few");
            assert!(s.moves.len() >= 5 && s.forms.len() >= 5 && s.short.len() >= 2, "{f:?}");
            for (all, out) in [(s.comes, false), (s.goes, true)] {
                for t in all.iter().filter(|t| **t != Trick::Own) {
                    used.entry((*t, out)).or_default().push(f);
                }
            }
        }
        for ((t, out), faces) in &used {
            let most = if matches!(t, Trick::Slash | Trick::Tear) { 2 } else { 4 };
            assert!(faces.len() <= most, "{t:?} out {out}: {faces:?}");
        }
        let sets: Vec<(Face, Vec<Trick>)> = Face::ALL
            .into_iter()
            .map(|f| {
                face::put_on(f);
                (f, style().comes.to_vec())
            })
            .collect();
        for (i, (a, one)) in sets.iter().enumerate() {
            for (b, two) in &sets[i + 1..] {
                let same = one.iter().filter(|t| **t != Trick::Own && two.contains(t)).count();
                assert!(same <= 2, "{a:?} and {b:?} share {same}");
            }
        }
    }

    /// What the user reads and what is heard have to be the same.
    #[test]
    fn a_word_is_there_when_it_is_sung() {
        for face in Face::ALL {
            face::put_on(face);
            let p = comes(way().lead, 4, false);
            assert!(p.see > 0.7 && p.ghost < 0.35, "{face:?} {p:?}");
            assert!(p.by.x.abs() + p.by.y.abs() < 0.26, "{face:?} {p:?}");
            assert!((p.grow - 1.0).abs() < 0.13 && p.part[2] - p.part[0] >= 0.5, "{face:?} {p:?}");
        }
    }

    #[test]
    fn every_word_comes_to_rest_and_leaves() {
        for face in Face::ALL {
            face::put_on(face);
            let p = comes(5000.0, 4, false);
            assert!((p.grow - 1.0).abs() < 0.01 && p.see == 1.0 && p.ghost == 0.0, "{face:?}");
            assert_eq!(p.part, REST.part, "{face:?}");
            assert!(p.by.x.abs() + p.by.y.abs() < 0.01, "{face:?}");
            let p = goes(1.0, 8, 9, 5);
            let gone = p.see < 0.01 || p.part[2] - p.part[0] < 0.01 || (p.still && p.by.y < -1.0);
            assert!(gone, "{face:?} {p:?}");
        }
    }
}
