//! Movement that lives inside a widget. Nothing here tells the application anything: a widget in
//! motion asks for its next frame, a widget at rest asks for nothing.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

static STILL: AtomicBool = AtomicBool::new(false);

/// Settings → Animations: off makes every change happen at once.
pub fn set_still(on: bool) {
    STILL.store(on, Ordering::Relaxed);
}

/// Everything changes at once.
pub fn still() -> bool {
    STILL.load(Ordering::Relaxed)
}

pub const QUICK: Duration = Duration::from_millis(140);
pub const EASY: Duration = Duration::from_millis(320);

/// How far along a change that began at `since` is, 0 to 1, fast at first and settling at the end.
pub fn along(since: Instant, now: Instant, over: Duration) -> f32 {
    if STILL.load(Ordering::Relaxed) {
        return 1.0;
    }
    let t = now.saturating_duration_since(since).as_secs_f32() / over.as_secs_f32();
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Something that is on or off and takes a moment to get there, from wherever it was.
#[derive(Debug, Clone, Copy, Default)]
pub struct Fade {
    on: bool,
    from: f32,
    since: Option<Instant>,
    /// Where it stood at the last frame.
    pub at: f32,
}

impl Fade {
    /// Already there.
    pub fn resting(on: bool) -> Self {
        Self { on, from: 0.0, since: None, at: if on { 1.0 } else { 0.0 } }
    }
    /// Moves towards `on`; true while another frame is needed.
    pub fn step(&mut self, on: bool, now: Instant, over: Duration) -> bool {
        if on != self.on {
            *self = Self { on, from: self.at, since: Some(now), at: self.at };
        }
        let Some(since) = self.since else { return false };
        let k = along(since, now, over);
        let to = if self.on { 1.0 } else { 0.0 };
        self.at = self.from + (to - self.from) * k;
        if k >= 1.0 {
            self.since = None;
        }
        self.since.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_turns_round_where_it_is_and_then_rests() {
        let t = Instant::now();
        let ms = |n| t + Duration::from_millis(n);
        let mut f = Fade::default();
        assert!(!f.step(false, t, QUICK), "at rest it asks for nothing");
        assert!(f.step(true, t, QUICK) && f.step(true, ms(40), QUICK));
        let half = f.at;
        assert!(half > 0.3 && half < 1.0);
        assert!(f.step(false, ms(40), QUICK));
        assert_eq!(f.at, half, "no jump");
        assert!(!f.step(false, ms(400), QUICK));
        assert_eq!(f.at, 0.0);
    }
}
