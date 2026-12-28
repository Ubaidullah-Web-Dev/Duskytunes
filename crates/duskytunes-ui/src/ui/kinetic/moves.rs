//! Where the next line stands, seen from the one before. The camera flies there, so this is what
//! decides how it moves.

use super::space::{v3, Stand, Turn};
use iced::Size;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Move {
    Right,
    Down,
    Up,
    Slant,
    Climb,
    /// Very far to the side, so everything smears.
    Whip,
    /// Through the line and on to one far behind it.
    Through,
    /// Backwards, until the next line comes in from behind the camera.
    Behind,
    /// To the next wall of the room we stand in.
    RoomR,
    RoomL,
    Floor,
    Ceiling,
    /// Around the corner of a large block.
    CubeR,
    CubeL,
    /// Over the edge of a drum.
    DrumUp,
    DrumDown,
    /// To the back of the page.
    Flip,
    Quarter,
    QuarterBack,
    BankR,
    BankL,
    /// Along a wide curve.
    BendR,
    BendL,
    /// Around and into the depth.
    Helix,
    Spiral,
    /// Into something tiny, and out again the next time.
    Dive,
    /// The short ones, for lines that follow each other at once.
    Below,
    Above,
    Beside,
    Deeper,
    Nearer,
    Twist,
}

impl Move {
    /// How much the camera moves back on the way, to show where it goes.
    pub fn hop(self) -> f32 {
        use Move::*;
        match self {
            Through | Behind | Dive | Helix | Spiral | Deeper | Nearer => 0.0,
            Below | Above | Beside | Twist => 0.06,
            RoomR | RoomL | Floor | Ceiling => 0.1,
            CubeR | CubeL | DrumUp | DrumDown | Flip => 0.34,
            _ => 0.22,
        }
    }
    /// `far`: how far away the camera stands. `size`: how large the line before is.
    pub fn from(self, was: Stand, room: Size, far: f32) -> Stand {
        use Move::*;
        let (w, h) = (room.width, room.height);
        let ((x, y, z), (tip, swing, roll)): ((f32, f32, f32), (f32, f32, f32)) = match self {
            Right => ((1.05 * w, 0.0, 0.0), (0.0, 0.0, 0.0)),
            Down => ((0.0, 1.2 * h, 0.0), (0.0, 0.0, 0.0)),
            Up => ((0.0, -1.2 * h, 0.0), (0.0, 0.0, 0.0)),
            Slant => ((0.8 * w, 0.85 * h, 0.0), (0.0, 0.0, 0.0)),
            Climb => ((0.85 * w, -0.8 * h, 0.12 * far), (0.0, 0.0, 0.0)),
            Whip => ((2.3 * w, 0.12 * h, 0.0), (0.0, 0.0, 0.0)),
            Through => ((0.1 * w, -0.05 * h, 1.7 * far), (0.0, 0.0, 0.0)),
            Behind => ((-0.08 * w, 0.06 * h, -1.7 * far), (0.0, 0.0, 0.0)),
            RoomR => ((0.6 * w, 0.0, -0.6 * w), (0.0, -90.0, 0.0)),
            RoomL => ((-0.6 * w, 0.0, -0.6 * w), (0.0, 90.0, 0.0)),
            Floor => ((0.0, 0.7 * h, -0.7 * h), (90.0, 0.0, 0.0)),
            Ceiling => ((0.0, -0.7 * h, -0.7 * h), (-90.0, 0.0, 0.0)),
            CubeR => ((0.57 * w, 0.0, 0.57 * w), (0.0, 90.0, 0.0)),
            CubeL => ((-0.57 * w, 0.0, 0.57 * w), (0.0, -90.0, 0.0)),
            DrumUp => ((0.0, -0.62 * h, 0.62 * h), (90.0, 0.0, 0.0)),
            DrumDown => ((0.0, 0.62 * h, 0.62 * h), (-90.0, 0.0, 0.0)),
            Flip => ((0.0, 0.0, 0.05 * far), (0.0, 168.0, 0.0)),
            Quarter => ((0.5 * w + 0.65 * h, 0.4 * w, 0.0), (0.0, 0.0, 90.0)),
            QuarterBack => ((0.5 * w + 0.65 * h, -0.4 * w, 0.0), (0.0, 0.0, -90.0)),
            BankR => ((1.0 * w, 0.5 * h, 0.0), (0.0, 0.0, 17.0)),
            BankL => ((0.95 * w, -0.5 * h, 0.0), (0.0, 0.0, -17.0)),
            BendR => ((0.95 * w, 0.0, 0.35 * w), (0.0, 42.0, 0.0)),
            BendL => ((-0.95 * w, 0.0, 0.35 * w), (0.0, -42.0, 0.0)),
            Helix => ((0.5 * w, 0.4 * h, 0.95 * far), (0.0, -34.0, 24.0)),
            Spiral => ((0.12 * w, 0.1 * h, 1.4 * far), (0.0, 0.0, 125.0)),
            Dive => ((0.2 * w, 0.12 * h, 0.2 * far), (0.0, 0.0, 0.0)),
            Below => ((0.0, 0.72 * h, 0.0), (0.0, 0.0, 0.0)),
            Above => ((0.0, -0.72 * h, 0.0), (0.0, 0.0, 0.0)),
            Beside => ((0.66 * w, 0.1 * h, 0.0), (0.0, 0.0, 0.0)),
            Deeper => ((0.04 * w, 0.12 * h, 0.75 * far), (0.0, 0.0, 0.0)),
            Nearer => ((-0.04 * w, 0.1 * h, -0.75 * far), (0.0, 0.0, 0.0)),
            Twist => ((0.3 * w, 0.62 * h, 0.0), (0.0, 0.0, 11.0)),
        };
        let size = match self {
            Dive if was.size > 0.6 => was.size * 0.34,
            Dive => was.size / 0.34,
            _ => was.size,
        };
        // Out of the small one the way is as long as the large one needs.
        let step = v3(x, y, z) * size.max(was.size);
        let turn = Turn::of(tip.to_radians(), swing.to_radians(), roll.to_radians());
        Stand::new(was.at + was.turn.turns(step), was.turn.then(turn), size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::kinetic::space::V3;

    const ROOM: Size = Size::new(1500.0, 620.0);
    const HERE: Stand = Stand { at: V3 { x: 0.0, y: 0.0, z: 0.0 }, turn: Turn::NONE, size: 1.0 };

    #[test]
    fn every_line_can_be_seen_from_its_front() {
        use Move::*;
        for m in [Right, RoomR, RoomL, Floor, Ceiling, CubeR, CubeL, DrumUp, DrumDown, Flip] {
            let s = m.from(HERE, ROOM, 1400.0);
            // The camera stands on the side the letters are read from.
            let eye = s.at + s.turn.turns(v3(0.0, 0.0, -1400.0));
            let (at, was) = (s.at - eye, HERE.at - eye);
            assert!(at.dot(s.turn.turns(v3(0.0, 0.0, 1.0))) > 0.0, "{m:?}");
            // From the inside of a room the wall before is beside us, from outside it is behind.
            assert!(was.long() > 300.0, "{m:?}");
        }
        // The walls of a room meet, and so do the sides of a block.
        for (m, side) in [(RoomR, -750.0), (CubeR, -750.0)] {
            let s = m.from(HERE, ROOM, 1400.0);
            let corner = s.place(v3(side, 0.0, 0.0));
            assert!((corner - v3(750.0, 0.0, 0.0)).long() < 260.0, "{m:?} {corner:?}");
        }
    }

    #[test]
    fn a_dive_comes_out_again() {
        let one = Move::Dive.from(HERE, ROOM, 1400.0);
        let two = Move::Dive.from(one, ROOM, 1400.0);
        assert!(one.size < 0.4 && (two.size - 1.0).abs() < 0.001);
    }
}
