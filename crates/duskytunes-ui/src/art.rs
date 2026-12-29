//! Cover art: downloaded in the background, cached on disk (`~/.cache/duskytunes/art`) and in
//! memory. A view asks for a URL, and a missing one is fetched on the next tick, so covers load as
//! they scroll into view.

use iced::widget::image::Handle;
use iced::Color;
use iced_wgpu::pictures::Pixels;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;
use tokio::sync::Semaphore;

const BUCKETS: [u32; 16] =
    [64, 96, 120, 128, 160, 226, 256, 300, 320, 384, 512, 544, 640, 800, 1024, 1200];

pub fn bucket(px: f32) -> u32 {
    if !px.is_finite() || px <= 64.0 {
        return 64;
    }
    BUCKETS.iter().copied().find(|b| *b as f32 >= px).unwrap_or(1200)
}

/// How large the cover of the song that plays was last shown, in real pixels. The next one is fetched
/// in this size before it is needed.
pub static LARGE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Added to a cover's address when its server has no sizes, to say what size to decode it at.
const AT: &str = "#cover=";

/// Ask Google's servers for the size we draw. Other covers are scaled down here, because a screen
/// full of full-size covers would use far too much memory.
pub fn thumb(url: &str, px: f32) -> String {
    if url.is_empty() {
        return String::new();
    }
    let b = bucket(px);
    if url.starts_with('/') {
        return format!("file://{url}{AT}{b}");
    }
    if let Some(i) = find_wh(url) {
        let (start, end) = i;
        return format!("{}=w{b}-h{b}{}", &url[..start], &url[end..]);
    }
    if let Some((start, end)) = find_s(url) {
        return format!("{}=s{b}{}", &url[..start], &url[end..]);
    }
    if let Some(at) = spotify_size(url) {
        let artist = url[..at].ends_with("ab676161");
        let size = match (b, artist) {
            (..=64, false) => "00004851",
            (..=300, false) => "00001e02",
            (_, false) => "0000b273",
            (..=160, true) => "0000f178",
            (..=320, true) => "00005174",
            (_, true) => "0000e5eb",
        };
        return format!("{}{size}{}{AT}{b}", &url[..at], &url[at + 8..]);
    }
    if let Some((before, after)) = soundcloud_size(url) {
        let size = match b {
            ..=120 => "t120x120",
            ..=200 => "t200x200",
            ..=300 => "t300x300",
            ..=512 => "t500x500",
            _ => "t1080x1080",
        };
        return format!("{before}-{size}{after}{AT}{b}");
    }
    if let Some((before, now)) = tidal_size(url) {
        let size = match b {
            ..=160 => 160,
            ..=320 => 320,
            ..=750 => 750,
            _ => now.max(750),
        };
        return format!("{before}/{size}x{size}.jpg{AT}{b}");
    }
    format!("{url}{AT}{b}")
}

/// A SoundCloud address without its size: `artworks-1-abc-t500x500.jpg`, or `-large.jpg`.
fn soundcloud_size(url: &str) -> Option<(&str, &str)> {
    let (before, name) = url.rsplit_once('-').filter(|_| url.contains(".sndcdn.com/"))?;
    let (size, _) = name.split_once('.')?;
    let known = size == "large" || (size.starts_with('t') && size.contains('x'));
    known.then(|| (before, &name[size.len()..]))
}
/// A TIDAL address without its size, and the size: `images/1/2/3/320x320.jpg`.
fn tidal_size(url: &str) -> Option<(&str, u32)> {
    let (before, name) = url.rsplit_once('/').filter(|_| url.contains("//resources.tidal.com/"))?;
    let (w, _) = name.strip_suffix(".jpg")?.split_once('x')?;
    Some((before, w.parse().ok()?))
}

/// Where a Spotify address says how large its picture is.
fn spotify_size(url: &str) -> Option<usize> {
    let kinds = ["/image/ab67616d", "/image/ab676161"];
    let at = kinds.iter().find_map(|k| url.find(k).map(|i| i + k.len()))?;
    url.get(at..at + 8).filter(|s| s.starts_with("0000")).map(|_| at)
}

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

/// Milliseconds since the app started, never 0 (0 means "not drawn yet").
fn now() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

static LAST_DRAWN: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Default)]
pub struct Seen(Arc<AtomicU64>);

impl Seen {
    pub fn touch(&self) {
        let t = now();
        self.0.store(t, Relaxed);
        LAST_DRAWN.store(t, Relaxed);
    }
}

#[derive(Debug, Clone)]
pub struct Art {
    pub handle: Handle,
    pub seen: Seen,
    pub accent: Option<Color>,
    /// Another colour of the cover, clearly different from the main one.
    pub second: Option<Color>,
    pub small: Arc<(u32, u32, Vec<u8>)>,
    /// How dark, how bright on the whole, and how light it is, from 0 to 1.
    pub tones: [f32; 3],
}

#[derive(Default)]
pub struct Cache {
    ready: HashMap<String, (Art, u64)>,
    loaded: usize,
    inflight: HashSet<String>,
    failed: HashSet<String>,
    tries: HashMap<String, u8>,
}

/// How many covers to remember. If more than this are on screen they are all kept, otherwise they
/// would be dropped and reloaded again and again.
const MOST: usize = 240;

impl Cache {
    pub fn get(&self, url: &str) -> Option<&Art> {
        self.ready.get(url).map(|(a, _)| a)
    }
    /// The same cover in whatever size there is, the largest first.
    pub fn any(&self, url: &str) -> Option<&Art> {
        if url.is_empty() {
            return None;
        }
        BUCKETS.iter().rev().find_map(|b| self.get(&thumb(url, *b as f32)))
    }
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
        self.loaded += 1;
        self.tries.remove(&url);
        self.ready.insert(url, (a, now()));
        if self.ready.len() > MOST {
            self.trim(now(), LAST_DRAWN.load(Relaxed));
        }
    }
    fn trim(&mut self, now: u64, last_drawn: u64) {
        let mut old: Vec<(u64, String)> = self
            .ready
            .iter()
            .map(|(u, (a, came))| (a.seen.0.load(Relaxed), *came, u))
            .filter(|(seen, came, _)| (*seen == 0 || seen + 1000 < last_drawn) && came + 2000 < now)
            .map(|(seen, came, u)| (seen.max(came), u.clone()))
            .collect();
        old.sort();
        for (_, u) in old.into_iter().take(self.ready.len().saturating_sub(MOST)) {
            self.ready.remove(&u);
        }
    }
    pub fn report(&self) -> String {
        format!("{} covers, {} loaded", self.ready.len(), self.loaded)
    }
    /// How long to wait before asking for this cover again. The internet may only have stumbled, but a
    /// cover that is not there does not come by asking.
    pub fn again(&mut self, url: &str, why: &str) -> Option<std::time::Duration> {
        if why.starts_with("HTTP 4") || url.starts_with("file://") {
            return None;
        }
        let n = self.tries.entry(url.to_string()).or_default();
        *n += 1;
        let wait = [2, 8, 30].get(usize::from(*n) - 1)?;
        Some(std::time::Duration::from_secs(*wait))
    }
    /// The covers that did not come, so that they are loaded now.
    pub fn retry_failed(&mut self) -> Vec<String> {
        self.tries.clear();
        let lost: Vec<String> = self.failed.drain().take(80).collect();
        self.inflight.extend(lost.iter().cloned());
        lost
    }
}

pub fn client() -> &'static reqwest::Client {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    C.get_or_init(|| {
        reqwest::Client::builder()
            .no_brotli()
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

pub async fn load(url: String) -> (String, Result<Art, String>) {
    let res = load_inner(&url).await;
    (url, res)
}

fn parts(key: &str) -> (&str, u32) {
    match key.rsplit_once(AT) {
        Some((u, n)) => (u, n.parse().unwrap_or(640)),
        None => (key, 1200),
    }
}

static FRESH: Mutex<VecDeque<(PathBuf, Pixels)>> = Mutex::new(VecDeque::new());
/// Unused covers are dropped above this many bytes. They can always be decoded again.
const FRESH_BYTES: usize = 6 * 1024 * 1024;

fn hand_over(key: &str, px: Pixels) -> Handle {
    let mut f = FRESH.lock().unwrap_or_else(|e| e.into_inner());
    f.push_back((PathBuf::from(key), px));
    while f.len() > 1 && f.iter().map(|(_, p)| p.2.len()).sum::<usize>() > FRESH_BYTES {
        f.pop_front();
    }
    Handle::from_path(key)
}

/// Only the renderer keeps the picture itself, and it asks here for the pixels.
pub fn hold_pictures_once() {
    iced_wgpu::pictures::source(iced_wgpu::pictures::Source {
        fresh: |key| {
            if let Some(word) = crate::ui::kinetic::fresh(key) {
                return Some(word);
            }
            if let Some(flap) = crate::ui::flaps::drawn(key) {
                return Some(flap);
            }
            let mut f = FRESH.lock().unwrap_or_else(|e| e.into_inner());
            let at = f.iter().position(|(k, _)| k == key)?;
            f.remove(at).map(|(_, px)| px)
        },
        load: |key| {
            if let Some(word) = crate::ui::kinetic::again(key) {
                return Some(word);
            }
            if let Some(flap) = crate::ui::flaps::drawn(key) {
                return Some(flap);
            }
            let (url, cap) = parts(key.to_str()?);
            let file = match url.strip_prefix("file://") {
                Some(p) => PathBuf::from(p),
                None => cache_path(url),
            };
            pixels(&std::fs::read(file).ok()?, cap).ok().map(raw)
        },
    });
}

fn raw(img: image::RgbaImage) -> Pixels {
    (img.width(), img.height(), img.into_raw())
}

pub async fn picture(key: String) -> Option<Pixels> {
    let (url, cap) = parts(&key);
    let bytes = fetch(url).await.ok()?;
    tokio::task::spawn_blocking(move || pixels(&bytes, cap).ok().map(raw)).await.ok()?
}

async fn load_inner(key: &str) -> Result<Art, String> {
    let (url, cap) = parts(key);
    let bytes = fetch(url).await?;
    let key = key.to_string();
    let art = tokio::task::spawn_blocking(move || decode(&key, &bytes, cap))
        .await
        .map_err(|e| e.to_string())?;
    if art.is_err() && !url.starts_with("file://") {
        // Not a picture, so ask again next time.
        let _ = tokio::fs::remove_file(cache_path(url)).await;
    }
    art
}

async fn fetch(url: &str) -> Result<Vec<u8>, String> {
    Ok(if let Some(path) = url.strip_prefix("file://") {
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
                // Written beside it first: half a cover would stay broken for good.
                let tmp = disk.with_extension("tmp");
                if tokio::fs::write(&tmp, &b).await.is_ok() {
                    let _ = tokio::fs::rename(&tmp, &disk).await;
                }
                b
            }
        }
    })
}

/// Cuts the black bars off a video thumbnail. A cover that is black all around is left alone.
fn unbarred(img: image::DynamicImage) -> image::DynamicImage {
    use image::GenericImageView;
    let (w, h) = img.dimensions();
    if w < 32 || h < 32 {
        return img;
    }
    let black = |x: u32, y: u32| img.get_pixel(x, y).0[..3].iter().all(|c| *c < 20);
    let row = |y: u32| (0..w).step_by((w / 48).max(1) as usize).all(|x| black(x, y));
    let most = h / 4;
    let above = (0..=most).take_while(|y| row(*y)).count() as u32;
    let below = (0..=most).take_while(|y| row(h - 1 - y)).count() as u32;
    let bar = above.min(below);
    if bar < (h / 90).max(1) || above.max(below) > most || above.abs_diff(below) > h / 25 {
        return img;
    }
    let column = |x: u32| (bar..h - bar).step_by((h / 48).max(1) as usize).all(|y| black(x, y));
    if column(w / 200) && column(w - 1 - w / 200) {
        return img;
    }
    let cut = |n: u32| n + (h / 160).max(1);
    img.crop_imm(0, cut(above), w, h - cut(above) - cut(below))
}

impl Art {
    fn toned(&self) -> [f32; 3] {
        let grey =
            |p: &[u8]| (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) / 255.0;
        let mut all: Vec<f32> = self.small.2.chunks_exact(4).map(grey).collect();
        if all.is_empty() {
            return [0.0, 0.5, 1.0];
        }
        all.sort_by(f32::total_cmp);
        let n = all.len();
        [all[n * 4 / 100], all.iter().sum::<f32>() / n as f32, all[n * 97 / 100]]
    }
    /// How bright the brighter half of its middle is, from 0 to 1.
    pub fn glare(&self) -> f32 {
        let (w, h, px) = &*self.small;
        let (from, to) = ((h / 5 * w * 4) as usize, (h * 4 / 5 * w * 4) as usize);
        let mut all: Vec<f32> = px
            .get(from..to)
            .unwrap_or_default()
            .chunks_exact(4)
            .map(|p| crate::theme::luma(Color::from_rgb8(p[0], p[1], p[2])))
            .collect();
        all.sort_by(|a, b| b.total_cmp(a));
        all.truncate(all.len() / 2);
        if all.is_empty() {
            0.0
        } else {
            all.iter().sum::<f32>() / all.len() as f32
        }
    }
}

fn pixels(bytes: &[u8], cap: u32) -> Result<image::RgbaImage, String> {
    let img = unbarred(image::load_from_memory(bytes).map_err(|e| e.to_string())?);
    let short = img.width().min(img.height());
    Ok(if short > cap {
        let to = |n: u32| (n as u64 * cap as u64 / short as u64) as u32;
        img.resize_exact(to(img.width()), to(img.height()), image::imageops::FilterType::Triangle)
    } else {
        img
    }
    .into_rgba8())
}

fn decode(key: &str, bytes: &[u8], cap: u32) -> Result<Art, String> {
    use image::imageops::{resize, FilterType::Triangle};
    let img = pixels(bytes, cap)?;
    let small = resize(&img, 64, 64, Triangle);
    let (accent, second) = main_colours(&small).map_or((None, None), |(a, b)| (Some(a), b));
    let small = resize(&small, 40, 40, Triangle);
    let mut art = Art {
        handle: hand_over(key, raw(img)),
        seen: Seen::default(),
        accent,
        second,
        small: Arc::new((40, 40, small.into_raw())),
        tones: [0.0, 0.5, 1.0],
    };
    art.tones = art.toned();
    Ok(art)
}

/// The colour there is most of, and the next one that looks different.
fn main_colours(img: &image::RgbaImage) -> Option<(Color, Option<Color>)> {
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
    let most = |far_from: Option<usize>| {
        let apart = |i: &usize| {
            far_from.is_none_or(|j| {
                let d = i.abs_diff(j);
                d.min(24 - d) >= 2
            })
        };
        (0..24).filter(apart).max_by(|a, b| bins[*a].3.total_cmp(&bins[*b].3))
    };
    let colour = |i: usize| {
        let (r, g, b, w) = bins[i];
        Color::from_rgb(r / w, g / w, b / w)
    };
    let first = most(None).filter(|i| bins[*i].3 > 0.5)?;
    let second = most(Some(first)).filter(|i| bins[*i].3 > (bins[first].3 * 0.14).max(0.5));
    Some((colour(first), second.map(colour)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soundcloud_and_tidal_covers_too() {
        let sc = |s: &str| format!("https://i1.sndcdn.com/artworks-0006-smsiqx-{s}.jpg");
        assert_eq!(thumb(&sc("large"), 226.0), format!("{}{AT}226", sc("t300x300")));
        assert_eq!(thumb(&sc("t500x500"), 48.0), format!("{}{AT}64", sc("t120x120")));
        assert_eq!(thumb(&sc("t500x500"), 700.0), format!("{}{AT}800", sc("t1080x1080")));
        let odd = "https://i1.sndcdn.com/artworks-large-id-nosize";
        assert_eq!(thumb(odd, 48.0), format!("{odd}{AT}64"));
        let td = |n: u32| format!("https://resources.tidal.com/images/1e/f1/{n}x{n}.jpg");
        assert_eq!(thumb(&td(320), 48.0), format!("{}{AT}64", td(160)));
        assert_eq!(thumb(&td(320), 560.0), format!("{}{AT}640", td(750)));
        assert_eq!(thumb(&td(1280), 900.0), format!("{}{AT}1024", td(1280)));
    }

    #[test]
    fn spotify_covers_are_asked_for_in_the_size_they_are_drawn() {
        let id = "baf89eb11ec7c657805d2da0";
        let of = |kind: &str| format!("https://i.scdn.co/image/{kind}{id}");
        let small = of("ab67616d00004851");
        assert_eq!(thumb(&small, 48.0), format!("{small}{AT}64"));
        assert_eq!(thumb(&small, 226.0), format!("{}{AT}226", of("ab67616d00001e02")));
        assert_eq!(thumb(&small, 500.0), format!("{}{AT}512", of("ab67616d0000b273")));
        let face = of("ab6761610000f178");
        assert_eq!(thumb(&face, 400.0), format!("{}{AT}512", of("ab6761610000e5eb")));
    }

    #[test]
    fn bars_go_and_frames_stay() {
        use image::GenericImageView;
        let paint = |f: &dyn Fn(u32, u32) -> bool| {
            image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(200, 200, |x, y| {
                image::Rgb(if f(x, y) { [0, 0, 0] } else { [200, 90, (x % 250) as u8] })
            }))
        };
        let bars = unbarred(paint(&|_, y| !(20..180).contains(&y)));
        assert_eq!(bars.dimensions(), (200, 158));
        let frame = unbarred(paint(&|x, y| !(20..180).contains(&y) || !(20..180).contains(&x)));
        assert_eq!(frame.dimensions(), (200, 200), "a black frame belongs to the cover");
        assert_eq!(unbarred(paint(&|_, y| y < 30)).dimensions(), (200, 200), "one side only");
        assert_eq!(unbarred(paint(&|_, _| true)).dimensions(), (200, 200), "all black");
    }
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
        assert_eq!(thumb("/home/a/cover.jpg", 64.0), "file:///home/a/cover.jpg#cover=64");
        assert_eq!(
            thumb("https://i.scdn.co/image/abc", 64.0),
            "https://i.scdn.co/image/abc#cover=64"
        );
    }

    fn cover() -> Art {
        Art {
            handle: Handle::from_rgba(1, 1, vec![0; 4]),
            seen: Seen::default(),
            accent: None,
            second: None,
            small: Arc::new((0, 0, Vec::new())),
            tones: [0.0, 0.5, 1.0],
        }
    }

    #[test]
    fn another_size_stands_in_until_the_right_one_is_there() {
        let url = "https://lh3.googleusercontent.com/x=w120-h120-l90-rj";
        let mut c = Cache::default();
        assert!(c.any(url).is_none() && c.any("").is_none());
        c.insert(thumb(url, 64.0), Ok(cover()));
        c.insert(thumb(url, 300.0), Ok(cover()));
        let large = c.get(&thumb(url, 300.0)).map(|a| a.handle.id());
        assert_eq!(c.any(url).map(|a| a.handle.id()), large);
        assert!(c.any("https://lh3.googleusercontent.com/y=w120-h120-l90-rj").is_none());
    }
    #[test]
    fn covers_on_screen_are_never_let_go() {
        let mut c = Cache::default();
        for i in 0..MOST + 10 {
            c.insert(format!("screen{i}"), Ok(cover()));
            c.insert(format!("gone{i}"), Ok(cover()));
        }
        assert_eq!(c.ready.len(), 2 * MOST + 20, "all just arrived");
        for (u, (a, came)) in c.ready.iter_mut() {
            *came = 1;
            a.seen.0.store(if u.starts_with("screen") { 60_000 } else { 5_000 }, Relaxed);
        }
        c.trim(120_000, 60_010);
        assert_eq!(c.ready.len(), MOST + 10, "over the limit rather than flickering");
        assert!(c.ready.keys().all(|u| u.starts_with("screen")));
        c.ready["screen3"].0.seen.0.store(70_000, Relaxed);
        c.trim(130_000, 90_000);
        assert_eq!(c.ready.len(), MOST);
        assert!(c.ready.contains_key("screen3"));
    }

    #[test]
    fn covers_are_decoded_at_the_size_they_are_drawn() {
        let mut png = Vec::new();
        image::RgbImage::new(1280, 720)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        assert_eq!(pixels(&png, 128).unwrap().dimensions(), (227, 128));
        assert_eq!(pixels(&png, 1200).unwrap().dimensions(), (1280, 720));
    }

    #[test]
    fn a_picture_waits_for_the_renderer_only_so_long() {
        let big = || (512, 512, vec![0u8; 512 * 512 * 4]);
        for i in 0..9 {
            hand_over(&format!("waits{i}"), big());
        }
        let f = FRESH.lock().unwrap();
        let held: Vec<_> = f.iter().filter(|(k, _)| k.starts_with("waits8")).collect();
        assert_eq!(held.len(), 1, "the newest is there");
        assert!(f.iter().map(|(_, p)| p.2.len()).sum::<usize>() <= FRESH_BYTES);
    }

    #[test]
    fn a_cover_that_did_not_come_is_asked_for_again() {
        let mut c = Cache::default();
        let u = "https://covers.example/a=w60-h60";
        assert!(c.begin(u));
        let waits: Vec<u64> =
            std::iter::from_fn(|| c.again(u, "timed out")).map(|w| w.as_secs()).collect();
        assert_eq!(waits, [2, 8, 30]);
        assert!(c.again("https://covers.example/b", "HTTP 404 Not Found").is_none());
        c.insert(u.into(), Err("timed out".into()));
        assert!(!c.begin(u));
        // The internet is back.
        assert_eq!(c.retry_failed(), [u]);
        assert!(!c.begin(u), "it is on its way already");
        assert!(c.again(u, "timed out").is_some());
    }
}
