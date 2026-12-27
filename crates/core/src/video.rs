//! Finds the music video of the playing song and works out which moment of the video matches which
//! moment of the song. The sound always comes from the song.

use crate::state::AppState;
use parking_lot::Mutex;
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::Arc;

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
    /// The lengths differ and nobody told us how the times match, so this is a guess.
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

/// A video we know exists, before its address was needed.
#[derive(Debug, Clone, PartialEq)]
struct Known {
    video_id: String,
    parts: Vec<Part>,
    secs: Option<f64>,
    loose: bool,
}
/// Recent answers. Each song is looked up when it starts, and again when its video is wanted.
static ASKED: Mutex<VecDeque<(String, Option<Known>)>> = Mutex::new(VecDeque::new());

/// Whether `w` has a video.
pub async fn exists(state: &AppState, w: &Wanted) -> bool {
    known(state, w).await.is_some()
}

/// The video for `w`, if there is one.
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
    // Do not remember errors, only real answers.
    let k = look(state, w).await.ok()?;
    let mut asked = ASKED.lock();
    asked.push_front((w.video_id.clone(), k.clone()));
    asked.truncate(40);
    k
}

/// The answers for songs whose sound was compared with their video's, kept over restarts.
const TIMES: &str = "video_times";
/// The sound of this much is enough, and more than any song has.
const LONGEST: u64 = 20 * 60 * 2 * crate::align::RATE as u64;

/// Listens to the song and its video to find out how their times match. `None` where that is known
/// without listening, and where they are not the same recording. Takes as long as two small
/// downloads, once for every song.
pub async fn times(state: &Arc<AppState>, w: &Wanted) -> Option<Vec<Part>> {
    static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let film = known(state, w).await?.video_id;
    if film == w.video_id {
        return None;
    }
    let _one = ONE.lock().await;
    let read = || -> serde_json::Map<String, serde_json::Value> {
        let all = state.db.get_setting(TIMES);
        all.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    };
    if let Some(a) = read().get(&w.video_id).filter(|a| a["video"] == film) {
        return serde_json::from_value(a["parts"].clone())
            .ok()
            .filter(|p: &Vec<Part>| !p.is_empty());
    }
    let small = innertube::AudioQuality::Low;
    let youtube = w.video_id.len() == 11 && !w.video_id.contains(':');
    let mut song = state.resolve(&w.video_id, false).await.ok()?;
    if youtube && song.stream_url.starts_with("http") {
        song = state.resolve_youtube(&w.video_id, false, small).await.unwrap_or(song);
    }
    // Raw sound from a pipe can only be read once, and the player does that.
    if !song.mpv_options.is_empty() {
        return None;
    }
    let video = state.resolve_youtube(&film, false, small).await.ok()?;
    let (song, video) = tokio::join!(sound(&song), sound(&video));
    let (song, video) = (song?, video?);
    let parts = tokio::task::spawn_blocking(move || crate::align::align(&song, &video));
    let parts = parts.await.ok()?;
    let mut all = read();
    if all.len() >= 400 {
        all.clear();
    }
    let answer = serde_json::json!({ "video": film, "parts": parts.clone().unwrap_or_default() });
    all.insert(w.video_id.clone(), answer);
    state.db.set_setting(TIMES, &serde_json::Value::Object(all).to_string());
    parts
}

/// All the sound of a stream, decoded by a second copy of this program.
async fn sound(data: &crate::orchestrator::PlaybackData) -> Option<Vec<i16>> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let one = |s: &str| s.replace(['\n', '\r'], "");
    let agent = data.headers.get("User-Agent").map(|a| one(a)).unwrap_or_default();
    let mut child = tokio::process::Command::new(std::env::current_exe().ok()?)
        .args(["listen", &crate::align::RATE.to_string()])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .ok()?;
    let mut to = child.stdin.take()?;
    to.write_all(format!("{agent}\n{}\n", one(&data.stream_url)).as_bytes()).await.ok()?;
    drop(to);
    let mut bytes = Vec::new();
    let mut out = child.stdout.take()?.take(LONGEST);
    let all =
        tokio::time::timeout(std::time::Duration::from_secs(180), out.read_to_end(&mut bytes));
    all.await.ok()?.ok()?;
    drop(out);
    // Half a song would be compared wrongly.
    let whole = (bytes.len() as u64) < LONGEST && child.wait().await.ok()?.success();
    whole.then(|| bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect())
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
    let title = short(&w.title);
    let found = state.it.search_videos(client, &format!("{artist} {title}")).await?;
    let rows = found.iter().take(12).map(|i| Row {
        title: &i.title,
        artists: &i.artists,
        secs: i.duration.as_deref().and_then(crate::lyrics::duration_str_secs),
    });
    let best = pick(rows, &w.title, artist, w.duration);
    for (i, f) in found.iter().take(12).enumerate() {
        let taken = best == Some(i);
        tracing::debug!(taken, title = %f.title, by = %f.artists, long = ?f.duration, "video");
    }
    let Some(best) = best else { return Ok(None) };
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

/// Words in the name of a video that say what it is, and how much they speak against it. Words
/// the song has in its own name do not count.
const SIGNS: [(&[&str], f64); 6] = [
    // Another recording, or no music video at all.
    (
        &[
            "instrumental",
            "karaoke",
            "cover",
            "covers",
            "reaction",
            "reacts",
            "slowed",
            "sped",
            "nightcore",
            "8d",
            "remix",
            "reverb",
            "boosted",
            "tutorial",
            "lesson",
            "chords",
            "tabs",
            "parody",
            "teaser",
            "trailer",
            "making",
            "behind",
            "interview",
            "hour",
            "hours",
            "loop",
            "fanmade",
        ],
        90.0,
    ),
    (&["live", "acoustic", "session", "sessions", "rehearsal", "unplugged", "demo"], 60.0),
    (&["audio"], 18.0),
    (&["lyric", "lyrics"], 12.0),
    (&["visualizer", "visualiser"], 6.0),
    (&["official"], -8.0),
];
/// Rather no video than one that costs more than this.
const MOST: f64 = 48.0;

/// Picks the search result that is really this song's video: the title matches, it is best from
/// the artist's own channel, and the length is close. `title` is the song's whole name.
fn pick<'a>(
    rows: impl Iterator<Item = Row<'a>>,
    title: &str,
    artist: &str,
    secs: Option<f64>,
) -> Option<usize> {
    let bare = |s: &str| -> String {
        s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
    };
    let words = |s: &str| -> Vec<String> {
        let low = s.to_lowercase();
        low.split(|c: char| !c.is_alphanumeric()).map(str::to_owned).collect()
    };
    let own_words = words(title);
    let (title, artist) = (bare(short(title)), bare(artist));
    let mut best: Option<(f64, usize)> = None;
    for (i, r) in rows.enumerate() {
        let (t, a) = (bare(r.title), bare(r.artists));
        if title.is_empty() || !t.contains(&title) {
            continue;
        }
        let mut cost = i as f64;
        if !artist.is_empty() && !a.contains(&artist) {
            if !t.contains(&artist) {
                continue;
            }
            // Somebody else has uploaded it.
            cost += 24.0;
        }
        let theirs = words(r.title);
        for (signs, by) in SIGNS {
            if signs
                .iter()
                .any(|w| theirs.iter().any(|t| t == w) && !own_words.iter().any(|o| o == w))
            {
                cost += by;
            }
        }
        if let (Some(ours), Some(theirs)) = (secs, r.secs) {
            let off = (ours - theirs).abs();
            // An hour-long loop is not the music video.
            if off > 240.0 {
                continue;
            }
            cost += if off <= 3.0 { -14.0 } else { (off / 6.0).min(20.0) };
        }
        if cost < MOST && best.is_none_or(|(c, _)| cost < c) {
            best = Some((cost, i));
        }
    }
    best.map(|b| b.1)
}
/// The name of a song without what stands in brackets.
fn short(title: &str) -> &str {
    let t = title.split(['(', '[']).next().unwrap_or_default().trim();
    if t.is_empty() {
        title
    } else {
        t
    }
}

/// The parts of a video that are music, one after the other, the way the song plays them. `all` is
/// its length in seconds.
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
        let fans = [
            Row { title: "Band - My Song (Instrumental)", artists: "Fan", secs: Some(200.0) },
            Row { title: "My Song (Live)", artists: "Band", secs: Some(201.0) },
            Row { title: "Band - My Song (Official Video)", artists: "Band", secs: Some(266.0) },
        ];
        assert_eq!(pick(fans.into_iter(), "My Song", "Band", Some(200.0)), Some(2));
        let only = [Row { title: "Band - My Song (Karaoke)", artists: "Fan", secs: Some(200.0) }];
        assert_eq!(pick(only.into_iter(), "My Song", "Band", Some(200.0)), None);
        let live = [Row { title: "My Song (Live)", artists: "Band", secs: Some(200.0) }];
        assert_eq!(pick(live.into_iter(), "My Song (Live)", "Band", Some(200.0)), Some(0));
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
