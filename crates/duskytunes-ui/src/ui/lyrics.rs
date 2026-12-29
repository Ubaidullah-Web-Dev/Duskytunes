//! The lyrics panel. `verse.rs` draws the words themselves.

use super::kit::*;
use super::verse::{Sing, Song, Verse};
use crate::app::{text, App, Message};
use crate::theme::{self, fs};
use crate::widgets::{icon, label};
use iced::widget::{column, container, mouse_area, row, space, stack, text as para};
use iced::{Center, Fill};
use serde_json::Value;
use std::sync::Arc;
use std::time::Instant;

#[derive(Default)]
pub struct Lyrics {
    pub id: String,
    pub data: Option<Value>,
    pub song: Arc<Song>,
    pub loading: bool,
    pub offset_ms: i64,
    /// When `position` was last known to be right.
    pub heard: Option<Instant>,
    /// The last position the daemon told us, in seconds.
    pub told: f64,
    /// The source chosen by hand.
    pub asked: &'static str,
    /// After scrolling by hand, wait a bit before following the song again.
    pub held: bool,
}

impl Lyrics {
    pub fn set(&mut self, data: Option<Value>, secs: f64) {
        self.song = Arc::new(data.as_ref().map(Song::new).unwrap_or_default());
        self.data = data;
        self.held = false;
        self.guess(secs);
    }
    pub fn guess(&mut self, secs: f64) {
        if self.song.synced || self.song.lines.is_empty() || secs < 30.0 {
            return;
        }
        if let Some(song) = self.data.as_ref().and_then(|d| Song::guessed(d, secs * 1000.0)) {
            self.song = Arc::new(song);
        }
    }
    pub fn doubt(&self) -> Option<&'static str> {
        if self.song.guess {
            return Some("timing is a guess");
        }
        let from = self.data.as_ref().map(|d| text(d, "timing")).unwrap_or_default();
        (from == "borrowed").then_some("timed after the original song")
    }
    fn flag(&self, k: &str) -> bool {
        self.data.as_ref().and_then(|d| d.get(k)).and_then(Value::as_bool).unwrap_or(false)
    }
    pub fn synced(&self) -> bool {
        self.song.synced
    }
}

pub fn view(app: &App, sing: Sing) -> El<'_> {
    let wet = super::faces::pool::afloat(&app.look);
    let l = match sing {
        Sing::Stage | Sing::Focus | Sing::Mini if crate::face::now() == crate::face::Face::Pool => {
            &wet
        }
        _ => &app.look,
    };
    let ly = &app.lyrics;
    let now = app.pb.now.as_ref();
    let get = |k: &str| now.map(|n| text(n, k)).unwrap_or_default();
    let mono = |s: &str| label(s).font(theme::mono()).size(fs::XS).color(l.ink_faint());
    if ly.loading {
        return container(
            column![
                mono("Resolving lyrics"),
                label(get("title")).size(fs::MD).color(l.p.ink),
                label(get("artists")).size(fs::SM).color(l.ink_muted())
            ]
            .spacing(4)
            .padding([0, 16]),
        )
        .center(Fill)
        .into();
    }
    let instrumental = ly.flag("instrumental");
    if instrumental || ly.song.lines.is_empty() {
        let (title, sub) = match (now.is_some(), instrumental) {
            (false, _) => ("Nothing is playing.", String::new()),
            (_, true) => (
                "Instrumental track.",
                "There are no vocal lines to follow for this recording.".into(),
            ),
            _ => (
                "No lyrics found for this track.",
                format!("{} \u{b7} {}", get("title"), get("artists")),
            ),
        };
        let mut c = column![
            icon("mic", fs::XL).color(l.ink_faint()),
            label(title).size(fs::MD).color(l.p.ink),
            para(sub).size(fs::SM).color(l.ink_muted()).center()
        ]
        .spacing(6)
        .align_x(Center);
        if now.is_some() && !instrumental {
            let other = maybe_btn(l, Some("search"), "Another source", Some(sources(ly)));
            c = c.push(space().height(6)).push(
                row![
                    btn(l, Some("search"), "Look again", false, Message::LyricsFrom("auto")),
                    crate::widgets::anchor(other)
                ]
                .spacing(8),
            );
        }
        return container(c).padding(16).center(Fill).into();
    }

    let verse = Verse::new(
        l,
        ly.song.clone(),
        app.lyric_pos_ms(),
        app.playing() && app.pb.seek_drag.is_none(),
        ly.held,
        sing,
    )
    .pace(app.pb.speed());
    let hint: El = if ly.held && ly.synced() {
        let back = row![
            icon("mic", fs::SM).color(l.on_accent(l.accent)),
            label("Back to the song").size(fs::SM).color(l.on_accent(l.accent))
        ]
        .spacing(8)
        .align_y(Center);
        let back =
            container(back).padding([0, 14]).center_y(34).style(plate_bare(l.accent, l.radius()));
        let back = mouse_area(back)
            .on_press(Message::LyricsHold(false))
            .interaction(iced::mouse::Interaction::Pointer);
        container(crate::widgets::arrive("back", (0.0, 14.0), None, back))
            .center_x(Fill)
            .height(Fill)
            .align_y(iced::Bottom)
            .padding(12)
            .into()
    } else {
        space().into()
    };

    if matches!(sing, Sing::Focus | Sing::Mini) {
        return stack![verse, hint].width(Fill).height(Fill).into();
    }
    let from = match ly.doubt() {
        Some(d) => format!("{}, {d}", credit(ly)),
        None => credit(ly),
    };
    let long = from.chars().count() > 34;
    let from = label(from).font(theme::mono()).size(fs::XS).color(l.ink_muted());
    let from = if long { from.fill() } else { from };
    let more = icon("chevron-down", fs::XS).color(l.ink_faint());
    let from = container(row![from, more].spacing(6).align_y(Center)).padding([0, 6]);
    let from = row_btn(l, from, 24.0, None, None, sources(ly));
    let card = ib("card")
        .dia(26.0)
        .size(fs::MD)
        .tip(crate::keys::hint("Lyric card", crate::keys::Act::Card))
        .on(l, Some(Message::Card(super::card::C::Open)));
    let first = row![container(from).width(Fill), card];
    let nudge = |s: &str, w: f32, d: i64| {
        let t = label(s).size(fs::XS).color(l.p.ink_dim);
        let b = row_btn(l, container(t).center_x(Fill), 26.0, None, None, Message::LyricsNudge(d));
        container(b).width(w)
    };
    let timing = ly.synced().then(|| {
        let now = label(format!("Timing {}", offset(ly.offset_ms))).size(fs::XS);
        row![
            container(now.color(l.ink_muted())).padding([0, 6]),
            space::horizontal(),
            nudge("\u{2212}0.1", 38.0, -100),
            nudge("Reset", 48.0, 0),
            nudge("+0.1", 38.0, 100)
        ]
        .align_y(Center)
    });
    let foot = column![first.spacing(4).align_y(Center)].push(timing).spacing(2);
    column![
        stack![verse, hint].width(Fill).height(Fill),
        container(hline(l.line_soft())).padding([0, 12]),
        container(foot).padding(pad(8.0, 10.0, 12.0, 10.0))
    ]
    .into()
}

/// Where lyrics can come from: the key the daemon knows, and the name.
const SOURCES: [(&str, &str); 10] = [
    ("auto", "The best match"),
    ("lyricsplus", "LyricsPlus (Apple, Musixmatch, QQ)"),
    ("boidu", "Boidu"),
    ("unison", "Unison"),
    ("lrclib", "LRCLIB"),
    ("youtube", "YouTube Music"),
    ("netease", "Netease"),
    ("qq", "QQ Music"),
    ("kugou", "Kugou"),
    ("ovh", "lyrics.ovh (words only)"),
];
pub fn sources(ly: &Lyrics) -> Message {
    let now = if ly.asked.is_empty() { "auto" } else { ly.asked };
    let all = SOURCES.iter().map(|(k, name)| (name.to_string(), *k == now, Message::LyricsFrom(k)));
    Message::OpenMenu(crate::app::MenuFor::Pick(all.collect()))
}
pub fn credit(ly: &Lyrics) -> String {
    match ly.data.as_ref().map(|d| text(d, "source")).unwrap_or_default() {
        "" => "Lyrics source".into(),
        s if s.starts_with("Source:") => s.to_string(),
        s => format!("Lyrics from {s}"),
    }
}

pub fn offset(ms: i64) -> String {
    match ms {
        0 => "0.0s".into(),
        _ => format!("{}{:.1}s", if ms > 0 { "+" } else { "" }, ms as f64 / 1000.0),
    }
}
