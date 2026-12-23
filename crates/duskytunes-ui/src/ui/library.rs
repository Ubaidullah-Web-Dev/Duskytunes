//! LocalMusic.qml, ListeningInsights.qml and SpotifyGate.qml.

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

/// The daemon's local library in the shape of a playlist, so the same table plays it.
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
                .font(theme::MONO)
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

fn span(secs: f64) -> String {
    let s = secs.max(0.0).round() as u64;
    let (h, m) = (s / 3600, s % 3600 / 60);
    if h > 0 {
        format!("{h}h {m}m")
    } else {
        format!("{m}m")
    }
}

pub fn insights(app: &App) -> El<'_> {
    let l = &app.look;
    let mut chips = row![].spacing(8);
    for (k, name) in [("day", "Day"), ("week", "Week"), ("month", "Month")] {
        chips = chips.push(chip(l, name, app.period == k, Message::Period(k)));
    }
    let d = match loaded(app, "listening history") {
        Ok(d) => d,
        Err(e) => return column![chips, e].padding(pad(16.0, 0.0, 0.0, 0.0)).into(),
    };
    let num = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let cell = |name: &str, value: String| {
        container(
            column![
                eyebrow(name, l.ink_muted()),
                label(value).font(theme::display()).size(fs::XL).color(l.p.ink)
            ]
            .spacing(8),
        )
        .padding(16)
        .width(200)
        .style(plate(l.tint5(), l.line_soft(), l.radius()))
    };
    let totals = row![
        cell("Plays", format!("{}", num(d, "plays"))),
        cell("Known duration", span(num(d, "knownDurationSeconds")))
    ]
    .spacing(12);
    let list = |key: &str, name: &'static str, main: &'static str, empty: &'static str| {
        let rows = arr(d, key);
        let most = rows.iter().map(|r| num(r, "plays")).fold(1.0, f64::max);
        let mut c = column![label(name).size(fs::LG).color(l.p.ink)].spacing(4).width(Fill);
        if rows.is_empty() {
            c = c.push(para(empty).size(fs::SM).color(l.ink_muted()));
        }
        for (i, r) in rows.iter().enumerate() {
            let plays = num(r, "plays");
            let mut words = column![label(text(r, main)).size(fs::MD).color(l.p.ink).fill()]
                .spacing(2)
                .width(Fill);
            if !text(r, "artists").is_empty() {
                words =
                    words.push(label(text(r, "artists")).size(fs::SM).color(l.ink_muted()).fill());
            }
            // How each compares with the most played.
            let part = ((plays / most * 1000.0) as u16).max(1);
            let bar = row![
                container(space()).width(iced::FillPortion(part)).height(2).style(bg(l.accent)),
                space().width(iced::FillPortion(1001 - part))
            ];
            let line = row![
                label(format!("{:02}", i + 1))
                    .font(theme::MONO)
                    .size(fs::XS)
                    .color(l.ink_faint())
                    .width(24),
                words,
                label(format!("{plays} play{}", if plays == 1.0 { "" } else { "s" }))
                    .font(theme::MONO)
                    .size(fs::XS)
                    .color(l.ink_muted())
            ];
            c = c.push(column![line.spacing(12).align_y(Center), bar].spacing(6).padding([6, 0]));
        }
        c
    };
    let artists =
        list("topArtists", "Top artists", "name", "Play some music and this fills itself in.");
    let songs = list("topTracks", "Top tracks", "title", "Nothing recorded for this period yet.");
    let lists: El = if super::home::page_width(app) >= 760.0 {
        row![artists, songs].spacing(48).into()
    } else {
        column![artists, songs].spacing(28).into()
    };
    scroll(app, column![chips, totals, lists].spacing(24).padding(pad(16.0, 10.0, 80.0, 0.0)))
}

/// Spotify is chosen and nobody is signed in to it.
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
        (_, "") => ("Premium is required for playback.".into(), l.ink_muted()),
        (_, e) => (
            format!(
                "{e}\nSpotify streams only to Premium accounts; YouTube Music plays without one."
            ),
            l.accent,
        ),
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
    fn spans_and_local_songs() {
        assert_eq!(
            (span(59.0), span(3700.0), span(-1.0)),
            ("0m".into(), "1h 1m".into(), "0m".into())
        );
        let c = as_collection(json!({ "songs": [{ "video_id": "LOCAL:a" }], "folders": ["/m"] }));
        assert_eq!((arr(&c, "items").len(), arr(&c, "folders").len()), (1, 1));
        assert_eq!(as_collection(json!({}))["items"], json!([]));
    }
}
