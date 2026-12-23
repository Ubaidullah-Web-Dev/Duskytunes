//! Spotify Soloist: when chosen in Settings, Spotify's own player does the playing and this window
//! only steers it. The daemon forwards its news as `soloist-event`; `soloist_control` commands it.

use crate::app::text;
use crate::playback::{clamp_position, fmt_time, Playback};
use serde_json::{json, Value};

#[derive(Default)]
pub struct Soloist {
    pub on: bool,
    pub loading: bool,
    pub error: String,
}

/// Events of the built-in player, which would overwrite what Spotify plays.
pub const OURS: [&str; 8] = [
    "now-playing",
    "position",
    "duration",
    "playback-state",
    "queue-changed",
    "queue-index",
    "volume",
    "rating",
];

fn id_of(v: Option<&Value>) -> String {
    let get = |k: &str| v.map(|v| text(v, k)).filter(|s| !s.is_empty());
    ["video_id", "videoId", "uri", "id"].into_iter().find_map(get).unwrap_or_default().into()
}

/// A playback request as Soloist's own; `None` leaves it as it is.
pub fn route(pb: &mut Playback, method: &str, p: &Value) -> Option<Result<Value, &'static str>> {
    let track = |id: String, why| if id.starts_with("spotify:track:") { Ok(id) } else { Err(why) };
    let num = |k: &str| p.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let act = |action: &str, args: Value| Ok(json!({ "action": action, "args": args }));
    Some(match method {
        "play" => track(id_of(p.get("item")), "Spotify Soloist can play Spotify tracks only")
            .and_then(|u| act("play", json!({ "uri": u }))),
        "play_playlist" => {
            let rows =
                p.get("items").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
            let u = id_of(rows.get(num("start") as usize).or(rows.first()));
            if u.starts_with("spotify:") {
                act("play", json!({ "uri": u }))
            } else {
                Err("No Spotify tracks to play")
            }
        }
        "play_index" => track(
            id_of(pb.queue_items.get(num("index") as usize)),
            "Spotify queue item unavailable",
        )
        .and_then(|u| act("play", json!({ "uri": u }))),
        "toggle_pause" => act(if pb.paused { "play" } else { "pause" }, json!({})),
        "next_track" => act("skip_next", json!({})),
        "prev_track" => act("skip_prev", json!({})),
        "seek" => {
            act("seek", json!({ "positionMs": (num("position") * 1000.0).round().max(0.0) as u64 }))
        }
        "set_volume" => {
            act("volume", json!({ "volume": num("volume").round().clamp(0.0, 100.0) as u64 }))
        }
        "toggle_shuffle" => {
            pb.shuffle = !pb.shuffle;
            act("shuffle", json!({ "enabled": pb.shuffle }))
        }
        "set_repeat" => act(
            "repeat",
            json!({ "mode": match text(p, "mode") { "one" => "track", "all" => "context", _ => "off" } }),
        ),
        "add_to_queue" | "play_next" => {
            let first = p.get("items").and_then(Value::as_array).and_then(|r| r.first());
            track(id_of(first), "Soloist queue accepts Spotify tracks only")
                .and_then(|u| act("add_to_queue", json!({ "uri": u })))
        }
        "move_in_queue" | "remove_from_queue" | "clear_queued" | "set_stop_after_current" => {
            Err("This queue operation is not supported by Spotify Soloist")
        }
        _ => return None,
    })
}

fn clock(ms: f64) -> String {
    fmt_time((ms / 1000.0).round())
}

pub fn track(pb: &mut Playback, n: &Value) {
    if text(n, "videoId").is_empty() {
        return;
    }
    let ms = |k: &str| n.get(k).and_then(Value::as_f64).unwrap_or(0.0).max(0.0);
    let title = if text(n, "title").is_empty() { "Unknown track" } else { text(n, "title") };
    let now = json!({ "videoId": text(n, "videoId"), "title": title, "artists": text(n, "artists"), "album": text(n, "album"),
        "thumbnail": text(n, "thumbnail"), "duration": clock(ms("durationMs")), "rating": "indifferent" });
    pb.duration = ms("durationMs") / 1000.0;
    pb.position = clamp_position(pb.duration, ms("positionMs") / 1000.0);
    pb.paused = n.get("paused").and_then(Value::as_bool).unwrap_or(false);
    if let Some(v) = n.get("volume").and_then(Value::as_f64).filter(|_| !pb.vol_drag) {
        pb.volume = v;
    }
    pb.now = Some(now);
    if id_of(pb.queue_items.first()) != text(n, "videoId") {
        pb.queue_items = vec![row(pb)];
    }
    pb.current_index = 0;
}

fn row(pb: &Playback) -> Value {
    let n = pb.now.as_ref().unwrap_or(&Value::Null);
    json!({ "video_id": text(n, "videoId"), "title": text(n, "title"), "artists": text(n, "artists"), "thumbnail": text(n, "thumbnail"), "duration": text(n, "duration") })
}

pub fn options(pb: &mut Playback, o: &Value) {
    if let Some(s) = o.get("shuffle").and_then(Value::as_bool) {
        pb.shuffle = s;
    }
    pb.repeat = match text(o, "repeat") {
        "track" | "one" => "one",
        "context" | "all" => "all",
        _ => "off",
    }
    .into();
}

/// Soloist's own queue, in Spotify's nested shape, after the playing track.
pub fn queue(pb: &mut Playback, src: &Value) {
    let found = ["queue", "items", "tracks", "next_tracks"].iter().find_map(|k| src.get(*k));
    let rows = found.and_then(|v| {
        v.as_array().or_else(|| v.get("items").or(v.get("tracks")).and_then(Value::as_array))
    });
    let mut out: Vec<Value> = pb.now.iter().map(|_| row(pb)).collect();
    for r in rows.into_iter().flatten() {
        let it = r.get("item").or(r.get("track")).unwrap_or(r);
        let id = ["uri", "video_id", "videoId"]
            .into_iter()
            .map(|k| text(it, k))
            .find(|s| !s.is_empty())
            .unwrap_or_default();
        if !id.starts_with("spotify:track:")
            || out.first().is_some_and(|f| text(f, "video_id") == id)
        {
            continue;
        }
        let dec = it.get("decorations").unwrap_or(&Value::Null);
        let at = |p: &str| dec.pointer(p).and_then(Value::as_str).unwrap_or_default();
        let names: Vec<&str> = dec
            .get("creators")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|c| c.pointer("/entity/decorations/identity/name").and_then(Value::as_str))
            .collect();
        let covers = dec
            .pointer("/visual_identity/cover")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default();
        let cover = covers
            .iter()
            .find(|c| text(c, "size") == "large")
            .or(covers.last())
            .map(|c| text(c, "url"))
            .unwrap_or(text(it, "thumbnail"));
        let or = |a: &str, b: &str| if a.is_empty() { b.to_string() } else { a.to_string() };
        out.push(json!({
            "video_id": id,
            "title": or(&or(at("/identity/name"), text(it, "title")), "Unknown track"),
            "artists": or(&names.join(", "), text(it, "artists")),
            "thumbnail": cover,
            "duration": clock(dec.pointer("/playback/duration_ms").and_then(Value::as_f64).unwrap_or(0.0)),
        }));
    }
    (pb.queue_items, pb.current_index) = (out, 0);
    pb.source_name = "Spotify".into();
}

/// True when the player should be asked again.
pub fn event(pb: &mut Playback, e: &Value) -> bool {
    let src = e.get("source").unwrap_or(&Value::Null);
    match text(e, "kind") {
        "playback_state" => {
            if let Some(n) = e.get("now") {
                track(pb, n);
            }
            if let Some(o) = src.get("options") {
                options(pb, o);
            }
        }
        "position_sync" => {
            if let Some(ms) = src.pointer("/position/position_ms").and_then(Value::as_f64) {
                pb.position = clamp_position(pb.duration, ms / 1000.0);
            }
        }
        "playback_changed" => pb.paused = text(src, "status") != "playing",
        "volume_changed" => {
            if let Some(v) = src.get("volume").and_then(Value::as_f64).filter(|_| !pb.vol_drag) {
                pb.volume = v;
            }
        }
        "queue_changed" => queue(pb, src),
        "options_changed" => options(pb, src.get("options").unwrap_or(src)),
        "track_changed" => return true,
        _ => {}
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requests_become_soloists() {
        let mut pb = Playback { paused: true, ..Playback::default() };
        assert_eq!(
            route(&mut pb, "toggle_pause", &json!({})),
            Some(Ok(json!({ "action": "play", "args": {} })))
        );
        assert_eq!(
            route(&mut pb, "seek", &json!({ "position": 12.5 })).unwrap().unwrap()["args"]
                ["positionMs"],
            12500
        );
        let list = json!({ "items": [{ "video_id": "spotify:track:a" }, { "video_id": "spotify:track:b" }], "start": 1 });
        assert_eq!(
            route(&mut pb, "play_playlist", &list).unwrap().unwrap()["args"]["uri"],
            "spotify:track:b"
        );
        assert!(route(&mut pb, "play", &json!({ "item": { "video_id": "yt" } })).unwrap().is_err());
        assert!(route(&mut pb, "move_in_queue", &json!({})).unwrap().is_err());
        assert!(route(&mut pb, "get_home", &json!({})).is_none());
    }
    #[test]
    fn its_news_fills_the_player() {
        let mut pb = Playback::default();
        let now = json!({ "videoId": "spotify:track:a", "title": "A", "durationMs": 61000, "positionMs": 5000, "volume": 40 });
        event(
            &mut pb,
            &json!({ "kind": "playback_state", "now": now, "source": { "options": { "shuffle": true, "repeat": "context" } } }),
        );
        assert_eq!(
            (pb.duration, pb.position, pb.volume, pb.shuffle, pb.repeat.as_str()),
            (61.0, 5.0, 40.0, true, "all")
        );
        let q = json!({ "items": [{ "item": { "uri": "spotify:track:a" } }, { "item": { "uri": "spotify:track:b", "decorations": { "identity": { "name": "B" },
            "creators": [{ "entity": { "decorations": { "identity": { "name": "X" } } } }], "playback": { "duration_ms": 90000 } } } }, { "uri": "ad" }] });
        event(&mut pb, &json!({ "kind": "queue_changed", "source": q }));
        assert_eq!(pb.queue_items.len(), 2);
        assert_eq!(
            (
                text(&pb.queue_items[1], "title"),
                text(&pb.queue_items[1], "artists"),
                text(&pb.queue_items[1], "duration")
            ),
            ("B", "X", "1:30")
        );
        assert!(event(&mut pb, &json!({ "kind": "track_changed" })));
    }
}
