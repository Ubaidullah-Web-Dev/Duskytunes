//! Smooth playback position. The player only reports it a few times a second, so this keeps moving
//! in between and corrects itself without jumping.

use super::fade::still;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, Default)]
pub struct Glide {
    pub at: f64,
    pub alive: f32,
    pub turn: f32,
    /// The usual time between two frames.
    pace: f64,
    told: f64,
    since: Option<Instant>,
    last: Option<Instant>,
}

fn left(dt: f64, k: f64) -> f64 {
    (-dt * k).exp()
}

impl Glide {
    /// `told` is the last reported position, `run` how much passes per second, `span` the total.
    pub fn step(&mut self, told: f64, run: f64, span: f64, held: bool, now: Instant) {
        let first = self.last.is_none();
        let dt = self.last.map_or(0.0, |l| now.saturating_duration_since(l).as_secs_f64());
        self.last = Some(now);
        // Frames are shown evenly, but reported a little early or late. Moving by the reported
        // time would make that visible.
        if self.pace == 0.0 || !(0.6..1.6).contains(&(dt / self.pace)) {
            self.pace = dt;
        } else {
            self.pace += (dt - self.pace) * 0.08;
        }
        let dt = if dt > 0.05 { dt } else { self.pace };
        if told != self.told || self.since.is_none() || run == 0.0 {
            (self.told, self.since) = (told, Some(now));
        }
        // A report can be late. If it is very late the player is probably loading.
        let age = self.since.map_or(0.0, |s| now.saturating_duration_since(s).as_secs_f64());
        let goal = (told + run * age.min(0.6)).min(span);
        let up = if run > 0.0 && !held { 1.0 } else { 0.0 };
        // After the window was idle, go straight to the right place.
        if first || held || still() || dt > 1.0 {
            self.at = goal;
            self.alive = if first || dt > 1.0 || still() { up } else { self.alive };
        } else {
            let to = goal - self.at - run * dt;
            // Small errors are corrected slowly, big jumps are animated.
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
    /// When the next frame is due, `None` for as soon as the screen can. Screens faster than the eye
    /// can follow get every second one.
    pub fn next(&self) -> Option<Duration> {
        (0.001..0.0095).contains(&self.pace).then(|| Duration::from_secs_f64(self.pace * 1.5))
    }
    pub fn off(&self, run: f64) -> f64 {
        if run > 0.0 {
            ((self.told - self.at).abs() - run * 0.6).max(0.0)
        } else {
            (self.told - self.at).abs()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_runs_evenly_between_words_from_the_player() {
        let t = Instant::now();
        let mut g = Glide::default();
        let (mut was, mut told) = (None, 10.0);
        for i in 0..180u64 {
            let ms = i * 16;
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
    fn frames_reported_unevenly_still_move_evenly() {
        let t = Instant::now();
        let mut g = Glide::default();
        let mut was: Option<f32> = None;
        for i in 0..240u64 {
            let late = [0, 1900, 300, 2600, 900][i as usize % 5];
            g.step(5.0, 1.0, 200.0, false, t + Duration::from_micros(i * 16_667 + late));
            if let Some(w) = was.filter(|_| i > 60) {
                let step = (g.turn - w).rem_euclid(std::f32::consts::TAU);
                assert!((step - 0.0383).abs() < 0.004, "frame {i}: {step}");
            }
            was = Some(g.turn);
        }
        assert!(g.next().is_none(), "at 60 a second none is left out");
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
