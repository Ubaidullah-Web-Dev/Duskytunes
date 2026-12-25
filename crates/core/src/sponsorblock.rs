//! SponsorBlock: which parts of a music video are not music. The service is only told the first
//! four hex digits of the id's hash, which thousands of videos share, and answers for all of them.

use sha2::{Digest, Sha256};
use std::sync::OnceLock;
use std::time::Duration;

const SERVICE: &str = "https://sponsor.ajay.app/api/skipSegments";
const KINDS: &str = r#"["music_offtopic","sponsor","selfpromo","interaction","intro","outro"]"#;
/// Too short to be worth a jump.
const SHORTEST: f64 = 1.5;

#[derive(serde::Deserialize)]
struct Video {
    #[serde(rename = "videoID")]
    id: String,
    #[serde(default)]
    segments: Vec<Segment>,
}
#[derive(serde::Deserialize)]
struct Segment {
    segment: [f64; 2],
}

fn client() -> &'static reqwest::Client {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    C.get_or_init(|| {
        reqwest::Client::builder()
            .no_brotli()
            .timeout(Duration::from_secs(8))
            .user_agent("Duskytunes")
            .build()
            .unwrap_or_default()
    })
}

/// Start and end of each part to jump over, in seconds and in order.
pub async fn parts(id: &str) -> Result<Vec<(f64, f64)>, reqwest::Error> {
    let url = format!("{SERVICE}/{}", prefix(id));
    let asked = [("categories", KINDS), ("actionTypes", r#"["skip"]"#)];
    let answer = client().get(url).query(&asked).send().await?;
    if answer.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(Vec::new());
    }
    let videos: Vec<Video> = answer.error_for_status()?.json().await?;
    Ok(of(videos, id))
}

fn prefix(id: &str) -> String {
    Sha256::digest(id.as_bytes()).iter().take(2).map(|b| format!("{b:02x}")).collect()
}

/// The parts to skip in this video, with touching ones merged.
fn of(videos: Vec<Video>, id: &str) -> Vec<(f64, f64)> {
    let mut parts: Vec<(f64, f64)> = videos
        .into_iter()
        .filter(|v| v.id == id)
        .flat_map(|v| v.segments)
        .map(|s| (s.segment[0].max(0.0), s.segment[1]))
        .filter(|(a, z)| a.is_finite() && z.is_finite() && z - a >= SHORTEST)
        .collect();
    parts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (a, z) in parts {
        match out.last_mut() {
            Some(last) if a <= last.1 + 0.5 => last.1 = last.1.max(z),
            _ => out.push((a, z)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_videos_parts_joined_where_they_touch() {
        // The service's own example: this id hashes to 9ed3...
        assert_eq!(prefix("dQw4w9WgXcQ").len(), 4);
        let said = r#"[
            {"videoID":"other","segments":[{"segment":[0,50]}]},
            {"videoID":"mine","segments":[
                {"segment":[200.0,215.5],"category":"outro"},
                {"segment":[0,12.2],"category":"intro"},
                {"segment":[12.4,20],"category":"music_offtopic"},
                {"segment":[90,90.4],"category":"sponsor"}]}]"#;
        let videos: Vec<Video> = serde_json::from_str(said).unwrap();
        assert_eq!(of(videos, "mine"), [(0.0, 20.0), (200.0, 215.5)]);
    }
}
