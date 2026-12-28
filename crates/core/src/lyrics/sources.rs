//! Asks several lyrics sources at once and compares their timing.
//!
//! Many songs exist in versions that start seconds apart, and sources often mix them up. LRCLIB
//! lists every copy it has with its length, so the copies as long as our recording can vote on when
//! the words really start.

use super::*;

/// Lyrics with the length of the recording they were timed for.
pub(super) struct Timed {
    pub lyrics: Lyrics,
    pub secs: Option<f64>,
}

async fn json(req: reqwest::RequestBuilder) -> Option<serde_json::Value> {
    let sent = req.header("User-Agent", LRCLIB_UA).timeout(Duration::from_secs(8)).send().await;
    let r = sent.ok()?.error_for_status().ok()?;
    r.json().await.ok()
}

fn query(req: &LyricsRequest, title: &'static str) -> Vec<(&'static str, String)> {
    let mut q = vec![(title, req.title.clone()), ("artist", req.artists.clone())];
    if let Some(a) = &req.album {
        q.push(("album", a.clone()));
    }
    if let Some(d) = req.duration.filter(|d| *d > 0.0) {
        q.push(("duration", format!("{}", d.round() as i64)));
    }
    q
}

/// LyricsPlus passes on what Apple, QQ, Deezer and Musixmatch have, often timed by the syllable.
pub(super) async fn lyricsplus(req: &LyricsRequest) -> Option<Timed> {
    let url = "https://lyricsplus.binimum.org/v2/lyrics/get";
    from_lyricsplus(&json(crate::http::client().get(url).query(&query(req, "title"))).await?)
}
fn from_lyricsplus(v: &serde_json::Value) -> Option<Timed> {
    let ms = |v: &serde_json::Value, k: &str| {
        v.get(k)?.as_f64().filter(|n| *n >= 0.0).map(|n| n.round() as u64)
    };
    let part = |v: &serde_json::Value| {
        let from = ms(v, "time")?;
        let text = v.get("text")?.as_str()?.to_owned();
        Some(LyricWord { text, start_ms: from, end_ms: from + ms(v, "duration").unwrap_or(0) })
    };
    let lines = v.get("lyrics")?.as_array()?.iter().filter_map(|l| {
        let whole = part(l)?;
        let words: Vec<_> = l
            .get("syllabus")
            .and_then(|s| s.as_array())
            .into_iter()
            .flatten()
            .filter_map(part)
            .collect();
        Some(LyricLine {
            end_time_ms: (whole.end_ms > whole.start_ms).then_some(whole.end_ms),
            words: (!words.is_empty()).then_some(words),
            ..LyricLine::simple(Some(whole.start_ms), whole.text.trim().to_owned())
        })
    });
    let by = v.pointer("/metadata/source").and_then(|s| s.as_str()).unwrap_or("LyricsPlus");
    let lyrics = from_parsed(by, lines.collect())?;
    let secs = v.pointer("/metadata/totalDuration").and_then(|d| d.as_str()).and_then(seconds);
    Some(Timed { lyrics, secs })
}

/// `3:21.570` as seconds.
fn seconds(s: &str) -> Option<f64> {
    s.split(':').try_fold(0.0, |all, p| Some(all * 60.0 + p.trim().parse::<f64>().ok()?))
}
/// How long the recording of a TTML file is.
pub(super) fn ttml_secs(ttml: &str) -> Option<f64> {
    let body = &ttml[ttml.find("<body")?..];
    seconds(&parse_xml_attr(&body[..body.find('>')?], "dur")?)
}

/// Unison: lyrics made and rated by its users.
pub(super) async fn unison(req: &LyricsRequest) -> Option<Timed> {
    let url = "https://unison.boidu.dev/lyrics";
    let v = json(crate::http::client().get(url).query(&query(req, "song"))).await?;
    let text = v.pointer("/data/lyrics")?.as_str()?;
    let lyrics = from_parsed("Unison", parse_lrc_or_ttml(text))?;
    Some(Timed { lyrics, secs: ttml_secs(text) })
}

/// Words without times, for when nobody else has the song.
pub(super) async fn ovh(req: &LyricsRequest) -> Option<Lyrics> {
    let r = plainer(req);
    let (by, name) = (urlencoding::encode(&r.artists), urlencoding::encode(&r.title));
    let v = json(crate::http::client().get(format!("https://api.lyrics.ovh/v1/{by}/{name}")));
    plain_from_text(v.await?.get("lyrics")?.as_str(), "lyrics.ovh")
}

/// All timed copies on LRCLIB that are as long as our recording.
async fn copies(req: &LyricsRequest, ours: f64) -> Vec<Timed> {
    let look = |title: String, by: String| async move {
        let q = [("track_name", title), ("artist_name", by)];
        let v = json(crate::http::client().get(format!("{LRCLIB_ROOT}/search")).query(&q)).await?;
        serde_json::from_value::<Vec<LrclibTrack>>(v).ok()
    };
    let r = plainer(req);
    let list = look(r.title, r.artists).await.unwrap_or_default();
    let mut out: Vec<Timed> = Vec::new();
    for t in list {
        let Some(secs) = t.duration.filter(|d| (d - ours).abs() <= 2.5) else { continue };
        let Some(lyrics) = lrclib_to_lyrics(&t).filter(|l| l.synced) else { continue };
        // The same file is often uploaded again. That is one opinion, not several.
        let sign = |l: &Lyrics| l.lines.iter().filter_map(|l| l.time_ms).sum::<u64>();
        if !out.iter().any(|o| sign(&o.lyrics) == sign(&lyrics)) {
            out.push(Timed { lyrics, secs: Some(secs) });
        }
    }
    out
}

/// How many ms later `other` sings the words of `mine`, if the two are the same song all along.
fn apart(mine: &[LyricLine], other: &[LyricLine]) -> Option<i64> {
    const SAME: i64 = 400;
    let keys = |l: &[LyricLine]| -> Vec<(i64, String)> {
        l.iter()
            .filter_map(|l| Some((l.time_ms? as i64, bare(&l.text))).filter(|(_, k)| !k.is_empty()))
            .collect()
    };
    let (a, b) = (keys(mine), keys(other));
    let mut off = Vec::new();
    for (at, k) in &a {
        let begins = |o: &str| o == k || (o.len() > 7 && k.starts_with(o));
        off.extend(b.iter().filter(|(_, o)| begins(o)).map(|(t, _)| t - at));
    }
    off.sort_unstable();
    // A chorus matches in many places, but only the true distance fits most of the lines.
    let mut best: Option<(usize, i64)> = None;
    for i in 0..off.len() {
        let n = off[i..].iter().take_while(|d| **d - off[i] <= SAME).count();
        let mid = off[i + n / 2];
        if best.is_none_or(|(m, d)| n > m || (n == m && mid.abs() < d.abs())) {
            best = Some((n, mid));
        }
    }
    let least = (a.len().min(b.len()) * 2 / 5).max(3);
    best.filter(|(n, _)| *n >= least).map(|(_, d)| d)
}

/// What most of `copies` say `mine` is off by: how many agree, of how many, and by how much.
fn vote(mine: &[LyricLine], copies: &[Timed]) -> (usize, usize, i64) {
    let mut off: Vec<i64> =
        copies.iter().filter_map(|c| apart(mine, &c.lyrics.lines)).collect::<Vec<_>>();
    off.sort_unstable();
    let mut best = (0, off.len(), 0i64);
    for i in 0..off.len() {
        let n = off[i..].iter().take_while(|d| **d - off[i] <= 700).count();
        let mid = off[i + n / 2];
        if n > best.0 || (n == best.0 && mid.abs() < best.2.abs()) {
            best = (n, off.len(), mid);
        }
    }
    best
}

fn moved(lines: &mut [LyricLine], by: i64) {
    let to = |ms: &mut u64| *ms = ms.saturating_add_signed(by);
    for l in lines {
        l.time_ms.iter_mut().chain(l.end_time_ms.iter_mut()).for_each(to);
        for w in l.words.iter_mut().flatten() {
            to(&mut w.start_ms);
            to(&mut w.end_ms);
        }
    }
}

fn bare(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Sets lines without word times to when most of `copies` hear them. Sources that only time whole
/// lines often show them half a second early. Copies also split long lines, which tells when the
/// second half starts.
fn tighten(lines: &mut [LyricLine], copies: &[Timed]) {
    const NEAR: i64 = 1100;
    let copies: Vec<Vec<(i64, String)>> = copies
        .iter()
        .filter(|c| apart(lines, &c.lyrics.lines).is_some_and(|d| d.abs() <= 700))
        .map(|c| {
            let l = c.lyrics.lines.iter();
            l.filter_map(|l| Some((l.time_ms? as i64, bare(&l.text))))
                .filter(|(_, k)| !k.is_empty())
                .collect()
        })
        .collect();
    if copies.len() < 2 {
        return;
    }
    let middle = |mut v: Vec<i64>| {
        v.sort_unstable();
        // Only when they agree. Otherwise nobody really knows.
        (v.len() >= 2 && v[v.len() * 3 / 4] - v[v.len() / 4] <= 350).then(|| v[v.len() / 2])
    };
    let mut from = 0;
    for i in 0..lines.len() {
        let next = lines.get(i + 1).and_then(|l| l.time_ms).unwrap_or(u64::MAX);
        let l = &mut lines[i];
        let (Some(at), key) = (l.time_ms.map(|t| t as i64), bare(&l.text)) else { continue };
        if key.is_empty() || l.words.is_some() {
            continue;
        }
        let mut starts = Vec::new();
        let mut parts: Vec<(usize, Vec<i64>)> = Vec::new();
        for c in &copies {
            let hit = (0..c.len())
                .filter(|j| (c[*j].0 - at).abs() <= NEAR && key.starts_with(c[*j].1.as_str()))
                .min_by_key(|j| (c[*j].0 - at).abs());
            let Some(mut j) = hit else { continue };
            starts.push(c[j].0);
            let mut done = c[j].1.len();
            while done < key.len() {
                j += 1;
                let Some((t, k)) = c.get(j).filter(|c| key[done..].starts_with(c.1.as_str()))
                else {
                    break;
                };
                match parts.iter_mut().find(|p| p.0 == done) {
                    Some(p) => p.1.push(*t),
                    None => parts.push((done, vec![*t])),
                }
                done += k.len();
            }
        }
        let start = middle(starts).unwrap_or(at).max(from);
        l.time_ms = Some(start as u64);
        from = start + 1;
        parts.sort_by_key(|p| p.0);
        let parts: Vec<(usize, i64)> = (parts.into_iter())
            .filter_map(|(n, t)| Some((n, middle(t)?)))
            .filter(|(_, t)| *t > start + 200 && (*t as u64) < next)
            .collect();
        let end = l.end_time_ms.unwrap_or(next).min(next).max(start as u64 + 500);
        if !parts.is_empty() && end != u64::MAX {
            l.words = phrases(&l.text, start as u64, &parts, end);
        }
    }
}

/// The line cut where each part begins. `parts`: how many letters come before it, and when.
fn phrases(text: &str, at: u64, parts: &[(usize, i64)], end: u64) -> Option<Vec<LyricWord>> {
    let mut out = vec![LyricWord { text: String::new(), start_ms: at, end_ms: end }];
    let (mut seen, mut k) = (0, 0);
    for word in text.split_whitespace() {
        if parts.get(k).is_some_and(|p| p.0 == seen) {
            let t = parts[k].1 as u64;
            out.last_mut()?.end_ms = t;
            out.push(LyricWord { text: String::new(), start_ms: t, end_ms: end.max(t + 300) });
            k += 1;
        }
        seen += bare(word).len();
        let last = &mut out.last_mut()?.text;
        last.push_str(word);
        last.push(' ');
    }
    (k == parts.len()).then_some(out)
}

/// How much two lines are the same, from 0 to 1. Sources spell the same words differently.
fn alike(a: &str, b: &str) -> f32 {
    let pairs = |s: &str| -> Vec<(char, char)> {
        let c: Vec<char> = s.chars().collect();
        c.windows(2).map(|w| (w[0], w[1])).collect()
    };
    let (a, mut b) = (pairs(a), pairs(b));
    let all = a.len() + b.len();
    let mut same = 0;
    for p in &a {
        if let Some(i) = b.iter().position(|q| q == p) {
            b.swap_remove(i);
            same += 1;
        }
    }
    2.0 * same as f32 / all.max(1) as f32
}

/// Whether nearly all of `part` stands in `whole`.
fn holds(whole: &str, part: &str) -> bool {
    let n = part.chars().count();
    let all: Vec<char> = whole.chars().collect();
    if all.len() < n {
        return false;
    }
    (0..=all.len() - n).any(|i| alike(&all[i..i + n].iter().collect::<String>(), part) > 0.7)
}

/// How many lines of `official` are also in `l` at about the same time, as a part of all.
fn follows(l: &[LyricLine], official: &[LyricLine]) -> f32 {
    let keys = |l: &[LyricLine]| -> Vec<(i64, String)> {
        l.iter()
            .filter_map(|l| Some((l.time_ms? as i64, bare(&l.text))))
            .filter(|(_, k)| k.chars().count() > 1)
            .collect()
    };
    let (a, b) = (keys(l), keys(official));
    let near = |(at, k): &&(i64, String)| {
        a.iter().enumerate().any(|(i, (t, o))| {
            // Some sources join two short lines, and the second half is sung later.
            let end = a.get(i + 1).map_or(t + 6000, |n| n.0);
            let same = (t - at).abs() <= 2200 && (alike(o, k) > 0.6 || k.contains(o));
            same || ((t - 2200)..(end + 1200)).contains(at) && holds(o, k)
        })
    };
    b.iter().filter(near).count() as f32 / b.len().max(1) as f32
}

/// Mistakes are copied from source to source, and then most of them agree on the words of another
/// cut. YouTube's own lyrics belong to exactly this recording: if they tell something else for a
/// while and one of the copies says the same, that copy is right. Its words get their times from
/// the same lines of the first choice.
fn refereed(mine: Lyrics, copies: &[Timed], official: &[LyricLine]) -> Lyrics {
    if official.len() < 8 {
        return mine;
    }
    let own = follows(&mine.lines, official);
    let other = copies.iter().map(|c| (follows(&c.lyrics.lines, official), c)).reduce(|a, b| {
        if b.0 > a.0 {
            b
        } else {
            a
        }
    });
    let Some((theirs, copy)) = other.filter(|(k, _)| own < 0.88 && *k >= own + 0.1) else {
        return mine;
    };
    tracing::debug!(own, theirs, "lyrics: another copy fits this recording better");
    let mut l = copy.lyrics.clone();
    if has_words(&mine) {
        super::lend_words(&mut l.lines, &mine.lines);
        repeat_words(&mut l.lines, &mine.lines);
        l.source = mine.source;
    } else {
        tighten(&mut l.lines, copies);
    }
    l
}

/// Lines that still have no word times get them from wherever else the same words are sung.
fn repeat_words(lines: &mut [LyricLine], sung: &[LyricLine]) {
    let known: Vec<(String, &Vec<LyricWord>)> =
        sung.iter().filter_map(|l| Some((bare(&l.text), l.words.as_ref()?))).collect();
    for i in 0..lines.len() {
        let next = lines.get(i + 1).and_then(|l| l.time_ms).unwrap_or(u64::MAX);
        let l = &mut lines[i];
        let (Some(at), key) = (l.time_ms, bare(&l.text)) else { continue };
        if l.words.is_some() || key.is_empty() {
            continue;
        }
        let best = known.iter().map(|(k, w)| (alike(k, &key), w)).filter(|(k, _)| *k > 0.8);
        let Some((_, words)) = best.reduce(|a, b| if b.0 > a.0 { b } else { a }) else { continue };
        let text: Vec<&str> = l.text.split_whitespace().collect();
        let (Some(first), Some(last)) = (words.first(), words.last()) else { continue };
        if text.len() != words.len() {
            continue;
        }
        // Squeezed when there is less time here.
        let long = last.end_ms.saturating_sub(first.start_ms).max(1);
        let k = (next.saturating_sub(at) as f64 / long as f64).min(1.0);
        let to = |ms: u64| at + (ms.saturating_sub(first.start_ms) as f64 * k) as u64;
        let words = words.iter().zip(text).map(|(w, t)| LyricWord {
            text: format!("{t} "),
            start_ms: to(w.start_ms),
            end_ms: to(w.end_ms),
        });
        l.words = Some(words.collect());
    }
}

/// Picks the best of `found` and corrects its start where the copies agree that it is off.
fn settle(mut found: Vec<Timed>, copies: Vec<Timed>, ours: Option<f64>) -> Option<Lyrics> {
    let Some(ours) = ours else { return found.into_iter().next().map(|t| t.lyrics) };
    let fits = |t: &Timed| t.secs.is_none_or(|s| (s - ours).abs() <= 2.5);
    found.retain(|t| t.lyrics.synced);
    // Stable: between equals the earlier source wins.
    found.sort_by_key(|t| (!fits(t), !has_words(&t.lyrics)));
    let Some(best) = found.into_iter().next() else {
        let (_, i) = (0..copies.len())
            .map(|i| {
                let (n, _, off) = vote(&copies[i].lyrics.lines, &copies);
                ((if off.abs() <= 700 { n } else { 0 }, std::cmp::Reverse(i)), i)
            })
            .max()?;
        let mut l = copies[i].lyrics.clone();
        tighten(&mut l.lines, &copies);
        return Some(l);
    };
    let right = fits(&best) && best.secs.is_some();
    let mut l = best.lyrics;
    let (n, of, off) = vote(&l.lines, &copies);
    let sure = if right { n >= 3 && n * 3 >= of * 2 } else { n >= 1 && n * 2 > of };
    if off.abs() > 350 && sure {
        tracing::debug!(off, votes = n, of, "lyrics: moved to fit this recording");
        moved(&mut l.lines, off);
    } else if n == 0 && best.secs.is_some_and(|s| (s - ours).abs() > 2.5) {
        l.timing = Some(Timing::Borrowed);
    }
    if !has_words(&l) {
        tighten(&mut l.lines, &copies);
    }
    Some(l)
}

/// The timed lyrics the sources agree on. `words`: whether the ones that time words may be asked.
/// `official`: the lines YouTube has for this recording.
pub(super) async fn agreed(
    req: &LyricsRequest,
    words: bool,
    official: impl std::future::Future<Output = Vec<LyricLine>>,
) -> Option<Lyrics> {
    let ours = req.duration.filter(|d| *d > 0.0);
    let sung = async {
        if !words {
            return Vec::new();
        }
        let plain = plainer(req);
        let shorter = (&plain.title, &plain.artists) != (&req.title, &req.artists);
        let boidu = async {
            match boidu_timed(req).await {
                None if shorter => boidu_timed(&plain).await,
                hit => hit,
            }
        };
        let (a, b, c) = tokio::join!(lyricsplus(&plain), boidu, unison(&plain));
        [a, b, c].into_iter().flatten().collect()
    };
    let known = async {
        match ours {
            Some(d) => copies(req, d).await,
            None => Vec::new(),
        }
    };
    let (found, copies, official) = tokio::join!(sung, known, official);
    let copied = copies.iter().map(|c| Timed { lyrics: c.lyrics.clone(), secs: c.secs }).collect();
    Some(refereed(settle(found, copied, ours)?, &copies, &official))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn song(from: u64, secs: f64) -> Timed {
        let lines = ["Ooh, baby", "I feel right", "Love might bring us back", "I feel so good"];
        let lines = (0..12)
            .map(|i| {
                let at = from + i as u64 * 4100 + (i as u64 % 3) * 700;
                LyricLine::simple(Some(at), lines[i % 4].into())
            })
            .collect();
        Timed { lyrics: from_parsed("t", lines).unwrap(), secs: Some(secs) }
    }
    fn start(l: Option<Lyrics>) -> u64 {
        l.unwrap().lines[0].time_ms.unwrap()
    }

    #[test]
    fn the_copies_correct_a_wrong_cut_but_not_a_right_one() {
        let copies = || vec![song(62_000, 403.0), song(47_300, 403.0), song(62_100, 402.0)];
        // Timed for the radio edit: moved to where this recording starts.
        assert_eq!(start(settle(vec![song(46_400, 261.0)], copies(), Some(402.3))), 62_100);
        // Nearly right: only fine-tuned, and the odd wrong copy is ignored.
        assert_eq!(start(settle(vec![song(61_800, 402.3)], copies(), Some(402.3))), 62_100);
        // Only copies: one of those that agree.
        assert_eq!(start(settle(Vec::new(), copies(), Some(402.3))), 62_100);
    }

    #[test]
    fn early_lines_wait_and_long_ones_learn_where_their_second_half_starts() {
        let line = |at: u64, s: &str| LyricLine::simple(Some(at), s.into());
        let mut ours = vec![
            line(61_741, "Ooh, baby"),
            line(65_966, "I feel right, the music sounds better"),
            line(73_439, "Love might bring us back"),
            line(81_300, "Nothing else to say"),
            line(85_200, "Tell me what you want"),
        ];
        let copy = |by: u64| Timed {
            lyrics: from_parsed(
                "t",
                vec![
                    line(61_900 + by, "Ooh baby"),
                    line(65_950 + by, "I feel right"),
                    line(67_350 + by, "The music sounds better"),
                    line(73_950 + by, "Love might bring us back"),
                    line(81_300 + by, "Nothing else to say"),
                    line(85_200 + by, "Tell me what you want"),
                ],
            )
            .unwrap(),
            secs: Some(402.0),
        };
        tighten(&mut ours, &[copy(0), copy(20), copy(40)]);
        let at: Vec<_> = ours.iter().map(|l| l.time_ms.unwrap()).collect();
        assert_eq!(at, [61_920, 65_970, 73_970, 81_320, 85_220]);
        let w = ours[1].words.as_ref().unwrap();
        assert_eq!((w[0].text.as_str(), w[0].end_ms), ("I feel right, ", 67_370));
        assert_eq!((w[1].text.as_str(), w[1].start_ms), ("the music sounds better ", 67_370));
        assert!(ours[0].words.is_none());
    }

    #[test]
    fn a_mistake_most_copies_share_is_found() {
        let verse = ["Gazing at the stars", "Holding you until sunrise", "Sleeping till midnight"];
        let hook = ["Get up on the floor", "Dancin' all night long"];
        let song = |second: &[&str], by: u64| {
            let all = hook.iter().chain(&hook).chain(&verse).chain(second).chain(&verse);
            let lines = all
                .enumerate()
                .map(|(i, s)| LyricLine::simple(Some(1000 + by + i as u64 * 2000), s.to_string()));
            from_parsed("t", lines.collect()).unwrap()
        };
        let wrong = ["Every time I look", "That smile was mine", "Do you know", "You are the best"];
        let right = [
            "Get up on the floor",
            "Dancin' all night long",
            "Get up on the floor",
            "Dancin' all night long",
        ];
        let timed = |lyrics: Lyrics| Timed { lyrics, secs: Some(30.0) };
        let mut mine = song(&wrong, 0);
        for l in &mut mine.lines {
            let at = l.time_ms.unwrap();
            let words = l.text.split_whitespace().enumerate();
            let word = |(i, t): (usize, &str)| LyricWord {
                text: format!("{t} "),
                start_ms: at + i as u64 * 300,
                end_ms: at + i as u64 * 300 + 300,
            };
            l.words = Some(words.map(word).collect());
        }
        let copies = [timed(song(&wrong, 40)), timed(song(&right, 80)), timed(song(&wrong, 90))];
        // YouTube only knows whole seconds, and spells a little differently.
        let mut official = song(&right, 0).lines;
        official.iter_mut().for_each(|l| l.text = l.text.replace("Dancin'", "Dancing"));
        let l = refereed(mine.clone(), &copies, &official);
        assert_eq!(l.lines[7].text, "Get up on the floor");
        let w = l.lines[7].words.as_ref().unwrap();
        assert_eq!((w.len(), w[1].start_ms - w[0].start_ms), (5, 300));
        assert_eq!(Some(w[0].start_ms), l.lines[7].time_ms);
        // Nobody else says so: nothing is changed. And neither if there is nothing to compare.
        let l = refereed(mine.clone(), &copies[..1], &official);
        assert_eq!(l.lines[7].text, "Every time I look");
        assert_eq!(refereed(mine, &copies, &[]).lines[7].text, "Every time I look");
        // Two short lines that somebody joined are still the same song.
        let short = song(&right, 0).lines;
        let long: Vec<_> = short
            .chunks(2)
            .map(|l| {
                let text: Vec<_> = l.iter().map(|l| l.text.as_str()).collect();
                LyricLine::simple(l[0].time_ms, text.join(", "))
            })
            .collect();
        assert!(follows(&long, &official) > 0.95, "{}", follows(&long, &official));
        assert!(follows(&song(&wrong, 0).lines, &official) < 0.8);
    }

    #[test]
    fn a_wrong_cut_nobody_can_correct_says_so() {
        let l = settle(vec![song(46_400, 261.0)], Vec::new(), Some(402.3)).unwrap();
        assert_eq!(l.timing, Some(Timing::Borrowed));
        assert!(settle(Vec::new(), Vec::new(), Some(100.0)).is_none());
    }

    #[tokio::test]
    #[ignore = "asks the real sources"]
    async fn real_songs() {
        for (title, artists, d) in [
            ("Music Sounds Better With You", "Stardust", 403.0),
            ("Music Sounds Better With You", "Stardust", 261.0),
            ("Blinding Lights", "The Weeknd", 201.0),
            ("Instant Crush (feat. Julian Casablancas)", "Daft Punk", 338.0),
            ("Tum Hi Ho", "Arijit Singh", 262.0),
        ] {
            let req = LyricsRequest {
                video_id: "x".into(),
                title: title.into(),
                artists: artists.into(),
                album: None,
                duration: Some(d),
                source: None,
            };
            let t = std::time::Instant::now();
            let l = agreed(&req, true, async { Vec::new() }).await;
            println!("{title} {d} in {:?}", t.elapsed());
            if let Some(l) = l {
                let first: Vec<_> = l.lines.iter().take(3).map(|l| (l.time_ms, &l.text)).collect();
                println!("   {} words={} {:?} {first:?}", l.source, has_words(&l), l.timing);
            }
            for c in copies(&req, d).await {
                let off = l_off(&req, &c).await;
                println!("   copy {:?} {:?} off {off:?}", c.secs, c.lyrics.lines[0].time_ms);
            }
        }
    }
    async fn l_off(req: &LyricsRequest, c: &Timed) -> Option<i64> {
        apart(&lyricsplus(&plainer(req)).await?.lyrics.lines, &c.lyrics.lines)
    }

    #[test]
    fn reads_lyricsplus() {
        let v = serde_json::json!({
            "metadata": { "source": "Apple", "totalDuration": "3:21.570" },
            "lyrics": [{ "time": 100, "duration": 900, "text": "Hello there",
                "syllabus": [{ "time": 100, "duration": 300, "text": "Hello " },
                             { "time": 400, "duration": 600, "text": "there" }] }]
        });
        let t = from_lyricsplus(&v).unwrap();
        assert!((t.secs.unwrap() - 201.57).abs() < 0.001 && t.lyrics.source == "Apple");
        let l = &t.lyrics.lines[0];
        assert_eq!((l.time_ms, l.end_time_ms), (Some(100), Some(1000)));
        assert_eq!(l.words.as_ref().unwrap()[1].end_ms, 1000);
        let d = ttml_secs(r#"<tt><body dur="6:42.285"><div>"#).unwrap();
        assert!((d - 402.285).abs() < 0.001);
    }
}
