//! Music videos. A switch on the cover picks cover or video. The sound always stays the song's own.
//! A helper program draws the picture and only runs while a video is on (`widgets/film.rs`,
//! `crates/player/src/video.rs`).

use super::kit::*;
use crate::app::{App, Message, Page, Pending};
use crate::face::{self, Face};
use crate::playback::{ToastKind, Track};
use crate::theme::{alpha, fs};
use crate::widgets::pill::pill;
use crate::widgets::{button, cover, film, icon, label};
use iced::widget::{button as looks, column, container, mouse_area, row, space, stack};
use iced::{Center, Color, Fill, Task};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// After this many seconds without anyone watching, the helper pauses. After the second number it
/// quits.
const REST: Duration = Duration::from_secs(2);
const LEAVE: Duration = Duration::from_secs(90);

#[derive(Debug, Clone)]
pub enum F {
    Show(bool),
    Toggle,
    Nudge(f64),
}

/// When the switch between cover and video can be seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    Always,
    /// While one points at the cover, and for a moment when there is something new.
    Near,
    Never,
}
impl Shown {
    pub const ALL: [(&'static str, &'static str); 3] =
        [("always", "Always"), ("near", "On hover"), ("never", "Hidden")];

    pub fn parse(s: &str) -> Shown {
        match s {
            "always" => Shown::Always,
            "never" => Shown::Never,
            _ => Shown::Near,
        }
    }
    pub fn key(self) -> &'static str {
        Shown::ALL[self as usize].0
    }
    pub fn next(self) -> Shown {
        Shown::parse(Shown::ALL[(self as usize + 1) % 3].0)
    }
}
/// How long the switch shows itself with a new song.
const HELLO: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct Film {
    id: String,
    there: bool,
    /// Until then the switch is seen without pointing at anything.
    hello: Option<Instant>,
    on: bool,
    asking: bool,
    parts: Vec<(f64, f64, f64)>,
    /// The parts come from listening to both. `asked`: that is on its way or done.
    heard: bool,
    asked: bool,
    secs: Option<f64>,
    over: bool,
    pub loose: bool,
    pub nudge: f64,
    reel: Option<Reel>,
    failed: u8,
}

struct Reel {
    child: Option<Child>,
    to: Option<ChildStdin>,
    broke: Arc<AtomicBool>,
    paused: Option<bool>,
}
impl Drop for Reel {
    fn drop(&mut self) {
        self.to = None;
        film::put(None);
        let Some(mut child) = self.child.take() else { return };
        std::thread::spawn(move || {
            for _ in 0..20 {
                if matches!(child.try_wait(), Ok(Some(_))) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            let _ = child.kill();
            let _ = child.wait();
        });
    }
}

fn helper() -> std::path::PathBuf {
    let beside = std::env::current_exe().ok().map(|p| p.with_file_name("duskytunesd"));
    beside.filter(|p| p.exists()).unwrap_or_else(|| "duskytunesd".into())
}

impl Reel {
    fn start(url: &str, agent: &str, at: f64, speed: f64, high: usize) -> std::io::Result<Reel> {
        static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::var_os("XDG_RUNTIME_DIR")
            .map_or_else(std::env::temp_dir, std::path::PathBuf::from);
        let file = dir.join(format!("duskytunes-film-{}-{n}", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let wide = (high * 16 / 9).next_multiple_of(2);
        let mut child = Command::new(helper())
            .arg("video")
            .arg(&file)
            .args([wide.to_string(), high.to_string()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let mut to = child.stdin.take();
        if let Some(to) = &mut to {
            // Sent through stdin, so the address does not show up in the process list.
            let one = |s: &str| s.replace(['\n', '\r'], "");
            writeln!(to, "{}\n{}\n{at:.3} {speed:.4}", one(agent), one(url))?;
        }
        let broke = Arc::new(AtomicBool::new(false));
        if let Some(out) = child.stdout.take() {
            let broke = broke.clone();
            std::thread::spawn(move || {
                for l in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                    if l == "open" {
                        let reel = film::Reel::open(&file, wide, high);
                        if reel.is_none() {
                            broke.store(true, Ordering::Relaxed);
                        }
                        film::put(reel);
                    }
                    // Once both sides have it open the name can go. The memory is freed when both
                    // are done.
                    let _ = std::fs::remove_file(&file);
                }
                let _ = std::fs::remove_file(&file);
                broke.store(true, Ordering::Relaxed);
            });
        }
        Ok(Reel { child: Some(child), to, broke, paused: None })
    }
    fn say(&mut self, l: &str) {
        if let Some(to) = &mut self.to {
            if writeln!(to, "{l}").is_err() {
                self.to = None;
            }
        }
    }
}

fn parts(v: &Value) -> Vec<(f64, f64, f64)> {
    let three = |p: &Value| {
        let n = |i: usize| p.get(i).and_then(Value::as_f64);
        Some((n(0)?, n(1)?, n(2)?))
    };
    v.as_array().map(|a| a.iter().filter_map(three).collect()).unwrap_or_default()
}
fn at(parts: &[(f64, f64, f64)], t: f64) -> f64 {
    let p = parts.iter().rev().find(|p| p.0 <= t).or(parts.first());
    p.map_or(t, |p| p.1 + t - p.0).max(0.0)
}

impl Film {
    fn wanted(&self) -> bool {
        self.on && self.there
    }
    pub fn showing(&self) -> bool {
        self.wanted() && !self.over
    }
    pub fn there(&self) -> bool {
        self.there
    }
}

impl App {
    fn film_params(&self) -> Option<Value> {
        let t = Track(self.pb.now.as_ref()?);
        Some(json!({
            "videoId": t.id(), "title": t.title(), "artists": t.artists(),
            "duration": self.pb.duration, "height": self.film_height(),
        }))
    }
    pub fn film_height(&self) -> i64 {
        self.prefs.get("videoHeight").and_then(Value::as_i64).unwrap_or(720).clamp(240, 1080)
    }

    pub fn film_follow(&mut self) -> Task<Message> {
        let id = match &self.pb.now {
            Some(n) if !self.soloist.on => Track(n).id(),
            _ => String::new(),
        };
        // The length tells the right video from others. Radio stations and videos themselves have
        // none.
        if id != self.film.id && (self.pb.duration > 0.0 || id.is_empty()) {
            self.film = Film { id: id.clone(), on: self.film.on, ..Film::default() };
            film::put(None);
            if let Some(p) = self.film_params().filter(|_| !id.is_empty()) {
                self.request("has_video", p, Pending::FilmThere(id));
            }
            return Task::none();
        }
        let playing = self.playing();
        let (t, speed) = (self.pb.shown_position(), self.pb.speed());
        let to = at(&self.film.parts, t) - self.film.nudge;
        let f = &mut self.film;
        if !f.wanted() {
            return Task::none();
        }
        f.over = f.secs.is_some_and(|s| to > s - 0.6);
        let unseen = film::unseen();
        let Some(reel) = &mut f.reel else {
            if !f.asking && unseen < REST {
                f.asking = true;
                let id = f.id.clone();
                if let Some(p) = self.film_params() {
                    self.request("get_video", p, Pending::Film(id));
                }
            }
            return Task::none();
        };
        if reel.broke.load(Ordering::Relaxed) || reel.to.is_none() {
            f.reel = None;
            return self.film_failed();
        }
        if unseen > LEAVE {
            f.reel = None;
            return Task::none();
        }
        let rest = !playing || unseen > REST;
        if reel.paused != Some(rest) {
            reel.paused = Some(rest);
            film::moves(!rest);
            reel.say(if rest { "pause" } else { "play" });
        }
        reel.say(&format!("at {:.3} {speed:.4}", to.max(0.0)));
        Task::none()
    }

    /// Failing once can be an expired address. After the second time, give up.
    fn film_failed(&mut self) -> Task<Message> {
        self.film.failed += 1;
        self.film.asking = false;
        if self.film.failed < 2 {
            return Task::none();
        }
        self.film.there = false;
        self.say("This song's video could not be played", ToastKind::Error)
    }

    pub fn film_again(&mut self) -> Task<Message> {
        self.film.reel = None;
        self.film.failed = 0;
        self.film_follow()
    }

    pub fn film_reply(&mut self, id: String, res: Result<Value, String>) -> Task<Message> {
        if id != self.film.id {
            return Task::none();
        }
        let v = match res {
            Ok(v) if !v.is_null() => v,
            _ => return self.film_failed(),
        };
        let nudge = self.prefs.get("videoShift").and_then(|n| n.get(&id)).and_then(Value::as_f64);
        let (t, speed) = (self.pb.shown_position(), self.pb.speed());
        let lead = if self.playing() { 0.8 * speed } else { 0.0 };
        let high = self.film_height() as usize;
        let f = &mut self.film;
        f.asking = false;
        f.loose = v.get("loose").and_then(Value::as_bool).unwrap_or(false);
        f.nudge = nudge.unwrap_or(0.0);
        f.secs = v.get("secs").and_then(Value::as_f64);
        // What was heard is better than what was guessed.
        if !f.heard {
            f.parts = v.get("parts").map(parts).unwrap_or_default();
        }
        if !f.on {
            return Task::none();
        }
        let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let from = (at(&f.parts, t) - f.nudge + lead).max(0.0);
        match Reel::start(&text("url"), &text("userAgent"), from, speed, high) {
            Ok(r) => f.reel = Some(r),
            Err(e) => {
                eprintln!("the video helper did not start: {e}");
                return self.film_failed();
            }
        }
        if !self.film.asked {
            self.film.asked = true;
            if let Some(p) = self.film_params() {
                self.request("get_video_times", p, Pending::FilmTimes(id));
            }
        }
        self.film_follow()
    }

    /// The daemon has listened to both, so the picture can move to where it belongs.
    pub fn film_times(&mut self, id: String, res: Result<Value, String>) -> Task<Message> {
        let heard = res.map(|v| parts(&v)).unwrap_or_default();
        if id != self.film.id || heard.is_empty() {
            return Task::none();
        }
        self.film.parts = heard;
        self.film.heard = true;
        self.film_follow()
    }

    pub fn film_there(&mut self, id: String, res: Result<Value, String>) -> Task<Message> {
        if id == self.film.id {
            self.film.there = res.ok().and_then(|v| v.as_bool()).unwrap_or(false);
            self.film.hello = self.film.there.then(|| Instant::now() + HELLO);
            film::put(None);
            return self.film_follow();
        }
        Task::none()
    }

    pub fn film(&mut self, m: F) -> Task<Message> {
        match m {
            F::Toggle => return self.film(F::Show(!self.film.on)),
            F::Show(on) if !self.film.there => {
                self.film.on = false;
                if on {
                    return self.say("This song has no video", ToastKind::Info);
                }
            }
            F::Show(on) => {
                self.film.on = on;
                self.film.hello = Some(Instant::now() + HELLO);
                self.film.failed = 0;
                if on {
                    film::put(None);
                    return self.film_follow();
                }
                self.film.reel = None;
            }
            F::Nudge(by) => {
                self.film.nudge = if by == 0.0 { 0.0 } else { self.film.nudge + by };
                let mut all = self
                    .prefs
                    .get("videoShift")
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                if all.len() > 300 {
                    all.clear();
                }
                all.insert(self.film.id.clone(), json!(self.film.nudge));
                self.prefs.set("videoShift", Value::Object(all));
                self.prefs.save();
                let task = self.film_follow();
                let n = self.film.nudge;
                let word = match n {
                    n if n > 0.0 => format!("Video {n:.1} s later"),
                    n if n < 0.0 => format!("Video {:.1} s earlier", -n),
                    _ => "Video as it was".into(),
                };
                return Task::batch([task, self.say(word, ToastKind::Info)]);
            }
        }
        Task::none()
    }
}

pub fn size(app: &App, px: f32) -> (f32, f32) {
    if app.film.showing() {
        ((px * 1.42).round(), (px * 1.42 * 9.0 / 16.0).round())
    } else {
        (px, px)
    }
}
pub fn round(app: &App) -> iced::border::Radius {
    match face::now() {
        Face::Lithic => app.look.slab(),
        Face::Material => 32.0,
        Face::Glass => 28.0,
        Face::Ink => 6.0,
        _ => 0.0,
    }
    .into()
}

pub fn screen<'a>(app: &App, name: &'static str, url: &str, w: f32, h: f32) -> El<'a> {
    cut_screen(app, name, url, (w, h), round(app))
}
/// With the corners of the frame it lies in.
pub fn cut_screen<'a>(
    app: &App,
    name: &'static str,
    url: &str,
    (w, h): (f32, f32),
    radius: iced::border::Radius,
) -> El<'a> {
    let px = h.max(w * 0.6);
    let (handle, rough, which) = super::kit::cover_now(app, name, url, px);
    let lift = app.look.p.paper_lift;
    let base: El = match &handle {
        Some(_) if !rough => space().into(),
        _ => container(artwork(app, url, px, 0.0, "music")).center(Fill).clip(true).into(),
    };
    let base = container(base)
        .width(w)
        .height(h)
        .style(move |_| fill_style(lift, iced::Border { radius, ..Default::default() }));
    cover::Cover {
        name,
        base: base.into(),
        handle,
        rough,
        which,
        radius,
        filter: iced::widget::image::FilterMethod::Linear,
        flies: name != cover::MINI && w < app.size.width,
        film: true,
    }
    .into()
}

/// For a cover, or a place near one.
pub fn switch<'a>(app: &App, room: f32) -> Option<El<'a>> {
    let s = switch_in_bar(app, room)?;
    if app.prefs.film_switch() == Shown::Always {
        return Some(s);
    }
    Some(crate::widgets::shy(s, false, 0.0).near_cover(app.film.hello).into())
}
/// Among other buttons, which come and go together.
pub fn switch_in_bar<'a>(app: &App, room: f32) -> Option<El<'a>> {
    if !app.film.there() || room < 150.0 || app.prefs.film_switch() == Shown::Never {
        return None;
    }
    let l = &match face::now() {
        Face::Departures => super::faces::departures::aboard(&app.look),
        _ => app.look.clone(),
    };
    let on = app.film.showing();
    let words = room >= 220.0;
    let r = match face::now() {
        Face::Lithic => -8.0,
        Face::Material | Face::Glass | Face::Metro | Face::Cosmos | Face::Mercury => 17.0,
        Face::Ink => 5.0,
        Face::Scrapbook => 2.0,
        Face::Deco => -9.0,
        Face::Cinema => 2.0,
        Face::Cards => 8.0,
        Face::Summit => 4.0,
        Face::Piano => 4.0,
        Face::Departures => 6.0,
        Face::Pool => 11.0,
        Face::Prix => 1.0,
        Face::Chrono => 9.0,
        Face::Desktop => face::RAISED,
        _ => 0.0,
    };
    let half = |name: &'static str, word: &'static str, mine: bool| -> El<'a> {
        let c = if mine { l.on_accent(l.accent) } else { l.p.ink };
        let mut w = row![icon(name, 16.0).color(c)].spacing(6).align_y(Center);
        if words {
            w = w.push(label(word).size(fs::SM).color(c));
        }
        let wide = if words { 82.0 } else { 34.0 };
        let mark: El = if mine {
            let edge = iced::Border { radius: r.into(), ..Default::default() };
            pill("film", l.accent, edge).into()
        } else {
            space().width(Fill).height(Fill).into()
        };
        let b = button(container(w).center(Fill))
            .padding(0)
            .width(wide)
            .height(30)
            .on_press(Message::Film(F::Show(word == "Video")))
            .style(move |_, _| looks::Style { text_color: c, ..looks::Style::default() });
        container(stack![mark, b]).width(wide).height(30).into()
    };
    let (line, thick) = match face::now() {
        Face::Comic | Face::Arcade => (l.p.ink, 3.0),
        _ => (alpha(l.p.ink, 0.12), 1.0),
    };
    let ground = alpha(l.p.paper, 0.9);
    let plate = move |_: &iced::Theme| {
        let edge = iced::Border {
            color: line,
            width: thick,
            radius: if r < 0.0 {
                r - 2.0
            } else if r > 0.0 {
                r + 2.0
            } else {
                0.0
            }
            .into(),
        };
        fill_style(ground, edge)
    };
    let waits = on && !film::here();
    let video = if waits { "clock" } else { "film" };
    let c = row![half("cd", "Cover", !on), half(video, "Video", on)].spacing(2);
    Some(container(c).padding(2.0 + thick).style(plate).into())
}

pub fn switched<'a>(app: &App, pic: impl Into<El<'a>>, w: f32) -> El<'a> {
    switched_below(app, pic, w, if w >= 220.0 { 12.0 } else { 6.0 })
}
/// `top`: how far below the upper edge the switch is.
pub fn switched_below<'a>(app: &App, pic: impl Into<El<'a>>, w: f32, top: f32) -> El<'a> {
    let Some(s) = switch_in_bar(app, w) else { return pic.into() };
    // As large as the picture, so all of it can be pointed at.
    let s = container(s).center_x(Fill).height(Fill).padding(pad(top, 0.0, 0.0, 0.0));
    let always = app.prefs.film_switch() == Shown::Always;
    let s = crate::widgets::shy(s, always, 0.0).near_cover(app.film.hello);
    stack![pic.into(), s].into()
}

pub fn floating(app: &App) -> Option<El<'_>> {
    let front = app.stage
        || app.theatre
        || app.focus
        || (app.page() == Page::Home
            && (face::now() != Face::Lithic || app.statue_choice() == "cover")
            && app.route().media.scroll < 420.0);
    let now = app.pb.now.as_ref().filter(|_| app.film.showing() && !front)?;
    let w = (app.size.width * 0.23).clamp(200.0, 380.0).round();
    let h = (w * 9.0 / 16.0).round();
    let pic = mouse_area(screen(app, cover::FLOAT, &Track(now).thumbnail(), w, h))
        .on_press(Message::Stage(true))
        .on_right_press(Message::NowMenu)
        .interaction(iced::mouse::Interaction::Pointer);
    let shut = button(container(icon("close", 16.0).color(Color::WHITE)).center(28))
        .padding(0)
        .on_press(Message::Film(F::Show(false)))
        .style(|_, _| looks::Style {
            background: Some(alpha(Color::BLACK, 0.55).into()),
            border: iced::Border { radius: 14.0.into(), ..Default::default() },
            ..looks::Style::default()
        });
    let shut = container(shut).width(Fill).align_x(iced::Right).padding(8);
    let pic = container(stack![pic, shut]).width(w).height(h);
    let below = match face::now() {
        Face::Lithic => crate::theme::size::PLAYER_BAR_H + 16.0,
        Face::Material | Face::Glass => 150.0,
        _ => super::faces::foot() + 18.0,
    };
    let side = if app.panel_shown() { crate::theme::size::PANEL_W } else { 0.0 } + 20.0;
    let c = container(pic).width(Fill).height(Fill).align_x(iced::Right).align_y(iced::Bottom);
    Some(column![c.padding(pad(0.0, side, below, 0.0))].into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_switch_goes_through_its_three_ways() {
        let ways = [Shown::Always, Shown::Near, Shown::Never];
        for (w, (key, _)) in ways.into_iter().zip(Shown::ALL) {
            assert_eq!((Shown::parse(key), w.key()), (w, key));
        }
        assert_eq!(ways.map(Shown::next), [Shown::Near, Shown::Never, Shown::Always]);
        assert_eq!(Shown::parse(""), Shown::Near);
    }

    #[test]
    fn a_moment_of_the_song_is_one_of_the_video() {
        assert_eq!(at(&[], 30.0), 30.0);
        let parts = [(0.0, 20.0, 80.0), (80.0, 110.0, 100.0)];
        assert_eq!(at(&parts, 0.0), 20.0);
        assert_eq!(at(&parts, 79.0), 99.0);
        assert_eq!(at(&parts, 85.0), 115.0);
        assert_eq!(at(&[(5.0, 0.0, 10.0)], 2.0), 0.0, "the song begins before the video");
    }
}
