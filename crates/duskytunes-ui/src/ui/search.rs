//! SearchPage.qml.

use super::frame::vscroll;
use super::home::{cards, card, page_width, section_head};
use super::kit::*;
use crate::app::{text, App, Message};
use crate::ids;
use crate::playback::Track;
use crate::theme::{self, fs, size, Theme};
use crate::widgets::{icon, label};
use iced::widget::{column, container, hover, mouse_area, row, space};
use iced::{Center, Fill};
use serde_json::Value;

pub fn view(app: &App) -> El<'_> {
    let l = &app.look;
    let s = &app.search;
    if !s.expanded.is_empty() {
        return expanded(app);
    }
    let bar = container(
        row![
            icon("search", fs::MD).color(l.ink_muted()),
            field(l, "search", "Search songs, albums, artists, playlists\u{2026}", &s.query, fs::MD, Message::SearchQuery, Message::SearchSubmit)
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
        eyebrow("// MUSIC / DISCOVERY", l.ink_faint()),
        label("Search").font(theme::DISPLAY).size(fs::TITLE).color(l.p.ink),
    ]
    .spacing(4);
    let msg = |m: String, c| -> El<'_> { container(label(m).size(fs::MD).color(c)).padding([8, 0]).into() };
    let body: El = if s.searching {
        msg("Resolving songs, artists, albums and playlists\u{2026}".into(), l.ink_muted())
    } else if !s.error.is_empty() {
        msg(s.error.clone(), l.p.alert)
    } else if let Some(res) = &s.res {
        results(app, res)
            .unwrap_or_else(|| msg(format!("No results for \u{201c}{}\u{201d}.", s.searched), l.ink_muted()))
    } else {
        history(app)
    };
    column![head, bar, body].spacing(16).height(Fill).into()
}

fn history(app: &App) -> El<'_> {
    let l = &app.look;
    let mut col = column![eyebrow("RECENT SEARCHES", l.ink_faint())].spacing(8).padding([8, 0]);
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
        col = col.push(row_btn(l, container(r).padding([0, 8]), 36.0, None, None, Message::SearchFor(q.clone())));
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
    let groups = [("albums", "Albums", 5), ("artists", "Artists", 3), ("playlists", "Playlists", 5)];
    let top = items(res, "top").first();
    if top.is_none() && songs.is_empty() && groups.iter().all(|(k, ..)| items(res, k).is_empty()) {
        return None;
    }
    let mut col = column![].spacing(24).width(Fill).padding(pad(0.0, 0.0, 80.0, 0.0));
    if let Some(t) = top {
        col = col.push(column![section_head(l, "Top result", "", None), top_card(app, t)].spacing(12));
    }
    if !songs.is_empty() {
        col = col.push(section_head(l, "Songs", "", Some(Message::SearchMore("songs"))));
        col = col.push(track_table(app, &songs[..songs.len().min(6)]));
    }
    for (key, title, max) in groups {
        let g = items(res, key);
        if !g.is_empty() {
            let head = section_head(l, title, "", Some(Message::SearchMore(key)));
            col = col.push(
                container(column![head, cards(app, &g[..g.len().min(max)], 160.0, 12.0)].spacing(12))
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
        eyebrow(&kind.to_uppercase(), l.ink_faint()),
        label(text(t, "title")).size(fs::MD).color(l.p.ink).fill()
    ]
    .spacing(4)
    .width(Fill);
    if !text(t, "subtitle").is_empty() {
        words = words.push(label(text(t, "subtitle")).size(fs::SM).color(l.ink_muted()).fill());
    }
    let mut r = row![artwork(app, text(t, "thumbnail"), 96.0, radius, glyph), words].spacing(12).align_y(Center);
    if kind != "artist" {
        r = r.push(btn(l, Some("play"), "Play", true, Message::PlayCard(t.clone())));
    }
    mouse_area(container(r).padding(12).max_width(560).style(plate(l.p.paper_lift, l.line(), l.radius())))
        .on_press(Message::OpenCard(t.clone()))
        .into()
}

/// TrackList.qml with its table header.
pub fn track_table<'a>(app: &'a App, songs: &[Value]) -> El<'a> {
    let l = &app.look;
    let wide = page_width(app) >= 900.0;
    let h = |s: &str| label(s).font(theme::MONO).size(fs::MICRO).tracking(1.4).color(l.ink_faint());
    let mut head = row![
        h("#").width(40).center(),
        space().width(40),
        container(h("TITLE")).width(iced::FillPortion(3)),
        container(h("ARTIST")).width(iced::FillPortion(2)),
    ]
    .spacing(12)
    .align_y(Center);
    if wide {
        head = head.push(h("ALBUM").width(192));
    }
    head = head.push(h("PLAYS").width(88).align_right()).push(h("LENGTH").width(56).align_right()).push(space().width(76));
    let mut col = column![container(head).padding([0, 8]).center_y(32), hline(l.line())];
    for (i, s) in songs.iter().enumerate() {
        col = col.push(track_row(app, s, i, wide));
    }
    col.into()
}

fn track_row<'a>(app: &'a App, song: &Value, index: usize, wide: bool) -> El<'a> {
    let l = &app.look;
    let t = Track(song);
    let id = t.id();
    let on = app.pb.now.as_ref().is_some_and(|n| text(n, "videoId") == id);
    let lead: El = if on {
        icon("music", fs::MD).color(l.accent).into()
    } else {
        label((index + 1).to_string()).font(theme::MONO).size(fs::SM).color(l.ink_muted()).into()
    };
    let mut title =
        row![label(t.title()).size(fs::MD).color(if on { l.accent } else { l.p.ink }).fill()].spacing(6).align_y(Center);
    if t.explicit() {
        title = title.push(explicit(l));
    }
    let glyph = ids::source_glyph(&id);
    if !glyph.is_empty() {
        title = title.push(icon(glyph, 14.0).color(theme::provider_color(ids::provider_of(&id))));
    }
    let cell = |s: String| label(s).size(fs::SM).color(l.ink_muted());
    let mut r = row![
        container(lead).center_x(40),
        artwork(app, &t.thumbnail(), 40.0, l.radius(), "music"),
        container(title).width(iced::FillPortion(3)),
        cell(t.artists()).width(iced::FillPortion(2)),
    ]
    .spacing(12)
    .align_y(Center);
    if wide {
        r = r.push(cell(t.album()).width(192));
    }
    r = r.push(label(text(song, "play_count")).size(fs::SM).color(l.ink_faint()).width(88).align_right());
    r = r.push(label(t.duration()).font(theme::MONO).size(fs::XS).color(l.ink_faint()).width(56).align_right());
    r = r.push(space().width(76));
    let liked = app.ratings.get(&id).map(String::as_str).unwrap_or(text(song, "rating")) == "like";
    let can_rate = !ids::is_local(&id) && !ids::is_radio(&id);
    let heart = || -> El<'a> {
        if !can_rate {
            return space().into();
        }
        ib("heart").size(fs::MD).dia(36.0).active(liked).on(l, Some(Message::Rate(id.clone(), !liked)))
    };
    let tail = |more: El<'a>| {
        container(row![heart(), container(more).width(36)].spacing(4)).padding([0, 8]).width(Fill).align_x(iced::Right)
    };
    let h = size::ROW_H - 1.0;
    let base = row_btn(
        l,
        container(r).padding([0, 8]),
        size::ROW_H - 1.0,
        on.then(|| Theme::accent_soft(l.accent)),
        None,
        Message::PlayCard(song.clone()),
    );
    let base = if liked { over(base, tail(space().into()).center_y(h)) } else { base };
    let lead: El = if on { space().into() } else { icon("play", fs::MD).color(l.p.ink).into() };
    let more = ib("more").size(fs::MD).dia(36.0).on(l, Some(Message::NotYet("The track menu")));
    let top = iced::widget::stack![
        container(container(lead).center_x(40)).padding([0, 8]).width(Fill).center_y(h),
        tail(more).center_y(h)
    ];
    let row = hover(base, top);
    column![row, container(hline(l.line_soft())).padding([0, 8])].into()
}

fn expanded(app: &App) -> El<'_> {
    let l = &app.look;
    let s = &app.search;
    let head = row![
        ib("arrow-left").dia(36.0).on(l, Some(Message::SearchBack)),
        label(format!("{} \u{b7} \u{201c}{}\u{201d}", s.expanded.to_uppercase(), s.searched)).size(fs::LG).color(l.p.ink).fill()
    ]
    .spacing(8)
    .align_y(Center);
    let body: El = if s.items.is_empty() {
        let m = if s.expanded_loading { "Loading\u{2026}" } else { "No results." };
        label(m).size(fs::MD).color(l.ink_muted()).into()
    } else if s.expanded == "songs" {
        vscroll(l, "page", track_table(app, &s.items))
            .on_scroll(|v| Message::ExpandedScrolled(v.content_bounds().height - v.absolute_offset().y - v.bounds().height))
            .into()
    } else {
        let per = ((page_width(app) + 16.0) / (size::CARD_W + 16.0)).floor().max(1.0) as usize;
        let rows = s.items.chunks(per).map(|c| row(c.iter().map(|i| card(app, i, size::CARD_W))).spacing(16).into());
        vscroll(l, "page", column(rows).spacing(24)).into()
    };
    column![head, body].spacing(12).padding(pad(8.0, 0.0, 0.0, 0.0)).height(Fill).into()
}
