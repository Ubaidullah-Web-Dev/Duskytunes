//! The music video of the playing song. Sound always comes from the song itself; this only finds a
//! picture for it and says which moment of the one belongs to which of the other.

use crate::state::AppState;
use parking_lot::Mutex;
use serde::Serialize;
use std::collections::VecDeque;

/// A stretch both have: where it starts in the song, where in the video, and how long it is, in
/// seconds.
pub type Part = (f64, f64, f64);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Film {
    pub video_id: String,
    pub url: String,
    pub user_agent: Option<String>,
    /// Empty where the times are the same.
    pub parts: Vec<Part>,
    /// How long the video is, where that is known.
    pub secs: Option<f64>,
    /// The times are only presumed to be the same: the lengths differ and nobody said how.
    pub loose: bool,
}

#[derive(Debug, Clone)]
pub struct Wanted {
    pub video_id: String,
    pub title: String,
    pub artists: String,
    pub duration: Option<f64>,
    /// How many pixels high at most.
    pub height: i32,
}

/// A film that is known to exist, before anybody asked for its address.
#[derive(Debug, Clone, PartialEq)]
struct Known {
    video_id: String,
    parts: Vec<Part>,
    secs: Option<f64>,
    loose: bool,
}
/// The last few answers: a song is asked about when it begins, and again when its film is wanted.
static ASKED: Mutex<VecDeque<(String, Option<Known>)>> = Mutex::new(VecDeque::new());

/// Whether there is a film to `w`.
pub async fn exists(state: &AppState, w: &Wanted) -> bool {
    known(state, w).await.is_some()
}

/// The film to `w`, or nothing where there is none.
pub async fn find(state: &AppState, w: &Wanted) -> Option<Film> {
    let k = known(state, w).await?;
    let (url, user_agent) = state.orchestrator.picture(&k.video_id, w.height).await?;
    let Known { video_id, parts, secs, loose } = k;
    Some(Film { video_id, url, user_agent, parts, secs, loose })
}

async fn known(state: &AppState, w: &Wanted) -> Option<Known> {
    if let Some((_, k)) = ASKED.lock().iter().find(|(id, _)| *id == w.video_id) {
        return k.clone();
    }
    // An error is no answer: only what was looked up is kept.
    let k = look(state, w).await.ok()?;
    let mut asked = ASKED.lock();
    asked.push_front((w.video_id.clone(), k.clone()));
    asked.truncate(40);
    k
}

async fn look(state: &AppState, w: &Wanted) -> Result<Option<Known>, innertube::Error> {
    let id = &w.video_id;
    // Songs of other services, files and stations have ids of their own.
    let youtube = id.len() == 11 && !id.contains(':');
    let Some(client) = state.clients.get(innertube::METADATA_CLIENT) else { return Ok(None) };
    if youtube {
        let own = match state.db.get_stream(id, 0).and_then(|s| s.is_video) {
            Some(known) => Some(known),
            None => state.orchestrator.is_video(id).await,
        };
        if own == Some(true) {
            let video_id = id.clone();
            return Ok(Some(Known { video_id, parts: Vec::new(), secs: None, loose: false }));
        }
    }
    let artist = w.artists.split([',', '&', '\u{2022}']).next().unwrap_or_default().trim();
    let title = w.title.split(['(', '[']).next().unwrap_or_default().trim();
    let title = if title.is_empty() { w.title.as_str() } else { title };
    let found = state.it.search_videos(client, &format!("{artist} {title}")).await?;
    let rows = found.iter().take(12).map(|i| Row {
        title: &i.title,
        artists: &i.artists,
        secs: i.duration.as_deref().and_then(crate::lyrics::duration_str_secs),
    });
    let Some(best) = pick(rows, title, artist, w.duration) else { return Ok(None) };
    let (row, video_id) = (&found[best], found[best].video_id.clone());
    let theirs = row.duration.as_deref().and_then(crate::lyrics::duration_str_secs);
    let same = matches!((w.duration, theirs), (Some(a), Some(b)) if (a - b).abs() <= 3.0);
    let mut parts = Vec::new();
    if !same && state.db.get_setting("sponsorblock").as_deref() == Some("true") {
        if let (Ok(skip), Some(all)) = (crate::sponsorblock::parts(&video_id).await, theirs) {
            parts = music_only(&skip, all);
        }
    }
    let loose = !same && parts.is_empty();
    Ok(Some(Known { video_id, parts, secs: theirs, loose }))
}

struct Row<'a> {
    title: &'a str,
    artists: &'a str,
    secs: Option<f64>,
}

/// The row that is a video of this very song: its title says so, somebody known made it, and the
/// nearer its length the better.
fn pick<'a>(
    rows: impl Iterator<Item = Row<'a>>,
    title: &str,
    artist: &str,
    secs: Option<f64>,
) -> Option<usize> {
    let bare = |s: &str| -> String {
        s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
    };
    let (title, artist) = (bare(title), bare(artist));
    let mut best: Option<(f64, usize)> = None;
    for (i, r) in rows.enumerate() {
        let (t, a) = (bare(r.title), bare(r.artists));
        if title.is_empty() || !t.contains(&title) {
            continue;
        }
        if !artist.is_empty() && !a.contains(&artist) && !t.contains(&artist) {
            continue;
        }
        let low = r.title.to_lowercase();
        let mut cost = i as f64;
        for (word, by) in [
            ("live", 25.0),
            ("cover", 40.0),
            ("reaction", 60.0),
            ("karaoke", 60.0),
            ("lyric", 9.0),
            ("audio", 14.0),
            ("visualizer", 6.0),
            ("slowed", 40.0),
            ("sped up", 40.0),
            ("official", -8.0),
        ] {
            if low.contains(word) {
                cost += by;
            }
        }
        if let (Some(ours), Some(theirs)) = (secs, r.secs) {
            let off = (ours - theirs).abs();
            // An hour's loop of it is no video of it.
            if off > 240.0 {
                continue;
            }
            cost += if off <= 3.0 { -14.0 } else { (off / 6.0).min(20.0) };
        }
        if best.is_none_or(|(c, _)| cost < c) {
            best = Some((cost, i));
        }
    }
    best.map(|b| b.1)
}

/// What is left of a video `all` seconds long without the parts that are not music, as the song
/// plays it: one after the other.
fn music_only(skip: &[(f64, f64)], all: f64) -> Vec<Part> {
    let (mut song, mut at, mut out) = (0.0, 0.0, Vec::new());
    for (from, to) in skip.iter().copied().chain([(all, all)]) {
        if from - at > 0.5 {
            out.push((song, at, from - at));
            song += from - at;
        }
        at = at.max(to);
    }
    if skip.is_empty() {
        out.clear();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_video_of_the_song_and_not_of_another() {
        let rows = [
            Row { title: "Somebody Else", artists: "X", secs: Some(200.0) },
            Row { title: "My Song (Live at Home)", artists: "Band", secs: Some(200.0) },
            Row {
                title: "Band - My Song (Official Video)",
                artists: "BandVEVO",
                secs: Some(231.0),
            },
            Row { title: "My Song", artists: "Somebody covering", secs: Some(200.0) },
        ];
        assert_eq!(pick(rows.into_iter(), "My Song", "Band", Some(200.0)), Some(2));
        let loops = [Row { title: "My Song 1 hour", artists: "Band", secs: Some(3600.0) }];
        assert_eq!(pick(loops.into_iter(), "My Song", "Band", Some(200.0)), None);
    }

    #[test]
    fn the_talking_is_left_out() {
        let parts = music_only(&[(0.0, 20.0), (100.0, 110.0)], 210.0);
        assert_eq!(parts, [(0.0, 20.0, 80.0), (80.0, 110.0, 100.0)]);
        assert!(music_only(&[], 210.0).is_empty());
    }
}
