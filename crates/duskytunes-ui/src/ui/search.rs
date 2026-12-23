//! SearchPage.qml.

use super::frame::vscroll;
use super::home::{card, cards, page_width, section_head};
use super::kit::*;
use super::tracks::{self, Opts};
use crate::app::{text, App, Message};
use crate::ids;
use crate::theme::{self, fs, size};
use crate::widgets::{icon, label};
use iced::widget::{column, container, mouse_area, row};
use iced::{Center, Fill};
use serde_json::Value;

pub fn view(app: &App) -> El<'_> {
    let l = &app.look;
    let s = &app.search;
    if super::library::gated(app) {
        return super::library::spotify_gate(app);
    }
    if !s.expanded.is_empty() {
        return expanded(app);
    }
    let bar = container(
        row![
            icon("search", fs::MD).color(l.ink_muted()),
            field(
                l,
                "search",
                "Search songs, albums, artists, playlists\u{2026}",
                &s.query,
                fs::MD,
                Message::SearchQuery,
                Message::Quick(super::quick::Q::Enter)
            )
        ]
        .spacing(8)
        .align_y(Center),
    )
    .padding(pad(0.0, 8.0, 0.0, 12.0))
    .height(44)
    .max_width(640)
    .align_y(Center)
    .style(plate(l.p.paper_lift, l.line(), l.radius()));
    let head = column![
        eyebrow("Music / discovery", l.ink_faint()),
        label("Search").font(theme::display()).size(fs::TITLE).color(l.p.ink),
    ]
    .spacing(4);
    let msg = |m: String, c| -> El<'_> {
        container(label(m).size(fs::MD).color(c)).padding([8, 0]).into()
    };
    let body: El = if s.searching {
        msg("Resolving songs, artists, albums and playlists\u{2026}".into(), l.ink_muted())
    } else if !s.error.is_empty() {
        msg(s.error.clone(), l.p.alert)
    } else if let Some(res) = &s.res {
        results(app, res).unwrap_or_else(|| {
            msg(format!("No results for \u{201c}{}\u{201d}.", s.searched), l.ink_muted())
        })
    } else {
        history(app)
    };
    let body = container(body).padding(pad(12.0, 0.0, 0.0, 0.0)).width(Fill).height(Fill);
    let body = super::quick::under(app, super::quick::Place::Search, body);
    column![column![head, typed(l, bar)].spacing(16), body].spacing(4).height(Fill).into()
}

fn history(app: &App) -> El<'_> {
    let l = &app.look;
    let mut col = column![eyebrow("Recent searches", l.ink_faint())].spacing(8).padding([8, 0]);
    if app.search.history.is_empty() {
        col = col.push(
            label("Search songs, artists, albums and playlists. Press Ctrl K from anywhere.")
                .size(fs::SM)
                .color(l.ink_muted()),
        );
    }
    for (i, q) in app.search.history.iter().enumerate() {
        let r = row![
            label(format!("{:02}", i + 1)).font(theme::MONO).size(fs::XS).color(l.ink_faint()),
            label(q.as_str()).size(fs::MD).color(l.p.ink).fill()
        ]
        .spacing(12)
        .align_y(Center);
        col = col.push(row_btn(
            l,
            container(r).padding([0, 8]),
            36.0,
            None,
            None,
            Message::SearchFor(q.clone()),
        ));
    }
    col.into()
}

fn items<'a>(res: &'a Value, k: &str) -> &'a [Value] {
    res.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
}

fn results<'a>(app: &'a App, res: &'a Value) -> Option<El<'a>> {
    let l = &app.look;
    let songs: Vec<Value> = if app.search.songs.is_empty() {
        items(res, "songs").iter().map(ids::as_song).collect()
    } else {
        app.search.songs.clone()
    };
    let groups =
        [("albums", "Albums", 5), ("artists", "Artists", 3), ("playlists", "Playlists", 5)];
    let top = items(res, "top").first();
    if top.is_none() && songs.is_empty() && groups.iter().all(|(k, ..)| items(res, k).is_empty()) {
        return None;
    }
    let mut col = column![].spacing(24).width(Fill).padding(pad(0.0, 0.0, 80.0, 0.0));
    if let Some(t) = top {
        col = col.push(column![section_head(l, "Top result", None), top_card(app, t)].spacing(12));
    }
    if !songs.is_empty() {
        col = col.push(section_head(l, "Songs", Some(Message::SearchMore("songs"))));
        let rows: Vec<&Value> = songs.iter().take(6).collect();
        col = col.push(tracks::table(app, &rows, Opts::default(), |i| {
            Message::PlayCard(rows[i].clone())
        }));
    }
    for (key, title, max) in groups {
        let g = items(res, key);
        if !g.is_empty() {
            let head = section_head(l, title, Some(Message::SearchMore(key)));
            col = col.push(
                container(
                    column![head, cards(app, &g[..g.len().min(max)], 160.0, 12.0)].spacing(12),
                )
                .padding(pad(12.0, 0.0, 0.0, 0.0)),
            );
        }
    }
    Some(vscroll(l, "page", col).into())
}

fn top_card<'a>(app: &'a App, t: &Value) -> El<'a> {
    let l = &app.look;
    let kind = text(t, "kind");
    let (glyph, radius) = match kind {
        "artist" => ("user", 48.0),
        "album" => ("cd", l.radius()),
        "playlist" => ("playlist", l.radius()),
        _ => ("music", l.radius()),
    };
    let mut words = column![
        eyebrow(&sentence(&kind.to_uppercase()), l.ink_faint()),
        label(text(t, "title")).size(fs::MD).color(l.p.ink).fill()
    ]
    .spacing(4)
    .width(Fill);
    if !text(t, "subtitle").is_empty() {
        words = words.push(label(text(t, "subtitle")).size(fs::SM).color(l.ink_muted()).fill());
    }
    let mut r = row![artwork(app, text(t, "thumbnail"), 96.0, radius, glyph), words]
        .spacing(12)
        .align_y(Center);
    if kind != "artist" {
        r = r.push(btn(l, Some("play"), "Play", true, Message::PlayCard(t.clone())));
    }
    mouse_area(container(r).padding(12).max_width(560).style(plate(
        l.p.paper_lift,
        l.line(),
        l.radius(),
    )))
    .on_press(Message::OpenCard(t.clone()))
    .into()
}

fn expanded(app: &App) -> El<'_> {
    let l = &app.look;
    let s = &app.search;
    let head = row![
        ib("arrow-left").dia(36.0).on(l, Some(Message::SearchBack)),
        label(format!(
            "{} \u{b7} \u{201c}{}\u{201d}",
            sentence(&s.expanded.to_uppercase()),
            s.searched
        ))
        .size(fs::LG)
        .color(l.p.ink)
        .fill()
    ]
    .spacing(8)
    .align_y(Center);
    let body: El = if s.items.is_empty() {
        let m = if s.expanded_loading { "Loading\u{2026}" } else { "No results." };
        label(m).size(fs::MD).color(l.ink_muted()).into()
    } else if s.expanded == "songs" {
        let rows: Vec<&Value> = s.items.iter().collect();
        let o = Opts { scroll: Some(app.route().media.scroll), ..Opts::default() };
        vscroll(l, "page", tracks::table(app, &rows, o, |i| Message::PlayCard(rows[i].clone())))
            .on_scroll(|v| {
                let y = v.absolute_offset().y;
                Message::Scrolled(y, v.content_bounds().height - y - v.bounds().height)
            })
            .into()
    } else {
        let per = ((page_width(app) + 16.0) / (size::CARD_W + 16.0)).floor().max(1.0) as usize;
        let rows = s
            .items
            .chunks(per)
            .map(|c| row(c.iter().map(|i| card(app, i, size::CARD_W))).spacing(16).into());
        vscroll(l, "page", column(rows).spacing(24)).into()
    };
    column![head, body].spacing(12).padding(pad(8.0, 0.0, 0.0, 0.0)).height(Fill).into()
}
