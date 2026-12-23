//! ShortcutPicker.qml and the shortcut tiles on Home. One field takes a name or a playlist link.

use super::home::page_width;
use super::kit::*;
use crate::app::{text, App, Dialog, Message, Pending};
use crate::playback::ToastKind;
use crate::theme::fs;
use crate::widgets::{icon, label};
use crate::{links, personal};
use iced::widget::{column, container, hover, row, space, text as para};
use iced::{Center, Fill, Task};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::time::Duration;

const SHOWN: usize = 40;

#[derive(Default)]
pub struct Pins {
    pub query: String,
    seq: u64,
    remote: Vec<Value>,
    loading: bool,
    note: String,
}

#[derive(Debug, Clone)]
pub enum P {
    Open,
    Type(String),
    Look(u64),
    /// Pin it, or unpin it when it is pinned.
    Toggle(Value),
}

fn picks(app: &App) -> &[Value] {
    app.personal.get("picks").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
}

impl App {
    pub fn is_pick(&self, id: &str) -> bool {
        picks(self).iter().any(|p| text(p, "id") == id)
    }

    pub fn pins(&mut self, m: P) -> Task<Message> {
        match m {
            P::Open => {
                self.pins = Pins { seq: self.pins.seq + 1, ..Pins::default() };
                return self.apply(Message::OpenDialog(Dialog::Shortcuts));
            }
            P::Type(q) => {
                let p = &mut self.pins;
                p.seq += 1;
                p.query = q;
                p.remote.clear();
                p.note.clear();
                p.loading = p.query.trim().chars().count() >= 2;
                let n = p.seq;
                if p.loading {
                    return Task::perform(
                        async { tokio::time::sleep(Duration::from_millis(250)).await },
                        move |_| Message::Pins(P::Look(n)),
                    );
                }
            }
            P::Look(n) if n == self.pins.seq => match links::playlist(&self.pins.query) {
                Some(Ok(id)) => {
                    self.request("get_playlist", json!({ "id": id }), Pending::PinLink(n, id))
                }
                Some(Err(e)) => {
                    self.pins.loading = false;
                    self.pins.note = e.into();
                }
                None => {
                    let q = self.pins.query.trim().to_string();
                    self.request("search_all", json!({ "query": q }), Pending::PinSearch(n));
                }
            },
            P::Look(_) => {}
            P::Toggle(item) => {
                let (id, title) = (text(&item, "id").to_string(), text(&item, "title").to_string());
                let was = self.is_pick(&id);
                let Some(()) = self.with_personal(|p, now| {
                    if was {
                        personal::remove_pick(p, &id);
                    } else {
                        personal::add_pick(p, &item, now);
                    }
                }) else {
                    return self.say("Shortcuts are not loaded yet", ToastKind::Error);
                };
                return self.say(
                    format!("{} {title}", if was { "Unpinned" } else { "Pinned" }),
                    ToastKind::Success,
                );
            }
        }
        Task::none()
    }

    pub fn pins_found(&mut self, n: u64, res: Result<Vec<Value>, String>) {
        if n != self.pins.seq {
            return;
        }
        self.pins.loading = false;
        match res {
            Ok(v) => self.pins.remote = v,
            Err(e) => self.pins.note = e,
        }
    }
}

/// What a search gives that can be pinned.
pub fn pinnable(res: &Value) -> Vec<Value> {
    let group = |k: &str| res.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
    ["top", "playlists", "albums", "artists", "songs"].iter().flat_map(|k| group(k)).collect()
}

/// A playlist read from a link, as a card.
pub fn as_card(id: &str, pl: &Value) -> Value {
    let art = if text(pl, "cover").is_empty() { text(pl, "thumbnail") } else { text(pl, "cover") };
    json!({ "kind": "playlist", "id": id, "title": text(pl, "title"), "subtitle": text(pl, "subtitle"), "thumbnail": art })
}

fn candidates(app: &App) -> Vec<Value> {
    let q = app.pins.query.trim().to_lowercase();
    let is_link = links::playlist(&q).is_some();
    let recent = super::home::recents_of(&app.personal, None, SHOWN);
    let mine = recent.into_iter().chain(app.playlists.iter().cloned());
    let mine = mine.filter(|i| {
        !is_link && ["title", "subtitle"].iter().any(|k| text(i, k).to_lowercase().contains(&q))
    });
    let mut seen = HashSet::new();
    mine.chain(app.pins.remote.iter().cloned())
        .filter(|i| {
            matches!(text(i, "kind"), "song" | "album" | "playlist" | "artist")
                && !text(i, "title").is_empty()
        })
        .filter(|i| seen.insert(text(i, "id").to_string()))
        .take(SHOWN)
        .collect()
}

pub fn dialog(app: &App) -> El<'_> {
    let l = &app.look;
    let p = &app.pins;
    let head = row![
        label("Add a shortcut").size(fs::LG).color(l.p.ink).fill(),
        ib("close").size(fs::MD).on(l, Some(Message::CloseOverlay))
    ]
    .align_y(Center);
    let bar = row![
        icon("search", fs::MD).color(l.ink_muted()),
        field(
            l,
            "dialog",
            "Search, or paste a playlist link\u{2026}",
            &p.query,
            fs::MD,
            |s| Message::Pins(P::Type(s)),
            Message::Noop
        )
    ];
    let bar = container(bar.spacing(8).align_y(Center))
        .padding([0, 12])
        .height(40)
        .align_y(Center)
        .style(plate(l.p.paper_lift, l.line(), l.radius()));
    let found = candidates(app);
    let mut col = column![head, typed(l, bar)].spacing(12);
    let note = if !p.note.is_empty() {
        p.note.as_str()
    } else if p.loading {
        "Searching\u{2026}"
    } else if found.is_empty() {
        "Nothing found. Try another name, or paste a YouTube playlist link."
    } else {
        ""
    };
    if !note.is_empty() {
        col = col.push(para(note).size(fs::SM).color(if p.note.is_empty() {
            l.ink_muted()
        } else {
            l.p.alert
        }));
    }
    let rows = found.into_iter().map(|it| {
        let (on, round) = (app.is_pick(text(&it, "id")), text(&it, "kind") == "artist");
        let words = column![
            label(text(&it, "title")).size(fs::MD).color(l.p.ink).fill(),
            label(what(&it)).size(fs::SM).color(l.ink_muted()).fill()
        ]
        .spacing(1);
        let r = row![
            artwork(
                app,
                text(&it, "thumbnail"),
                40.0,
                if round { 20.0 } else { l.radius() },
                if round { "user" } else { "music" }
            ),
            words.width(Fill),
            icon(if on { "check-circle" } else { "add" }, fs::MD).color(if on {
                l.accent
            } else {
                l.ink_muted()
            })
        ];
        row_btn(
            l,
            container(r.spacing(12).align_y(Center)).padding([0, 8]),
            52.0,
            None,
            None,
            Message::Pins(P::Toggle(it)),
        )
    });
    col.push(
        container(super::frame::vscroll(l, "dialog-list", column(rows)))
            .height((app.size.height - 260.0).clamp(120.0, 416.0)),
    )
    .into()
}

pub fn what(it: &Value) -> String {
    let kind = match text(it, "kind") {
        "song" => "Song",
        "album" => "Album",
        "playlist" => "Playlist",
        _ => "Artist",
    };
    match text(it, "subtitle") {
        "" => kind.into(),
        // YouTube's own subtitles often begin with the kind.
        s if s.starts_with(kind) => s.into(),
        s => format!("{kind} \u{b7} {s}"),
    }
}

/// The pinned tiles and one to add more; nothing without a shortcut.
pub fn grid(app: &App) -> Option<El<'_>> {
    let l = &app.look;
    let mine = picks(app);
    if mine.is_empty() {
        return None;
    }
    let cols = ((page_width(app) + 12.0) / 252.0).floor().clamp(1.0, 4.0) as usize;
    let mut tiles: Vec<El> = Vec::new();
    for it in mine {
        let round = text(it, "kind") == "artist";
        let r = row![
            artwork(
                app,
                text(it, "thumbnail"),
                44.0,
                if round { 22.0 } else { l.radius() },
                if round { "user" } else { "music" }
            ),
            column![
                label(text(it, "title")).size(fs::MD).color(l.p.ink).fill(),
                label(what(it)).size(fs::XS).color(l.ink_muted()).fill()
            ]
            .spacing(1)
            .width(Fill)
        ];
        let base = row_btn(
            l,
            container(r.spacing(10).align_y(Center)).padding([0, 6]),
            56.0,
            Some(l.tint5()),
            Some(l.line_soft()),
            Message::OpenCard(it.clone()),
        );
        let mut acts = row![].spacing(2).align_y(Center);
        if !round {
            acts = acts.push(
                ib("play")
                    .size(fs::SM)
                    .dia(28.0)
                    .primary()
                    .on(l, Some(Message::PlayCard(it.clone()))),
            );
        }
        acts = acts.push(
            ib("close")
                .size(fs::SM)
                .dia(28.0)
                .tip("Remove shortcut")
                .on(l, Some(Message::Pins(P::Toggle(it.clone())))),
        );
        let acts = container(acts).padding(3).style(plate_bare(l.p.paper_lift, l.radius()));
        tiles.push(hover(
            base,
            container(acts)
                .padding([0, 6])
                .width(Fill)
                .height(56)
                .align_x(iced::Right)
                .align_y(Center),
        ));
    }
    let more = row![
        icon("add", fs::MD).color(l.ink_muted()),
        label("Add shortcut").size(fs::MD).color(l.ink_muted())
    ]
    .spacing(8)
    .align_y(Center);
    tiles.push(row_btn(
        l,
        container(more).center_x(Fill),
        56.0,
        None,
        Some(l.line()),
        Message::Pins(P::Open),
    ));
    let mut col = column![].spacing(12);
    let mut tiles = tiles.into_iter().peekable();
    while tiles.peek().is_some() {
        let mut r = row![].spacing(12);
        for _ in 0..cols {
            r = r.push(tiles.next().unwrap_or_else(|| space::horizontal().into()));
        }
        col = col.push(r);
    }
    Some(column![heading(l, Some("pin"), "Shortcuts", "選"), col].spacing(16).into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cards_say_what_they_are_once() {
        assert_eq!(
            what(&json!({ "kind": "playlist", "subtitle": "Playlist \u{b7} YouTube" })),
            "Playlist \u{b7} YouTube"
        );
        assert_eq!(what(&json!({ "kind": "song", "subtitle": "Sia" })), "Song \u{b7} Sia");
        assert_eq!(what(&json!({ "kind": "artist" })), "Artist");
        assert_eq!(
            as_card("VLx", &json!({ "title": "T", "thumbnail": "a", "cover": null }))["thumbnail"],
            "a"
        );
    }
}
