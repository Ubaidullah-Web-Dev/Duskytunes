//! The mountain of Summit in numbers. `summit.wgsl` works it out in the same way: here it is needed to
//! know whether the pointer is on the route, and to print it on cards.

/// Where the ridge is: the top as a part of the width, and how far down the top and the foot are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slope {
    pub peak: f32,
    pub high: f32,
    pub foot: f32,
}

impl Slope {
    /// Lower in a narrow window, or it would be a needle.
    pub fn broad(self, w: f32) -> Slope {
        Slope { high: self.high.max(self.foot - 0.42 * w), ..self }
    }
    /// So far from the edge that the flag has room beside it. `k`: how large the flag is.
    pub fn clear(self, k: f32, w: f32) -> Slope {
        Slope { peak: self.peak.min(1.0 - 52.0 * k / w.max(1.0)).max(0.5), ..self }
    }
}

const WAY: [(f32, f32); 12] = [
    (0.0, 1.0),
    (0.1625, 0.946),
    (0.325, 0.855),
    (0.475, 0.781),
    (0.6, 0.653),
    (0.706, 0.554),
    (0.794, 0.306),
    (0.8575, 0.0),
    (0.9, 0.186),
    (0.956, 0.33),
    (1.0, 0.388),
    (1.4, 0.75),
];
/// Where the top is in that list.
pub const TOP: f32 = 0.8575;

fn hash(x: f32, y: f32) -> f32 {
    let (a, b) = ((x * 0.1031).rem_euclid(1.0), (y * 0.1031).rem_euclid(1.0));
    let d = a * (b + 33.33) + b * (a + 33.33) + a * (a + 33.33);
    let (a, b, c) = (a + d, b + d, a + d);
    ((a + b) * c).rem_euclid(1.0)
}
fn noise(x: f32, row: f32) -> f32 {
    let (i, f) = (x.floor(), x - x.floor());
    let k = f * f * (3.0 - 2.0 * f);
    hash(i, row) * (1.0 - k) + hash(i + 1.0, row) * k
}
fn cloud(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let (u, v) = (x - i, y - j);
    let (u, v) = (u * u * (3.0 - 2.0 * u), v * v * (3.0 - 2.0 * v));
    let row = |j: f32| hash(i, j) * (1.0 - u) + hash(i + 1.0, j) * u;
    row(j) * (1.0 - v) + row(j + 1.0) * v
}
/// Sharp tops and round valleys, along a line.
fn crags(mut x: f32, n: i32) -> f32 {
    let (mut all, mut a, mut sum) = (0.0, 0.5, 0.0);
    for k in 0..n {
        all += a * (1.0 - (2.0 * noise(x, k as f32 * 7.0 + 3.0) - 1.0).abs());
        sum += a;
        x = x * 2.07 + 5.1;
        a *= 0.48;
    }
    all / sum
}
/// The same over a surface.
fn crag(mut x: f32, mut y: f32, n: i32) -> f32 {
    let (mut all, mut a, mut sum) = (0.0, 0.5, 0.0);
    for _ in 0..n {
        let one = 1.0 - (2.0 * cloud(x, y) - 1.0).abs();
        all += a * one * one;
        sum += a;
        (x, y) = (x * 1.62 - y * 1.18 + 3.7, x * 1.18 + y * 1.62 + 1.3);
        a *= 0.5;
    }
    all / sum
}
fn mist(mut x: f32, mut y: f32, n: i32) -> f32 {
    let (mut all, mut a, mut sum) = (0.0, 0.5, 0.0);
    for _ in 0..n {
        all += a * cloud(x, y);
        sum += a;
        (x, y) = (x * 1.62 - y * 1.18 + 3.7, x * 1.18 + y * 1.62 + 1.3);
        a *= 0.5;
    }
    all / sum
}
fn soft(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Slope {
    /// How far down the ridge is at `x` of a picture this wide.
    pub fn at(self, x: f32, w: f32) -> f32 {
        let span = self.foot - self.high;
        let u = (x / w * TOP / self.peak).clamp(0.0, 1.39);
        let i = WAY.iter().rposition(|p| p.0 <= u).unwrap_or(0).min(WAY.len() - 2);
        let (a, b) = (WAY[i], WAY[i + 1]);
        let base = a.1 + (b.1 - a.1) * (u - a.0) / (b.0 - a.0);
        let f = (484.0 / span).clamp(0.6, 4.0);
        let near = ((x - w * self.peak).abs() * f / 70.0).min(1.0);
        let rough = (crags(x * f * 0.016, 5) - 0.55) * 0.095 * near;
        self.high + span * (base - rough - (crags(x * f * 0.09, 3) - 0.5) * 0.0145)
    }
}

/// What it is painted with.
#[derive(Debug, Clone, Copy)]
pub struct Paints {
    pub sky: [f32; 3],
    pub low: [f32; 3],
    pub lit: [f32; 3],
    pub shade: [f32; 3],
    pub rock: [f32; 3],
    pub mist: [f32; 3],
    pub night: bool,
}
fn mix(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
}
/// The colour at one place. `ridge`: how far down the first range is there. `foot`: the same for its foot.
fn painted((x, y): (f32, f32), h: f32, (ridge, m): (f32, Slope), p: &Paints) -> [f32; 3] {
    let foot = m.foot;
    let z = h / 960.0;
    let (gx, gy) = (x / z, y / z);
    let t = (y / (0.65 * h)).clamp(0.0, 1.0);
    let mut c = mix(p.sky, p.low, t.powf(1.25));
    let puff = ((mist(gx * 0.004, gy * 0.013 + 4.0, 5) - 0.5) * 2.4).clamp(0.0, 1.0);
    let white = mix(p.low, [1.0; 3], if p.night { 0.12 } else { 0.55 });
    c = mix(c, white, puff * (0.25 + 0.6 * t) * if p.night { 0.4 } else { 1.0 });
    let high = ((foot - m.high) / z / 484.0).min(1.0);
    let far = |seed: f32, down: f32, f: f32, wob: f32| {
        foot / z - down - crags(gx * f + seed, 6) * 250.0 * high + wob * (gx * 0.003 + seed).sin()
    };
    let layers = [
        (far(9.0, 156.0, 0.0042, 60.0), 0.008, 360.0, 0.5),
        (far(31.0, 76.0, 0.0034, 30.0), 0.009, 330.0, 0.28),
        (ridge / z, 0.0105, 0.0, 0.0),
    ];
    for (top, s, fog, wash) in layers {
        let d = gy - top;
        if d < -1.0 {
            continue;
        }
        // Large faces first, and gullies in them that are filled with snow further down.
        let lean = |a: f32, b: f32| (a * s, b * s * 0.62 + a * s * 0.22);
        let hi = |a: f32, b: f32, k: f32, n: i32| {
            let (u, v) = lean(a, b);
            crag(u * k, v * k, n)
        };
        let slant = |k: f32, e: f32, n: i32| {
            (hi(gx + e, d, k, n) - hi(gx - e, d, k, n)) * 0.9
                + (hi(gx, d + e, k, n) - hi(gx, d - e, k, n)) * 0.55
        };
        let deep = soft(20.0, 330.0, d);
        let own = hi(gx, d, 1.0, 4);
        let large = slant(0.42, 5.0, 2) * 0.062 / s;
        let fine = slant(1.0, 1.8, 4) * 0.092 / s;
        let l = 0.6 + 0.1 * deep + large + fine * (1.0 - 0.72 * deep);
        let l = soft(0.02, 1.0, l);
        let mut m = mix(p.shade, p.lit, l);
        let rock = (1.0 - soft(0.16, 0.34, l)) * (1.0 - soft(0.36, 0.52, own)) * soft(3.0, 9.0, d);
        m = mix(m, p.rock, 0.66 * rock * (1.0 - 0.8 * deep));
        // Mist lies in the valleys.
        let f = if wash > 0.0 { soft(0.0, fog, d) } else { soft(foot / z - 60.0, 930.0, gy) };
        m = mix(m, p.mist, f * f);
        m = mix(m, mix(p.low, p.mist, 0.4), wash);
        c = mix(c, m, (d * z + 0.5).clamp(0.0, 1.0));
    }
    mix(c, p.mist, soft(0.86 * h, h, y))
}

/// The whole picture. It is worked out at half the size, which nobody sees in snow.
pub fn picture((w, h): (f32, f32), m: Slope, p: Paints) -> impl Fn(f32, f32) -> [f32; 3] {
    const LESS: f32 = 2.0;
    let (n, rows) = ((w / LESS) as usize + 2, (h / LESS) as usize + 2);
    let ridge: Vec<f32> = (0..n).map(|i| m.at(i as f32 * LESS, w)).collect();
    let mut all = vec![[0.0f32; 3]; n * rows];
    let each = rows.div_ceil(4) * n;
    std::thread::scope(|s| {
        for (k, part) in all.chunks_mut(each).enumerate() {
            let ridge = &ridge;
            s.spawn(move || {
                for (i, c) in part.iter_mut().enumerate() {
                    let i = i + k * each;
                    let at = ((i % n) as f32 * LESS, (i / n) as f32 * LESS);
                    *c = painted(at, h, (ridge[i % n], m), &p);
                }
            });
        }
    });
    move |x, y| {
        let (u, v) = ((x / LESS).max(0.0), (y / LESS).max(0.0));
        let (i, j) = ((u as usize).min(n - 2), (v as usize).min(rows - 2));
        let (a, b) = ((u - i as f32).min(1.0), (v - j as f32).min(1.0));
        let at = |i: usize, j: usize| all[j * n + i];
        mix(mix(at(i, j), at(i + 1, j), a), mix(at(i, j + 1), at(i + 1, j + 1), a), b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_goes_up_to_the_top() {
        for (w, h) in [(1800.0, 1000.0), (400.0, 700.0), (1800.0, 60.0)] {
            let m = Slope { peak: 0.86, high: h * 0.4, foot: h * 0.9 };
            assert!((m.at(w * m.peak, w) - m.high).abs() < (m.foot - m.high) * 0.05);
            for i in 0..=100 {
                let y = m.at(w * i as f32 / 100.0, w);
                assert!(y > m.high - 0.08 * h && y < m.foot + 0.08 * h, "{i} {y}");
            }
        }
    }
}
