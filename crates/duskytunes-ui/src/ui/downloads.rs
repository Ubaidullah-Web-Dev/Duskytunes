//! Downloads.qml, DownloadsPage.qml, DownloadButton.qml and lib/collections.js.

use super::frame::vscroll;
use super::kit::*;
use crate::app::{text, App, Message, Page};
use crate::ids;
use crate::theme::{self, alpha, fs};
use crate::widgets::{icon, label};
use iced::widget::canvas::{self, path::Arc, Frame, Geometry, LineCap, Path, Stroke};
use iced::widget::{column, container, row, space, stack, text as para};
use iced::{mouse, Center, Color, Fill, Radians, Rectangle, Renderer};
use serde_json::{json, Value};
use std::collections::HashSet;

#[derive(Default)]
pub struct Downloads {
    pub jobs: Vec<Value>,
    pub loaded: bool,
    pub error: String,
    /// The folder, format and so on; null until asked for.
    pub settings: Value,
    /// The collections whose tracks are listed.
    pub open: HashSet<String>,
}

impl Downloads {
    pub fn apply(&mut self, d: &Value) {
        if let Some(jobs) = d.get("jobs").and_then(Value::as_array) {
            self.jobs = jobs.clone();
            self.loaded = true;
            self.error.clear();
        }
    }
    pub fn job_for(&self, video_id: &str) -> Option<&Value> {
        self.jobs.iter().find(|j| !video_id.is_empty() && text(j, "videoId") == video_id)
    }
    /// Downloading or waiting to.
    pub fn busy(&self) -> usize {
        self.jobs.iter().filter(|j| waiting(j)).count()
    }
    /// What is moving first, then by age.
    fn queue(&self) -> Vec<&Value> {
        let mut out: Vec<&Value> = self.jobs.iter().filter(|j| waiting(j)).collect();
        out.sort_by_key(|j| (status(j) != "downloading", at(j, "createdAt")));
        out
    }
    /// Newest first.
    fn history(&self) -> Vec<&Value> {
        let mut out: Vec<&Value> = self.jobs.iter().filter(|j| !waiting(j)).collect();
        let when = |j: &Value| {
            if at(j, "finishedAt") > 0 {
                at(j, "finishedAt")
            } else {
                at(j, "createdAt")
            }
        };
        out.sort_by_key(|j| std::cmp::Reverse(when(j)));
        out
    }
}

fn status(j: &Value) -> &str {
    text(j, "status")
}
fn waiting(j: &Value) -> bool {
    matches!(status(j), "downloading" | "queued")
}
fn at(j: &Value, k: &str) -> i64 {
    j.get(k).and_then(Value::as_i64).unwrap_or(0)
}
fn percent(j: &Value) -> f32 {
    j.get("progress").and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 100.0) as f32
}

/// Why a track can or cannot be saved, and whether it can.
pub fn reason(id: &str) -> (bool, &'static str) {
    let tail = |p: &str, ok: fn(char) -> bool| {
        id.strip_prefix(p).is_some_and(|t| !t.is_empty() && t.chars().all(ok))
    };
    match ids::provider_of(id) {
        "" => (false, "Nothing is playing."),
        "local" => (false, "This track is already a local file."),
        "radio" => (false, "Live radio can\u{2019}t be downloaded."),
        "spotify" if tail("spotify:track:", |c| c.is_ascii_alphanumeric()) => {
            (true, "Saves a matching YouTube audio track.")
        }
        "soundcloud" if tail("sc:track:", |c| c.is_ascii_digit()) => {
            (true, "Save this SoundCloud track.")
        }
        "youtube"
            if id.len() == 11
                && id.chars().all(|c| c.is_ascii_alphanumeric() || "_-".contains(c)) =>
        {
            (true, "Save this track.")
        }
        _ => (false, "This track can\u{2019}t be downloaded."),
    }
}

/// A flat row, or the tracks of one album or playlist.
#[derive(Debug, PartialEq)]
enum Entry<'a> {
    Job(&'a Value),
    Group { label: &'a str, kind: &'a str, jobs: Vec<&'a Value> },
}

/// A group stands where its first track sorted.
fn group<'a>(list: &[&'a Value]) -> Vec<Entry<'a>> {
    let mut out: Vec<Entry<'a>> = Vec::new();
    for j in list {
        let name = text(j, "collection");
        if name.is_empty() {
            out.push(Entry::Job(j));
            continue;
        }
        let found = out.iter_mut().find_map(|e| match e {
            Entry::Group { label, jobs, .. } if *label == name => Some(jobs),
            _ => None,
        });
        match found {
            Some(jobs) => jobs.push(j),
            None => out.push(Entry::Group {
                label: name,
                kind: text(j, "collectionKind"),
                jobs: vec![j],
            }),
        }
    }
    out
}

/// What a finished batch reply amounts to.
pub fn batch_summary(res: &Value) -> (String, bool) {
    let n = |k: &str| at(res, k);
    let added = n("added");
    let mut parts = Vec::new();
    if added > 0 {
        parts.push(format!("{added} track{} added", if added == 1 { "" } else { "s" }));
    }
    if n("alreadyDownloaded") > 0 {
        parts.push(format!("{} already saved", n("alreadyDownloaded")));
    }
    if n("skipped") > 0 {
        parts.push(format!("{} unavailable", n("skipped")));
    }
    (
        if parts.is_empty() { "Nothing new to download".into() } else { parts.join(" \u{b7} ") },
        added > 0,
    )
}

pub fn view(app: &App) -> El<'_> {
    let l = &app.look;
    let d = &app.downloads;
    let (queue, history) = (d.queue(), d.history());
    let note = |s: &str, c: Color| -> El<'_> { para(s.to_string()).size(fs::SM).color(c).into() };
    let folder = text(&d.settings, "path");
    let sub = if folder.is_empty() {
        "Save a track with the download arrow beside its heart in the player.".to_string()
    } else {
        format!("Saving to {folder}")
    };
    let head = column![
        label("Downloads").font(theme::display()).size(fs::TITLE).color(l.p.ink),
        label(sub).size(fs::SM).color(l.ink_muted()).fill()
    ]
    .spacing(4)
    .padding(pad(8.0, 0.0, 0.0, 0.0));
    let on = app.connected();
    let buttons = row![
        maybe_btn(
            l,
            Some("folder"),
            "Open folder",
            on.then(|| Message::Call("open_download_folder", json!({})))
        ),
        maybe_btn(
            l,
            Some("trash"),
            "Clear history",
            (on && !history.is_empty()).then_some(Message::ClearDownloads)
        ),
        space::horizontal(),
        btn(
            l,
            Some("settings"),
            "Settings",
            false,
            Message::Nav(Page::Settings, json!({ "section": "downloads" }))
        )
    ]
    .spacing(8);
    let mut col =
        column![head, buttons, hline(l.line())].spacing(16).padding(pad(0.0, 0.0, 80.0, 0.0));
    if !on {
        let words = "Disconnected from Duskytunes. This list will update when it reconnects.";
        let r = row![icon("alert", fs::MD).color(l.p.alert), note(words, l.p.ink_dim)]
            .spacing(8)
            .align_y(Center);
        col = col.push(container(r).padding([8, 12]).width(Fill).style(plate(
            l.tint5(),
            l.line(),
            l.radius(),
        )));
    } else if !d.error.is_empty() {
        col = col.push(note(&d.error, l.p.alert)).push(btn(
            l,
            None,
            "Try again",
            false,
            Message::Reload,
        ));
    } else if !d.loaded {
        col = col.push(note("Loading downloads\u{2026}", l.ink_muted()));
    }
    if d.jobs.is_empty() {
        if d.loaded && d.error.is_empty() {
            let words = "Save a track with the download arrow beside its heart in the player. Downloads keep running when you close the window.";
            let c = column![
                icon("download", fs::HERO).color(l.ink_faint()),
                label("No downloads yet").size(fs::LG).color(l.p.ink),
                container(para(words).size(fs::MD).color(l.ink_muted()).center()).max_width(480)
            ]
            .spacing(8)
            .align_x(Center);
            col = col.push(container(c).center_x(Fill).padding(pad(40.0, 0.0, 0.0, 0.0)));
        }
        return vscroll(l, "page", col).into();
    }
    let titled =
        |name: &str, n: usize| if n > 0 { format!("{name} \u{b7} {n}") } else { name.to_string() };
    let mut a = column![heading(l, None, &titled("Queue", queue.len()))].spacing(8);
    if queue.is_empty() {
        a = a.push(note("Nothing downloading right now.", l.ink_muted()));
    }
    for e in group(&queue) {
        a = a.push(entry(app, e));
    }
    let mut b = column![
        heading(l, None, &titled("History", history.len())),
        note("Latest 200 downloads. Clearing history keeps your music files.", l.ink_faint())
    ]
    .spacing(8)
    .padding(pad(8.0, 0.0, 0.0, 0.0));
    if history.is_empty() {
        b = b.push(note("Finished downloads will appear here.", l.ink_muted()));
    }
    for e in group(&history) {
        b = b.push(entry(app, e));
    }
    vscroll(l, "page", col.push(a).push(b)).into()
}

fn entry<'a>(app: &'a App, e: Entry<'a>) -> El<'a> {
    match e {
        Entry::Job(j) => job(app, j),
        Entry::Group { label, kind, jobs } => collection(app, label, kind, jobs),
    }
}

/// A thin progress line, 240 px at most.
fn bar<'a>(l: &Look, pct: f32) -> El<'a> {
    let pct = pct.round() as u16;
    let part = |p: u16, c: Color| {
        container(space()).width(iced::FillPortion(p)).height(4).style(plate_bare(c, 2.0))
    };
    let mut r = row![].width(Fill);
    if pct > 0 {
        r = r.push(part(pct, l.accent));
    }
    if pct < 100 {
        r = r.push(part(100 - pct, alpha(l.accent, 0.0)));
    }
    container(r).max_width(240).height(4).style(plate_bare(l.line_soft(), 2.0)).into()
}

fn tool<'a>(l: &Look, name: &'static str, msg: Message) -> El<'a> {
    ib(name).size(fs::MD).dia(36.0).on(l, Some(msg))
}

fn job<'a>(app: &'a App, j: &'a Value) -> El<'a> {
    let l = &app.look;
    let st = status(j);
    let title = if text(j, "title").is_empty() { "Untitled" } else { text(j, "title") };
    let mut by = row![].spacing(6).align_y(Center);
    if !text(j, "source").is_empty() {
        by = by.push(eyebrow(text(j, "source"), l.ink_faint()));
    }
    by = by.push(label(text(j, "artists")).size(fs::SM).color(l.ink_muted()).fill());
    let small = |s: &str, c: Color| label(s).size(fs::SM).color(c).fill();
    let state: El = match st {
        "downloading" => row![
            bar(l, percent(j)),
            label(format!("{}%", percent(j).round()))
                .font(theme::mono())
                .size(fs::SM)
                .color(l.ink_muted())
        ]
        .spacing(8)
        .align_y(Center)
        .into(),
        "queued" => small("Waiting in queue", l.ink_muted()).into(),
        "completed" => {
            let file = text(j, "filePath").rsplit('/').next().unwrap_or_default();
            small(if file.is_empty() { "Saved" } else { file }, l.ink_muted()).into()
        }
        "failed" => {
            let e = text(j, "error");
            para(if e.is_empty() { "Download failed" } else { e })
                .size(fs::SM)
                .color(l.p.alert)
                .into()
        }
        _ => small("Cancelled", l.ink_muted()).into(),
    };
    let mut words =
        column![label(title).size(fs::MD).color(l.p.ink).fill(), by, state].spacing(2).width(Fill);
    let warnings =
        j.get("warnings").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    if st == "completed" && !warnings.is_empty() {
        let w: Vec<&str> = warnings.iter().filter_map(Value::as_str).collect();
        words = words.push(para(w.join(" \u{b7} ")).size(fs::SM).color(l.ink_faint()));
    }
    let id = json!({ "id": text(j, "id") });
    let act = match st {
        "downloading" | "queued" => tool(l, "close", Message::Call("cancel_download", id)),
        "completed" => tool(l, "folder", Message::Call("open_download", id)),
        _ => tool(l, "loading", Message::Call("retry_download", id)),
    };
    let r = row![artwork(app, text(j, "thumbnail"), 44.0, l.radius(), "music"), words, act]
        .spacing(12)
        .align_y(Center);
    hovered_row(l, container(r).padding(8).width(Fill))
}

fn collection<'a>(app: &'a App, name: &'a str, kind: &str, jobs: Vec<&'a Value>) -> El<'a> {
    let l = &app.look;
    let count = |s: &str| jobs.iter().filter(|j| status(j) == s).count();
    let (done, moving, queued) = (count("completed"), count("downloading"), count("queued"));
    let (failed, cancelled) = (count("failed"), count("cancelled"));
    let active = moving + queued > 0;
    let sum: f32 = jobs
        .iter()
        .map(|j| match status(j) {
            "downloading" => percent(j),
            "queued" => 0.0,
            _ => 100.0,
        })
        .sum();
    let pct = sum / jobs.len().max(1) as f32;
    let mut parts = Vec::new();
    if moving > 0 {
        parts.push(format!("Downloading {done} of {}", jobs.len()));
    } else if done > 0 {
        parts.push(format!("{done} saved"));
    }
    for (n, word) in [(queued, "waiting"), (failed, "failed"), (cancelled, "cancelled")] {
        if n > 0 {
            parts.push(format!("{n} {word}"));
        }
    }
    let cover =
        jobs.iter().map(|j| text(j, "thumbnail")).find(|t| !t.is_empty()).unwrap_or_default();
    let mut words = column![
        eyebrow(if kind == "album" { "Album" } else { "Playlist" }, l.ink_faint()),
        label(name).size(fs::MD).color(l.p.ink).fill()
    ]
    .spacing(2)
    .width(Fill);
    if active {
        let p = label(format!("{}%", pct.round()))
            .font(theme::mono())
            .size(fs::SM)
            .color(l.ink_muted());
        words = words.push(row![bar(l, pct), p].spacing(8).align_y(Center));
    }
    let tone = if failed + cancelled > 0 { l.p.alert } else { l.ink_muted() };
    words = words.push(label(parts.join(" \u{b7} ")).size(fs::SM).color(tone).fill());
    let mut head =
        row![artwork(app, cover, 44.0, l.radius(), "music"), words].spacing(12).align_y(Center);
    if let Some(j) = jobs.iter().find(|j| status(j) == "completed") {
        head = head.push(tool(
            l,
            "folder",
            Message::Call("open_download", json!({ "id": text(j, "id") })),
        ));
    }
    if active {
        let ids = jobs.iter().filter(|j| waiting(j)).map(|j| text(j, "id").to_string()).collect();
        head = head.push(tool(l, "close", Message::CancelDownloads(ids)));
    }
    let open = app.downloads.open.contains(name);
    head = head.push(tool(
        l,
        if open { "chevron-down" } else { "chevron-right" },
        Message::ToggleCollection(name.into()),
    ));
    let mut col = column![head].spacing(4);
    if open {
        col = col.push(
            container(column(jobs.into_iter().map(|j| job(app, j))))
                .padding(pad(0.0, 0.0, 0.0, 16.0)),
        );
    }
    hovered_row(l, container(col).padding(8).width(Fill))
}

/// The arrow beside the heart: the playing track's download, as a button.
pub fn button<'a>(app: &App, id: &str) -> El<'a> {
    let l = &app.look;
    let job = app.downloads.job_for(id);
    let st = job.map(status).unwrap_or_default();
    let (can, _) = reason(id);
    let (name, tint) = match st {
        "completed" => ("check-circle", l.accent),
        "failed" => ("alert", l.p.alert),
        "downloading" | "queued" => ("download", l.p.ink),
        _ if can => ("download", l.ink_muted()),
        _ => ("download", alpha(l.ink_faint(), 0.55)),
    };
    let mut b = ib(name).size(fs::MD);
    b.color = Some(tint);
    let b = b.on(l, Some(Message::Download));
    match job.filter(|j| waiting(j)) {
        Some(j) => {
            let ring = Ring { part: percent(j) / 100.0, on: l.accent, off: alpha(l.accent, 0.25) };
            stack![b, canvas::Canvas::new(ring).width(32).height(32)].into()
        }
        None => b,
    }
}

struct Ring {
    part: f32,
    on: Color,
    off: Color,
}
impl canvas::Program<Message> for Ring {
    type State = ();
    fn draw(
        &self,
        _: &(),
        r: &Renderer,
        _: &iced::Theme,
        b: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut f = Frame::new(r, b.size());
        let rad = b.width * 0.36;
        let line =
            |c| Stroke::default().with_color(c).with_width(2.0).with_line_cap(LineCap::Round);
        f.stroke(&Path::circle(f.center(), rad), line(self.off));
        if self.part > 0.0 {
            let start = -std::f32::consts::FRAC_PI_2;
            let arc = Arc {
                center: f.center(),
                radius: rad,
                start_angle: Radians(start),
                end_angle: Radians(start + std::f32::consts::TAU * self.part),
            };
            f.stroke(&Path::new(|p| p.arc(arc)), line(self.on));
        }
        vec![f.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_can_be_saved() {
        assert!(
            reason("YaEG2aWJnZ8").0 && reason("sc:track:12").0 && reason("spotify:track:4aB").0
        );
        for id in
            ["", "LOCAL:/a.flac", "DUSKYTUNES_RADIO:x", "sc:track:", "spotify:album:4aB", "short"]
        {
            assert!(!reason(id).0, "{id}");
        }
    }
    #[test]
    fn albums_collapse_where_their_first_track_stands() {
        let j = |id: &str, c: &str| json!({ "id": id, "collection": c, "collectionKind": "album" });
        let all = [j("1", ""), j("2", "A"), j("3", ""), j("4", "A")];
        let g = group(&all.iter().collect::<Vec<_>>());
        assert_eq!(g.len(), 3);
        assert_eq!(g[1], Entry::Group { label: "A", kind: "album", jobs: vec![&all[1], &all[3]] });
    }
    #[test]
    fn the_queue_shows_what_moves_first_and_history_the_newest() {
        let mut d = Downloads::default();
        d.apply(&json!({ "jobs": [
            { "id": "q", "status": "queued", "createdAt": 1 }, { "id": "d", "status": "downloading", "createdAt": 2 },
            { "id": "old", "status": "completed", "finishedAt": 5 }, { "id": "new", "status": "failed", "finishedAt": 9 }] }));
        let ids = |v: Vec<&Value>| v.iter().map(|j| text(j, "id").to_string()).collect::<Vec<_>>();
        assert_eq!(
            (ids(d.queue()), ids(d.history()), d.busy()),
            (vec!["d".into(), "q".into()], vec!["new".into(), "old".into()], 2)
        );
    }
    #[test]
    fn a_batch_says_what_happened() {
        assert_eq!(
            batch_summary(&json!({ "added": 1, "alreadyDownloaded": 2 })),
            ("1 track added \u{b7} 2 already saved".into(), true)
        );
        assert_eq!(batch_summary(&json!({})), ("Nothing new to download".into(), false));
    }
}
