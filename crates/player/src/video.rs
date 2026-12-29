//! The picture of a music video, in a process of its own (`duskytunesd video`): it exists only while
//! a video is on screen, and everything it needed goes with it. libmpv decodes without sound and
//! draws into memory shared with the window; the window says on stdin where the song is, and the
//! picture follows it.
//!
//! Started as `video <file> <width> <height>`; `file` is made here, private to the user. The first
//! line on stdin is the user agent, the second the address, the third where to begin (seconds) and
//! how fast. Then, one a line: `at <seconds> <speed>` (the song is there now), `pause`, `play`.
//! Closing stdin ends it. On stdout: `open` once there is a first picture, `end` when it broke.

use duskytunes_protocol::shed::{self, Watch};
use libmpv2_sys as mpv;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::io::{BufRead, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::ptr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;

/// The head of the shared memory, in `u32`s: what it is, then the width, height and bytes a line of
/// the picture, which of the two pictures is the newest, how many there have been, and
/// pictures a second times 1000.
pub const HEAD: usize = 64;
pub const MAGIC: u32 = 0x4456_4944;
/// One is shown while the other is painted.
pub const PICTURES: usize = 2;

/// The bytes the file has for pictures of up to `w` by `h`.
pub fn room(w: usize, h: usize) -> usize {
    HEAD + PICTURES * stride(w) * h
}
fn stride(w: usize) -> usize {
    (w * 4).next_multiple_of(64)
}
/// `w` by `h` made to fit into `most`, even in both.
fn fitted((w, h): (i64, i64), most: (usize, usize)) -> (usize, usize) {
    if w <= 0 || h <= 0 {
        return most;
    }
    let k = (most.0 as f64 / w as f64).min(most.1 as f64 / h as f64).min(1.0);
    let even = |n: i64, most: usize| (((n as f64 * k) as usize) & !1).clamp(2, most);
    (even(w, most.0), even(h, most.1))
}

/// How to get the picture back in step with the song: nothing, slightly faster or slower, or a
/// jump.
#[derive(Debug, PartialEq)]
enum Follow {
    Speed(f64),
    Jump,
}
/// How long before it is seen a picture has to be the newest one, in seconds: mpv names its time when
/// it is ready and not when it is drawn, and the window takes a moment to show it. Measured by
/// comparing screenshots with the video.
fn lead(fps: f64) -> f64 {
    0.05 + 1.1 / if (10.0..=60.0).contains(&fps) { fps } else { 30.0 }
}
fn follow(song: f64, picture: f64, speed: f64) -> Follow {
    let off = song - picture;
    if off.abs() > 1.2 {
        Follow::Jump
    } else if off.abs() < 0.015 {
        Follow::Speed(speed)
    } else {
        Follow::Speed(speed * (1.0 + (off * 0.6).clamp(-0.12, 0.12)))
    }
}

enum Say {
    Picture,
    Line(String),
    Over,
}

unsafe extern "C" fn woken(to: *mut c_void) {
    let to = &*(to as *const Sender<Say>);
    let _ = to.send(Say::Picture);
}

struct Mpv(*mut mpv::mpv_handle);
impl Mpv {
    fn set(&self, k: &str, v: &str) {
        let (k, v) = (CString::new(k).unwrap(), CString::new(v.replace('\0', "")).unwrap());
        // An option this libmpv does not know is not worth failing over.
        unsafe { mpv::mpv_set_option_string(self.0, k.as_ptr(), v.as_ptr()) };
    }
    fn property(&self, k: &str, v: &str) {
        let (k, v) = (CString::new(k).unwrap(), CString::new(v).unwrap());
        unsafe { mpv::mpv_set_property_string(self.0, k.as_ptr(), v.as_ptr()) };
    }
    fn number(&self, k: &str) -> Option<f64> {
        let k = CString::new(k).unwrap();
        let mut n = 0f64;
        let to = &mut n as *mut f64 as *mut c_void;
        let r = unsafe {
            mpv::mpv_get_property(self.0, k.as_ptr(), mpv::mpv_format_MPV_FORMAT_DOUBLE, to)
        };
        (r >= 0).then_some(n)
    }
    fn command(&self, words: &[&str]) -> c_int {
        let words: Vec<CString> =
            words.iter().map(|w| CString::new(w.replace('\0', "")).unwrap()).collect();
        let mut args: Vec<*const c_char> = words.iter().map(|w| w.as_ptr()).collect();
        args.push(ptr::null());
        unsafe { mpv::mpv_command(self.0, args.as_mut_ptr()) }
    }
}

/// Runs until stdin closes. The code it ends with.
pub fn run(args: &[String]) -> i32 {
    match show(args) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("video: {e}");
            println!("end");
            1
        }
    }
}

/// All the sound of an address, decoded as fast as it arrives: one channel, `rate` samples a second,
/// at most `most` of them. `None` if it broke off, was longer or took too long, because half a song
/// would be compared wrongly. It keeps the thread busy until then.
pub fn listen(agent: &str, url: &str, rate: u32, most: usize) -> Option<Vec<i16>> {
    use std::io::Read;
    use std::os::fd::{FromRawFd, OwnedFd};
    let mut ends = [0; 2];
    // SAFETY: room for the two ends; both are owned from here on.
    let (out, into) = unsafe {
        if libc::pipe2(ends.as_mut_ptr(), libc::O_CLOEXEC) < 0 {
            return None;
        }
        (OwnedFd::from_raw_fd(ends[0]), OwnedFd::from_raw_fd(ends[1]))
    };
    let core = Mpv(unsafe {
        // libmpv refuses to start with another decimal point.
        libc::setlocale(libc::LC_NUMERIC, c"C".as_ptr());
        mpv::mpv_create()
    });
    if url.is_empty() || core.0.is_null() {
        return None;
    }
    let to = format!("/proc/self/fd/{}", into.as_raw_fd());
    let per_second = rate.to_string();
    for (k, v) in LEAN.into_iter().chain([
        ("vid", "no"),
        ("ao", "pcm"),
        ("ao-pcm-file", &to),
        ("ao-pcm-waveheader", "no"),
        ("audio-samplerate", &per_second),
        ("audio-channels", "mono"),
        ("audio-format", "s16"),
        ("demuxer-max-bytes", "2MiB"),
        ("demuxer-max-back-bytes", "0"),
    ]) {
        core.set(k, v);
    }
    if !agent.is_empty() {
        core.set("user-agent", agent);
    }
    let reads = std::thread::spawn(move || {
        let (mut all, mut some) = (Vec::<i16>::new(), vec![0u8; 32 * 1024]);
        let (mut out, mut odd) = (std::fs::File::from(out), 0);
        // Reads to the end even if it is too much, or the other side would wait forever.
        while let Ok(n) = out.read(&mut some[odd..]) {
            if n == 0 {
                break;
            }
            let n = n + odd;
            if all.len() <= most {
                all.extend(
                    some[..n & !1].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])),
                );
            }
            odd = n & 1;
            if odd == 1 {
                some[0] = some[n - 1];
            }
        }
        all
    });
    let began = std::time::Instant::now();
    let mut whole =
        unsafe { mpv::mpv_initialize(core.0) } >= 0 && core.command(&["loadfile", url]) >= 0;
    while whole {
        let e = unsafe { &*mpv::mpv_wait_event(core.0, 1.0) };
        match e.event_id {
            mpv::mpv_event_id_MPV_EVENT_END_FILE => {
                let end = unsafe { &*(e.data as *const mpv::mpv_event_end_file) };
                whole = end.error >= 0;
                break;
            }
            mpv::mpv_event_id_MPV_EVENT_SHUTDOWN => whole = false,
            _ if began.elapsed() > Duration::from_secs(180) => whole = false,
            _ => {}
        }
    }
    // What is still on its way is written when it is taken down.
    unsafe { mpv::mpv_terminate_destroy(core.0) };
    drop(into);
    let all = reads.join().ok()?;
    (whole && !all.is_empty() && all.len() <= most).then_some(all)
}

/// mpv without everything that is for a window of its own.
const LEAN: [(&str, &str); 16] = [
    ("config", "no"),
    ("terminal", "no"),
    ("load-scripts", "no"),
    ("load-stats-overlay", "no"),
    ("load-console", "no"),
    ("load-auto-profiles", "no"),
    ("load-select", "no"),
    ("load-positioning", "no"),
    ("load-commands", "no"),
    ("load-context-menu", "no"),
    ("osc", "no"),
    ("ytdl", "no"),
    ("osd-level", "0"),
    ("sid", "no"),
    ("audio-display", "no"),
    // The default sets four megabytes aside.
    ("curl-buffer-size", "512KiB"),
];

fn show(args: &[String]) -> Result<(), String> {
    let [file, w, h] = args else { return Err("needs a file, a width and a height".into()) };
    let size = |s: &String| s.parse::<usize>().ok().filter(|n| (16..=3840).contains(n));
    let (Some(w), Some(h)) = (size(w), size(h)) else { return Err("bad size".into()) };
    let len = room(w, h);
    let shm = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(file)
        .map_err(|e| e.to_string())?;
    shm.set_len(len as u64).map_err(|e| e.to_string())?;
    let map = unsafe {
        let all = libc::PROT_READ | libc::PROT_WRITE;
        libc::mmap(ptr::null_mut(), len, all, libc::MAP_SHARED, shm.as_raw_fd(), 0)
    };
    if map == libc::MAP_FAILED {
        return Err("no memory to share".into());
    }
    let head = |i: usize| unsafe { &*(map as *const AtomicU32).add(i) };

    let mut lines = std::io::stdin().lock().lines();
    let mut line = || lines.next().and_then(Result::ok).unwrap_or_default();
    let (agent, url, begin) = (line(), line(), line());
    // Another thread listens to the rest.
    drop(lines);
    if url.is_empty() {
        return Err("nothing to show".into());
    }
    let mut begin = begin.split(' ').filter_map(|n| n.parse::<f64>().ok());
    let (at, mut speed) = (begin.next().unwrap_or(0.0).max(0.0), begin.next().unwrap_or(1.0));

    let core = Mpv(unsafe { mpv::mpv_create() });
    if core.0.is_null() {
        return Err("libmpv did not start".into());
    }
    for (k, v) in LEAN.into_iter().chain([
        ("sub-font-provider", "none"),
        ("osd-font-provider", "none"),
        ("sub-auto", "no"),
        ("vo", "libmpv"),
        ("aid", "no"),
        ("audio", "no"),
        ("hwdec", "no"),
        ("keep-open", "yes"),
        // Every thread keeps pictures of its own, and one is quick enough unless they are large. mpv
        // would take one for every core to turn them into colours, which takes twice the work.
        ("vd-lavc-threads", if h > 720 { "2" } else { "1" }),
        ("zimg-threads", "1"),
        ("sws-scaler", "bilinear"),
        ("sws-fast", "yes"),
        ("demuxer-max-bytes", "6MiB"),
        ("demuxer-max-back-bytes", "256KiB"),
        ("demuxer-readahead-secs", "10"),
        ("framedrop", "vo"),
    ]) {
        core.set(k, v);
    }
    if !agent.is_empty() {
        core.set("user-agent", &agent);
    }
    core.set("start", &format!("{at:.3}"));
    core.set("speed", &format!("{speed:.4}"));
    if unsafe { mpv::mpv_initialize(core.0) } < 0 {
        return Err("libmpv did not start".into());
    }
    // Loading the libraries filled megabytes that a film never looks at again.
    shed::libraries();
    shed::code();

    let mut ctx: *mut mpv::mpv_render_context = ptr::null_mut();
    let mut how = [
        mpv::mpv_render_param {
            type_: mpv::mpv_render_param_type_MPV_RENDER_PARAM_API_TYPE,
            data: mpv::MPV_RENDER_API_TYPE_SW.as_ptr() as *mut c_void,
        },
        mpv::mpv_render_param { type_: 0, data: ptr::null_mut() },
    ];
    let r = unsafe { mpv::mpv_render_context_create(&mut ctx, core.0, how.as_mut_ptr()) };
    if r < 0 {
        return Err(unsafe { CStr::from_ptr(mpv::mpv_error_string(r)) }.to_string_lossy().into());
    }
    let (to, from) = channel();
    // Both live until the process ends.
    let waker: &'static Sender<Say> = Box::leak(Box::new(to.clone()));
    unsafe {
        let to = waker as *const Sender<Say> as *mut c_void;
        mpv::mpv_render_context_set_update_callback(ctx, Some(woken), to);
    }
    if core.command(&["loadfile", &url]) < 0 {
        return Err("it did not open".into());
    }
    drop(url);
    let heard = to.clone();
    std::thread::spawn(move || {
        for l in std::io::stdin().lock().lines().map_while(Result::ok) {
            if heard.send(Say::Line(l)).is_err() {
                return;
            }
        }
        let _ = heard.send(Say::Over);
    });

    let (mut shown, mut paused, mut jumped) = (0u32, false, std::time::Instant::now());
    let (mut size, mut fps) = ((0usize, 0usize), 0.0);
    let (mut watch, mut looked) = (Watch::default(), std::time::Instant::now());
    loop {
        let every = if shown > 0 { Watch::EVERY } else { Watch::EVERY / 8 };
        if looked.elapsed() > every {
            looked = std::time::Instant::now();
            watch.look();
        }
        // Empty mpv's event queue now and then. Only a broken stream matters here.
        let say = from.recv_timeout(every.min(Duration::from_millis(500)));
        loop {
            let e = unsafe { &*mpv::mpv_wait_event(core.0, 0.0) };
            match e.event_id {
                mpv::mpv_event_id_MPV_EVENT_NONE => break,
                mpv::mpv_event_id_MPV_EVENT_END_FILE => {
                    let end = unsafe { &*(e.data as *const mpv::mpv_event_end_file) };
                    if end.error < 0 {
                        return Err("the stream broke off".into());
                    }
                }
                mpv::mpv_event_id_MPV_EVENT_VIDEO_RECONFIG => size = (0, 0),
                _ => {}
            }
        }
        match say {
            Ok(Say::Over) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
            Ok(Say::Line(l)) => {
                let mut w = l.split(' ');
                match w.next() {
                    Some("pause") => {
                        paused = true;
                        core.property("pause", "yes");
                    }
                    Some("play") => {
                        paused = false;
                        core.property("pause", "no");
                    }
                    Some("at") => {
                        let mut n = w.filter_map(|n| n.parse::<f64>().ok());
                        let Some(song) = n.next().filter(|n| n.is_finite()) else { continue };
                        speed = n.next().filter(|n| (0.1..=4.0).contains(n)).unwrap_or(speed);
                        let Some(here) = core.number("time-pos") else { continue };
                        let song = if paused { song } else { song + lead(fps) * speed };
                        match follow(song.max(0.0), here, speed) {
                            // A jump takes a moment, so only ask for it once.
                            Follow::Jump if jumped.elapsed() > Duration::from_millis(1500) => {
                                jumped = std::time::Instant::now();
                                let ahead = if paused { 0.0 } else { 0.25 * speed };
                                let to = format!("{:.3}", song.max(0.0) + ahead);
                                core.command(&["seek", &to, "absolute+exact"]);
                            }
                            Follow::Jump => {}
                            Follow::Speed(k) => core.property("speed", &format!("{k:.4}")),
                        }
                    }
                    _ => {}
                }
            }
            Ok(Say::Picture) => {
                let news = unsafe { mpv::mpv_render_context_update(ctx) };
                if news & mpv::mpv_render_update_flag_MPV_RENDER_UPDATE_FRAME as u64 == 0 {
                    continue;
                }
                if size == (0, 0) {
                    let n = |k| core.number(k).unwrap_or(0.0) as i64;
                    let is = (n("dwidth"), n("dheight"));
                    size = fitted(is, (w, h));
                    fps = core.number("container-fps").unwrap_or(0.0);
                    head(6).store((fps * 1000.0) as u32, Ordering::Relaxed);
                }
                let line = stride(size.0);
                let slot = shown as usize % PICTURES;
                let mut wh = [size.0 as c_int, size.1 as c_int];
                let mut pitch = line;
                let at = unsafe { (map as *mut u8).add(HEAD + slot * stride(w) * h) };
                let p = |type_, data| mpv::mpv_render_param { type_, data };
                let mut how = [
                    p(
                        mpv::mpv_render_param_type_MPV_RENDER_PARAM_SW_SIZE,
                        wh.as_mut_ptr() as *mut c_void,
                    ),
                    p(
                        mpv::mpv_render_param_type_MPV_RENDER_PARAM_SW_FORMAT,
                        c"rgb0".as_ptr() as *mut c_void,
                    ),
                    p(
                        mpv::mpv_render_param_type_MPV_RENDER_PARAM_SW_STRIDE,
                        &mut pitch as *mut usize as *mut c_void,
                    ),
                    p(mpv::mpv_render_param_type_MPV_RENDER_PARAM_SW_POINTER, at as *mut c_void),
                    p(0, ptr::null_mut()),
                ];
                if unsafe { mpv::mpv_render_context_render(ctx, how.as_mut_ptr()) } < 0 {
                    continue;
                }
                for (i, v) in [size.0, size.1, line, slot].into_iter().enumerate() {
                    head(i + 1).store(v as u32, Ordering::Relaxed);
                }
                shown = shown.wrapping_add(1);
                head(5).store(shown, Ordering::Release);
                if shown == 1 {
                    head(0).store(MAGIC, Ordering::Release);
                    println!("open");
                    let _ = std::io::stdout().flush();
                    // The libraries fill megabytes when they are loaded, and a film needs few.
                    shed::libraries();
                    watch.look();
                }
            }
        }
    }
    // The system frees everything else when the process ends.
    unsafe { mpv::mpv_render_context_free(ctx) };
    let _ = std::fs::remove_file(file);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_follows_the_song() {
        assert_eq!(follow(10.0, 10.01, 1.0), Follow::Speed(1.0));
        assert_eq!(follow(90.0, 10.0, 1.0), Follow::Jump);
        let Follow::Speed(k) = follow(10.4, 10.0, 1.25) else { panic!() };
        assert!(k > 1.25 && k < 1.42, "behind, so a little faster: {k}");
        let Follow::Speed(k) = follow(10.0, 10.4, 1.0) else { panic!() };
        assert!(k < 1.0 && k > 0.87);
    }

    #[test]
    fn pictures_fit_and_are_even() {
        assert_eq!(fitted((1920, 1080), (1280, 720)), (1280, 720));
        assert_eq!(fitted((640, 360), (1280, 720)), (640, 360), "nothing is blown up");
        assert_eq!(fitted((720, 1280), (1280, 720)), (404, 720));
        assert_eq!(fitted((0, 0), (1280, 720)), (1280, 720));
        assert!(room(1280, 720) >= HEAD + PICTURES * 1280 * 720 * 4);
    }

    /// A real libmpv draws its own test picture into the shared memory.
    #[test]
    fn a_picture_arrives() {
        let file = std::env::temp_dir().join(format!("dt-video-{}", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let me = std::env::current_exe().unwrap();
        // The test runner starts itself again as the helper.
        let mut child = std::process::Command::new(me)
            .args(["--exact", "video::tests::helper", "--nocapture", "--ignored"])
            .env("DT_VIDEO_FILE", &file)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let mut to = child.stdin.take().unwrap();
        writeln!(to, "\nav://lavfi:testsrc=size=320x180:rate=30\n0 1").unwrap();
        let word = |b: &[u8], i: usize| u32::from_ne_bytes(b[i * 4..i * 4 + 4].try_into().unwrap());
        let begun = std::time::Instant::now();
        let seen = loop {
            let b = std::fs::read(&file).unwrap_or_default();
            if b.len() == room(640, 360) && word(&b, 0) == MAGIC && word(&b, 5) > 3 {
                break b;
            }
            assert!(begun.elapsed() < Duration::from_secs(20), "no picture came");
            std::thread::sleep(Duration::from_millis(50));
        };
        assert_eq!((word(&seen, 1), word(&seen, 2)), (320, 180));
        let at = HEAD + word(&seen, 4) as usize * stride(640) * 360;
        let colours: std::collections::HashSet<&[u8]> =
            seen[at..at + word(&seen, 3) as usize * 180].chunks(4).map(|p| &p[..3]).collect();
        assert!(colours.len() > 5, "a test picture has colours");
        drop(to);
        assert!(child.wait().unwrap().success());
        assert!(!file.exists(), "it leaves nothing behind");
    }

    #[test]
    #[ignore = "the helper of the test above"]
    fn helper() {
        if let Ok(f) = std::env::var("DT_VIDEO_FILE") {
            std::process::exit(run(&[f, "640".into(), "360".into()]));
        }
    }

    /// A wave file whose every sample is known.
    fn wave(seconds: usize) -> (std::path::PathBuf, Vec<i16>) {
        let n = 8000 * seconds;
        let s: Vec<i16> = (0..n).map(|i| ((i as f64 * 0.31).sin() * 9000.0) as i16).collect();
        let mut b = b"RIFF".to_vec();
        b.extend((36 + n as u32 * 2).to_le_bytes());
        b.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        b.extend(8000u32.to_le_bytes());
        b.extend(16000u32.to_le_bytes());
        b.extend(b"\x02\0\x10\0data");
        b.extend((n as u32 * 2).to_le_bytes());
        b.extend(s.iter().flat_map(|v| v.to_le_bytes()));
        let file = std::env::temp_dir().join(format!("dt-wave-{}-{seconds}", std::process::id()));
        std::fs::write(&file, b).unwrap();
        (file, s)
    }
    #[test]
    fn it_hears_every_sample() {
        let (file, was) = wave(40);
        let url = file.to_str().unwrap();
        let heard = listen("", url, 8000, was.len() + 8000).expect("it hears something");
        assert!(heard.len().abs_diff(was.len()) < 200, "{} of {}", heard.len(), was.len());
        let off = heard.iter().zip(&was).filter(|(a, b)| a.abs_diff(**b) > 40).count();
        assert!(off < was.len() / 1000, "{off} are wrong");
        assert!(listen("", url, 8000, 8000).is_none(), "longer than wanted");
        let _ = std::fs::remove_file(file);
    }
}
