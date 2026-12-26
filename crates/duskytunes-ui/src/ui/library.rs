//! Local music and the Spotify sign-in page.

use super::kit::*;
use super::media::{centred, collection, filter, grid, loaded, scroll};
use super::settings::{Pick, Set};
use super::tracks::Opts;
use crate::app::{text, App, Message};
use crate::theme::{self, fs};
use crate::widgets::{icon, label};
use iced::widget::{column, container, row, space, text as para};
use iced::{Center, Fill};
use serde_json::{json, Value};

fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
}

/// Local music in the shape of a playlist, so the same table can show it.
pub fn as_collection(mut lib: Value) -> Value {
    let songs = lib.get_mut("songs").map(Value::take).unwrap_or_default();
    if let Some(o) = lib.as_object_mut() {
        o.insert("items".into(), if songs.is_array() { songs } else { json!([]) });
    }
    lib
}

pub fn local(app: &App) -> El<'_> {
    let l = &app.look;
    let d = match loaded(app, "local music") {
        Ok(d) => d,
        Err(e) => return e,
    };
    let folders = arr(d, "folders");
    let mut chips = row![].spacing(8).align_y(Center);
    for f in folders.iter().filter_map(Value::as_str) {
        let r = row![
            label(super::settings::shorten(f, 44))
                .font(theme::mono())
                .size(fs::SM)
                .color(l.p.ink_dim),
            ib("close")
                .size(fs::SM)
                .dia(24.0)
                .tip("Stop watching this folder")
                .on(l, Some(Message::Set(Set::RemoveFolder(f.into()))))
        ];
        chips = chips.push(
            container(r.spacing(4).align_y(Center))
                .padding(pad(0.0, 4.0, 0.0, 12.0))
                .height(32)
                .align_y(Center)
                .style(plate(l.tint5(), l.line(), l.radius())),
        );
    }
    if folders.is_empty() {
        chips = chips.push(
            label("No folders yet. Add the one your music sits in.")
                .size(fs::SM)
                .color(l.ink_muted()),
        );
    }
    let top = row![
        container(super::frame::hscroll(l, chips)).width(Fill),
        pill(
            l,
            Some("add"),
            "Add folder",
            false,
            Some(Message::Set(Set::Browse(Pick::MusicFolder)))
        ),
        pill(l, Some("on-repeat"), "Rescan", false, Some(Message::Reload)),
    ];
    let view = app.local_view;
    let mut tabs = row![].spacing(8).align_y(Center);
    for (k, name) in [("songs", "Songs"), ("albums", "Albums"), ("artists", "Artists")] {
        tabs = tabs.push(chip(l, name, view == k, Message::LocalView(k)));
    }
    let tabs = tabs.push(space::horizontal()).push(filter(app, "Filter"));
    let head =
        column![top.spacing(8).align_y(Center), tabs].spacing(16).padding(pad(16.0, 0.0, 0.0, 0.0));
    if view == "songs" {
        let some = !arr(d, "items").is_empty();
        let play = |shuffle| some.then_some(Message::PlayFrom(None, Some(shuffle)));
        let controls = row![
            maybe_primary(l, Some("play"), "Play all", play(false)),
            maybe_btn(l, Some("shuffle"), "Shuffle", play(true))
        ]
        .spacing(12);
        let o = Opts { source: "Local music".into(), ..Opts::default() };
        return collection(app, d, head.into(), controls.into(), o, None);
    }
    let q = app.route().media.query.trim().to_lowercase();
    let hit =
        |c: &&Value| ["title", "subtitle"].iter().any(|k| text(c, k).to_lowercase().contains(&q));
    let cards: Vec<Value> = arr(d, view).iter().filter(hit).cloned().collect();
    if cards.is_empty() {
        return column![head, centred(app, "Nothing on this device matches.", false)].into();
    }
    scroll(app, column![head, grid(app, &cards)].spacing(16))
}

pub fn gated(app: &App) -> bool {
    app.pb.provider == "spotify"
        && !app.pb.spotify.get("signedIn").and_then(Value::as_bool).unwrap_or(false)
}

pub fn spotify_gate(app: &App) -> El<'_> {
    let l = &app.look;
    let sp = &app.pb.spotify;
    let (waiting, failure) = (text(sp, "flow") == "browser", text(sp, "error"));
    let go = match (waiting, failure) {
        (true, _) => "Waiting for your browser\u{2026}",
        (_, "") => "Sign in to Spotify",
        _ => "Try another account",
    };
    let (note, ink) = match (waiting, failure) {
        (true, _) => (
            "Finish the authorization in the tab that opened, then come back here.".to_string(),
            l.ink_muted(),
        ),
        (_, "") => (
            "Premium plays from Spotify itself. With a free account your library and playlists are here too, and the songs play from YouTube Music.".into(),
            l.ink_muted(),
        ),
        (_, e) => (e.to_string(), l.accent),
    };
    let col = column![
        icon("spotify", 40.0).color(theme::provider_color("spotify")),
        btn(l, None, go, true, Message::Call("spotify_sign_in", json!({}))),
        para(note).size(fs::SM).color(ink).align_x(Center)
    ];
    container(col.spacing(12).max_width(440).align_x(Center)).center(Fill).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_songs_become_a_collection() {
        let c = as_collection(json!({ "songs": [{ "video_id": "LOCAL:a" }], "folders": ["/m"] }));
        assert_eq!((arr(&c, "items").len(), arr(&c, "folders").len()), (1, 1));
        assert_eq!(as_collection(json!({}))["items"], json!([]));
    }
}
