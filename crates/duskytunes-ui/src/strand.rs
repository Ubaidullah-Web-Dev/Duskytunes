//! What a song looks like from end to end, for the timeline: as loud as it was where it has been
//! heard, and where it has not, whether somebody sings there. What was heard is kept in a small
//! file for each song, so the next time its shape is there from the first second.

use crate::ui::verse::Song;
use std::path::PathBuf;
use std::sync::Arc;

pub const PARTS: usize = 240;

#[derive(Default)]
pub struct Strand {
    id: String,
    /// The loudness of each part, 0 where it has not been heard.
    heard: Vec<f32>,
    /// Up to where, in seconds, and whether there is something to save.
    last: Option<f64>,
    fresh: bool,
    /// What `shape` was made from, besides `heard`.
    from: (usize, u64, usize),
    /// 0 to 1 for each part.
    pub shape: Arc<Vec<f32>>,
}

fn file(id: &str) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut h);
    crate::theme::cache_home().join("duskytunes/strands").join(format!("{:016x}", h.finish()))
}

/// A steady unevenness, so that a quiet stretch still looks cut by hand.
fn grain(i: usize) -> f32 {
    let n = (i as u32).wrapping_mul(2_654_435_761) ^ 0x5bd1_e995;
    ((n >> 13) & 0xff) as f32 / 255.0
}

impl Strand {
    /// Another song: put the old one's shape away and look for this one's.
    pub fn open(&mut self, id: &str) {
        if self.id == id {
            return;
        }
        self.save();
        let known = std::fs::read(file(id)).ok().filter(|b| b.len() == PARTS && !id.is_empty());
        let heard =
            known.map_or(vec![0.0; PARTS], |b| b.into_iter().map(|v| v as f32 / 255.0).collect());
        *self = Strand { id: id.to_string(), heard, ..Strand::default() };
    }

    pub fn save(&mut self) {
        if !std::mem::take(&mut self.fresh) || self.id.is_empty() {
            return;
        }
        let path = file(&self.id);
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ =
            std::fs::write(path, self.heard.iter().map(|v| (v * 255.0) as u8).collect::<Vec<_>>());
    }

    /// Playback has come to `at` seconds of `of`, and was `loud` since the last time.
    pub fn hear(&mut self, at: f64, of: f64, loud: Option<f32>) {
        let from = self.last.replace(at);
        let (Some(from), Some(loud)) = (from, loud) else { return };
        // A jump, or a pause: nobody heard what is between.
        if of <= 0.0 || at <= from || at - from > 4.0 || self.heard.len() != PARTS {
            return;
        }
        let part = |t: f64| ((t / of * PARTS as f64) as usize).min(PARTS - 1);
        for v in &mut self.heard[part(from)..=part(at)] {
            // Heard again, it settles to the middle of both.
            let was = if *v > 0.0 { *v } else { loud };
            *v = ((was + loud) / 2.0).clamp(0.01, 1.0);
        }
        self.fresh = true;
        self.from = (0, 0, 0);
    }

    /// Bring the shape up to date. `samples` is the provider's own drawing of the song, if any.
    pub fn draw(&mut self, song: &Arc<Song>, of: f64, samples: &[f32]) {
        let from = (Arc::as_ptr(song) as usize, of.to_bits(), samples.len() + 1);
        if self.from == from || self.heard.len() != PARTS {
            return;
        }
        self.from = from;
        let most = self.heard.iter().chain(samples).fold(0.0f32, |m, v| m.max(*v)).max(0.001);
        let sung = song.sung_parts(of * 1000.0, PARTS);
        let raw: Vec<f32> = (0..PARTS)
            .map(|i| {
                let g = grain(i);
                if !samples.is_empty() {
                    return 0.08 + 0.92 * samples[i * samples.len() / PARTS] / most;
                }
                match (self.heard[i], sung.get(i)) {
                    (v, _) if v > 0.0 => 0.12 + 0.88 * (v / most).powf(1.4),
                    (_, Some(true)) => 0.4 + 0.2 * g,
                    (_, Some(false)) => 0.12 + 0.1 * g,
                    _ => 0.24 + 0.16 * g,
                }
            })
            .collect();
        self.shape = Arc::new(raw);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_song_takes_the_shape_it_was_heard_in() {
        let song = Arc::new(Song::new(&serde_json::json!({ "synced": true, "lines": [
            { "time_ms": 60000, "text": "Now somebody sings", "end_time_ms": 90000 },
            { "time_ms": 90000, "text": "" }] })));
        let mut s = Strand { id: "x".into(), heard: vec![0.0; PARTS], ..Strand::default() };
        s.draw(&song, 240.0, &[]);
        assert!(s.shape[70] > s.shape[20] && s.shape[70] > s.shape[200], "sung parts stand out");
        // One second is one part here.
        s.hear(10.0, 240.0, Some(0.9));
        assert!(s.heard.iter().all(|v| *v == 0.0), "the first word only says where it is");
        s.hear(11.5, 240.0, Some(0.8));
        s.hear(100.0, 240.0, Some(0.8));
        s.hear(101.0, 240.0, Some(0.2));
        s.draw(&song, 240.0, &[]);
        assert!(s.shape[10] > 0.9 && s.shape[100] < 0.4 && s.shape[50] < 0.3);
        assert_eq!(s.heard.iter().filter(|v| **v > 0.0).count(), 4, "not what was jumped over");
        s.draw(&song, 240.0, &[0.0, 1.0]);
        assert!(s.shape[10] < 0.1 && s.shape[200] == 1.0, "the provider's own drawing wins");
    }
}
