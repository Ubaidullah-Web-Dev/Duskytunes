use super::space::{v3, Stand, Turn};
use iced::Size;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Move {
    Right,
    Down,
    Up,
    Slant,
    Climb,
    Whip,
    Through,
    Behind,
    RoomR,
    RoomL,
    Floor,
    Ceiling,
    CubeR,
    CubeL,
    DrumUp,
    DrumDown,
    Flip,
    Quarter,
    QuarterBack,
    BankR,
    BankL,
    BendR,
    BendL,
    Helix,
    Spiral,
    Dive,
    Below,
    Above,
    Beside,
    Deeper,
    Nearer,
    Twist,
}

impl Move {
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
            let eye = s.at + s.turn.turns(v3(0.0, 0.0, -1400.0));
            let (at, was) = (s.at - eye, HERE.at - eye);
            assert!(at.dot(s.turn.turns(v3(0.0, 0.0, 1.0))) > 0.0, "{m:?}");
            assert!(was.long() > 300.0, "{m:?}");
        }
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
