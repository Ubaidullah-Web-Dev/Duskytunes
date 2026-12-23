//! Artwork: fetched off the UI thread, cached on disk (`~/.cache/duskytunes/art`) and in memory,
//! decoded to RGBA once. The view asks for a URL; a miss is recorded and fetched on the next tick,
//! so covers load lazily as they scroll into view, the way QML's asynchronous `Image` did.

use iced::widget::image::Handle;
use iced::Color;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};
use tokio::sync::Semaphore;

const BUCKETS: [u32; 16] =
    [64, 96, 120, 128, 160, 226, 256, 300, 320, 384, 512, 544, 640, 800, 1024, 1200];

/// lib/style.js bucket().
pub fn bucket(px: f32) -> u32 {
    if !px.is_finite() || px <= 64.0 {
        return 64;
    }
    BUCKETS.iter().copied().find(|b| *b as f32 >= px).unwrap_or(1200)
}

/// lib/style.js thumb(): ask Google's image servers for the size we draw at.
pub fn thumb(url: &str, px: f32) -> String {
    if url.is_empty() {
        return String::new();
    }
    if url.starts_with('/') {
        return format!("file://{url}");
    }
    let b = bucket(px);
    if let Some(i) = find_wh(url) {
        let (start, end) = i;
        return format!("{}=w{b}-h{b}{}", &url[..start], &url[end..]);
    }
    if let Some((start, end)) = find_s(url) {
        return format!("{}=s{b}{}", &url[..start], &url[end..]);
    }
    url.to_string()
}

/// The span of the first `=w<digits>-h<digits>`.
fn find_wh(url: &str) -> Option<(usize, usize)> {
    let bytes = url.as_bytes();
    let mut i = 0;
    while let Some(off) = url[i..].find("=w") {
        let s = i + off;
        let mut j = s + 2;
        let d1 = j;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if j > d1 && url[j..].starts_with("-h") {
            let mut k = j + 2;
            let d2 = k;
            while k < bytes.len() && bytes[k].is_ascii_digit() {
                k += 1;
            }
            if k > d2 {
                return Some((s, k));
            }
        }
        i = s + 2;
    }
    None
}

fn find_s(url: &str) -> Option<(usize, usize)> {
    let bytes = url.as_bytes();
    let mut i = 0;
    while let Some(off) = url[i..].find("=s") {
        let s = i + off;
        let mut j = s + 2;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if j > s + 2 {
            return Some((s, j));
        }
        i = s + 2;
    }
    None
}

#[derive(Debug, Clone)]
pub struct Art {
    pub handle: Handle,
    /// The cover's dominant saturated colour (for the "artwork" accent policy).
    pub accent: Option<Color>,
    /// Decoded size in memory.
    pub bytes: usize,
    /// A small RGBA copy for the room backdrop.
    pub small: Arc<(u32, u32, Vec<u8>)>,
}

#[derive(Default)]
pub struct Cache {
    ready: HashMap<String, Art>,
    order: std::collections::VecDeque<String>,
    bytes: usize,
    inflight: HashSet<String>,
    failed: HashSet<String>,
}

/// Decoded covers kept in memory. An evicted cover that scrolls back is re-read from disk.
const MAX_BYTES: usize = 48 * 1024 * 1024;

impl Cache {
    pub fn get(&self, url: &str) -> Option<&Art> {
        self.ready.get(url)
    }
    /// Whether `url` should be fetched now; marks it in flight.
    pub fn begin(&mut self, url: &str) -> bool {
        !url.is_empty()
            && !self.ready.contains_key(url)
            && !self.failed.contains(url)
            && self.inflight.insert(url.to_string())
    }
    pub fn insert(&mut self, url: String, art: Result<Art, String>) {
        self.inflight.remove(&url);
        let Ok(a) = art else {
            self.failed.insert(url);
            return;
        };
        self.bytes += a.bytes;
        self.order.push_back(url.clone());
        self.ready.insert(url, a);
        while self.bytes > MAX_BYTES && self.order.len() > 1 {
            if let Some(old) = self.order.pop_front().and_then(|u| self.ready.remove(&u)) {
                self.bytes -= old.bytes;
            }
        }
    }
    /// The daemon or the network came back: failed covers may load now.
    pub fn retry_failed(&mut self) {
        self.failed.clear();
    }
}

pub fn client() -> &'static reqwest::Client {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    C.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(20))
            .user_agent("Duskytunes")
            .build()
            .expect("http client")
    })
}

fn permits() -> &'static Semaphore {
    static S: OnceLock<Semaphore> = OnceLock::new();
    S.get_or_init(|| Semaphore::new(6))
}

fn cache_path(url: &str) -> std::path::PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut h);
    crate::theme::cache_home().join("duskytunes/art").join(format!("{:016x}", h.finish()))
}

/// Fetch (or read from disk) and decode one image.
pub async fn load(url: String) -> (String, Result<Art, String>) {
    let res = load_inner(&url).await;
    (url, res)
}

async fn load_inner(url: &str) -> Result<Art, String> {
    // An address that names a size was asked for at that size; anything else can be any size at all.
    let cap = if find_s(url).is_some() || url.contains("=w") { 1200 } else { 640 };
    let bytes: Vec<u8> = if let Some(path) = url.strip_prefix("file://") {
        tokio::fs::read(path).await.map_err(|e| e.to_string())?
    } else {
        let disk = cache_path(url);
        match tokio::fs::read(&disk).await {
            Ok(b) if !b.is_empty() => b,
            _ => {
                let _permit = permits().acquire().await.map_err(|e| e.to_string())?;
                let resp = client().get(url).send().await.map_err(|e| e.to_string())?;
                if !resp.status().is_success() {
                    return Err(format!("HTTP {}", resp.status()));
                }
                let b = resp.bytes().await.map_err(|e| e.to_string())?.to_vec();
                if let Some(dir) = disk.parent() {
                    let _ = tokio::fs::create_dir_all(dir).await;
                }
                let _ = tokio::fs::write(&disk, &b).await;
                b
            }
        }
    };
    tokio::task::spawn_blocking(move || decode(&bytes, cap)).await.map_err(|e| e.to_string())?
}

fn decode(bytes: &[u8], cap: u32) -> Result<Art, String> {
    let img = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
    let img = if img.width().max(img.height()) > cap {
        img.resize(cap, cap, image::imageops::FilterType::Triangle)
    } else {
        img
    }
    .to_rgba8();
    let small = image::imageops::resize(&img, 64, 64, image::imageops::FilterType::Triangle);
    let accent = dominant(&small);
    let (w, h) = (img.width(), img.height());
    Ok(Art {
        bytes: (w * h * 4) as usize,
        handle: Handle::from_rgba(w, h, img.into_raw()),
        accent,
        small: Arc::new((64, 64, small.into_raw())),
    })
}

/// The most common saturated hue, weighted by saturation (ArtAccent.qml's sampling, simplified).
fn dominant(img: &image::RgbaImage) -> Option<Color> {
    let mut bins = [(0.0f32, 0.0f32, 0.0f32, 0.0f32); 24];
    for p in img.pixels() {
        let c = Color::from_rgb8(p[0], p[1], p[2]);
        let (h, s, l) = crate::theme::to_hsl(c);
        if s < 0.2 || !(0.12..=0.9).contains(&l) {
            continue;
        }
        let w = s * (1.0 - (l - 0.5).abs());
        let b = &mut bins[((h * 24.0) as usize).min(23)];
        b.0 += c.r * w;
        b.1 += c.g * w;
        b.2 += c.b * w;
        b.3 += w;
    }
    let best = bins.iter().max_by(|a, b| a.3.total_cmp(&b.3))?;
    (best.3 > 0.5).then(|| Color::from_rgb(best.0 / best.3, best.1 / best.3, best.2 / best.3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumb_rewrites_like_style_js() {
        assert_eq!(bucket(10.0), 64);
        assert_eq!(bucket(130.0), 160);
        assert_eq!(bucket(5000.0), 1200);
        assert_eq!(
            thumb("https://yt3.googleusercontent.com/abc=w120-h120-l90-rj", 168.0),
            "https://yt3.googleusercontent.com/abc=w226-h226-l90-rj"
        );
        assert_eq!(
            thumb("https://lh3.googleusercontent.com/x=s88-c", 300.0),
            "https://lh3.googleusercontent.com/x=s300-c"
        );
        assert_eq!(thumb("/home/a/cover.jpg", 64.0), "file:///home/a/cover.jpg");
        assert_eq!(thumb("https://i.scdn.co/image/abc", 64.0), "https://i.scdn.co/image/abc");
    }
}
