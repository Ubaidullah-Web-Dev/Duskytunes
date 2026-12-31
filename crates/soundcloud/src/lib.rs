mod auth;
mod client;
mod models;

pub use auth::SoundcloudAuth;
pub use client::{Error, Result, SoundCloud};
pub use models::{
    DiscoverItem, Page, Playlist, PlaylistDetail, SearchResults, Selection, SystemPlaylist, Track,
    Transcoding, User, UserRef,
};

use std::sync::LazyLock;

use regex::Regex;

static SCRIPT_SRC_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"src="(https://a-v2\.sndcdn\.com/assets/[^"]+\.js)""#).unwrap());
static CLIENT_ID_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"client_id\s*[:=]\s*"([A-Za-z0-9]{32})""#).unwrap());

pub fn upscale_artwork(url: &str) -> String {
    url.replace("-large.", "-t500x500.")
}

pub fn downsample_waveform(samples: &[u32], height: u32, buckets: usize) -> Vec<u8> {
    if buckets == 0 {
        return Vec::new();
    }
    if samples.is_empty() {
        return vec![0; buckets];
    }
    let n = samples.len();
    let denom =
        u64::from(if height == 0 { samples.iter().copied().max().unwrap_or(1) } else { height })
            .max(1);
    let mut out = Vec::with_capacity(buckets);
    for i in 0..buckets {
        let start = i * n / buckets;
        let end = (((i + 1) * n) / buckets).max(start + 1).min(n);
        let peak = samples[start..end].iter().copied().max().unwrap_or(0);
        out.push((u64::from(peak) * 100 / denom).min(100) as u8);
    }
    out
}

pub(crate) fn asset_script_srcs(html: &str) -> Vec<String> {
    SCRIPT_SRC_RE.captures_iter(html).map(|c| c[1].to_string()).collect()
}

pub(crate) fn scrape_client_id_from_js(js: &str) -> Option<String> {
    CLIENT_ID_RE.captures(js).map(|c| c[1].to_string())
}

pub(crate) fn parse_tag_list(list: &str) -> Vec<String> {
    let mut tags = Vec::new();
    let mut buf = String::new();
    let mut quoted = false;
    for c in list.chars() {
        match c {
            '"' => {
                if quoted && !buf.is_empty() {
                    tags.push(std::mem::take(&mut buf));
                }
                quoted = !quoted;
            }
            ' ' | '\t' if !quoted => {
                if !buf.is_empty() {
                    tags.push(std::mem::take(&mut buf));
                }
            }
            _ => buf.push(c),
        }
    }
    if !buf.is_empty() {
        tags.push(buf);
    }
    tags
}

pub(crate) fn nonempty(s: Option<String>) -> Option<String> {
    s.filter(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artwork_upscales_large_to_t500() {
        assert_eq!(
            upscale_artwork("https://i1.sndcdn.com/artworks-abc123-0-large.jpg"),
            "https://i1.sndcdn.com/artworks-abc123-0-t500x500.jpg"
        );
        assert_eq!(
            upscale_artwork("https://i1.sndcdn.com/avatars-XYZ-large.png"),
            "https://i1.sndcdn.com/avatars-XYZ-t500x500.png"
        );
        let bare = "https://i1.sndcdn.com/artworks-large-id-nosize";
        assert_eq!(upscale_artwork(bare), bare);
    }

    #[test]
    fn waveform_downsamples_to_240_peaks_in_range() {
        let samples: Vec<u32> = (0..1800).collect();
        let out = downsample_waveform(&samples, 1800, 240);
        assert_eq!(out.len(), 240);
        assert!(out.iter().all(|&s| s <= 100));
        assert!(out.windows(2).all(|w| w[0] <= w[1]));
        assert!(*out.last().unwrap() >= 99);
        assert!(out[0] < 5);
    }

    #[test]
    fn waveform_bucket_is_max_not_mean() {
        let mut samples = vec![0u32; 240];
        samples[0] = 100;
        let out = downsample_waveform(&samples, 100, 240);
        assert_eq!(out.len(), 240);
        assert_eq!(out[0], 100);
        assert!(out[1..].iter().all(|&s| s == 0));
    }

    #[test]
    fn waveform_scales_relative_to_height() {
        let samples = vec![70u32; 240];
        let out = downsample_waveform(&samples, 140, 240);
        assert!(out.iter().all(|&s| s == 50));
    }

    #[test]
    fn client_id_regex_finds_id_in_bundle_snippet() {
        let js = r#"...,e.exports={api_host:"api-v2.soundcloud.com",client_id:"Pb72ranhoyt6gw7hM7TkzUItXlMWSNSo",app_version:"1"},..."#;
        assert_eq!(
            scrape_client_id_from_js(js).as_deref(),
            Some("Pb72ranhoyt6gw7hM7TkzUItXlMWSNSo")
        );
        let js2 = r#"var t;t.client_id="abcdefghij0123456789ABCDEFGHIJKL";"#;
        assert_eq!(
            scrape_client_id_from_js(js2).as_deref(),
            Some("abcdefghij0123456789ABCDEFGHIJKL")
        );
        assert_eq!(scrape_client_id_from_js(r#"client_id:"tooShort01234567890123456789""#), None);
        assert_eq!(scrape_client_id_from_js("no client id here"), None);
    }

    #[test]
    fn asset_srcs_collect_bundle_scripts_only() {
        let html = r#"
            <script src="https://a-v2.sndcdn.com/assets/0-abc.js"></script>
            <script src="https://example.com/other.js"></script>
            <script src="https://a-v2.sndcdn.com/assets/49-xyz.js" crossorigin></script>
        "#;
        let srcs = asset_script_srcs(html);
        assert_eq!(
            srcs,
            vec![
                "https://a-v2.sndcdn.com/assets/0-abc.js".to_string(),
                "https://a-v2.sndcdn.com/assets/49-xyz.js".to_string(),
            ]
        );
    }

    #[test]
    fn tag_list_respects_quoted_multiword_tags() {
        assert_eq!(
            parse_tag_list(r#"dance "hip hop" pop "drum and bass""#),
            vec!["dance", "hip hop", "pop", "drum and bass"]
        );
        assert!(parse_tag_list("").is_empty());
    }
}
