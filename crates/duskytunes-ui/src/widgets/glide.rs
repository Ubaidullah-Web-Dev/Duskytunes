//! Where a song is, between the few times a second that the player says so. The place moves on by
//! itself, takes a correction without a jump, and travels there when the song is another one.

use super::fade::still;
use std::time::Instant;

#[derive(Debug, Clone, Copy, Default)]
pub struct Glide {
    /// Where it is shown.
    pub at: f64,
    /// 1 while it runs, 0 at rest: how high the wave stands.
    pub alive: f32,
    /// How far the wave has moved, in radians.
    pub turn: f32,
    told: f64,
    since: Option<Instant>,
    last: Option<Instant>,
}

/// How much of the way is left after `dt`, going `k` times quicker than a second.
fn left(dt: f64, k: f64) -> f64 {
    (-dt * k).exp()
}

impl Glide {
    /// One frame. `told` is the last word on the place, `run` how many of its units pass in a
    /// second, `span` how many there are.
    pub fn step(&mut self, told: f64, run: f64, span: f64, held: bool, now: Instant) {
        let first = self.last.is_none();
        let dt = self.last.map_or(0.0, |l| now.saturating_duration_since(l).as_secs_f64());
        self.last = Some(now);
        if told != self.told || self.since.is_none() || run == 0.0 {
            (self.told, self.since) = (told, Some(now));
        }
        // It may be late, but not by long: then the player has stopped to load.
        let age = self.since.map_or(0.0, |s| now.saturating_duration_since(s).as_secs_f64());
        let goal = (told + run * age.min(0.6)).min(span);
        let up = if run > 0.0 && !held { 1.0 } else { 0.0 };
        // After a rest of the window it is simply there.
        if first || held || still() || dt > 1.0 {
            self.at = goal;
            self.alive = if first || dt > 1.0 || still() { up } else { self.alive };
        } else {
            let to = goal - self.at - run * dt;
            // A small error is let run out unseen; a leap is travelled.
            let k = if to.abs() > span * 0.004 { 9.0 } else { 2.5 };
            self.at += run * dt + to * (1.0 - left(dt, k));
        }
        self.at = self.at.clamp(0.0, span);
        self.alive += (up - self.alive) * (1.0 - left(dt, 7.0) as f32);
        if (up - self.alive).abs() < 0.004 {
            self.alive = up;
        }
        if !still() {
            self.turn = (self.turn + dt.min(0.1) as f32 * 2.3 * self.alive) % std::f32::consts::TAU;
        }
    }
    /// How far it still has to travel to where it was told to be.
    pub fn off(&self, run: f64) -> f64 {
        if run > 0.0 {
            // Running, it is never told again exactly where it is.
            ((self.told - self.at).abs() - run * 0.6).max(0.0)
        } else {
            (self.told - self.at).abs()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn it_runs_evenly_between_words_from_the_player() {
        let t = Instant::now();
        let mut g = Glide::default();
        let (mut was, mut told) = (None, 10.0);
        for i in 0..180u64 {
            let ms = i * 16;
            // The player speaks four times a second, a little late now and then.
            if ms % 256 < 16 {
                told = 10.0 + ms as f64 / 1000.0 - if ms % 512 < 16 { 0.03 } else { 0.0 };
            }
            g.step(told, 1.0, 200.0, false, t + Duration::from_millis(ms));
            if let Some(w) = was {
                let step = g.at - w;
                assert!(step > 0.008 && step < 0.024, "frame {i}: {step}");
            }
            was = Some(g.at);
        }
        assert!((g.at - 12.86).abs() < 0.06, "{}", g.at);
        assert_eq!(g.alive, 1.0);
    }

    #[test]
    fn another_song_is_travelled_to_and_a_pause_calms_it() {
        let t = Instant::now();
        let ms = |n| t + Duration::from_millis(n);
        let mut g = Glide::default();
        g.step(100.0, 1.0, 200.0, false, ms(0));
        g.step(0.0, 1.0, 200.0, false, ms(16));
        assert!(g.at > 60.0 && g.at < 100.0, "on its way: {}", g.at);
        for i in 2..80 {
            g.step(0.0, 0.0, 200.0, false, ms(16 * i));
        }
        assert!(g.at < 0.5 && g.alive == 0.0, "{g:?}");
        assert!(g.off(0.0) < 0.5);
        g.step(50.0, 0.0, 200.0, true, ms(1300));
        assert_eq!(g.at, 50.0, "held, it is under the finger");
    }
}
