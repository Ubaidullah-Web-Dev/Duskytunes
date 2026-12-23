//! lib/recommendations.js: "Picked for you", ranked on this computer from the provider's own feed and
//! what was played here. Relevance first, then variety: each pick is weighed against those before.

use crate::app::text;
use crate::ids::provider_of;
use crate::personal::first_artist;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

const MOST: usize = 12;
const POOL: usize = 300;
const DAY: f64 = 86_400_000.0;
const LAMBDA: f64 = 0.72;

struct Artist {
    count: f64,
    last: f64,
    name: String,
}

struct Entry<'a> {
    item: &'a Value,
    rank: usize,
    worth: f64,
    artist: String,
    alike: f64,
}

fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}
fn fade(elapsed: f64, half_life: f64) -> f64 {
    if elapsed > 0.0 {
        2f64.powf(-elapsed / half_life)
    } else {
        1.0
    }
}
fn artist_key(it: &Value) -> String {
    let run = it
        .get("artistRuns")
        .and_then(Value::as_array)
        .and_then(|r| r.iter().map(|x| text(x, "id")).find(|i| !i.is_empty()));
    match (text(it, "artistId"), run, text(it, "kind")) {
        ("", Some(r), _) => r.into(),
        ("", None, "artist") => text(it, "id").into(),
        ("", None, _) => first_artist(text(it, "subtitle")).into(),
        (id, ..) => id.into(),
    }
}
pub fn provider_name(p: &str) -> &'static str {
    match p {
        "youtube" => "YouTube Music",
        "spotify" => "Spotify",
        "soundcloud" => "SoundCloud",
        _ => "your feed",
    }
}

/// The picks and a line saying where they came from.
pub fn build(
    sections: &[Value],
    personal: &Value,
    provider: &str,
    now: f64,
) -> (Vec<Value>, String) {
    let obj = |k: &str| personal.get(k).and_then(Value::as_object).into_iter().flatten();
    let recent: HashMap<&str, f64> = obj("recent")
        .filter(|(id, _)| provider_of(id) == provider)
        .map(|(id, r)| (id.as_str(), num(r, "at")))
        .collect();
    let artists: HashMap<&str, Artist> = obj("artists")
        .filter(|(k, a)| provider_of(k) == provider && num(a, "count") > 0.0)
        .map(|(k, a)| {
            (
                k.as_str(),
                Artist {
                    count: num(a, "count"),
                    last: num(a, "lastPlayedAt"),
                    name: text(a, "name").into(),
                },
            )
        })
        .collect();
    let mut by_name: HashMap<String, &Artist> = HashMap::new();
    for a in artists.values() {
        let n = first_artist(&a.name).to_lowercase();
        if !n.is_empty() && by_name.get(&n).is_none_or(|b| b.count < a.count) {
            by_name.insert(n, a);
        }
    }
    let most = artists.values().map(|a| a.count).fold(0.0, f64::max);
    let picks =
        personal.get("picks").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let pinned: HashSet<&str> = picks.iter().map(|p| text(p, "id")).collect();
    let pinned_artists: HashSet<String> = picks
        .iter()
        .filter(|p| provider_of(text(p, "id")) == provider)
        .map(artist_key)
        .filter(|k| !k.is_empty())
        .collect();
    let known = !recent.is_empty() || !artists.is_empty() || !pinned_artists.is_empty();

    let mut seen = HashSet::new();
    let all = sections.iter().filter_map(|s| s.get("items").and_then(Value::as_array)).flatten();
    let mut pool: Vec<Entry> = all
        .filter(|i| {
            matches!(text(i, "kind"), "song" | "album" | "playlist" | "artist")
                && !text(i, "title").trim().is_empty()
        })
        .filter(|i| {
            let id = text(i, "id");
            !id.is_empty() && seen.insert(id) && provider_of(id) == provider && !pinned.contains(id)
        })
        .take(POOL)
        .enumerate()
        .map(|(rank, item)| {
            let key = artist_key(item);
            let art = artists.get(key.as_str()).or_else(|| {
                by_name.get(&first_artist(text(item, "subtitle")).to_lowercase()).copied()
            });
            let liking = art.map_or(0.0, |a| a.count / most.max(1.0));
            let lately =
                art.filter(|a| a.last > 0.0).map_or(0.0, |a| fade(now - a.last, 14.0 * DAY));
            let heard = recent.get(text(item, "id")).map_or(0.0, |at| fade(now - at, 3.0 * DAY));
            let yes = |b: bool| f64::from(u8::from(b));
            let worth = 0.45 / (1.0 + 0.06 * rank as f64)
                + 0.40 * liking
                + 0.20 * lately
                + 0.15 * yes(pinned_artists.contains(&key))
                - 0.70 * heard
                - 0.30 * yes(text(item, "thumbnail").is_empty());
            let artist = art
                .filter(|a| !a.name.is_empty())
                .map_or(key.clone(), |a| first_artist(&a.name).into())
                .to_lowercase();
            Entry { item, rank, worth, artist, alike: 0.0 }
        })
        .collect();

    let mut out: Vec<Value> = Vec::new();
    while out.len() < MOST && !pool.is_empty() {
        let score = |e: &Entry| LAMBDA * e.worth - (1.0 - LAMBDA) * e.alike;
        let best = (0..pool.len())
            .max_by(|a, b| {
                let (a, b) = (&pool[*a], &pool[*b]);
                score(a)
                    .total_cmp(&score(b))
                    .then(a.worth.total_cmp(&b.worth))
                    .then(b.rank.cmp(&a.rank))
            })
            .unwrap_or(0);
        let e = pool.remove(best);
        for o in &mut pool {
            let same = if !e.artist.is_empty() && o.artist == e.artist {
                1.0
            } else if text(o.item, "kind") == text(e.item, "kind") {
                0.28
            } else {
                0.0
            };
            o.alike = o.alike.max(same);
        }
        out.push(e.item.clone());
    }
    let why = if known {
        "Based on your recent listening and shortcuts, with room for different artists. Ranked on your device.".into()
    } else {
        format!(
            "A varied selection from {}. Your listening will help shape future picks.",
            provider_name(provider)
        )
    };
    (out, why)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn song(id: &str, by: &str) -> Value {
        json!({ "kind": "song", "id": id, "title": id, "subtitle": by, "thumbnail": "t" })
    }
    fn ids(v: &[Value]) -> Vec<&str> {
        v.iter().map(|i| text(i, "id")).collect()
    }
    #[test]
    fn regulars_rise_and_what_just_played_sinks() {
        let feed = [
            json!({ "items": [song("a", "Nobody"), song("b", "Else"), song("c", "Flume"), song("d", "Other")] }),
        ];
        let me = json!({ "artists": { "Flume": { "name": "Flume", "count": 9, "lastPlayedAt": 1000.0 } }, "recent": { "a": { "at": 1000.0 } } });
        let (v, why) = build(&feed, &me, "youtube", 2000.0);
        assert_eq!((ids(&v)[0], *ids(&v).last().unwrap()), ("c", "a"));
        assert!(why.starts_with("Based on"));
    }
    #[test]
    fn a_new_listener_gets_the_feed_without_repeats_strangers_or_pins() {
        let feed = [
            json!({ "items": [song("a", "X"), song("a", "X"), song("spotify:track:1", "Y"), song("p", "Z"), json!({ "kind": "song", "id": "n" })] }),
        ];
        let (v, why) = build(&feed, &json!({}), "youtube", 0.0);
        assert_eq!(ids(&v), ["a", "p"]);
        assert!(why.starts_with("A varied"));
        assert_eq!(
            ids(&build(&feed, &json!({ "picks": [{ "id": "p" }] }), "youtube", 0.0).0),
            ["a"]
        );
        assert!(build(&[], &Value::Null, "tidal", 0.0).0.is_empty());
    }
    #[test]
    fn one_artist_does_not_fill_the_shelf() {
        let mut items: Vec<Value> = (0..20).map(|i| song(&format!("f{i}"), "Flume")).collect();
        items.push(json!({ "kind": "album", "id": "z", "title": "z", "subtitle": "Odd", "thumbnail": "t" }));
        let (v, _) = build(&[json!({ "items": items })], &json!({}), "youtube", 0.0);
        assert!(v.len() == 12 && ids(&v)[..3].contains(&"z"), "{:?}", ids(&v));
    }
}
