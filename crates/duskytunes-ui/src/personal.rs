//! lib/personal.js: what was played, the shortcuts and the favourite artists. The daemon only
//! stores this blob; the interface keeps it, so every function here changes a plain JSON value.

use crate::app::text;
use serde_json::{json, Map, Value};

const MAX_PICKS: usize = 18;
const MAX_KEPT: usize = 100;

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Any stored value, made whole: a broken or older one loses only what cannot be read.
pub fn hydrate(raw: &Value) -> Value {
    let mut v = raw.as_object().cloned().unwrap_or_default();
    for k in ["picks", "saved", "pins", "dismissedSeeds"] {
        if !v.get(k).is_some_and(Value::is_array) {
            v.insert(k.into(), json!([]));
        }
    }
    for k in ["recent", "artists"] {
        if !v.get(k).is_some_and(Value::is_object) {
            v.insert(k.into(), json!({}));
        }
    }
    // `manual: false` marks tiles an old version added by itself.
    if let Some(p) = v.get_mut("picks").and_then(Value::as_array_mut) {
        p.retain(|t| {
            t.get("id").is_some_and(Value::is_string) && t.get("manual") != Some(&json!(false))
        });
    }
    if !v.get("home").is_some_and(Value::is_object) {
        v.insert("home".into(), json!({ "order": [], "hidden": [], "seen": [] }));
    }
    Value::Object(v)
}

fn map<'a>(p: &'a mut Value, k: &str) -> Option<&'a mut Map<String, Value>> {
    p.get_mut(k).and_then(Value::as_object_mut)
}
fn picks(p: &mut Value) -> Option<&mut Vec<Value>> {
    p.get_mut("picks").and_then(Value::as_array_mut)
}
fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}

/// Keep the hundred entries with the highest `by`, and always `new`: ranked by plays alone, a new
/// artist could never enter a full list.
fn cap(m: &mut Map<String, Value>, by: &str, new: &str) {
    if m.len() > MAX_KEPT {
        let mut all: Vec<(String, f64)> = m
            .iter()
            .map(|(k, v)| (k.clone(), if k == new { f64::MAX } else { num(v, by) }))
            .collect();
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        all[MAX_KEPT..].iter().for_each(|(k, _)| drop(m.remove(k)));
    }
}

pub fn note_recent(p: &mut Value, item: &Value, now: u64) {
    let id = text(item, "id").to_string();
    if id.is_empty() {
        return;
    }
    let mut entry = item.clone();
    entry["at"] = json!(now);
    if let Some(r) = map(p, "recent") {
        r.insert(id.clone(), entry);
        cap(r, "at", &id);
    }
}

/// The lead artist of a joined credit.
pub fn first_artist(s: &str) -> &str {
    let lower = s.to_ascii_lowercase();
    let word = [" feat.", " feat ", " ft.", " ft "].iter().filter_map(|w| lower.find(w));
    let end = s.find([',', '&', '\u{2022}']).into_iter().chain(word).min().unwrap_or(s.len());
    s[..end].trim()
}

/// A song began: the event's `videoId`, `title`, `artists`, `artistId`, `thumbnail`.
pub fn note_play(p: &mut Value, n: &Value, now: u64) {
    let (id, artists, artist_id) = (text(n, "videoId"), text(n, "artists"), text(n, "artistId"));
    let mut song = json!({ "kind": "song", "id": id, "title": text(n, "title"), "subtitle": artists, "thumbnail": text(n, "thumbnail") });
    if !artist_id.is_empty() {
        song["artistId"] = json!(artist_id);
    }
    note_recent(p, &song, now);
    touch_pick(p, id, now);
    if artists.is_empty() {
        return;
    }
    let key = if artist_id.is_empty() { artists } else { artist_id };
    if let Some(a) = map(p, "artists") {
        let count = a.get(key).map_or(0.0, |v| num(v, "count")) as u64 + 1;
        a.insert(
            key.into(),
            json!({ "name": first_artist(artists), "count": count, "lastPlayedAt": now }),
        );
        cap(a, "count", key);
    }
}

/// The YouTube artists played most.
pub fn top_artists(p: &Value, most: usize) -> Vec<String> {
    let all = p.get("artists").and_then(Value::as_object);
    let mut v: Vec<(&String, f64)> = all
        .into_iter()
        .flatten()
        .filter(|(k, _)| k.starts_with("UC"))
        .map(|(k, a)| (k, num(a, "count")))
        .collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.into_iter().take(most).map(|(k, _)| k.clone()).collect()
}

pub fn touch_pick(p: &mut Value, id: &str, now: u64) -> bool {
    let Some(t) = picks(p).and_then(|v| v.iter_mut().find(|t| text(t, "id") == id)) else {
        return false;
    };
    t["lastUsedAt"] = json!(now);
    true
}

/// False when it was a shortcut already. A full grid drops the one unused the longest.
pub fn add_pick(p: &mut Value, item: &Value, now: u64) -> bool {
    if touch_pick(p, text(item, "id"), now) {
        return false;
    }
    let mut t = item.clone();
    t["lastUsedAt"] = json!(now);
    if let Some(v) = picks(p) {
        v.push(t);
        while v.len() > MAX_PICKS {
            let old = (0..v.len())
                .min_by(|a, b| num(&v[*a], "lastUsedAt").total_cmp(&num(&v[*b], "lastUsedAt")));
            v.remove(old.unwrap_or(0));
        }
    }
    true
}

pub fn remove_pick(p: &mut Value, id: &str) {
    if let Some(v) = picks(p) {
        v.retain(|t| text(t, "id") != id);
    }
    if let Some(d) = p.get_mut("dismissedSeeds").and_then(Value::as_array_mut) {
        if !d.iter().any(|x| x == id) {
            d.push(json!(id));
        }
    }
}

/// After signing out: drop what only that account could open. Songs stay.
pub fn forget(p: &mut Value, spotify: bool) {
    if let Some(r) = map(p, "recent") {
        r.retain(|id, v| {
            let theirs = id.starts_with("spotify:");
            let own_list = text(v, "kind") == "playlist" && text(v, "subtitle").starts_with("Your");
            if spotify {
                !theirs
            } else {
                theirs || !(id == "LM" || id == "VLLM" || own_list)
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plays_are_counted_and_capped() {
        let mut p = hydrate(&Value::Null);
        for i in 0..120u64 {
            note_play(
                &mut p,
                &json!({ "videoId": format!("v{i}"), "title": "t", "artists": format!("A{i} feat. B") }),
                i,
            );
        }
        assert_eq!(
            (p["recent"].as_object().unwrap().len(), p["artists"].as_object().unwrap().len()),
            (100, 100)
        );
        assert!(p["recent"].get("v0").is_none() && p["recent"]["v119"]["at"] == 119);
        note_play(&mut p, &json!({ "videoId": "v119", "artists": "Z, Y", "artistId": "UC1" }), 500);
        note_play(&mut p, &json!({ "videoId": "v118", "artists": "Z, Y", "artistId": "UC1" }), 501);
        assert_eq!(p["artists"]["UC1"], json!({ "name": "Z", "count": 2, "lastPlayedAt": 501 }));
    }
    #[test]
    fn shortcuts_drop_the_stalest_and_remember_removals() {
        let mut p =
            hydrate(&json!({ "picks": [{ "id": "auto", "manual": false }, 3], "other": 1 }));
        assert_eq!((p["picks"].as_array().unwrap().len(), &p["other"]), (0, &json!(1)));
        for i in 0..19u64 {
            assert!(add_pick(&mut p, &json!({ "id": format!("p{i}") }), 10 + i));
        }
        assert!(!add_pick(&mut p, &json!({ "id": "p5" }), 99));
        let ids: Vec<_> =
            p["picks"].as_array().unwrap().iter().map(|t| text(t, "id").to_string()).collect();
        assert_eq!((ids.len(), ids.contains(&"p0".to_string())), (18, false));
        remove_pick(&mut p, "p5");
        assert_eq!(p["dismissedSeeds"], json!(["p5"]));
    }
    #[test]
    fn signing_out_forgets_only_that_account() {
        let mut p = hydrate(
            &json!({ "recent": { "LM": {}, "song": { "kind": "song" }, "spotify:x": { "subtitle": "Your list", "kind": "playlist" },
            "PL": { "kind": "playlist", "subtitle": "Your playlist" }, "PUB": { "kind": "playlist", "subtitle": "Chart" } } }),
        );
        forget(&mut p, false);
        assert_eq!(p["recent"].as_object().unwrap().keys().collect::<Vec<_>>().len(), 3);
        forget(&mut p, true);
        assert!(p["recent"].get("spotify:x").is_none() && p["recent"].get("PUB").is_some());
    }
    #[test]
    fn lead_artists() {
        for (s, a) in [
            ("Flume", "Flume"),
            ("Flume, Kai", "Flume"),
            ("A & B", "A"),
            ("Dr. Dre ft. Snoop", "Dr. Dre"),
            ("Left Feat. X", "Left"),
            ("", ""),
        ] {
            assert_eq!(first_artist(s), a);
        }
    }
}
