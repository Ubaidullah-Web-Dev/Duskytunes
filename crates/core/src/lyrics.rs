//! Lyrics fetching.
//!
//! 1. LyricsPlus, Boidu and Unison (word by word) and LRCLIB are asked together, and the timing most
//!    of them agree on wins (`sources.rs`). The first three are behind the `lyrics_boidu` setting,
//!    because they see every song played.
//! 2. YouTube Music's own timed lyrics.
//! 3. Netease, QQ and Kugou, matched on length (`best_by_duration`).
//! 4. Words without times: LRCLIB, YouTube Music, lyrics.ovh.
//!
//! Results are cached in SQLite (`lyrics_cache`): hits forever, "no lyrics" verdicts for 24h.
//! A run where every provider merely *errored* (offline) caches nothing, so lyrics come back
//! when the network does. Everything is best-effort — a lyrics failure is never a user error.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::state::AppState;

mod sources;

/// Goes up when lyrics are matched better than before, so what was kept is looked up again.
const REVISION: &str = "3";

/// How long a cached "no lyrics found" verdict suppresses refetching.
const MISS_TTL_SECS: i64 = 24 * 3600;

const LRCLIB_ROOT: &str = "https://lrclib.net/api";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricWord {
    pub text: String,
    pub start_ms: u64,
    pub end_ms: u64,
}

/// One display line. `time_ms` present ⇔ the line is synced (a plain-lyrics response has none).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricLine {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_time_ms: Option<u64>,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub words: Option<Vec<LyricWord>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translation: Option<String>,
    /// Latin reading of `text` (`romanize.rs`). Only filled on the way to a client, never cached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub romanized: Option<String>,
}

impl LyricLine {
    pub fn simple(time_ms: Option<u64>, text: String) -> Self {
        Self { time_ms, end_time_ms: None, text, words: None, translation: None, romanized: None }
    }
}

/// What the UI gets (and what `lyrics_cache` stores as JSON).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lyrics {
    /// Attribution shown in the panel footer ("LRCLIB", "Musixmatch", …).
    pub source: String,
    pub synced: bool,
    #[serde(default)]
    pub instrumental: bool,
    pub lines: Vec<LyricLine>,
    /// Where the timing comes from, if it is not from this exact recording.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timing: Option<Timing>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Timing {
    /// Taken from another recording and stretched to this one's length.
    Borrowed,
    /// We looked, but found none.
    Unknown,
}

#[derive(Clone)]
pub struct LyricsRequest {
    pub video_id: String,
    pub title: String,
    pub artists: String,
    pub album: Option<String>,
    /// Track length in seconds (mpv's), tightens LRCLIB matching. `None`/0 when unknown yet.
    pub duration: Option<f64>,
    /// The one source the listener chose, or "auto" to look everything up again.
    pub source: Option<String>,
}

/// `DUSKYTUNES_LYRICS_ONLY=<boidu|netease|qq|kugou>` pins the chain to that one provider and bypasses
/// the cache both ways. The last three sit below Boidu, LRCLIB and YouTube Music, so on a normal
/// catalogue nothing ever reaches them and they cannot be exercised by just playing tracks.
///
/// Unset (the default) leaves the chain exactly as it ships. Testing aid, not a user setting.
fn forced_provider() -> Option<String> {
    std::env::var("DUSKYTUNES_LYRICS_ONLY").ok().filter(|s| !s.is_empty())
}

/// True for credit lines (writer, producer). Some sources time them like lyrics.
fn is_credit(line: &str) -> bool {
    const ROLES: [&str; 25] = [
        "作词",
        "作詞",
        "作曲",
        "编曲",
        "編曲",
        "制作人",
        "製作人",
        "制作",
        "监制",
        "監製",
        "混音",
        "母带",
        "母帶",
        "录音",
        "錄音",
        "和声",
        "和聲",
        "吉他",
        "贝斯",
        "鼓手",
        "出品",
        "发行",
        "發行",
        "词",
        "曲",
    ];
    // QQ Music lists the writers as one long word: `Abel"TheWeeknd"Tesfaye/MaxMartin/OscarHolter`.
    if line.matches('/').count() >= 2 && !line.contains(" /") && !line.contains("/ ") {
        let names = line.split('/').filter(|n| n.chars().next().is_some_and(char::is_uppercase));
        return names.count() == line.split('/').count();
    }
    let Some((role, _)) = line.split_once([':', '\u{ff1a}']) else { return false };
    let role = role.trim();
    role.chars().count() <= 10 && ROLES.iter().any(|r| role.starts_with(r))
}

/// Cache-through entry point for the `get_lyrics` command.
pub async fn get_lyrics(state: &AppState, req: LyricsRequest) -> Option<Lyrics> {
    let mut lyrics = known_or_fetched(state, req).await?;
    lyrics.lines.retain(|l| !is_credit(&l.text));
    (lyrics.instrumental || !lyrics.lines.is_empty()).then_some(lyrics)
}

async fn known_or_fetched(state: &AppState, req: LyricsRequest) -> Option<Lyrics> {
    // Local companions/tags take precedence over remote cache entries, including cached misses.
    let file = crate::local::song_path(&req.video_id).map(std::path::PathBuf::from);
    // A saved song has its lyrics inside. Online there may be better ones.
    let file = file.or_else(|| state.saved.path(&req.video_id).filter(|_| !state.online()));
    if let Some(path) = file {
        if let Ok(Some(lyrics)) = tokio::task::spawn_blocking(move || local_lyrics(&path)).await {
            return Some(lyrics);
        }
    }
    let now = now_secs();
    let video_id = req.video_id.clone();
    let auto = req.source.as_deref() == Some("auto");
    let picked = req.source.clone().filter(|_| !auto);
    if let Some(only) = &picked {
        let found = pinned(state, &req, only).await;
        if let Some(json) = found.as_ref().and_then(|l| serde_json::to_string(l).ok()) {
            state.db.put_lyrics(&video_id, Some(&json), now);
        }
        return found;
    }
    if state.db.get_setting("lyrics_revision").as_deref() != Some(REVISION) {
        state.db.clear_lyrics_cache();
        state.db.set_setting("lyrics_revision", REVISION);
    }
    let forced = forced_provider();
    if forced.is_none() && !auto {
        if let Some(cached) = state.db.get_lyrics(&video_id, now, MISS_TTL_SECS) {
            let mut lyrics: Lyrics = cached.and_then(|json| serde_json::from_str(&json).ok())?;
            if borrow_times(&mut lyrics, &req).await {
                if let Ok(json) = serde_json::to_string(&lyrics) {
                    state.db.put_lyrics(&video_id, Some(&json), now);
                }
            }
            return Some(lyrics);
        }
    }
    // Only the lines are timed, so ask one more source for word timing.
    let mut wish = req;
    let (mut lyrics, cacheable) = fetch(state, &mut wish).await;
    if forced.is_none() && state.db.get_setting("lyrics_boidu").as_deref() != Some("false") {
        if let Some(l) = lyrics.as_mut().filter(|l| l.synced && !l.instrumental && !has_words(l)) {
            if let Ok(Some(sung)) =
                tokio::time::timeout(Duration::from_secs(9), kugou_words(&wish)).await
            {
                let n = lend_words(&mut l.lines, &sung);
                tracing::debug!(lines = l.lines.len(), timed = n, "lyrics: word times from Kugou");
            }
        }
    }
    if let Some(l) = lyrics.as_mut().filter(|_| forced.is_none()) {
        borrow_times(l, &wish).await;
    }
    if cacheable && forced.is_none() {
        let json = lyrics.as_ref().and_then(|l| serde_json::to_string(l).ok());
        state.db.put_lyrics(&video_id, json.as_deref(), now);
    }
    lyrics
}

/// Read downloaded companions before querying providers. No network is needed for local lyrics.
fn local_lyrics(audio: &std::path::Path) -> Option<Lyrics> {
    use lofty::file::TaggedFileExt;
    use lofty::tag::ItemKey;
    use std::io::Read;

    fn companion(path: &std::path::Path) -> Option<String> {
        const LIMIT: u64 = 512 * 1024;
        let metadata = std::fs::symlink_metadata(path).ok()?;
        if !metadata.is_file() || metadata.len() > LIMIT {
            return None;
        }
        let mut text = String::new();
        std::fs::File::open(path).ok()?.take(LIMIT + 1).read_to_string(&mut text).ok()?;
        (text.len() as u64 <= LIMIT).then_some(text)
    }

    if let Some(text) = companion(&audio.with_extension("lrc")) {
        if let Some(lyrics) = from_parsed("Local LRC", parse_lrc(&text)) {
            return Some(lyrics);
        }
    }
    if let Ok(tagged) = lofty::probe::Probe::open(audio).and_then(|probe| probe.read()) {
        for tag in tagged.tags() {
            let Some(text) = tag.get_string(&ItemKey::Lyrics) else { continue };
            let found = from_parsed("Embedded lyrics", parse_lrc(text))
                .or_else(|| plain_from_text(Some(text), "Embedded lyrics"));
            if found.is_some() {
                return found;
            }
        }
    }
    companion(&audio.with_extension("txt"))
        .and_then(|text| plain_from_text(Some(&text), "Local lyrics"))
}

/// Run the provider chain. Second value: cache the outcome — true only when the track's duration
/// was known (LRCLIB matching is loose without it and lands on wrong *cuts* of the song, lyrics
/// seconds off the audio) AND some provider answered definitively (found / not-found) rather
/// than merely erroring (offline must not poison the cache with a 24h "no lyrics").
async fn fetch(state: &AppState, req: &mut LyricsRequest) -> (Option<Lyrics>, bool) {
    let mut definitive = false;

    // 0. `next()` up front: it carries the lyrics browseId AND — via its seed item — the exact
    //    length of the cut this videoId plays. The queue item often has no duration (card plays;
    //    stream-cache replays skip /player entirely), and duration is what keeps LRCLIB from
    //    matching a differently-timed cut, so resolve it here where it's always available.
    //    A local file has no videoId to ask about — its duration came off the file itself, and
    //    YouTube has no lyrics browseId for it. Skip straight to LRCLIB (title + artist), which is
    //    the only provider that can answer for it anyway.
    let next = if crate::local::is_local_song(&req.video_id) {
        None
    } else {
        match state
            .it
            .next(state.clients.get(innertube::METADATA_CLIENT).unwrap(), Some(&req.video_id), None)
            .await
        {
            Ok(n) => Some(n),
            Err(e) => {
                tracing::debug!(error = %e, "lyrics: next() failed");
                None
            }
        }
    };
    let browse_id = next.as_ref().and_then(|n| n.lyrics_browse_id.clone());
    if req.duration.is_none() {
        req.duration = next.as_ref().and_then(|n| {
            let item = n.items.iter().find(|i| i.video_id == req.video_id)?;
            duration_str_secs(item.duration.as_deref()?)
        });
    }
    let req = &*req;

    // Pinned to one provider: run it alone and report whatever it says, hit or miss.
    if let Some(only) = forced_provider() {
        return (pinned(state, req, &only).await, false);
    }

    // 1. The sources that time words, checked against every copy on LRCLIB.
    let words = state.db.get_setting("lyrics_boidu").as_deref() != Some("false");
    let official = async {
        let (Some(bid), Some(client)) =
            (&browse_id, state.clients.get(innertube::LYRICS_TIMED_CLIENT))
        else {
            return Vec::new();
        };
        let ask = state.it.lyrics_timed(client, bid);
        let lines = tokio::time::timeout(Duration::from_secs(5), ask).await;
        let lines = lines.ok().and_then(Result::ok).unwrap_or_default();
        lines.into_iter().map(|l| LyricLine::simple(Some(l.time_ms), l.text)).collect()
    };
    if let Some(l) = sources::agreed(req, words, official).await {
        return (Some(l), req.duration.is_some());
    }

    // 2. LRCLIB exact match.
    let lr = lrclib_get(req).await;
    if let Ok(hit) = &lr {
        definitive = true;
        if let Some(l) = hit.as_ref().and_then(lrclib_to_lyrics) {
            if l.synced || l.instrumental {
                return (Some(l), req.duration.is_some());
            }
        }
    }

    // 3. YouTube Music timed lyrics.
    if next.is_some() {
        definitive = true; // a next() answer with no lyrics tab IS "YT has no lyrics"
    }
    if let (Some(bid), Some(client)) =
        (&browse_id, state.clients.get(innertube::LYRICS_TIMED_CLIENT))
    {
        match state.it.lyrics_timed(client, bid).await {
            Ok(lines) if !lines.is_empty() => {
                return (
                    Some(Lyrics {
                        source: "YouTube Music".into(),
                        synced: true,
                        instrumental: false,
                        timing: None,
                        lines: lines
                            .into_iter()
                            .map(|l| LyricLine::simple(Some(l.time_ms), l.text))
                            .collect(),
                    }),
                    true,
                );
            }
            Ok(_) => {}
            Err(e) => tracing::debug!(error = %e, "lyrics: timed browse failed"),
        }
    }

    // 4. Netease Cloud Music provider (synced + word timestamps + translations)
    if let Ok(Some(l)) = netease_get(req).await {
        return (Some(l), req.duration.is_some());
    }

    // 5. QQ Music provider
    if let Ok(Some(l)) = qqmusic_get(req).await {
        return (Some(l), req.duration.is_some());
    }

    // 6. Kugou provider
    if let Ok(Some(l)) = kugou_get(req).await {
        return (Some(l), req.duration.is_some());
    }

    // 3. LRCLIB fuzzy search — a synced fuzzy match still beats any plain text, so it outranks
    //    the plain tier below. (YT lyrics are region-licensed and can be entirely absent.)
    let searched = lrclib_search(req).await;
    if let Ok(hit) = &searched {
        definitive = true;
        if let Some(l) = hit.as_ref().and_then(lrclib_to_lyrics).filter(|l| l.synced) {
            return (Some(l), req.duration.is_some());
        }
    }

    // --- plain tier -------------------------------------------------------------------------

    // 4a. Plain from LRCLIB's exact match.
    if let Ok(Some(hit)) = &lr {
        if let Some(l) = plain_from_text(hit.plain_lyrics.as_deref(), "LRCLIB") {
            return (Some(l), req.duration.is_some());
        }
    }

    // 4b. Plain from YT (WEB_REMIX).
    if let Some(bid) = &browse_id {
        if let Some(client) = state.clients.get(innertube::METADATA_CLIENT) {
            match state.it.lyrics_plain(client, bid).await {
                Ok(Some(p)) => {
                    // Footer is YT's own attribution ("Source: Musixmatch") — surface it.
                    let source = p.footer.unwrap_or_else(|| "YouTube Music".into());
                    if let Some(l) = plain_from_text(Some(&p.text), &source) {
                        return (Some(l), true);
                    }
                }
                Ok(None) => {}
                Err(e) => tracing::debug!(error = %e, "lyrics: plain browse failed"),
            }
        }
    }

    // 4c. Plain from the fuzzy search.
    if let Ok(Some(hit)) = &searched {
        if let Some(l) = lrclib_to_lyrics(hit) {
            return (Some(l), req.duration.is_some());
        }
    }

    if let Some(l) = sources::ovh(req).await {
        return (Some(l), req.duration.is_some());
    }

    (None, definitive)
}

/// Asks a single source.
async fn pinned(state: &AppState, req: &LyricsRequest, only: &str) -> Option<Lyrics> {
    let plain = plainer(req);
    let hit = match only {
        "lyricsplus" => sources::lyricsplus(&plain).await.map(|t| t.lyrics),
        "boidu" => boidu_get(req).await.ok().flatten(),
        "unison" => sources::unison(&plain).await.map(|t| t.lyrics),
        "ovh" => sources::ovh(req).await,
        "lrclib" => match lrclib_get(req).await {
            Ok(Some(t)) if t.synced_lyrics.is_some() => lrclib_to_lyrics(&t),
            _ => lrclib_search(&plain).await.ok().flatten().as_ref().and_then(lrclib_to_lyrics),
        },
        "youtube" => youtube(state, req).await,
        "netease" => netease_get(req).await.ok().flatten(),
        "qq" => qqmusic_get(req).await.ok().flatten(),
        "kugou" => kugou_get(req).await.ok().flatten(),
        other => {
            tracing::warn!(provider = other, "lyrics: unknown source");
            None
        }
    };
    tracing::debug!(provider = only, lines = hit.as_ref().map_or(0, |l| l.lines.len()), "pinned");
    hit
}

async fn youtube(state: &AppState, req: &LyricsRequest) -> Option<Lyrics> {
    let meta = state.clients.get(innertube::METADATA_CLIENT)?;
    let bid = state.it.next(meta, Some(&req.video_id), None).await.ok()?.lyrics_browse_id?;
    if let Some(client) = state.clients.get(innertube::LYRICS_TIMED_CLIENT) {
        let lines = state.it.lyrics_timed(client, &bid).await.unwrap_or_default();
        let lines = lines.into_iter().map(|l| LyricLine::simple(Some(l.time_ms), l.text));
        if let Some(l) = from_parsed("YouTube Music", lines.collect()) {
            return Some(l);
        }
    }
    let p = state.it.lyrics_plain(meta, &bid).await.ok()??;
    plain_from_text(Some(&p.text), p.footer.as_deref().unwrap_or("YouTube Music"))
}

// --- times of another recording -------------------------------------------------------------

/// Guesses the original song behind a remix, slowed or sped up upload. "don toliver - tiramisu
/// (sincerely Lue. remix)" becomes "tiramisu" by "don toliver".
fn originals(req: &LyricsRequest) -> Vec<(String, String)> {
    let bare = |s: &str| {
        let s = s.split(['(', '[', '|']).next().unwrap_or_default().to_lowercase();
        let mut s = s.trim();
        const TAILS: [&str; 11] = [
            "slowed + reverb",
            "slowed and reverb",
            "slowed & reverb",
            "slowed",
            "sped up",
            "speed up",
            "nightcore",
            "reverb",
            "remix",
            "lyrics",
            "visualizer",
        ];
        while let Some(cut) = TAILS.iter().find_map(|t| s.strip_suffix(t)) {
            s = cut.trim_end_matches([' ', '-', '+', '/', ',', '~']);
        }
        s.trim().to_string()
    };
    let who = req.artists.split([',', '&', '\u{2022}']).next().unwrap_or_default().trim();
    let mut out = Vec::new();
    for dash in [" - ", " \u{2013} ", " \u{2014} "] {
        if let Some((by, name)) = req.title.split_once(dash) {
            out.push((bare(by), bare(name)));
        }
    }
    out.push((who.to_lowercase(), bare(&req.title)));
    out.retain(|(_, name)| !name.is_empty());
    out.dedup();
    out
}

/// How many of `plain`'s lines are sung in `timed` too, in the same order, 0 to 1.
fn alike(plain: &[LyricLine], timed: &[LyricLine]) -> f64 {
    let bare = |l: &LyricLine| -> String {
        l.text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
    };
    let timed: Vec<String> = timed.iter().map(bare).filter(|s| !s.is_empty()).collect();
    let plain: Vec<String> = plain.iter().map(bare).filter(|s| !s.is_empty()).collect();
    let (mut at, mut same) = (0, 0usize);
    for p in &plain {
        // Sources split lines differently, so a partial match is enough.
        let hit = |t: &String| {
            t == p
                || (p.len() > 7 && t.contains(p.as_str()))
                || (t.len() > 7 && p.contains(t.as_str()))
        };
        if let Some(i) = timed[at..].iter().take(12).position(hit) {
            at += i;
            same += 1;
        }
    }
    same as f64 / plain.len().max(1) as f64
}

/// `timed` stretched so that a recording of `theirs` seconds takes `ours`.
fn stretched(mut timed: Vec<LyricLine>, theirs: f64, ours: f64) -> Vec<LyricLine> {
    let k = ours / theirs;
    let to = |ms: u64| (ms as f64 * k).round() as u64;
    for l in &mut timed {
        l.time_ms = l.time_ms.map(to);
        l.end_time_ms = l.end_time_ms.map(to);
        for w in l.words.iter_mut().flatten() {
            (w.start_ms, w.end_ms) = (to(w.start_ms), to(w.end_ms));
        }
    }
    timed
}

/// If this recording has no timed lyrics, try those of the original song. Returns true once we
/// looked, so the result can be cached.
async fn borrow_times(lyrics: &mut Lyrics, req: &LyricsRequest) -> bool {
    let Some(ours) = req.duration.filter(|d| *d > 30.0) else { return false };
    if lyrics.synced || lyrics.instrumental || lyrics.timing.is_some() || lyrics.lines.is_empty() {
        return false;
    }
    let mut best: Option<(f64, f64, Vec<LyricLine>)> = None;
    let look = async {
        for (by, name) in originals(req) {
            let q = [("track_name", name.as_str()), ("artist_name", by.as_str())];
            let list = get(format!("{LRCLIB_ROOT}/search")).query(&q).send().await?;
            let list: Vec<LrclibTrack> = list.error_for_status()?.json().await?;
            for t in list {
                let Some(theirs) = t.duration.filter(|d| *d > 30.0) else { continue };
                // A bigger difference means it is another version, not just another speed.
                if !(0.6..=1.7).contains(&(ours / theirs)) {
                    continue;
                }
                let Some(l) = lrclib_to_lyrics(&t).filter(|l| l.synced) else { continue };
                let (same, off) = (alike(&lyrics.lines, &l.lines), (ours / theirs).ln().abs());
                let better = best.as_ref().is_none_or(|(s, o, _)| {
                    same > s + 0.05 || ((same - s).abs() <= 0.05 && off < *o)
                });
                if same >= 0.6 && better {
                    best = Some((same, off, stretched(l.lines, theirs, ours)));
                }
            }
            if best.is_some() {
                break;
            }
        }
        Ok::<_, reqwest::Error>(())
    };
    let asked = tokio::time::timeout(Duration::from_secs(8), look).await;
    match best {
        Some((_, _, lines)) => {
            (lyrics.lines, lyrics.synced) = (lines, true);
            lyrics.timing = Some(Timing::Borrowed);
        }
        None if matches!(asked, Ok(Ok(()))) => lyrics.timing = Some(Timing::Unknown),
        // Offline or too slow. Try again another time.
        None => return false,
    }
    true
}

// --- LRCLIB (https://lrclib.net/docs) -------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrclibTrack {
    #[serde(default)]
    instrumental: bool,
    #[serde(default)]
    plain_lyrics: Option<String>,
    #[serde(default)]
    synced_lyrics: Option<String>,
    #[serde(default)]
    duration: Option<f64>,
}

/// LRCLIB asks integrations to identify themselves via User-Agent.
const LRCLIB_UA: &str = concat!("Duskytunes/", env!("CARGO_PKG_VERSION"), " desktop");

/// A GET to LRCLIB, carrying the two things this API wants from us: who we are, and a bound on how
/// long we will wait. Both used to be baked into a client of our own.
fn get(url: String) -> reqwest::RequestBuilder {
    crate::http::client().get(url).header("User-Agent", LRCLIB_UA).timeout(Duration::from_secs(15))
}

/// `/api/get`: exact signature match. `Ok(None)` = definitive "not in LRCLIB" (404);
/// `Err` = transport trouble (don't cache a negative off it).
async fn lrclib_get(req: &LyricsRequest) -> Result<Option<LrclibTrack>, reqwest::Error> {
    let mut q: Vec<(&str, String)> =
        vec![("track_name", req.title.clone()), ("artist_name", req.artists.clone())];
    if let Some(album) = &req.album {
        q.push(("album_name", album.clone()));
    }
    if let Some(d) = req.duration.filter(|d| *d > 0.0) {
        q.push(("duration", format!("{}", d.round() as i64)));
    }
    let resp = get(format!("{LRCLIB_ROOT}/get")).query(&q).send().await?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    Ok(Some(resp.error_for_status()?.json().await?))
}

/// `/api/search`: fuzzy fallback. Prefers a synced candidate whose duration is within ±5s of
/// ours (when known); returns the best or `Ok(None)`.
async fn lrclib_search(req: &LyricsRequest) -> Result<Option<LrclibTrack>, reqwest::Error> {
    let q = [("track_name", req.title.as_str()), ("artist_name", req.artists.as_str())];
    let list: Vec<LrclibTrack> = get(format!("{LRCLIB_ROOT}/search"))
        .query(&q)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let ours = req.duration.filter(|d| *d > 0.0);
    // Distance from our track's length; unknown-length candidates rank last but aren't excluded.
    let dist = |t: &LrclibTrack| match (ours, t.duration) {
        (Some(a), Some(b)) => (a - b).abs(),
        _ => f64::INFINITY,
    };
    let close = |t: &LrclibTrack| ours.is_none() || dist(t) <= 5.0;
    let synced = |t: &LrclibTrack| t.synced_lyrics.as_deref().is_some_and(|s| !s.trim().is_empty());
    // Prefer the synced candidate whose duration is CLOSEST to ours — LRCLIB carries multiple
    // cuts of popular tracks, and a 4s-different cut plays lyrics 4s off the audio.
    let mut best_synced: Option<(f64, LrclibTrack)> = None;
    let mut best_plain: Option<LrclibTrack> = None;
    for t in list {
        if !close(&t) {
            continue;
        }
        if synced(&t) {
            let d = dist(&t);
            if best_synced.as_ref().is_none_or(|(bd, _)| d < *bd) {
                best_synced = Some((d, t));
            }
        } else if best_plain.is_none() {
            best_plain = Some(t);
        }
    }
    Ok(best_synced.map(|(_, t)| t).or(best_plain))
}

/// Best `Lyrics` an LRCLIB track yields: instrumental > synced > plain > nothing.
fn lrclib_to_lyrics(t: &LrclibTrack) -> Option<Lyrics> {
    if t.instrumental {
        return Some(Lyrics {
            source: "LRCLIB".into(),
            synced: false,
            instrumental: true,
            timing: None,
            lines: Vec::new(),
        });
    }
    if let Some(lrc) = t.synced_lyrics.as_deref().filter(|s| !s.trim().is_empty()) {
        let lines = parse_lrc(lrc);
        if !lines.is_empty() {
            return Some(Lyrics {
                source: "LRCLIB".into(),
                synced: true,
                instrumental: false,
                timing: None,
                lines,
            });
        }
    }
    plain_from_text(t.plain_lyrics.as_deref(), "LRCLIB")
}

/// Plain text → un-timed lines (blank lines kept as stanza breaks).
fn plain_from_text(text: Option<&str>, source: &str) -> Option<Lyrics> {
    let text = text?.trim();
    if text.is_empty() {
        return None;
    }
    Some(Lyrics {
        source: source.to_owned(),
        synced: false,
        instrumental: false,
        timing: None,
        lines: text.lines().map(|l| LyricLine::simple(None, l.trim_end().to_owned())).collect(),
    })
}

/// A provider's parsed lines as a result, or `None` when there was nothing to show.
///
/// `synced` is derived from the lines rather than asserted by the caller. TTML without `begin`
/// attributes, and JSON items carrying text but no time, both parse to real lines with no cue.
/// Declaring those synced puts the UI in its synced view, where no line ever highlights (none has
/// a cue to pass) and clicking one to seek does nothing: lyrics that look broken, rather than
/// lyrics that read as plain text.
fn from_parsed(source: &str, mut lines: Vec<LyricLine>) -> Option<Lyrics> {
    if lines.is_empty() {
        return None;
    }
    lines.iter_mut().for_each(part_voices);
    Some(Lyrics {
        source: source.to_owned(),
        // Any cue at all: an LRC with untimed credit or stanza lines is still a synced lyric.
        synced: lines.iter().any(|l| l.time_ms.is_some()),
        instrumental: false,
        timing: None,
        lines,
    })
}

/// The second voice stands in brackets, and often comes without a space between it and the first:
/// `(Baby, we both know)That the nights`.
fn part_voices(line: &mut LyricLine) {
    let Some(words) = &mut line.words else { return };
    let mut apart = false;
    for i in 1..words.len() {
        let next = words[i].text.chars().next();
        let last = words[i - 1].text.chars().next_back();
        let (Some(last), Some(next)) = (last, next) else { continue };
        let ends = last == ')' && next.is_alphanumeric();
        let begins = next == '(' && !last.is_whitespace() && last != '(';
        if ends || begins {
            words[i - 1].text.push(' ');
            apart = true;
        }
    }
    if apart {
        line.text = words.iter().map(|w| w.text.as_str()).collect::<String>().trim().to_owned();
    }
}

// --- LRC parsing ----------------------------------------------------------------------------

/// Parse LRC text (`[mm:ss.xx] line`) into sorted lines. Handles multiple timestamps per line
/// (`[t1][t2]text` — the line repeats at both cues) and skips metadata tags (`[ar:…]`).
/// Timestamped empty lines are kept: they're instrumental gaps the UI can show as such.
fn parse_lrc(lrc: &str) -> Vec<LyricLine> {
    let mut out = Vec::new();
    for raw in lrc.lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        while let Some(after) = rest.strip_prefix('[') {
            let Some(end) = after.find(']') else { break };
            match parse_lrc_time(&after[..end]) {
                Some(ms) => {
                    times.push(ms);
                    rest = after[end + 1..].trim_start();
                }
                // Not a timestamp: a metadata tag ([ar:…] — no times yet, line skipped) or
                // bracketed lyric text ("[Chorus]" — keep it as the line's text).
                None => break,
            }
        }
        for &ms in &times {
            out.push(LyricLine::simple(Some(ms), rest.to_owned()));
        }
    }
    out.sort_by_key(|l| l.time_ms);
    out
}

/// `mm:ss`, `mm:ss.xx`, or `mm:ss.xxx` → milliseconds.
fn parse_lrc_time(tag: &str) -> Option<u64> {
    let (m, rest) = tag.split_once(':')?;
    let m: u64 = m.trim().parse().ok()?;
    let (s, frac) = match rest.split_once('.') {
        Some((s, f)) => (s, Some(f)),
        None => (rest, None),
    };
    let s: u64 = s.trim().parse().ok()?;
    let ms = match frac {
        Some(f) => {
            let digits: String = f.chars().filter(char::is_ascii_digit).take(3).collect();
            let val: u64 = digits.parse().ok()?;
            match digits.len() {
                1 => val * 100,
                2 => val * 10,
                _ => val,
            }
        }
        None => 0,
    };
    Some((m * 60 + s) * 1000 + ms)
}

/// `"3:21"` / `"1:02:03"` → seconds.
pub(crate) fn duration_str_secs(s: &str) -> Option<f64> {
    let mut total: u64 = 0;
    for part in s.split(':') {
        total = total * 60 + part.trim().parse::<u64>().ok()?;
    }
    (total > 0).then_some(total as f64)
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

// --- Additional Providers (minilyricsv2 & LyricsPlus) --------------------------------------

/// Boidu provider (boidu.dev / Better Lyrics API)
async fn boidu_get(req: &LyricsRequest) -> Result<Option<Lyrics>, reqwest::Error> {
    Ok(boidu_timed(req).await.map(|t| t.lyrics))
}
async fn boidu_timed(req: &LyricsRequest) -> Option<sources::Timed> {
    let mut q: Vec<(&str, String)> = vec![("s", req.title.clone()), ("a", req.artists.clone())];
    if let Some(album) = &req.album {
        q.push(("al", album.clone()));
    }
    if let Some(d) = req.duration.filter(|d| *d > 0.0) {
        q.push(("d", format!("{}", d.round() as i64)));
    }

    let url = "https://lyrics-api.boidu.dev/getLyrics";
    tracing::debug!("lyrics: querying Boidu provider");
    let resp: serde_json::Value = match crate::http::client()
        .get(url)
        .query(&q)
        .header("User-Agent", LRCLIB_UA)
        .timeout(Duration::from_secs(8))
        .send()
        .await
    {
        Ok(r) => match r.json().await {
            Ok(j) => j,
            Err(e) => {
                tracing::debug!(error = %e, "lyrics: Boidu json parse failed");
                return None;
            }
        },
        Err(e) => {
            tracing::debug!(error = %e, "lyrics: Boidu request failed");
            return None;
        }
    };

    let lrc_str = resp
        .get("ttml")
        .or_else(|| resp.get("syncedLyrics"))
        .or_else(|| resp.get("lyrics"))
        .or_else(|| resp.get("lrc"))
        .and_then(|v| {
            if let Some(s) = v.as_str() {
                if !s.trim().is_empty() {
                    return Some(s.to_string());
                }
            }
            if v.is_array() {
                return serde_json::to_string(v).ok();
            }
            None
        });

    let secs = lrc_str.as_deref().and_then(sources::ttml_secs);
    let hit = lrc_str.and_then(|lrc| from_parsed("Boidu", parse_lrc_or_ttml(&lrc)));
    match &hit {
        Some(l) => tracing::debug!(count = l.lines.len(), synced = l.synced, "lyrics: Boidu hit"),
        None => tracing::debug!("lyrics: Boidu returned no lines"),
    }
    hit.map(|lyrics| sources::Timed { lyrics, secs })
}

/// How far a search hit's length may sit from the track we're actually playing. Same tolerance the
/// LRCLIB search above uses, for the same reason.
const MATCH_TOLERANCE_SECS: f64 = 5.0;

/// Pick the search hit closest in length to what we're playing, rejecting anything further off than
/// `MATCH_TOLERANCE_SECS`.
///
/// The three providers below rank remixes, live cuts and radio edits right next to the original
/// (Kugou's top hit for "Shape of You" is a 263s edit of a 233s song, and Netease ranks a 231s
/// remix second), so taking whatever came back first plays lyrics seconds out of step with the
/// audio. Closest-match rather than first-within-tolerance matters: the remix is often inside the
/// window too, and only the distance separates it from the real cut.
///
/// With no length on our side there is nothing to check, so the first hit stands. A candidate whose
/// own length is missing ranks last but is not dropped — if a provider renames the field we want
/// degraded matching, not a provider that silently returns nothing.
fn best_by_duration<T>(
    ours: Option<f64>,
    cands: &[T],
    secs: impl Fn(&T) -> Option<f64>,
) -> Option<&T> {
    let Some(ours) = ours.filter(|d| *d > 0.0) else {
        return cands.first();
    };
    cands
        .iter()
        .map(|c| (secs(c).map_or(f64::INFINITY, |d| (d - ours).abs()), c))
        .filter(|(d, _)| *d <= MATCH_TOLERANCE_SECS || d.is_infinite())
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, c)| c)
}

/// Netease Cloud Music provider (supports LRC, word timestamps, & translations)
async fn netease_get(req: &LyricsRequest) -> Result<Option<Lyrics>, reqwest::Error> {
    let query = format!("{} {}", req.title, req.artists);
    // POST `/api/search/get`, not GET `/api/search/get/web`: the latter now answers with an
    // encrypted hex blob instead of JSON, which parsed to "no hit" and left this provider dead.
    let resp: serde_json::Value = match crate::http::client()
        .post("https://music.163.com/api/search/get")
        .form(&[("s", query.as_str()), ("type", "1"), ("limit", "5"), ("offset", "0")])
        .header("User-Agent", LRCLIB_UA)
        .header("Referer", "https://music.163.com/")
        .timeout(Duration::from_secs(8))
        .send()
        .await
    {
        Ok(r) => match r.json().await {
            Ok(j) => j,
            Err(_) => return Ok(None),
        },
        Err(_) => return Ok(None),
    };

    let songs = resp
        .pointer("/result/songs")
        .and_then(|v| v.as_array())
        .map(|v| v.as_slice())
        .unwrap_or_default();
    // Netease reports track length in milliseconds.
    let hit =
        best_by_duration(req.duration, songs, |s| Some(s.get("duration")?.as_f64()? / 1000.0));
    let Some(id) = hit.and_then(|s| s.get("id")).and_then(|v| v.as_u64()) else {
        return Ok(None);
    };

    let lyric_url = format!("https://music.163.com/api/song/lyric?id={id}&lv=1&kv=1&tv=-1");
    let l_resp: serde_json::Value = match crate::http::client()
        .get(&lyric_url)
        .header("User-Agent", LRCLIB_UA)
        .header("Referer", "https://music.163.com/")
        .timeout(Duration::from_secs(8))
        .send()
        .await
    {
        Ok(r) => match r.json().await {
            Ok(j) => j,
            Err(_) => return Ok(None),
        },
        Err(_) => return Ok(None),
    };

    let lrc_str = l_resp.pointer("/lrc/lyric").and_then(|v| v.as_str());
    let klyric_str = l_resp.pointer("/klyric/lyric").and_then(|v| v.as_str());
    let tlyric_str = l_resp.pointer("/tlyric/lyric").and_then(|v| v.as_str());

    if let Some(lrc) = lrc_str {
        let mut lines = parse_lrc_or_ttml(lrc);
        if let Some(klrc) = klyric_str {
            let klines = parse_lrc_or_ttml(klrc);
            lines = lrc_mux(lines, klines);
        }
        if let Some(tlrc) = tlyric_str {
            let tlines = parse_lrc(tlrc);
            for l in &mut lines {
                if let Some(t_time) = l.time_ms {
                    if let Some(tl) = tlines.iter().find(|t| t.time_ms == Some(t_time)) {
                        if !tl.text.trim().is_empty() {
                            l.translation = Some(tl.text.clone());
                        }
                    }
                }
            }
        }
        return Ok(from_parsed("Netease Cloud Music", lines));
    }
    Ok(None)
}

/// QQ Music provider
async fn qqmusic_get(req: &LyricsRequest) -> Result<Option<Lyrics>, reqwest::Error> {
    let query = format!("{} {}", req.title, req.artists);
    let search_url = format!(
        "https://c.y.qq.com/soso/fcgi-bin/client_search_cp?w={}&format=json",
        urlencoding::encode(&query)
    );
    let resp: serde_json::Value = match crate::http::client()
        .get(&search_url)
        .header("User-Agent", LRCLIB_UA)
        .header("Referer", "https://y.qq.com/")
        .timeout(Duration::from_secs(8))
        .send()
        .await
    {
        Ok(r) => match r.json().await {
            Ok(j) => j,
            Err(_) => return Ok(None),
        },
        Err(_) => return Ok(None),
    };

    let songs = resp
        .pointer("/data/song/list")
        .and_then(|v| v.as_array())
        .map(|v| v.as_slice())
        .unwrap_or_default();
    // QQ reports track length in whole seconds, as `interval`.
    let hit = best_by_duration(req.duration, songs, |s| s.get("interval")?.as_f64());
    let Some(mid) = hit.and_then(|s| s.get("songmid")).and_then(|v| v.as_str()) else {
        return Ok(None);
    };

    let lyric_url = format!(
        "https://c.y.qq.com/lyric/fcgi-bin/fcg_query_lyric_new.fcg?songmid={mid}&format=json&nobase64=1"
    );
    let l_resp: serde_json::Value = match crate::http::client()
        .get(&lyric_url)
        .header("User-Agent", LRCLIB_UA)
        .header("Referer", "https://y.qq.com/")
        .timeout(Duration::from_secs(8))
        .send()
        .await
    {
        Ok(r) => match r.json().await {
            Ok(j) => j,
            Err(_) => return Ok(None),
        },
        Err(_) => return Ok(None),
    };

    let mut lyric_raw = l_resp.get("lyric").and_then(|v| v.as_str()).unwrap_or("");
    let decoded;
    if let Ok(bytes) = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, lyric_raw)
    {
        if let Ok(s) = String::from_utf8(bytes) {
            decoded = s;
            lyric_raw = &decoded;
        }
    }
    Ok(from_parsed("QQ Music", parse_lrc_or_ttml(lyric_raw)))
}

/// Kugou provider
/// The same request without the title's extras and with only the first artist.
fn plainer(req: &LyricsRequest) -> LyricsRequest {
    let title = req.title.split(['(', '[']).next().unwrap_or_default().trim();
    let artist = req.artists.split([',', '&', '\u{2022}']).next().unwrap_or_default().trim();
    LyricsRequest {
        title: if title.is_empty() { req.title.clone() } else { title.to_owned() },
        artists: if artist.is_empty() { req.artists.clone() } else { artist.to_owned() },
        album: None,
        ..req.clone()
    }
}

fn has_words(l: &Lyrics) -> bool {
    // A "word" with spaces inside is half a line. That is worth less than real word times.
    let one = |w: &LyricWord| !w.text.trim().contains(' ');
    l.lines.iter().filter_map(|l| l.words.as_ref()).any(|w| !w.is_empty() && w.iter().all(one))
}

/// Kugou's own format, which times every word: `krc1`, then zlib under a repeating key.
fn unlock_krc(bytes: &[u8]) -> Option<String> {
    use std::io::Read;
    const KEY: [u8; 16] = [64, 71, 97, 119, 94, 50, 116, 71, 81, 54, 49, 45, 206, 210, 110, 105];
    const LIMIT: u64 = 1024 * 1024;
    let body: Vec<u8> = bytes
        .strip_prefix(b"krc1")?
        .iter()
        .enumerate()
        .map(|(i, b)| b ^ KEY[i % KEY.len()])
        .collect();
    let mut text = String::new();
    flate2::read::ZlibDecoder::new(&body[..]).take(LIMIT).read_to_string(&mut text).ok()?;
    Some(text)
}

/// `[line start,length]<word start,length,0>word<…>word`, the words counted from their line.
fn parse_krc(text: &str) -> Vec<LyricLine> {
    let two = |s: &str| -> Option<(u64, u64)> {
        let mut n = s.split(',').map(|n| n.trim().parse::<u64>().ok());
        Some((n.next()??, n.next()??))
    };
    let line = |l: &str| -> Option<LyricLine> {
        let (head, rest) = l.trim().strip_prefix('[')?.split_once(']')?;
        let (at, len) = two(head)?;
        let mut words = Vec::new();
        for part in rest.split('<').skip(1) {
            let (when, word) = part.split_once('>')?;
            let (from, long) = two(when)?;
            words.push(LyricWord {
                text: word.to_owned(),
                start_ms: at + from,
                end_ms: at + from + long,
            });
        }
        let text: String = words.iter().map(|w| w.text.as_str()).collect();
        Some(LyricLine {
            end_time_ms: Some(at + len),
            words: Some(words),
            ..LyricLine::simple(Some(at), text.trim().to_owned())
        })
    };
    text.lines().filter_map(line).filter(|l| !l.text.is_empty()).collect()
}

/// Copies word timing from `sung` into `lines` and returns how many lines got it. The usual offset
/// between the two is removed first. If they differ too much it is another version of the song, and
/// its timing is useless here.
fn lend_words(lines: &mut [LyricLine], sung: &[LyricLine]) -> usize {
    const APART: i64 = 2500;
    let bare = |s: &str| -> String {
        s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
    };
    let keys: Vec<String> = sung.iter().map(|l| bare(&l.text)).collect();
    let mut pairs: Vec<(usize, usize, i64)> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let (Some(at), key) = (l.time_ms, bare(&l.text)) else { continue };
        if key.is_empty() {
            continue;
        }
        let near = sung
            .iter()
            .enumerate()
            .filter(|(k, _)| keys[*k] == key)
            .filter_map(|(k, s)| Some((k, at as i64 - s.time_ms? as i64)))
            .filter(|(_, d)| d.abs() <= APART)
            .min_by_key(|(_, d)| d.abs());
        pairs.extend(near.map(|(k, d)| (i, k, d)));
    }
    let said = lines.iter().filter(|l| l.time_ms.is_some() && !bare(&l.text).is_empty()).count();
    if pairs.is_empty() || pairs.len() * 3 < said {
        return 0;
    }
    let mut off: Vec<i64> = pairs.iter().map(|p| p.2).collect();
    off.sort_unstable();
    let shift = off[off.len() / 2];
    for (i, k, _) in &pairs {
        let line = &mut lines[*i];
        let Some(mut words) = sung[*k].words.clone() else { continue };
        for w in &mut words {
            w.start_ms = w.start_ms.saturating_add_signed(shift);
            w.end_ms = w.end_ms.saturating_add_signed(shift);
        }
        // The words match, so keep our spelling.
        let ours: Vec<&str> = line.text.split_whitespace().collect();
        if ours.len() == words.len() {
            for (w, o) in words.iter_mut().zip(&ours) {
                w.text = format!("{o} ");
            }
        }
        line.words = Some(words);
    }
    pairs.len()
}

/// The song's lines from Kugou with a time for every word.
async fn kugou_words(req: &LyricsRequest) -> Option<Vec<LyricLine>> {
    let bytes = kugou_file(&plainer(req), "krc").await?;
    let lines = parse_krc(&unlock_krc(&bytes)?);
    (!lines.is_empty()).then_some(lines)
}

/// A song's lyrics file from Kugou, as `krc` or `lrc`.
async fn kugou_file(req: &LyricsRequest, format: &str) -> Option<Vec<u8>> {
    let get = |url: String| async move {
        let sent = crate::http::client().get(&url).timeout(Duration::from_secs(8)).send().await;
        sent.ok()?.json::<serde_json::Value>().await.ok()
    };
    let query = format!("{} {}", req.title, req.artists);
    let found = get(format!(
        "https://songsearch.kugou.com/song_search_v2?keyword={}&page=1&pagesize=5",
        urlencoding::encode(&query)
    ))
    .await?;
    let songs = found.pointer("/data/lists")?.as_array()?;
    // Kugou reports track length in whole seconds, as `Duration`.
    let hit = best_by_duration(req.duration, songs, |s| s.get("Duration")?.as_f64())?;
    let hash = hit.get("FileHash")?.as_str()?;
    // `hash=`, not `h=`: the latter is not a parameter this endpoint knows, so it answered
    // "paramter_error: empty hash and keyword" for every track and the provider never returned
    // anything at all.
    let known =
        get(format!("https://krcs.kugou.com/search?ver=1&man=yes&client=mobi&hash={hash}")).await?;
    let id = known.pointer("/candidates/0/id")?.as_str()?;
    let key = known.pointer("/candidates/0/accesskey")?.as_str()?;
    let file = get(format!(
        "https://lyrics.kugou.com/download?ver=1&client=pc&id={id}&accesskey={key}&fmt={format}"
    ))
    .await?;
    let content = file.get("content")?.as_str()?;
    base64::Engine::decode(&base64::engine::general_purpose::STANDARD, content).ok()
}

async fn kugou_get(req: &LyricsRequest) -> Result<Option<Lyrics>, reqwest::Error> {
    let Some(bytes) = kugou_file(req, "lrc").await else { return Ok(None) };
    let text = String::from_utf8(bytes).unwrap_or_default();
    Ok(from_parsed("Kugou", parse_lrc_or_ttml(&text)))
}

// --- TTML / AAML / eLRC Parsing & LRCMux ----------------------------------------------------

fn parse_time_val(v: &serde_json::Value) -> Option<u64> {
    if let Some(f) = v.as_f64() {
        if f < 500.0 {
            Some((f * 1000.0) as u64)
        } else {
            Some(f as u64)
        }
    } else if let Some(u) = v.as_u64() {
        if u < 500 {
            Some(u * 1000)
        } else {
            Some(u)
        }
    } else if let Some(s) = v.as_str() {
        if let Ok(f) = s.parse::<f64>() {
            if f < 500.0 {
                Some((f * 1000.0) as u64)
            } else {
                Some(f as u64)
            }
        } else {
            None
        }
    } else {
        None
    }
}

fn parse_lrc_or_ttml(text: &str) -> Vec<LyricLine> {
    let trimmed = text.trim();

    // 1. JSON Array / KPOE / LyricsPlus format
    if (trimmed.starts_with('[') || trimmed.starts_with('{'))
        && (trimmed.contains("\"text\"")
            || trimmed.contains("\"time\"")
            || trimmed.contains("\"words\"")
            || trimmed.contains("\"start\"")
            || trimmed.contains("\"startTime\""))
    {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
            let mut out = Vec::new();
            let arr_opt = val
                .as_array()
                .or_else(|| val.get("lyrics").and_then(|v| v.as_array()))
                .or_else(|| val.get("lines").and_then(|v| v.as_array()))
                .or_else(|| val.get("element").and_then(|v| v.as_array()));
            if let Some(arr) = arr_opt {
                for item in arr {
                    let line_text = item
                        .get("text")
                        .or_else(|| item.get("words"))
                        .or_else(|| item.get("line"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    let time_val = item
                        .get("time")
                        .or_else(|| item.get("startTime"))
                        .or_else(|| item.get("start"))
                        .or_else(|| item.get("t"))
                        .and_then(parse_time_val);

                    // Parse inner word array if present
                    let mut words = Vec::new();
                    if let Some(w_arr) = item.get("words").and_then(|v| v.as_array()) {
                        for w in w_arr {
                            let w_text = w
                                .get("text")
                                .or_else(|| w.get("word"))
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                            let w_start = w
                                .get("startTime")
                                .or_else(|| w.get("start"))
                                .or_else(|| w.get("time"))
                                .and_then(parse_time_val)
                                .or(time_val);
                            let w_end = w
                                .get("endTime")
                                .or_else(|| w.get("end"))
                                .and_then(parse_time_val)
                                .or_else(|| w_start.map(|s| s + 500));
                            if let (Some(b), Some(e)) = (w_start, w_end) {
                                words.push(LyricWord { text: w_text, start_ms: b, end_ms: e });
                            }
                        }
                    }

                    if !line_text.is_empty() || time_val.is_some() {
                        out.push(LyricLine {
                            time_ms: time_val,
                            end_time_ms: None,
                            text: line_text,
                            words: if !words.is_empty() { Some(words) } else { None },
                            translation: None,
                            romanized: None,
                        });
                    }
                }
                if !out.is_empty() {
                    out.sort_by_key(|l| l.time_ms);
                    return out;
                }
            }
        }
    }

    // 2. TTML / AAML XML
    if trimmed.starts_with('<') || trimmed.contains("<p ") || trimmed.contains("<tt") {
        let ttml_lines = parse_ttml_aaml(trimmed);
        if !ttml_lines.is_empty() {
            return ttml_lines;
        }
    }

    // 3. LRC / eLRC
    parse_elrc(text)
}

/// TTML and Apple Music AAML XML parser
fn parse_ttml_aaml(xml: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    let mut pos = 0;
    while let Some(p_start) = xml[pos..].find("<p") {
        let abs_p_start = pos + p_start;
        let Some(p_tag_end) = xml[abs_p_start..].find('>') else {
            break;
        };
        let abs_p_tag_end = abs_p_start + p_tag_end;
        let p_tag_str = &xml[abs_p_start..abs_p_tag_end + 1];

        let Some(p_close) = xml[abs_p_tag_end..].find("</p>") else {
            break;
        };
        let abs_p_close = abs_p_tag_end + p_close;
        let inner_str = &xml[abs_p_tag_end + 1..abs_p_close];

        pos = abs_p_close + 4;

        let line_begin = parse_xml_attr(p_tag_str, "begin").and_then(|s| parse_ttml_time(&s));
        let line_end = parse_xml_attr(p_tag_str, "end").and_then(|s| parse_ttml_time(&s));

        let mut words: Vec<LyricWord> = Vec::new();
        let mut span_pos = 0;
        let mut plain_text_buf = String::new();

        while let Some(s_start) = inner_str[span_pos..].find("<span") {
            let abs_s_start = span_pos + s_start;
            let Some(s_tag_end) = inner_str[abs_s_start..].find('>') else {
                break;
            };
            let abs_s_tag_end = abs_s_start + s_tag_end;
            let s_tag_str = &inner_str[abs_s_start..abs_s_tag_end + 1];

            let before = strip_xml_tags(&inner_str[span_pos..abs_s_start]);
            if !before.is_empty() {
                plain_text_buf.push_str(&before);
                if let Some(last_w) = words.last_mut() {
                    last_w.text.push_str(&before);
                }
            }

            let Some(s_close) = inner_str[abs_s_tag_end..].find("</span>") else {
                break;
            };
            let abs_s_close = abs_s_tag_end + s_close;
            let w_text = strip_xml_tags(&inner_str[abs_s_tag_end + 1..abs_s_close]);

            let w_begin =
                parse_xml_attr(s_tag_str, "begin").and_then(|s| parse_ttml_time(&s)).or(line_begin);
            let w_end =
                parse_xml_attr(s_tag_str, "end").and_then(|s| parse_ttml_time(&s)).or(line_end);

            if let (Some(b), Some(e)) = (w_begin, w_end) {
                if !w_text.is_empty() {
                    words.push(LyricWord { text: w_text.clone(), start_ms: b, end_ms: e });
                }
            }
            plain_text_buf.push_str(&w_text);
            span_pos = abs_s_close + 7;
        }

        if span_pos < inner_str.len() {
            plain_text_buf.push_str(&strip_xml_tags(&inner_str[span_pos..]));
        }

        let words_opt = if !words.is_empty() { Some(words) } else { None };
        let full_text = plain_text_buf.trim().to_string();
        if !full_text.is_empty() || line_begin.is_some() {
            lines.push(LyricLine {
                time_ms: line_begin,
                end_time_ms: line_end,
                text: full_text,
                words: words_opt,
                translation: None,
                romanized: None,
            });
        }
    }
    lines.sort_by_key(|l| l.time_ms);
    lines
}

/// Enhanced LRC parser (line timestamps + word inline timestamp tags)
fn parse_elrc(lrc: &str) -> Vec<LyricLine> {
    let mut base_lines = parse_lrc(lrc);
    for line in &mut base_lines {
        if line.text.contains('<') || line.text.contains('(') {
            let mut words = Vec::new();
            let mut text_buf = String::new();
            let mut last_ms = line.time_ms.unwrap_or(0);

            let mut pos = 0;
            let text_bytes = line.text.as_bytes();
            while pos < text_bytes.len() {
                if text_bytes[pos] == b'<' {
                    if let Some(end_idx) = line.text[pos..].find('>') {
                        let tag = &line.text[pos + 1..pos + end_idx];
                        if let Some(w_ms) = parse_lrc_time(tag) {
                            pos += end_idx + 1;
                            let next_tag_idx = line.text[pos..]
                                .find('<')
                                .map(|i| pos + i)
                                .unwrap_or(line.text.len());
                            let w_str = &line.text[pos..next_tag_idx];
                            text_buf.push_str(w_str);
                            words.push(LyricWord {
                                text: w_str.to_string(),
                                start_ms: last_ms,
                                end_ms: w_ms,
                            });
                            last_ms = w_ms;
                            pos = next_tag_idx;
                            continue;
                        }
                    }
                }
                // `pos` is a BYTE offset, so step by the character's own width. Indexing it as a
                // char offset silently mangles every non-ASCII line (and the CJK providers below
                // are where word timings mostly come from). Every other jump above lands on an
                // ASCII `<`/`>`, so slicing here is always on a char boundary.
                let ch = line.text[pos..].chars().next().unwrap_or(' ');
                text_buf.push(ch);
                pos += ch.len_utf8();
            }

            if !words.is_empty() {
                line.text = text_buf.trim().to_string();
                line.words = Some(words);
            }
        }
    }
    base_lines
}

/// LRCMux multiplexer: merges line lyrics with word timing or translations
fn lrc_mux(mut primary: Vec<LyricLine>, word_source: Vec<LyricLine>) -> Vec<LyricLine> {
    if word_source.is_empty() {
        return primary;
    }
    for p in &mut primary {
        let Some(p_time) = p.time_ms else {
            continue;
        };
        let best = word_source.iter().find(|ws| {
            if let Some(ws_time) = ws.time_ms {
                (p_time as i64 - ws_time as i64).abs() <= 800
            } else {
                false
            }
        });
        if let Some(ws) = best {
            if p.words.is_none() && ws.words.is_some() {
                p.words = ws.words.clone();
            }
            if p.translation.is_none() && ws.translation.is_some() {
                p.translation = ws.translation.clone();
            }
            if p.end_time_ms.is_none() && ws.end_time_ms.is_some() {
                p.end_time_ms = ws.end_time_ms;
            }
        }
    }
    primary
}

fn parse_ttml_time(s: &str) -> Option<u64> {
    let s = s.trim();
    if let Some(rest) = s.strip_suffix("ms") {
        return rest.parse::<u64>().ok();
    }
    if let Some(rest) = s.strip_suffix('s') {
        let secs: f64 = rest.parse().ok()?;
        return Some((secs * 1000.0) as u64);
    }
    if s.contains(':') {
        let parts: Vec<&str> = s.split(':').collect();
        if parts.len() == 3 {
            let h: u64 = parts[0].parse().ok()?;
            let m: u64 = parts[1].parse().ok()?;
            let secs: f64 = parts[2].parse().ok()?;
            return Some((h * 3600 + m * 60) * 1000 + (secs * 1000.0) as u64);
        } else if parts.len() == 2 {
            let m: u64 = parts[0].parse().ok()?;
            let secs: f64 = parts[1].parse().ok()?;
            return Some(m * 60 * 1000 + (secs * 1000.0) as u64);
        }
    }
    let secs: f64 = s.parse().ok()?;
    Some((secs * 1000.0) as u64)
}

fn parse_xml_attr(tag: &str, attr: &str) -> Option<String> {
    let pattern = format!("{attr}=\"");
    if let Some(idx) = tag.find(&pattern) {
        let start = idx + pattern.len();
        let end = tag[start..].find('"')?;
        return Some(tag[start..start + end].to_string());
    }
    let pattern_single = format!("{attr}='");
    if let Some(idx) = tag.find(&pattern_single) {
        let start = idx + pattern_single.len();
        let end = tag[start..].find('\'')?;
        return Some(tag[start..start + end].to_string());
    }
    None
}

fn strip_xml_tags(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        if c == '<' {
            in_tag = true;
        } else if c == '>' {
            in_tag = false;
        } else if !in_tag {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lyrics come from ten strangers' servers. Whatever they send, reading it must not panic.
    #[test]
    fn damaged_lyrics_never_panic() {
        use rand::{rngs::StdRng, Rng, SeedableRng};
        // No kana: each new Japanese text would load the whole dictionary again.
        const SOUND: [&str; 6] = [
            "[ti:Song]\n[00:12.34] Synced w\u{f6}rds\n[01:02:03]\u{6b4c}\u{8bcd}\n[00:15.00][00:20.5]Twice",
            "[00:12.34]<00:12.34>Synced <00:12.90>w\u{f6}rds<00:13.20>\n[00:14.00]v1:<00:14.00>\u{1f3b5}",
            "[1200,900]<0,300,0>Syn<300,200,0>ced<500,400,0> \u{6b4c}\n[2300,100]<0,100,0>x",
            "<tt xml:lang=\"ja\"><body dur=\"3:10.5\"><div><p begin=\"12.34\" end='13.0s' ttm:agent=\"v2\"><span begin=\"12.34\" end=\"12.9\">Syn</span><span ttm:role=\"x-bg\"><span begin=\"00:12.9\">\u{6b4c}</span></span></p></div></body></tt>",
            "\u{53}\u{430}\u{43c} \u{c0ac}\u{b791} \u{0645}\u{0631}\u{062d}\u{0628}\u{0627} \u{0928}\u{092e}\u{0938}\u{094d}\u{0924}\u{0947}",
            "<p begin=\"99999999999999999999h\">[9999999999:99.999]<999999999999999999999,9,9>",
        ];
        const BITS: [&str; 16] = [
            "<",
            ">",
            "[",
            "]",
            "\"",
            "</p>",
            "<p",
            "<span",
            "</span>",
            ":",
            ",",
            ".",
            "\n",
            "\u{1f468}\u{200d}\u{1f469}",
            "\u{0301}",
            "\u{0}",
        ];
        let mut rng = StdRng::seed_from_u64(5);
        for round in 0..6000 {
            let mut c: Vec<char> = SOUND[round % SOUND.len()].chars().collect();
            for _ in 0..rng.gen_range(0..6) {
                let at = rng.gen_range(0..=c.len());
                let to = (at + rng.gen_range(0..12)).min(c.len());
                match rng.gen_range(0..4) {
                    0 => c.truncate(at),
                    1 => drop(c.drain(at..to)),
                    2 => {
                        let again: Vec<char> = c[at..to].to_vec();
                        c.splice(at..at, again);
                    }
                    _ => drop(c.splice(at..at, BITS[rng.gen_range(0..BITS.len())].chars())),
                }
            }
            let text: String = c.into_iter().collect();
            let mut all = vec![
                parse_lrc(&text),
                parse_krc(&text),
                parse_elrc(&text),
                parse_lrc_or_ttml(&text),
                parse_ttml_aaml(&text),
            ];
            let _ =
                (duration_str_secs(&text), parse_xml_attr(&text, "begin"), parse_ttml_time(&text));
            for lines in all.drain(..) {
                if let Some(mut l) = from_parsed("test", lines) {
                    crate::romanize::romanize_lyrics(&mut l);
                }
            }
            if let Some(mut l) = plain_from_text(Some(&text), "test") {
                crate::romanize::romanize_lyrics(&mut l);
            }
        }
    }

    #[test]
    fn local_companions_preserve_timing_and_reject_oversized_text() {
        struct Temp(std::path::PathBuf);
        impl Drop for Temp {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let nonce =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let directory = Temp(
            std::env::temp_dir()
                .join(format!("duskytunes-local-lyrics-{}-{nonce}", std::process::id())),
        );
        std::fs::create_dir(&directory.0).unwrap();
        let audio = directory.0.join("Song (1).mp3");
        std::fs::write(audio.with_extension("txt"), "Plain fallback").unwrap();
        std::fs::write(audio.with_extension("lrc"), "[00:12.34] Synced words").unwrap();
        let lyrics = local_lyrics(&audio).unwrap();
        assert!(lyrics.synced);
        assert_eq!(lyrics.lines[0].time_ms, Some(12340));
        assert_eq!(lyrics.lines[0].text, "Synced words");
        std::fs::write(audio.with_extension("lrc"), "invalid timing").unwrap();
        assert_eq!(local_lyrics(&audio).unwrap().lines[0].text, "Plain fallback");
        std::fs::File::create(audio.with_extension("txt"))
            .unwrap()
            .set_len(512 * 1024 + 1)
            .unwrap();
        assert!(local_lyrics(&audio).is_none());

        // Inside the song they keep their times. The song is one silent WAV sample.
        use lofty::file::AudioFile;
        use lofty::tag::{ItemKey, Tag, TagType};
        let audio = directory.0.join("inside.wav");
        let mut wav = b"RIFF\x26\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
        wav.extend(b"\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\x02\0\0\0\0\0");
        std::fs::write(&audio, wav).unwrap();
        for (text, time) in [("[00:12.34]Synced words", Some(12340)), ("Synced words", None)] {
            let mut song = lofty::read_from_path(&audio).unwrap();
            let mut tag = Tag::new(TagType::Id3v2);
            tag.insert_text(ItemKey::Lyrics, text.into());
            lofty::file::TaggedFileExt::insert_tag(&mut song, tag);
            song.save_to_path(&audio, lofty::config::WriteOptions::default()).unwrap();
            let lyrics = local_lyrics(&audio).unwrap();
            assert_eq!(lyrics.lines[0].time_ms, time);
            assert_eq!(lyrics.lines[0].text, "Synced words");
        }
    }

    #[test]
    fn parses_basic_lrc() {
        let lrc = "[ar:Fleetwood Mac]\n[00:27.93] Listen to the wind blow\n[00:31.16] Watch the sun rise\n";
        let lines = parse_lrc(lrc);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].time_ms, Some(27930));
        assert_eq!(lines[0].text, "Listen to the wind blow");
        assert_eq!(lines[1].time_ms, Some(31160));
    }

    #[test]
    fn multi_timestamp_line_repeats() {
        let lines = parse_lrc("[00:10.00][01:10.00]la la la");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].time_ms, Some(10000));
        assert_eq!(lines[1].time_ms, Some(70000));
        assert!(lines.iter().all(|l| l.text == "la la la"));
    }

    #[test]
    fn keeps_bracketed_lyric_text_and_gap_lines() {
        let lines = parse_lrc("[00:05.5][Chorus] yeah\n[00:20.123]\n[00:30] plain seconds");
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].time_ms, Some(5500));
        assert_eq!(lines[0].text, "[Chorus] yeah");
        assert_eq!(lines[1].time_ms, Some(20123));
        assert_eq!(lines[1].text, "");
        assert_eq!(lines[2].time_ms, Some(30000));
    }

    #[test]
    fn plain_text_splits_lines() {
        let l = plain_from_text(Some("one\ntwo\n\nthree"), "LRCLIB").unwrap();
        assert!(!l.synced);
        assert_eq!(l.lines.len(), 4);
        assert_eq!(l.lines[2].text, "");
    }

    #[test]
    fn parses_ttml_aaml_word_timestamps() {
        let xml = r#"<tt><p begin="00:10.500" end="00:14.200"><span begin="00:10.500" end="00:11.200">Hello </span><span begin="00:11.200" end="00:12.100">world </span></p></tt>"#;
        let lines = parse_ttml_aaml(xml);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].time_ms, Some(10500));
        assert_eq!(lines[0].end_time_ms, Some(14200));
        assert_eq!(lines[0].text, "Hello world");
        let words = lines[0].words.as_ref().unwrap();
        assert_eq!(words.len(), 2);
        assert_eq!(words[0].text, "Hello ");
        assert_eq!(words[0].start_ms, 10500);
        assert_eq!(words[0].end_ms, 11200);
    }

    #[test]
    fn parses_elrc_inline_word_timestamps() {
        let lrc = "[00:10.50]<00:10.50>Hello <00:11.20>world";
        let lines = parse_elrc(lrc);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].time_ms, Some(10500));
        assert_eq!(lines[0].text, "Hello world");
        let words = lines[0].words.as_ref().unwrap();
        assert_eq!(words.len(), 2);
        assert_eq!(words[0].text, "Hello ");
        assert_eq!(words[1].text, "world");
    }

    #[test]
    fn elrc_keeps_non_ascii_text_intact() {
        // Text before the first word tag goes through the char-by-char path, which used to walk
        // byte offsets as if they were char offsets and shredded anything multi-byte.
        let lines = parse_elrc("[00:12.00]私は<00:12.50>歌う");
        assert_eq!(lines[0].text, "私は歌う");
        let words = lines[0].words.as_ref().unwrap();
        assert_eq!(words.len(), 1);
        assert_eq!(words[0].text, "歌う");
        assert_eq!(words[0].end_ms, 12500);
    }

    #[test]
    fn a_remix_is_looked_up_as_what_it_was_made_from() {
        let req = |title: &str, artists: &str| LyricsRequest {
            video_id: String::new(),
            title: title.into(),
            artists: artists.into(),
            album: None,
            duration: Some(161.0),
            source: None,
        };
        let first = |t, a| originals(&req(t, a)).remove(0);
        let is = |by: &str, name: &str| (by.to_string(), name.to_string());
        let t = first("don toliver - tiramisu (sincerely Lue. remix)", "sincerely Lue.");
        assert_eq!(t, is("don toliver", "tiramisu"));
        assert_eq!(
            first("Let It Happen (Slowed)", "Tame Impala"),
            is("tame impala", "let it happen")
        );
        assert_eq!(first("Resonance slowed + reverb", "Home"), is("home", "resonance"));
        assert_eq!(first("Sweater Weather - sped up", "X"), is("x", "sweater weather"));
    }

    #[test]
    fn credits_are_not_sung() {
        assert!(is_credit("作词 : Selena Gomez/Abel Tesfaye") && is_credit("曲：A"));
        assert!(!is_credit("Listen: I'm on my 14 carats") && !is_credit("作词"));
        assert!(!is_credit("我说:你好"));
        assert!(is_credit("Abel\"TheWeeknd\"Tesfaye/AhmadBalshe/MaxMartin"));
        assert!(!is_credit("and/or/if you go") && !is_credit("24/7 I think of you"));
    }

    #[test]
    fn times_are_borrowed_only_for_the_same_words_and_stretched() {
        let l = |at: Option<u64>, t: &str| LyricLine::simple(at, t.into());
        let plain = [l(None, "Call me when you need it"), l(None, ""), l(None, "I'm riding")];
        let timed =
            [l(Some(1000), "Call me, when you need it!"), l(Some(2000), "I'm ridin' / I'm riding")];
        assert_eq!(alike(&plain, &timed), 1.0);
        assert_eq!(alike(&plain, &[l(Some(0), "Something else altogether")]), 0.0);
        assert_eq!(stretched(timed.to_vec(), 100.0, 125.0)[1].time_ms, Some(2500));
    }

    #[test]
    fn from_parsed_derives_synced_from_the_lines() {
        // TTML with no `begin` parses to real lines carrying no cue. Declaring those synced is
        // what put the UI in a synced view whose highlight could never move.
        let untimed = parse_lrc_or_ttml("<tt><body><div><p>no timing here</p></div></body></tt>");
        assert!(!untimed.is_empty());
        assert!(!from_parsed("X", untimed).unwrap().synced);

        // Same for a JSON payload whose items carry text but no time.
        let json = parse_lrc_or_ttml(r#"[{"text":"one"},{"text":"two"}]"#);
        assert!(!json.is_empty());
        assert!(!from_parsed("X", json).unwrap().synced);

        let timed = parse_lrc_or_ttml("[00:01.00]one\n[00:02.00]two");
        assert!(from_parsed("X", timed).unwrap().synced);

        assert!(from_parsed("X", Vec::new()).is_none());
    }

    #[test]
    fn two_voices_do_not_run_into_each_other() {
        let word = |t: &str| LyricWord { text: t.into(), start_ms: 0, end_ms: 9 };
        let said = |all: &[&str]| {
            let mut l = LyricLine::simple(Some(0), all.concat());
            l.words = Some(all.iter().map(|t| word(t)).collect());
            from_parsed("X", vec![l]).unwrap().lines[0].text.clone()
        };
        assert_eq!(said(&["(we ", "know)", "That ", "is"]), "(we know) That is");
        assert_eq!(said(&["Stay", "(oh", ")", "!"]), "Stay (oh)!");
        assert_eq!(said(&["a", "sleep ", "(now)"]), "asleep (now)");
    }

    /// Real Kugou/Netease search shapes: the original is not first, and a remix sits inside the
    /// tolerance window, so only closest-match picks the right cut.
    #[test]
    fn word_times_are_lent_to_the_same_words() {
        let krc =
            "[ti:x]\n[1000,900]<0,300,0>Do <300,300,0>I <600,300,0>know\n[3000,500]<0,500,0>Yes\n";
        let sung = parse_krc(krc);
        assert_eq!((sung.len(), sung[0].text.as_str()), (2, "Do I know"));
        assert_eq!(sung[0].words.as_ref().unwrap()[1].start_ms, 1300);
        // Ours says it 400 ms later, and spells it its own way.
        let mut ours = vec![
            LyricLine::simple(Some(1400), "Do I know?".into()),
            LyricLine::simple(Some(3400), "Yes".into()),
            LyricLine::simple(Some(9000), "Only here".into()),
        ];
        assert_eq!(lend_words(&mut ours, &sung), 2);
        let w = ours[0].words.as_ref().unwrap();
        assert_eq!((w[2].text.as_str(), w[2].start_ms, w[2].end_ms), ("know? ", 2000, 2300));
        assert!(ours[2].words.is_none());
        // Another cut of the song, ten seconds off, lends nothing.
        let mut other = vec![LyricLine::simple(Some(11000), "Do I know".into())];
        assert_eq!(lend_words(&mut other, &sung), 0);
    }

    #[test]
    fn best_by_duration_skips_remixes_and_wrong_cuts() {
        let secs = |t: &(f64, &str)| Some(t.0);
        // Kugou's actual top hit for "Shape of You" is a 263s edit of a 233s song.
        let kugou = [(263.0, "wrong cut"), (251.0, "dj edit"), (233.0, "original")];
        assert_eq!(best_by_duration(Some(233.0), &kugou, secs).unwrap().1, "original");
        // Netease ranks a 231s remix second; both are within 5s, distance breaks the tie.
        let netease = [(233.7, "original"), (231.2, "stormzy remix")];
        assert_eq!(best_by_duration(Some(233.0), &netease, secs).unwrap().1, "original");
        // Nothing close enough beats a wrong answer.
        assert!(best_by_duration(Some(233.0), &kugou[..2], secs).is_none());
        // No length on our side: nothing to check, first hit stands.
        assert_eq!(best_by_duration(None, &kugou, secs).unwrap().1, "wrong cut");
        // A hit with no length of its own still gets used rather than silently dropped.
        let unknown = [(0.0, "no duration")];
        let none = |_: &(f64, &str)| None;
        assert_eq!(best_by_duration(Some(233.0), &unknown, none).unwrap().1, "no duration");
    }

    #[test]
    fn lrc_mux_combines_lines_and_word_sources() {
        let primary = vec![LyricLine::simple(Some(10000), "Hello world".into())];
        let word_source = vec![LyricLine {
            time_ms: Some(10100),
            end_time_ms: Some(14000),
            text: "Hello world".into(),
            words: Some(vec![LyricWord { text: "Hello ".into(), start_ms: 10100, end_ms: 12000 }]),
            translation: Some("Halo dunia".into()),
            romanized: None,
        }];
        let muxed = lrc_mux(primary, word_source);
        assert_eq!(muxed.len(), 1);
        assert!(muxed[0].words.is_some());
        assert_eq!(muxed[0].translation.as_deref(), Some("Halo dunia"));
    }

    /// Are the external providers still alive? Hits all four for real, so it is NOT in the default
    /// run (network test policy: network tests are opt-in, or `cargo test` fails offline):
    ///   cargo test -p duskytunes --lib -- --ignored --nocapture
    ///
    /// This exists because a provider that is *broken* and a provider that simply *has no lyrics
    /// for this track* both return `Ok(None)`, and nothing else in the chain can tell them apart:
    /// each one just falls through to the next. Netease and Kugou both shipped in PR #13 querying
    /// endpoints that answered an error for every track, and stayed unnoticed for exactly that
    /// reason. Run this after touching a provider, and whenever lyrics quietly get worse.
    ///
    /// **Read the output, don't just trust the pass.** It fails only when *every* provider is
    /// silent, because a single "no hit" is not proof of breakage: these are third-party
    /// catalogues, they drop tracks, and Kugou in particular throttles by IP and answers
    /// `total: 0` to everything for a while rather than returning an error. A provider that is
    /// genuinely dead prints "no hit" on every track you try, run after run.
    #[tokio::test]
    #[ignore = "hits four live lyrics APIs"]
    async fn providers_are_alive() {
        let req = LyricsRequest {
            video_id: "test".into(),
            title: "Shape of You".into(),
            artists: "Ed Sheeran".into(),
            album: None,
            duration: Some(233.0),
            source: None,
        };
        let mut alive = 0;
        for (name, hit) in [
            ("Boidu", boidu_get(&req).await),
            ("Netease Cloud Music", netease_get(&req).await),
            ("QQ Music", qqmusic_get(&req).await),
            ("Kugou", kugou_get(&req).await),
        ] {
            match hit {
                Ok(Some(l)) => {
                    println!("{name}: {} lines, synced={}", l.lines.len(), l.synced);
                    assert_eq!(l.source, name);
                    assert!(!l.lines.is_empty());
                    alive += 1;
                }
                // Transport errors never reach here: the providers collapse them into Ok(None),
                // which is exactly why a dead one is invisible in normal use.
                Ok(None) => println!("{name}: NO HIT"),
                Err(e) => println!("{name}: ERROR {e}"),
            }
        }
        assert!(alive > 0, "no lyrics from any provider (offline?)");

        // Boidu is the only provider carrying per-word timings, and the karaoke sweep renders
        // nothing without them. Checked here rather than in its own test: a second live test runs
        // concurrently with this one, and the added latency alone was enough to trip another
        // provider's 8s timeout and fail the run.
        let boidu = boidu_get(&req).await.unwrap().expect("Boidu hit");
        assert!(boidu.lines.iter().any(|l| l.words.is_some()));
    }
}
