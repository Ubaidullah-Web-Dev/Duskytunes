//! lib/ids.js and lib/browse.js: what an id says about its source, and card -> song.
use serde_json::{json, Value};

pub const LOCAL_PLAYLIST: &str = "DUSKYTUNES_LOCAL_PLAYLIST:";

pub fn is_local(id: &str) -> bool {
    ["LOCAL:", "LOCALALBUM:", "LOCALARTIST:"].iter().any(|p| id.starts_with(p))
}
pub fn is_radio(id: &str) -> bool {
    id.starts_with("DUSKYTUNES_RADIO:")
}
pub fn is_smart_playlist(id: &str) -> bool {
    matches!(id, "DUSKYTUNES_ON_REPEAT" | "DUSKYTUNES_RECENTLY_PLAYED" | "DUSKYTUNES_REDISCOVER")
}
pub fn provider_of(id: &str) -> &'static str {
    match id {
        "" => "",
        i if is_local(i) => "local",
        i if is_radio(i) => "radio",
        i if i.starts_with("spotify:") => "spotify",
        i if i.starts_with("sc:") => "soundcloud",
        i if i.starts_with("tidal:") => "tidal",
        _ => "youtube",
    }
}
/// A playlist's page id: YouTube's own lists open under "VL".
pub fn playlist_browse_id(id: &str) -> String {
    if id.is_empty()
        || id.starts_with("VL")
        || id.starts_with(LOCAL_PLAYLIST)
        || provider_of(id) != "youtube"
    {
        return id.into();
    }
    format!("VL{id}")
}
/// The source icon's name, "" for none.
pub fn source_glyph(id: &str) -> &'static str {
    match provider_of(id) {
        p @ ("spotify" | "soundcloud" | "tidal") => p,
        "youtube" if !id.starts_with("DUSKYTUNES_") => "youtube-music",
        _ => "",
    }
}
/// A browse card (kind "song") as the queue-row shape `play` takes.
pub fn as_song(i: &Value) -> Value {
    let g = |k: &str| i.get(k).cloned().unwrap_or(Value::Null);
    let run_id = i
        .get("artistRuns")
        .and_then(Value::as_array)
        .and_then(|r| r.iter().find_map(|x| x.get("id").filter(|v| v.is_string()).cloned()));
    let mut song = json!({
        "video_id": g("id"), "title": g("title"),
        "artists": i.get("subtitle").and_then(Value::as_str).unwrap_or(""),
        "artist_runs": g("artistRuns"), "artist_id": run_id.unwrap_or(g("artistId")),
        "duration": g("duration"), "play_count": g("playCount"), "thumbnail": g("thumbnail"),
        "explicit": g("explicit"), "is_upload": g("isUpload"),
    });
    // JSON.stringify dropped undefined keys; the daemon's struct wants them absent, not null.
    if let Some(o) = song.as_object_mut() {
        o.retain(|_, v| !v.is_null());
    }
    song
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn providers_and_glyphs() {
        assert_eq!(provider_of("sc:1"), "soundcloud");
        assert_eq!(provider_of("LOCAL:/a"), "local");
        assert_eq!(source_glyph("OsfAnsMY21M"), "youtube-music");
        assert_eq!(source_glyph("DUSKYTUNES_ON_REPEAT"), "");
        assert_eq!(source_glyph("LOCAL:/a"), "");
    }
    #[test]
    fn cards_become_songs_without_null_keys() {
        let s = as_song(&json!({"id":"x","title":"T","subtitle":"A","explicit":true}));
        assert_eq!(s["video_id"], "x");
        assert_eq!(s["artists"], "A");
        assert!(s.get("duration").is_none());
    }
}
