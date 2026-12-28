//! Turns raw sound into spectrum bars: a Fourier transform, bands spaced the way we hear, and bars
//! that rise fast and fall slowly, like in cava.

use std::f32::consts::TAU;

pub const BANDS: usize = 40;
const SIZE: usize = 4096;
const LOW: f32 = 50.0;
const HIGH: f32 = 10_000.0;
const KEEP: f32 = 0.45;

fn fft(re: &mut [f32], im: &mut [f32], turn: &[(f32, f32)]) {
    let n = re.len();
    let shift = usize::BITS - n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> shift;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut half = 1;
    while half < n {
        let step = n / (2 * half);
        for start in (0..n).step_by(2 * half) {
            for k in 0..half {
                let (c, s) = turn[k * step];
                let (a, b) = (start + k, start + k + half);
                let (x, y) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                (re[b], im[b]) = (re[a] - x, im[a] - y);
                re[a] += x;
                im[a] += y;
            }
        }
        half *= 2;
    }
}

#[derive(Clone, Copy, Default)]
struct Bar {
    last: f32,
    peak: f32,
    fall: f32,
    held: f32,
}

pub struct Spectrum {
    rate: f32,
    /// Fall faster at a lower frame rate, so it looks the same.
    gravity: f32,
    /// Low notes need a longer stretch of sound, so also keep it at a quarter of the rate.
    near: Vec<f32>,
    far: Vec<f32>,
    turn: Vec<(f32, f32)>,
    window: Vec<f32>,
    bars: [Bar; BANDS],
    gain: f32,
    settling: bool,
}

impl Spectrum {
    pub fn new(rate: usize, fps: f32) -> Self {
        let at = |i: usize| i as f32 / SIZE as f32 * TAU;
        Self {
            rate: rate as f32,
            gravity: ((60.0 / fps).powf(2.5) * 1.54 / KEEP).max(1.0),
            near: vec![0.0; SIZE],
            far: vec![0.0; SIZE],
            turn: (0..SIZE / 2).map(|i| (at(i).cos(), -at(i).sin())).collect(),
            window: (0..SIZE).map(|i| 0.5 - 0.5 * at(i).cos()).collect(),
            bars: [Bar::default(); BANDS],
            gain: 1.0,
            settling: true,
        }
    }

    /// How strong each frequency is in both sounds. One goes in as the real part and one as the
    /// imaginary part, so that one transform does for two. The halves of the result tell them apart.
    fn strengths(&self) -> (Vec<f32>, Vec<f32>) {
        let shaped = |sound: &[f32]| -> Vec<f32> {
            sound.iter().zip(&self.window).map(|(s, w)| s * w).collect()
        };
        let (mut re, mut im) = (shaped(&self.near), shaped(&self.far));
        fft(&mut re, &mut im, &self.turn);
        (0..SIZE / 2)
            .map(|k| {
                let other = (SIZE - k) % SIZE;
                let (a, b, c, d) = (re[k], im[k], re[other], im[other]);
                let long = |x: f32, y: f32| 0.5 * (x * x + y * y).sqrt();
                (long(a + c, b - d), long(b + d, c - a))
            })
            .unzip()
    }

    /// The number of samples has to divide by four.
    pub fn feed(&mut self, audio: &[f32]) -> Vec<f32> {
        let silent = audio.iter().all(|v| v.abs() < 1e-5);
        let push = |to: &mut Vec<f32>, new: &mut dyn Iterator<Item = f32>| {
            to.extend(new);
            to.drain(..to.len() - SIZE);
        };
        push(&mut self.near, &mut audio.iter().copied());
        push(&mut self.far, &mut audio.chunks(4).map(|c| c.iter().sum::<f32>() / c.len() as f32));
        let (near, far) = self.strengths();
        let edge = |i: usize| LOW * (HIGH / LOW).powf(i as f32 / BANDS as f32);
        let mut over = false;
        let raw: Vec<f32> = (0..BANDS)
            .map(|i| {
                let (a, b) = (edge(i), edge(i + 1));
                let (of, rate) =
                    if b < 1_200.0 { (&far, self.rate / 4.0) } else { (&near, self.rate) };
                let bin = |f: f32| f * SIZE as f32 / rate;
                let first = bin(a).round() as usize;
                let last = (bin(b).round() as usize).clamp(first + 1, SIZE / 2);
                let mean = of[first..last].iter().sum::<f32>() / (last - first) as f32;
                // High notes are always quieter. Lift them, or that end never moves.
                mean * (a * b).sqrt().powf(0.75) * 1e-4
            })
            .collect();
        for (b, raw) in self.bars.iter_mut().zip(raw) {
            let mut v = raw * self.gain;
            if v < b.last {
                v = (b.peak * (1.0 - b.fall * b.fall * self.gravity)).max(0.0);
                b.fall += 0.028;
            } else {
                (b.peak, b.fall) = (v, 0.0);
            }
            b.last = v;
            v += b.held * KEEP;
            b.held = v;
            over |= v > 1.0;
        }
        // Quiet and loud songs should fill the same height.
        if over {
            self.gain *= 0.96;
            self.settling = false;
        } else if !silent {
            self.gain = (self.gain * if self.settling { 1.1 } else { 1.004 }).min(1e4);
        }
        self.bars.iter().map(|b| if b.held < 0.004 { 0.0 } else { b.held.min(1.0) }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn play(s: &mut Spectrum, hz: f32, loud: f32, frames: usize) -> Vec<f32> {
        let tone: Vec<f32> =
            (0..1600 * frames).map(|i| loud * (TAU * hz * i as f32 / 48_000.0).sin()).collect();
        tone.chunks(1600).map(|c| s.feed(c)).last().unwrap()
    }
    fn top(v: &[f32]) -> usize {
        (0..v.len()).max_by(|a, b| v[*a].total_cmp(&v[*b])).unwrap()
    }
    #[test]
    fn a_tone_lights_its_own_band() {
        for (hz, loud) in [
            (60.0, 0.5),
            (110.0, 0.5),
            (440.0, 0.02),
            (1_000.0, 0.5),
            (3_000.0, 0.5),
            (8_000.0, 0.9),
        ] {
            let v = play(&mut Spectrum::new(48_000, 30.0), hz, loud, 120);
            let want = ((hz / LOW).ln() / (HIGH / LOW).ln() * BANDS as f32) as usize;
            assert!(top(&v).abs_diff(want) <= 1, "{hz} Hz lit {} instead of {want}", top(&v));
            assert!(
                v[top(&v)] > 0.6 && v.iter().all(|x| (0.0..=1.0).contains(x)),
                "{hz}: {:?}",
                v[top(&v)]
            );
            assert!(v.iter().filter(|x| **x > 0.3).count() <= 5, "{hz} spread: {v:?}");
        }
    }
    #[test]
    fn silence_falls_to_nothing() {
        let mut s = Spectrum::new(48_000, 30.0);
        play(&mut s, 440.0, 0.5, 60);
        let first = s.feed(&[0.0; 1600]);
        assert!(first.iter().any(|v| *v > 0.1), "falls, not cut off");
        let last = (0..40).map(|_| s.feed(&[0.0; 1600])).last().unwrap();
        assert!(last.iter().all(|v| *v == 0.0), "{last:?}");
    }
}
