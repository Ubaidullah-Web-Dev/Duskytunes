//! The room the moving lyrics fly through: x to the right, y down, z away from us. Lines stand in it
//! at any angle, and a camera with a weight of its own goes from one to the next.

use iced::{Point, Rectangle, Vector};
use iced_wgpu::posing::Posed;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}
pub const fn v3(x: f32, y: f32, z: f32) -> V3 {
    V3 { x, y, z }
}
impl V3 {
    pub fn dot(self, o: V3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn long(self) -> f32 {
        self.dot(self).sqrt()
    }
    fn cross(self, o: V3) -> V3 {
        v3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
}
impl std::ops::Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        v3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl std::ops::Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl std::ops::Mul<f32> for V3 {
    type Output = V3;
    fn mul(self, k: f32) -> V3 {
        v3(self.x * k, self.y * k, self.z * k)
    }
}

/// How something is turned.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turn {
    w: f32,
    v: V3,
}
impl Default for Turn {
    fn default() -> Turn {
        Turn::NONE
    }
}
impl Turn {
    pub const NONE: Turn = Turn { w: 1.0, v: v3(0.0, 0.0, 0.0) };
    /// Around an axis as long as the angle.
    pub fn by(axis: V3) -> Turn {
        let a = axis.long();
        if a < 1e-6 {
            return Turn { w: 1.0, v: axis * 0.5 };
        }
        let (sin, cos) = (a * 0.5).sin_cos();
        Turn { w: cos, v: axis * (sin / a) }
    }
    /// `tip`: the upper edge away from us. `swing`: the right side away from us. `roll`: clockwise.
    pub fn of(tip: f32, swing: f32, roll: f32) -> Turn {
        let x = Turn::by(v3(-tip, 0.0, 0.0));
        let y = Turn::by(v3(0.0, -swing, 0.0));
        Turn::by(v3(0.0, 0.0, roll)).then(x).then(y)
    }
    /// First `self` and then `o`, seen from inside.
    pub fn then(self, o: Turn) -> Turn {
        let w = self.w * o.w - self.v.dot(o.v);
        let v = o.v * self.w + self.v * o.w + self.v.cross(o.v);
        let k = 1.0 / (w * w + v.dot(v)).sqrt().max(1e-6);
        Turn { w: w * k, v: v * k }
    }
    pub fn back(self) -> Turn {
        Turn { w: self.w, v: self.v * -1.0 }
    }
    pub fn turns(self, p: V3) -> V3 {
        let t = self.v.cross(p) * 2.0;
        p + t * self.w + self.v.cross(t)
    }
    /// The shortest way from no turn at all to this one.
    fn axis(self) -> V3 {
        let (w, v) = if self.w < 0.0 { (-self.w, self.v * -1.0) } else { (self.w, self.v) };
        let sin = v.long();
        if sin < 1e-5 {
            return v * 2.0;
        }
        v * (2.0 * sin.atan2(w) / sin)
    }
    /// The way from `self` to `o`, in the axes of the room.
    fn to(self, o: Turn) -> V3 {
        o.then(self.back()).axis()
    }
    #[cfg(test)]
    pub fn angle(self, o: Turn) -> f32 {
        self.to(o).long()
    }
}

/// A place and how it is turned there.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Stand {
    pub at: V3,
    pub turn: Turn,
    pub size: f32,
}
impl Stand {
    pub const fn new(at: V3, turn: Turn, size: f32) -> Stand {
        Stand { at, turn, size }
    }
    pub fn place(&self, p: V3) -> V3 {
        self.at + self.turn.turns(p * self.size)
    }
}

/// What the camera looks at. It stands `far / zoom` before it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub at: V3,
    pub turn: Turn,
    pub zoom: f32,
}

/// Always on its way somewhere, and never with a jerk: it follows something that follows the goal, so
/// it sets off as softly as it arrives.
#[derive(Debug, Clone, Copy)]
pub struct Camera {
    goal: Look,
    now: Look,
    pub speed: V3,
    pub spin: V3,
    pub dolly: f32,
    pub placed: bool,
}
impl Default for Camera {
    fn default() -> Camera {
        let look = Look { at: V3::default(), turn: Turn::default(), zoom: 1.0 };
        let none = V3::default();
        Camera { goal: look, now: look, speed: none, spin: none, dolly: 0.0, placed: false }
    }
}
impl Camera {
    pub fn view(&self) -> Look {
        self.now
    }
    /// Where it was a moment ago.
    pub fn was(&self, dt: f32) -> Look {
        Look {
            at: self.now.at - self.speed * dt,
            turn: Turn::by(self.spin * -dt).then(self.now.turn),
            zoom: self.now.zoom * (-self.dolly * dt).exp(),
        }
    }
    pub fn follow(&mut self, to: Look, quick: f32, dt: f32) {
        if !self.placed {
            *self = Camera { goal: to, now: to, placed: true, ..Camera::default() };
            return;
        }
        // In small steps, so that a slow frame ends at the same place as several quick ones.
        let steps = (dt / 0.009).ceil().max(1.0);
        let dt = dt / steps;
        let (part, fall) = (1.0 - (-quick * dt).exp(), (-quick * dt).exp());
        for _ in 0..steps as usize {
            let g = &mut self.goal;
            g.at = g.at + (to.at - g.at) * part;
            g.turn = Turn::by(g.turn.to(to.turn) * part).then(g.turn);
            g.zoom *= (to.zoom / g.zoom).powf(part);

            let far = self.now.at - g.at;
            let push = (self.speed + far * quick) * dt;
            self.speed = (self.speed - push * quick) * fall;
            self.now.at = g.at + (far + push) * fall;

            let far = g.turn.to(self.now.turn);
            let push = (self.spin + far * quick) * dt;
            self.spin = (self.spin - push * quick) * fall;
            self.now.turn = Turn::by((far + push) * fall).then(g.turn);

            let far = (self.now.zoom / g.zoom).ln();
            let push = (self.dolly + quick * far) * dt;
            self.dolly = (self.dolly - quick * push) * fall;
            self.now.zoom = g.zoom * ((far + push) * fall).exp();
        }
    }
}

/// Looks through the camera.
#[derive(Debug, Clone, Copy)]
pub struct Eye {
    /// The middle of the picture on the screen, and how far away things are that have their real size.
    pub mid: Point,
    pub far: f32,
    pub look: Look,
    /// Where it was when the shutter opened.
    pub was: Look,
    pub screen: Rectangle,
}

/// Closer than this part of the way to what it looks at, nothing can be seen any more.
const NEAR: f32 = 0.1;

impl Eye {
    fn through(&self, look: &Look, p: V3) -> V3 {
        let c = look.turn.back().turns(p - look.at);
        v3(c.x, c.y, c.z / self.far + 1.0 / look.zoom)
    }
    /// The screen and how far away it is.
    pub fn sees(&self, p: V3) -> Option<(Point, f32)> {
        let c = self.through(&self.look, p);
        (c.z * self.look.zoom > NEAR).then(|| (self.mid + Vector::new(c.x / c.z, c.y / c.z), c.z))
    }
    /// `right`, `down`: where the picture goes from its middle, one pixel long.
    fn rows(&self, look: &Look, at: V3, right: V3, down: V3) -> [[f32; 3]; 3] {
        let o = self.through(look, at);
        let back = look.turn.back();
        let (u, v) = (back.turns(right), back.turns(down));
        let w = [u.z / self.far, v.z / self.far, o.z];
        let (mx, my) = (self.mid.x, self.mid.y);
        [
            [u.x + mx * w[0], v.x + mx * w[1], o.x + mx * w[2]],
            [u.y + my * w[0], v.y + my * w[1], o.y + my * w[2]],
            w,
        ]
    }
    /// A flat picture there, and how far away it is. `was`: where it was when the shutter opened.
    pub fn poses(&self, is: Flat, was: Flat, half: (f32, f32)) -> Option<(Posed, f32)> {
        let rows = self.rows(&self.look, is.at, is.right, is.down);
        let deep = rows[2][2];
        if deep * self.look.zoom < NEAR {
            return None;
        }
        let mut p = Posed::flat(Point::ORIGIN);
        p.rows = rows;
        let old = Posed { rows: self.rows(&self.was, was.at, was.right, was.down), ..p };
        let back = turned_back(&rows);
        let far = |x: f32, y: f32| -> Option<[f32; 2]> {
            let on = old.sees(Point::new(x, y))?;
            let at = Posed { rows: back?, ..p }.sees(on);
            at.map(|a| [a.x - x, a.y - y])
        };
        if let Some(m) = far(0.0, 0.0) {
            let side = |q: Option<[f32; 2]>, d: f32| {
                q.map_or([0.0; 2], |q| [(q[0] - m[0]) / d, (q[1] - m[1]) / d])
            };
            let (hx, hy) = (half.0.max(1.0), half.1.max(1.0));
            // Not further than it is high, or nothing would be left of it.
            let most = half.1 * 1.3;
            let k = (most / m[0].hypot(m[1]).max(0.001)).min(1.0);
            let less = |v: [f32; 2]| v.map(|v| (v * k).clamp(-0.8, 0.8));
            p.smear =
                [m.map(|v| v * k), less(side(far(hx, 0.0), hx)), less(side(far(0.0, hy), hy))];
        }
        let one = rows[0][0] - self.mid.x * rows[2][0];
        let two = rows[1][0] - self.mid.y * rows[2][0];
        let (one, two) = (one.hypot(two), self.tall(&rows));
        p.fine = deep / one.max(two).max(0.01);
        Some((p, deep))
    }
    fn tall(&self, rows: &[[f32; 3]; 3]) -> f32 {
        let x = rows[0][1] - self.mid.x * rows[2][1];
        x.hypot(rows[1][1] - self.mid.y * rows[2][1])
    }
}

/// A flat thing in the room: its middle, and where its right and its lower side are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flat {
    pub at: V3,
    pub right: V3,
    pub down: V3,
}
impl Flat {
    pub fn new(s: Stand) -> Flat {
        let one = |x: f32, y: f32| s.turn.turns(v3(x, y, 0.0)) * s.size;
        Flat { at: s.at, right: one(1.0, 0.0), down: one(0.0, 1.0) }
    }
    pub fn wide(self, x: f32, y: f32) -> Flat {
        Flat { right: self.right * x, down: self.down * y, ..self }
    }
}

/// The way back from the screen to the picture.
fn turned_back(m: &[[f32; 3]; 3]) -> Option<[[f32; 3]; 3]> {
    let c = |a: usize, b: usize, i: usize, j: usize| m[a][i] * m[b][j] - m[a][j] * m[b][i];
    let det = m[0][0] * c(1, 2, 1, 2) - m[0][1] * c(1, 2, 0, 2) + m[0][2] * c(1, 2, 0, 1);
    if det.abs() < 1e-9 {
        return None;
    }
    let k = 1.0 / det;
    Some([
        [c(1, 2, 1, 2) * k, -c(0, 2, 1, 2) * k, c(0, 1, 1, 2) * k],
        [-c(1, 2, 0, 2) * k, c(0, 2, 0, 2) * k, -c(0, 1, 0, 2) * k],
        [c(1, 2, 0, 1) * k, -c(0, 2, 0, 1) * k, c(0, 1, 0, 1) * k],
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    fn near(a: V3, b: V3) -> bool {
        (a - b).long() < 0.002
    }
    fn eye(look: Look) -> Eye {
        let screen = Rectangle { x: 0.0, y: 0.0, width: 1600.0, height: 900.0 };
        Eye { mid: Point::new(800.0, 450.0), far: 1000.0, look, was: look, screen }
    }
    const STILL: Look =
        Look { at: v3(0.0, 0.0, 0.0), turn: Turn { w: 1.0, v: v3(0.0, 0.0, 0.0) }, zoom: 1.0 };

    #[test]
    fn turning_goes_the_right_way() {
        let right = v3(1.0, 0.0, 0.0);
        assert!(near(Turn::of(0.0, 0.0, FRAC_PI_2).turns(right), v3(0.0, 1.0, 0.0)));
        assert!(near(Turn::of(0.0, FRAC_PI_2, 0.0).turns(right), v3(0.0, 0.0, 1.0)));
        assert!(near(Turn::of(FRAC_PI_2, 0.0, 0.0).turns(v3(0.0, -1.0, 0.0)), v3(0.0, 0.0, 1.0)));
        let a = Turn::of(0.3, -0.8, 1.9);
        assert!(near(a.back().turns(a.turns(v3(1.0, 2.0, 3.0))), v3(1.0, 2.0, 3.0)));
        assert!(near(a.then(a.back()).turns(right), right));
    }

    #[test]
    fn what_is_looked_at_is_in_the_middle_and_has_its_size() {
        let e = eye(STILL);
        assert_eq!(e.sees(V3::default()).unwrap().0, Point::new(800.0, 450.0));
        assert_eq!(e.sees(v3(100.0, 20.0, 0.0)).unwrap().0, Point::new(900.0, 470.0));
        let p = e.sees(v3(100.0, 0.0, 1000.0)).unwrap().0;
        assert!((p.x - 850.0).abs() < 0.01, "twice as far is half as large");
        assert!(e.sees(v3(0.0, 0.0, -950.0)).is_none(), "at the camera");
        let close = eye(Look { zoom: 2.0, ..STILL });
        assert!((close.sees(v3(100.0, 0.0, 0.0)).unwrap().0.x - 1000.0).abs() < 0.01);
    }

    #[test]
    fn a_picture_and_its_points_agree() {
        let look = Look { at: v3(30.0, -20.0, 100.0), turn: Turn::of(0.2, 0.4, 0.1), zoom: 1.2 };
        let s = Stand::new(v3(50.0, 10.0, 200.0), Turn::of(-0.3, 0.5, 0.7), 1.5);
        let e = eye(look);
        let (p, _) = e.poses(Flat::new(s), Flat::new(s), (100.0, 40.0)).unwrap();
        for (x, y) in [(0.0, 0.0), (90.0, -30.0), (-70.0, 25.0)] {
            let a = p.sees(Point::new(x, y)).unwrap();
            let b = e.sees(s.place(v3(x, y, 0.0))).unwrap().0;
            assert!((a.x - b.x).hypot(a.y - b.y) < 0.05, "{a:?} {b:?}");
        }
        assert!(p.smear.iter().flatten().all(|v| v.abs() < 0.01), "nothing moved: {:?}", p.smear);
    }

    #[test]
    fn it_smears_as_far_as_it_moved() {
        let e = Eye { was: Look { at: v3(-12.0, 0.0, 0.0), ..STILL }, ..eye(STILL) };
        let f = Flat::new(Stand::new(V3::default(), Turn::default(), 1.0));
        let (p, _) = e.poses(f, f, (100.0, 40.0)).unwrap();
        assert!((p.smear[0][0] - 12.0).abs() < 0.01 && p.smear[0][1].abs() < 0.01, "{p:?}");
        // Going closer smears away from the middle.
        let e = Eye { was: Look { zoom: 0.9, ..STILL }, ..eye(STILL) };
        let (p, _) = e.poses(f, f, (100.0, 40.0)).unwrap();
        assert!(p.smear[0][0].abs() < 0.01 && (p.smear[1][0] + 0.1).abs() < 0.01, "{p:?}");
    }

    #[test]
    fn the_camera_arrives_and_rests() {
        let to = Look { at: v3(900.0, 300.0, 500.0), turn: Turn::of(0.0, 1.3, 0.0), zoom: 1.4 };
        let mut c = Camera::default();
        c.follow(STILL, 6.0, 0.016);
        let (mut was, mut fastest) = (0.0, 0.0f32);
        for i in 0..120 {
            c.follow(to, 6.0, 0.016);
            let x = c.view().at.x;
            assert!(x >= was - 0.01 && x <= 900.5, "{x}");
            if i == 0 {
                assert!(x < 3.0, "it sets off softly: {x}");
            }
            fastest = fastest.max(x - was);
            was = x;
        }
        assert!(was > 890.0 && c.view().turn.angle(to.turn) < 0.02, "{was}");
        assert!(fastest < 900.0 / 14.0, "{fastest}");
        // The same way, however long a frame takes.
        let (mut a, mut b) = (Camera::default(), Camera::default());
        a.follow(STILL, 6.0, 0.016);
        b.follow(STILL, 6.0, 0.016);
        (0..32).for_each(|_| a.follow(to, 6.0, 0.008));
        (0..8).for_each(|_| b.follow(to, 6.0, 0.032));
        assert!((a.view().at - b.view().at).long() < 12.0);
    }
}
