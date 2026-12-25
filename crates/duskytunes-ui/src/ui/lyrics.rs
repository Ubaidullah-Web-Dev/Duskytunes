//! LyricsPanel.qml: what surrounds the words of the song (`verse.rs` sings them).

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
    /// The track these are for.
    pub id: String,
    pub data: Option<Value>,
    pub song: Arc<Song>,
    pub loading: bool,
    pub offset_ms: i64,
    /// When the daemon last said where playback is.
    pub heard: Option<Instant>,
    /// Scrolled by hand: the view waits before it follows the song again.
    pub held: bool,
}

impl Lyrics {
    pub fn set(&mut self, data: Option<Value>, secs: f64) {
        self.song = Arc::new(data.as_ref().map(Song::new).unwrap_or_default());
        self.data = data;
        self.held = false;
        self.guess(secs);
    }
    /// Words nobody timed are spread over the song, once its length is known.
    pub fn guess(&mut self, secs: f64) {
        if self.song.synced || self.song.lines.is_empty() || secs < 30.0 {
            return;
        }
        if let Some(song) = self.data.as_ref().and_then(|d| Song::guessed(d, secs * 1000.0)) {
            self.song = Arc::new(song);
        }
    }
    /// What there is to say about the times, when they are not this recording's own.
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

/// The words of what plays, or why there are none. Only the panel and Now Playing have a footer.
pub fn view(app: &App, sing: Sing) -> El<'_> {
    let l = &app.look;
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
            c = c.push(btn(l, Some("loading"), "Retry lookup", false, Message::LyricsRetry));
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
    );
    let hint: El = if ly.held && ly.synced() {
        let back = row![
            icon("loading", fs::SM).color(l.on_accent(l.accent)),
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
    let source = ly.data.as_ref().map(|d| text(d, "source")).unwrap_or_default();
    let credit = match source {
        "" => String::new(),
        s if s.starts_with("Source:") => s.to_string(),
        s => format!("Lyrics from {}", s),
    };
    let credit = match ly.doubt() {
        Some(d) => format!("{credit}, {d}"),
        None => credit,
    };
    let mut foot =
        row![label(credit).font(theme::mono()).size(fs::MICRO).color(l.ink_faint()).fill()]
            .spacing(4)
            .align_y(Center);
    foot = foot.push(
        ib("card")
            .dia(24.0)
            .size(fs::MD)
            .tip("Lyric card \u{b7} C")
            .on(l, Some(Message::Card(super::card::C::Open))),
    );
    if ly.synced() {
        let nudge = |s: &str, d: i64| {
            let t = label(s).font(theme::mono()).size(fs::MICRO).color(l.p.ink_dim);
            row_btn(l, container(t).center_x(Fill), 24.0, None, None, Message::LyricsNudge(d))
        };
        foot = foot
            .push(
                label(format!("Timing {}", offset(ly.offset_ms)))
                    .font(theme::mono())
                    .size(fs::MICRO)
                    .color(l.ink_faint()),
            )
            .push(container(nudge("\u{2212}0.5", -500)).width(34))
            .push(container(nudge("Reset", 0)).width(40))
            .push(container(nudge("+0.5", 500)).width(34));
    }
    column![
        stack![verse, hint].width(Fill).height(Fill),
        hline(l.line_soft()),
        container(foot).padding([8, 12])
    ]
    .into()
}

pub fn offset(ms: i64) -> String {
    match ms {
        0 => "0.0s".into(),
        _ => format!("{}{:.1}s", if ms > 0 { "+" } else { "" }, ms as f64 / 1000.0),
    }
}
