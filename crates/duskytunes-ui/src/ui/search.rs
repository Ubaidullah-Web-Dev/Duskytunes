//! SearchPage.qml.

use super::frame::vscroll;
use super::home::{card, cards, page_width, section_head};
use super::kit::*;
use super::tracks::{self, Opts};
use crate::app::{text, App, Message};
use crate::ids;
use crate::theme::{self, fs, size};
use crate::widgets::{button, icon, label};
use iced::widget::{button as looks, column, container, mouse_area, row};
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
        landing(app)
    };
    let body = container(body).padding(pad(12.0, 0.0, 0.0, 0.0)).width(Fill).height(Fill);
    let body = super::quick::under(app, super::quick::Place::Search, body);
    column![column![head, typed(l, bar)].spacing(16), body].spacing(4).height(Fill).into()
}

/// A recent search: press it to search again, or its cross to forget it.
fn kept<'a>(l: &Look, q: &'a str) -> El<'a> {
    let t = l.t.clone();
    let words = row![icon("clock", fs::SM).color(l.ink_faint()), label(short(q)).size(fs::MD)]
        .spacing(8)
        .align_y(Center);
    let go = button(container(words).height(Fill).align_y(Center))
        .padding(pad(0.0, 4.0, 0.0, 12.0))
        .height(34)
        .on_press(Message::SearchFor(q.to_string()))
        .style(move |_, st| looks::Style {
            text_color: if st == looks::Status::Active { t.ink_muted() } else { t.p.ink },
            ..looks::Style::default()
        });
    let cross = ib("close")
        .size(fs::XS)
        .dia(26.0)
        .tip("Forget this search")
        .on(l, Some(Message::ForgetSearch(Some(q.to_string()))));
    container(row![go, cross].align_y(Center))
        .padding(pad(0.0, 4.0, 0.0, 0.0))
        .style(plate(l.p.paper_lift, l.line(), l.radius()))
        .into()
}

/// So that one long search does not take the whole line.
fn short(q: &str) -> String {
    match q.char_indices().nth(40) {
        Some((i, _)) => format!("{}\u{2026}", q[..i].trim_end()),
        None => q.to_string(),
    }
}

/// What could be searched for: the artists played most, then those of what was played last, then
/// whoever is on the shelves of Home. Never what was just searched.
fn ideas(personal: &Value, shelves: &[Value], searched: &[String], most: usize) -> Vec<String> {
    let count = |a: &Value| a.get("count").and_then(Value::as_f64).unwrap_or(0.0);
    let mut played: Vec<&Value> = personal
        .get("artists")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|m| m.values())
        .collect();
    played.sort_by(|a, b| count(b).total_cmp(&count(a)));
    let artist = |i: &Value| match text(i, "kind") {
        "artist" => text(i, "title").to_string(),
        "song" => crate::personal::first_artist(text(i, "subtitle")).to_string(),
        _ => String::new(),
    };
    let recent = super::home::recents_of(personal, None, 30);
    let shelved = shelves.iter().flat_map(|s| items(s, "items")).map(artist);
    let mut out: Vec<String> = Vec::new();
    for name in played
        .iter()
        .map(|a| text(a, "name").to_string())
        .chain(recent.iter().map(artist))
        .chain(shelved)
    {
        let known = |l: &[String]| l.iter().any(|o| o.eq_ignore_ascii_case(&name));
        if !name.is_empty() && !known(&out) && !known(searched) {
            out.push(name);
        }
        if out.len() == most {
            break;
        }
    }
    out
}

/// The page before anything is searched.
pub fn landing(app: &App) -> El<'_> {
    let l = &app.look;
    let h = &app.home;
    let searched = &app.search.history;
    let flow = |all: Vec<El<'static>>| row(all).spacing(8).wrap().vertical_spacing(8);
    let mut col = column![].spacing(32).width(Fill).padding(pad(8.0, 0.0, 80.0, 0.0));
    if !searched.is_empty() {
        let clear = btn(l, None, "Clear", false, Message::ForgetSearch(None));
        let head = row![container(heading(l, Some("clock"), "Recent searches")).width(Fill), clear]
            .align_y(Center);
        let all = row(searched.iter().map(|q| kept(l, q))).spacing(8).wrap().vertical_spacing(8);
        col = col.push(column![head, all].spacing(14));
    }
    let ideas = ideas(&app.personal, &h.sections, searched, 12);
    if !ideas.is_empty() {
        let all = ideas.iter().map(|n| chip(l, &short(n), false, Message::SearchFor(n.clone())));
        let head = heading(l, Some("search"), "Try searching for");
        col = col.push(column![head, flow(all.collect())].spacing(14));
    }
    if !h.familiar.is_empty() {
        let artists: Vec<Value> = h
            .familiar
            .iter()
            .map(|a| {
                let (id, name) = (text(a, "channelId"), text(a, "name"));
                serde_json::json!({ "kind": "artist", "id": id, "title": name, "thumbnail": text(a, "thumbnail") })
            })
            .collect();
        let head = section_head(l, "Your artists", None);
        col = col.push(column![head, cards(app, &artists, 128.0, 20.0)].spacing(12));
    }
    if !h.chips.is_empty() {
        let all = h.chips.iter().map(|c| {
            chip(l, text(c, "title"), false, Message::Mood(text(c, "params").to_string()))
        });
        let head = heading(l, Some("radio"), "By mood");
        col = col.push(column![head, flow(all.collect())].spacing(14));
    }
    let fresh = h.sections.iter().find(|s| items(s, "items").len() >= 4);
    if !h.picked.is_empty() {
        let head = section_head(l, "Picked for you", None);
        col = col.push(column![head, cards(app, &h.picked, 148.0, 16.0)].spacing(12));
    } else if let Some(s) = fresh {
        col = col.push(super::home::shelf(app, s));
    }
    let hint = "Press Ctrl K to search from anywhere.";
    col = col.push(label(hint).size(fs::SM).color(l.ink_faint()));
    vscroll(l, "page", col).into()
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ideas_are_the_artists_heard_most_and_not_what_was_searched() {
        let me = json!({
            "artists": { "a": { "name": "Muse", "count": 2 }, "b": { "name": "Justice", "count": 9 } },
            "recent": { "s": { "id": "s", "kind": "song", "subtitle": "Air, Beck", "at": 5 },
                        "p": { "id": "p", "kind": "playlist", "subtitle": "Mix", "at": 6 } }
        });
        let shelves = [json!({ "items": [{ "kind": "artist", "title": "muse" },
                                         { "kind": "artist", "title": "Moby" }] })];
        let searched = ["justice".to_string()];
        assert_eq!(ideas(&me, &shelves, &searched, 9), ["Muse", "Air", "Moby"]);
        assert_eq!(ideas(&Value::Null, &shelves, &[], 1), ["muse"]);
    }

    #[test]
    fn a_long_search_is_shortened_between_letters() {
        assert_eq!(short("caf\u{e9}"), "caf\u{e9}");
        assert_eq!(short(&"\u{e9}".repeat(50)).chars().count(), 41);
    }
}
