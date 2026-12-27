//! Which moment of a video belongs to which moment of a song, found by listening to both. The
//! beginnings of notes are compared, so another master or loudness does not matter.

use crate::video::Part;

/// What both are decoded to: one channel, this many samples a second.
pub const RATE: usize = 8000;
const HOP: usize = RATE / 100;
const WINDOW: usize = 256;
const BANDS: usize = 8;
/// Four fine steps of 10 ms.
const COARSE: usize = 4;
/// The song is looked up in pieces this long, one starting every `EVERY`. In coarse steps.
const PIECE: usize = 200;
const EVERY: usize = 100;
/// How many places a piece may turn out to belong to. A chorus sounds the same every time.
const GUESSES: usize = 6;
/// What it costs to say that the video was cut here.
const CUT: f32 = 2.5;
/// Below this it is another recording.
const ALIKE: f32 = 0.3;

type Step = [f32; BANDS];

/// `None` when they do not sound like the same recording.
pub fn align(song: &[i16], video: &[i16]) -> Option<Vec<Part>> {
    let (song, video) = (onsets(song), onsets(video));
    let (a, b) = (thin(&song), thin(&video));
    if a.len() < PIECE || b.len() < PIECE {
        return None;
    }
    let starts: Vec<usize> = (0..=(a.len() - PIECE) / EVERY).map(|i| i * EVERY).collect();
    let power = lengths(&b, PIECE);
    let guesses: Vec<Vec<(i64, f32)>> =
        starts.iter().map(|&s| places(&a[s..s + PIECE], &b, &power, s)).collect();
    let way = likeliest(&guesses)?;
    let score = way.iter().map(|w| w.1).sum::<f32>() / way.len() as f32;
    let sure = way.iter().filter(|w| w.1 > ALIKE).count();
    if score < ALIKE || sure * 2 < way.len() {
        return None;
    }

    // Pieces in a row with the same distance are one part.
    let mut runs: Vec<(usize, usize, i64)> = Vec::new();
    for (i, w) in way.iter().enumerate() {
        match runs.last_mut() {
            Some(r) if (r.2 - w.0).abs() <= 1 => r.1 = i,
            _ => runs.push((i, i, w.0)),
        }
    }
    // A cut that only one doubtful piece speaks for is none.
    if runs.len() > 1 {
        runs.retain(|r| r.1 > r.0 || way[r.0].1 > 0.5);
    }
    let step = HOP as f64 / RATE as f64;
    let mut out: Vec<Part> = Vec::new();
    let mut from = 0;
    for (i, r) in runs.iter().enumerate() {
        let to = runs.get(i + 1).map_or(a.len(), |n| {
            split(&a, &b, (r.2, n.2), (starts[r.1], (starts[n.0] + PIECE).min(a.len())))
        });
        if to <= from {
            continue;
        }
        let fine = (from * COARSE, (to * COARSE).min(song.len()));
        let off = exact(&song, &video, fine, r.2 * COARSE as i64) * step;
        let start = from as f64 * COARSE as f64 * step;
        out.push((start, start + off, (to - from) as f64 * COARSE as f64 * step));
        from = to;
    }
    // A flash at the very beginning or end is a slip, not a scene.
    while out.len() > 1 && out[0].2 < 1.0 {
        let gone = out.remove(0);
        let back = out[0].0 - gone.0;
        out[0] = (gone.0, out[0].1 - back, out[0].2 + back);
    }
    while out.len() > 1 && out[out.len() - 1].2 < 1.0 {
        let gone = out.pop().map_or(0.0, |p| p.2);
        if let Some(last) = out.last_mut() {
            last.2 += gone;
        }
    }
    (!out.is_empty()).then_some(out)
}

/// How much louder each band gets, every 10 ms, evened out so that quiet parts count as well.
fn onsets(pcm: &[i16]) -> Vec<Step> {
    const EDGES: [usize; BANDS + 1] = [2, 4, 7, 11, 17, 26, 40, 64, 112];
    let shape: Vec<f32> = (0..WINDOW)
        .map(|i| 0.5 - 0.5 * (i as f32 / WINDOW as f32 * std::f32::consts::TAU).cos())
        .collect();
    let n = pcm.len().saturating_sub(WINDOW) / HOP;
    let mut before = [0.0; BANDS];
    let mut all: Vec<Step> = Vec::with_capacity(n);
    let (mut re, mut im) = ([0.0f32; WINDOW], [0.0f32; WINDOW]);
    for i in 0..n {
        for k in 0..WINDOW {
            re[k] = pcm[i * HOP + k] as f32 / 32768.0 * shape[k];
            im[k] = 0.0;
        }
        fft(&mut re, &mut im);
        let mut now = [0.0; BANDS];
        for (b, e) in EDGES.windows(2).enumerate() {
            let sum: f32 = (e[0]..e[1]).map(|k| re[k] * re[k] + im[k] * im[k]).sum();
            now[b] = (sum + 1e-4).ln();
        }
        let up = std::array::from_fn(|b| if i == 0 { 0.0 } else { (now[b] - before[b]).max(0.0) });
        before = now;
        all.push(up);
    }
    // Against the average of the second around it.
    let half = 50;
    let mut out = all.clone();
    for b in 0..BANDS {
        let mut sums = vec![0.0f64; n + 1];
        for i in 0..n {
            sums[i + 1] = sums[i] + all[i][b] as f64;
        }
        for (i, o) in out.iter_mut().enumerate() {
            let (from, to) = (i.saturating_sub(half), (i + half).min(n));
            let mean = ((sums[to] - sums[from]) / (to - from).max(1) as f64) as f32;
            o[b] = (all[i][b] - mean) / (mean + 0.05);
        }
    }
    out
}

fn thin(all: &[Step]) -> Vec<Step> {
    let one = |c: &[Step]| std::array::from_fn(|b| c.iter().map(|s| s[b]).sum::<f32>());
    all.chunks_exact(COARSE).map(one).collect()
}
fn dot(a: &[Step], b: &[Step]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (0..BANDS).map(|i| x[i] * y[i]).sum::<f32>()).sum()
}
/// How strong every stretch of `n` steps is.
fn lengths(all: &[Step], n: usize) -> Vec<f32> {
    let mut sums = vec![0.0f64; all.len() + 1];
    for (i, s) in all.iter().enumerate() {
        sums[i + 1] = sums[i] + s.iter().map(|x| (x * x) as f64).sum::<f64>();
    }
    (0..=all.len() - n).map(|i| ((sums[i + n] - sums[i]) as f32).max(0.0).sqrt()).collect()
}

/// The places of `b` that sound most like `piece`, as distances from where it is in the song.
fn places(piece: &[Step], b: &[Step], power: &[f32], start: usize) -> Vec<(i64, f32)> {
    let own = dot(piece, piece).sqrt();
    let floor = power.iter().sum::<f32>() / power.len() as f32 * 0.2;
    let score: Vec<f32> = power
        .iter()
        .enumerate()
        .map(|(i, p)| dot(piece, &b[i..i + PIECE]) / (own * p.max(floor)).max(1e-6))
        .collect();
    let mut tops: Vec<(i64, f32)> = (0..score.len())
        .filter(|&i| i == 0 || score[i] >= score[i - 1])
        .filter(|&i| i + 1 == score.len() || score[i] > score[i + 1])
        .map(|i| (i as i64 - start as i64, score[i]))
        .collect();
    tops.sort_by(|a, b| b.1.total_cmp(&a.1));
    tops.truncate(GUESSES);
    tops
}

/// One place for every piece, so that they fit well and the video has few cuts.
fn likeliest(all: &[Vec<(i64, f32)>]) -> Option<Vec<(i64, f32)>> {
    let mut best: Vec<Vec<(f32, usize)>> = Vec::new();
    for (i, now) in all.iter().enumerate() {
        if now.is_empty() {
            return None;
        }
        let row = now.iter().map(|g| {
            if i == 0 {
                return (g.1, 0);
            }
            let from =
                all[i - 1].iter().zip(&best[i - 1]).enumerate().map(|(k, (was, b))| {
                    (b.0 - if (was.0 - g.0).abs() <= 1 { 0.0 } else { CUT }, k)
                });
            let top = from.max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((0.0, 0));
            (top.0 + g.1, top.1)
        });
        best.push(row.collect());
    }
    let last = best.last()?;
    let mut k = (0..last.len()).max_by(|a, b| last[*a].0.total_cmp(&last[*b].0))?;
    let mut out = Vec::new();
    for i in (0..all.len()).rev() {
        out.push(all[i][k]);
        k = best[i][k].1;
    }
    out.reverse();
    Some(out)
}

/// Where between `from` and `to` the video jumps from one distance to the other.
fn split(a: &[Step], b: &[Step], (was, is): (i64, i64), (from, to): (usize, usize)) -> usize {
    let fits = |i: usize, off: i64| {
        let j = i as i64 + off;
        let other = usize::try_from(j).ok().and_then(|j| b.get(j));
        other.map_or(-1.0, |o| dot(std::slice::from_ref(&a[i]), std::slice::from_ref(o)))
    };
    let mut sum: f32 = (from..to).map(|i| fits(i, is)).sum();
    let mut best = (sum, from);
    for i in from..to {
        sum += fits(i, was) - fits(i, is);
        if sum > best.0 {
            best = (sum, i + 1);
        }
    }
    best.1
}

/// The distance in fine steps, more exact than one of them.
fn exact(a: &[Step], b: &[Step], (from, to): (usize, usize), near: i64) -> f64 {
    let fits = |off: i64| -> f32 {
        let lo = from.max(usize::try_from(-off).unwrap_or(0));
        let hi = to.min(usize::try_from(b.len() as i64 - off).unwrap_or(0));
        if lo >= hi {
            return 0.0;
        }
        let at = |i: usize| (i as i64 + off) as usize;
        dot(&a[lo..hi], &b[at(lo)..at(hi)])
    };
    let reach = COARSE as i64 * 2;
    let all: Vec<f32> = (near - reach..=near + reach).map(fits).collect();
    let k = (0..all.len()).max_by(|x, y| all[*x].total_cmp(&all[*y])).unwrap_or(reach as usize);
    let mut at = (near - reach) as f64 + k as f64;
    if k > 0 && k + 1 < all.len() {
        let (l, m, r) = (all[k - 1] as f64, all[k] as f64, all[k + 1] as f64);
        let bend = l - 2.0 * m + r;
        if bend < 0.0 {
            at += (0.5 * (l - r) / bend).clamp(-0.5, 0.5);
        }
    }
    at
}

fn fft(re: &mut [f32; WINDOW], im: &mut [f32; WINDOW]) {
    let bits = WINDOW.trailing_zeros();
    for i in 0..WINDOW {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if j > i {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= WINDOW {
        let turn = -std::f32::consts::TAU / len as f32;
        for k in 0..len / 2 {
            let (s, c) = (turn * k as f32).sin_cos();
            for i in (k..WINDOW).step_by(len) {
                let j = i + len / 2;
                let (x, y) = (re[j] * c - im[j] * s, re[j] * s + im[j] * c);
                (re[j], im[j]) = (re[i] - x, im[i] - y);
                (re[i], im[i]) = (re[i] + x, im[i] + y);
            }
        }
        len *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Notes at random moments, the same for the same seed.
    fn tune(seed: u32, secs: usize) -> Vec<i16> {
        let mut n = seed;
        let mut next = || {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (n >> 16) as f32 / 65536.0
        };
        let mut out = vec![0.0f32; secs * RATE];
        let mut at = 0;
        while at < out.len() {
            let (pitch, loud) = (120.0 + next() * 1800.0, 0.2 + next() * 0.5);
            for (i, s) in out[at..].iter_mut().take(RATE / 2).enumerate() {
                let t = i as f32 / RATE as f32;
                *s += loud * (-t * 9.0).exp() * (t * pitch * std::f32::consts::TAU).sin();
            }
            at += (RATE as f32 * (0.09 + next() * 0.4)) as usize;
        }
        out.into_iter().map(|s| (s * 9000.0) as i16).collect()
    }
    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 0.012
    }

    #[test]
    fn a_video_that_begins_later() {
        let song = tune(7, 60);
        let mut video = tune(99, 13);
        video.truncate(12 * RATE + 2777);
        video.extend(song.iter().map(|s| s / 3));
        let parts = align(&song, &video).unwrap();
        assert_eq!(parts.len(), 1, "{parts:?}");
        assert!(near(parts[0].1 - parts[0].0, 12.0 + 2777.0 / RATE as f64), "{parts:?}");
    }

    #[test]
    fn a_video_with_a_scene_in_the_middle() {
        let song = tune(3, 80);
        let mut video = song[..41 * RATE].to_vec();
        video.extend(tune(55, 9));
        video.extend(&song[41 * RATE..]);
        let parts = align(&song, &video).unwrap();
        assert_eq!(parts.len(), 2, "{parts:?}");
        assert!(near(parts[0].1, 0.0) && near(parts[1].1 - parts[1].0, 9.0), "{parts:?}");
        assert!((parts[1].0 - 41.0).abs() < 0.3, "{parts:?}");
    }

    #[test]
    fn another_song_is_not_forced_to_fit() {
        assert_eq!(align(&tune(1, 60), &tune(2, 70)), None);
        assert_eq!(align(&tune(1, 60), &[]), None);
    }
}
