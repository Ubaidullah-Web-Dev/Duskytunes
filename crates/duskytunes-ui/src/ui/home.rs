//! HomePage.qml: greeting, search, Audio Lab, the playing hero, recents, chips and shelves.

use super::frame::{hscroll, vscroll};
use super::kit::*;
use super::lab;
use crate::app::{text, App, Message};
use crate::playback::Track;
use crate::theme::{self, alpha, fs, size};
use crate::widgets::{icon, label};
use iced::widget::{column, container, hover, image, mouse_area, row, space, stack};
use iced::{gradient, Center, Color, Fill, Radians};
use serde_json::{json, Value};

pub fn greeting(hour: u32) -> &'static str {
    match hour {
        0..=4 => "Still up",
        5..=11 => "Good morning",
        12..=16 => "Good afternoon",
        17..=21 => "Good evening",
        _ => "Good night",
    }
}

/// How wide the page column is, for the layouts that change with it.
pub fn page_width(app: &App) -> f32 {
    let nav = if app.sidebar_open { size::SIDEBAR_W } else { 56.0 };
    let panel = if app.panel_shown() { size::PANEL_W } else { 0.0 };
    (app.size.width - nav - panel - 2.0 * size::PAGE_PAD).max(200.0)
}

pub fn view(app: &App) -> El<'_> {
    let l = &app.look;
    let h = &app.home;
    let mut hello = greeting(crate::clock::hour()).to_string();
    if app.pb.auth.get("signedIn").and_then(Value::as_bool).unwrap_or(false) {
        let name = text(&app.pb.auth, "name");
        if !name.is_empty() {
            hello = format!("{hello}, {name}");
        }
    }
    let guest = app.pb.provider == "soundcloud"
        && !app.pb.soundcloud.get("signedIn").and_then(Value::as_bool).unwrap_or(false);
    let sub = if guest {
        "SoundCloud \u{b7} listening as a guest"
    } else {
        "Pick up where you left off, or find the next thing worth hearing."
    };
    let mut bar = row![
        icon("search", fs::MD).color(l.ink_muted()),
        field(l, "hero-search", "Search tracks, albums, artists\u{2026}", &h.query, fs::MD, Message::HeroQuery, Message::Quick(super::quick::Q::Enter))
    ]
    .spacing(8)
    .align_y(Center);
    if h.query.is_empty() {
        bar = bar.push(
            container(eyebrow("Ctrl+K", l.ink_muted())).padding([0, 6]).center_y(24).style(plate(l.tint5(), l.line(), l.radius())),
        );
    }
    let bar = container(bar)
        .padding(pad(0.0, 8.0, 0.0, 12.0))
        .height(44)
        .align_y(Center)
        .style(plate(l.p.paper_lift, l.line(), l.radius()));
    let head = column![
        label(hello).font(theme::DISPLAY).size(fs::HERO).color(l.p.ink).fill(),
        label(sub).size(fs::SM).color(l.ink_muted()).fill(),
        container(bar).padding(pad(8.0, 0.0, 0.0, 0.0)),
    ]
    .spacing(8);

    let mut col = column![].spacing(24).width(Fill);
    if app.lab_on() {
        col = col.push(lab::view(app, 192.0));
    }
    if app.pb.now.is_some() {
        col = col.push(hero(app));
    }
    if h.selected.is_empty() {
        let recents = recents(&app.personal, &app.pb.provider);
        if !recents.is_empty() {
            col = col.push(recent_grid(app, &recents));
        }
    }
    if !h.chips.is_empty() {
        let mut chips = row![chip(l, "All", h.selected.is_empty(), Message::HomeChip(String::new()))].spacing(8);
        for c in &h.chips {
            let p = text(c, "params");
            chips = chips.push(chip(l, text(c, "title"), h.selected == p, Message::HomeChip(p.into())));
        }
        col = col.push(hscroll(l, chips));
    }
    let status = |s: &str, c: Color| label(s).size(fs::MD).color(c);
    if h.loading {
        col = col.push(status("Loading\u{2026}", l.ink_muted()));
    } else if !h.error.is_empty() {
        col = col.push(status(&h.error, l.p.alert));
    }
    let mut shelves = column![].spacing(28).width(Fill);
    for s in &h.sections {
        shelves = shelves.push(shelf(app, s));
    }
    if h.loading_more {
        shelves = shelves.push(status("Loading more\u{2026}", l.ink_muted()));
    }
    // The suggestions hang 4 px under the field, over whatever follows.
    let rest = container(column![col, shelves].spacing(28)).padding(pad(20.0, 0.0, 0.0, 0.0));
    let rest = super::quick::under(app, super::quick::Place::Home, rest);
    vscroll(l, "page", column![head, rest].spacing(4))
        .on_scroll(|v| {
            let y = v.absolute_offset().y;
            Message::Scrolled(y, v.content_bounds().height - y - v.bounds().height)
        })
        .into()
}

fn hero(app: &App) -> El<'_> {
    let l = &app.look;
    let Some(now) = &app.pb.now else { return space().into() };
    let w = page_width(app);
    let compact = w < 720.0;
    let (h, art, margin, gap) = if compact { (192.0, 136.0, 16.0, 12.0) } else { (236.0, 192.0, 20.0, 28.0) };
    let t = Track(now);
    let lift = l.p.paper_lift;

    let cover: El = match app.art.get(&crate::art::thumb(&t.thumbnail(), art * 2.0)) {
        Some(a) => image(a.handle.clone())
            .width(w * 0.56)
            .height(h)
            .content_fit(iced::ContentFit::Cover)
            .opacity(if compact { 0.15_f32 } else { 0.28 })
            .into(),
        None => space().into(),
    };
    let veil = container(space()).width(Fill).height(h).style(move |_| {
        let g = gradient::Linear::new(Radians(std::f32::consts::FRAC_PI_2))
            .add_stop(0.0, lift)
            .add_stop(0.57, alpha(lift, 0.91))
            .add_stop(1.0, alpha(lift, 0.46));
        fill_style(g, border(Color::TRANSPARENT, 0.0, 8.0))
    });
    let paused = app.pb.paused;
    let mut buttons = row![btn(
        l,
        Some(if paused { "play" } else { "pause" }),
        if paused { "Resume" } else { "Pause" },
        true,
        Message::Call("toggle_pause", json!({}))
    )]
    .spacing(8);
    if w >= 588.0 {
        buttons = buttons.push(btn(l, None, "Focus", false, Message::Focus(true)));
    }
    if w >= 640.0 {
        buttons = buttons.push(ib("queue").dia(36.0).outlined().on(l, Some(Message::Panel(false))));
    }
    let words = column![
        eyebrow(if paused { "CONTINUE LISTENING" } else { "NOW PLAYING" }, l.ink_muted()),
        label(t.title()).font(theme::DISPLAY).size(if compact { fs::XL } else { fs::HERO }).color(l.p.ink).fill(),
        label(t.artists()).size(fs::MD).color(l.ink_muted()).fill(),
        space::vertical(),
        buttons
    ]
    .spacing(8)
    .width(Fill)
    .height(Fill);
    let front = container(row![words, artwork(app, &t.thumbnail(), art, l.radius(), "music")].spacing(gap).align_y(Center))
        .padding(margin)
        .width(Fill)
        .height(h);
    let under = container(container(cover).width(Fill).align_x(iced::Right))
        .width(Fill)
        .height(h)
        .style(plate(lift, l.line_soft(), l.radius()));
    stack![under, veil, front].width(Fill).height(h).into()
}

/// Personal.recent(100) for this provider, newest first, six of them.
pub fn recents(personal: &Value, provider: &str) -> Vec<Value> {
    let mut v: Vec<Value> = personal
        .get("recent")
        .and_then(Value::as_object)
        .map(|o| o.values().cloned().collect())
        .unwrap_or_default();
    v.sort_by_key(|r| std::cmp::Reverse(r.get("at").and_then(Value::as_f64).unwrap_or(0.0) as i64));
    v.retain(|r| crate::ids::provider_of(text(r, "id")) == provider);
    v.truncate(6);
    v
}

fn recent_meta(it: &Value, now_ms: f64) -> String {
    let kind = match text(it, "kind") {
        "song" => "Song",
        "album" => "Album",
        "playlist" => "Playlist",
        _ => "Artist",
    };
    let at = it.get("at").and_then(Value::as_f64).unwrap_or(0.0);
    let age = (now_ms - at).max(0.0);
    let when = match age {
        _ if at == 0.0 => String::new(),
        a if a < 3.6e6 => "Recently".into(),
        a if a < 8.64e7 => "Today".into(),
        a if a < 1.728e8 => "Yesterday".into(),
        a => format!("{} days ago", (a / 8.64e7) as u64),
    };
    [kind, text(it, "subtitle"), &when].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" \u{b7} ")
}

fn recent_grid<'a>(app: &'a App, items: &[Value]) -> El<'a> {
    let l = &app.look;
    let now = crate::clock::now_ms();
    let cell = |it: &Value| -> El<'a> {
        let round = text(it, "kind") == "artist";
        let content = row![
            artwork(app, text(it, "thumbnail"), 48.0, if round { 24.0 } else { l.radius() }, if round { "user" } else { "music" }),
            column![
                label(text(it, "title")).size(fs::MD).color(l.p.ink).fill(),
                label(recent_meta(it, now)).size(fs::SM).color(l.ink_muted()).fill()
            ]
            .spacing(2)
            .width(Fill)
        ]
        .spacing(12)
        .align_y(Center);
        let base = row_btn(l, container(content).padding([0, 8]), 56.0, None, None, Message::OpenCard(it.clone()));
        if round {
            return base;
        }
        let play = ib("play").size(fs::SM).on(l, Some(Message::PlayCard(it.clone())));
        hover(base, container(play).padding([0, 8]).width(Fill).height(56).align_x(iced::Right).align_y(Center))
    };
    let two = page_width(app) >= 600.0;
    let mut grid = column![].spacing(4);
    for pair in items.chunks(if two { 2 } else { 1 }) {
        let mut r = row![].spacing(32);
        for it in pair {
            r = r.push(cell(it));
        }
        if two && pair.len() == 1 {
            r = r.push(space::horizontal());
        }
        grid = grid.push(r);
    }
    column![heading(l, Some("jump-back"), "Recently played", "戻"), grid].spacing(16).into()
}

pub fn shelf<'a>(app: &'a App, s: &'a Value) -> El<'a> {
    let l = &app.look;
    let items = s.get("items").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let more = text(s, "moreBrowseId");
    let see_all = (!more.is_empty()).then(|| {
        Message::Nav(
            crate::app::Page::List,
            json!({ "id": more, "title": text(s, "title"), "params": s.get("moreParams") }),
        )
    });
    column![section_head(l, text(s, "title"), "章", see_all), cards(app, items, size::CARD_W, 16.0)].spacing(16).into()
}

/// A heading with the "SEE ALL" link.
pub fn section_head<'a>(l: &Look, title: &str, mark: &str, more: Option<Message>) -> El<'a> {
    let mut r = row![container(heading(l, None, title, mark)).width(Fill)].spacing(12).align_y(Center);
    if let Some(m) = more {
        r = r.push(
            mouse_area(
                row![eyebrow("SEE ALL", l.ink_muted()), icon("arrow-right", fs::SM).color(l.ink_muted())]
                    .spacing(4)
                    .align_y(Center),
            )
            .on_press(m)
            .interaction(iced::mouse::Interaction::Pointer),
        );
    }
    r.into()
}

/// A rail of cards.
pub fn cards<'a>(app: &'a App, items: &[Value], w: f32, gap: f32) -> El<'a> {
    hscroll(&app.look, row(items.iter().map(|i| card(app, i, w))).spacing(gap))
}

/// MediaCard.qml.
pub fn card<'a>(app: &'a App, it: &Value, w: f32) -> El<'a> {
    let l = &app.look;
    let round = text(it, "kind") == "artist";
    let radius = if round { w / 2.0 } else { l.radius() };
    let line = |s: &str, sz: f32, c: Color| {
        let t = label(s).size(sz).color(c).fill();
        if round {
            t.center()
        } else {
            t
        }
    };
    let mut col = column![
        artwork(app, text(it, "thumbnail"), w, radius, if round { "user" } else { "music" }),
        line(text(it, "title"), fs::MD, l.p.ink)
    ]
    .spacing(8)
    .width(w);
    if !text(it, "subtitle").is_empty() {
        col = col.push(line(text(it, "subtitle"), fs::SM, l.ink_muted()));
    }
    let base = mouse_area(col)
        .on_press(Message::OpenCard(it.clone()))
        .on_right_press(Message::OpenMenu(crate::app::MenuFor::Card(it.clone())))
       .interaction(iced::mouse::Interaction::Pointer);
    let accent = l.accent;
    let play: El = if round {
        space().into()
    } else {
        let mut b = ib("play").size(fs::MD).dia(36.0).primary();
        b.fill = Some(accent);
        b.on(l, Some(Message::PlayCard(it.clone())))
    };
    let ring = container(play)
        .width(w)
        .height(w)
        .padding(8)
        .align_x(iced::Right)
        .align_y(iced::Bottom)
        .style(move |_| fill_style(Color::TRANSPARENT, border(accent, 1.5, radius)));
    hover(base, ring)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn greets_by_the_hour() {
        assert_eq!(greeting(3), "Still up");
        assert_eq!(greeting(11), "Good morning");
        assert_eq!(greeting(23), "Good night");
    }
    #[test]
    fn recents_are_this_providers_newest_first() {
        let p = json!({ "recent": {
            "a": { "id": "a", "kind": "song", "at": 1 }, "b": { "id": "b", "kind": "song", "at": 3 },
            "s": { "id": "spotify:track:1", "kind": "song", "at": 9 } } });
        let ids: Vec<_> = recents(&p, "youtube").iter().map(|r| text(r, "id").to_string()).collect();
        assert_eq!(ids, ["b", "a"]);
    }
    #[test]
    fn recent_meta_says_when() {
        let it = json!({ "kind": "song", "subtitle": "Sia", "at": 1000.0 });
        assert_eq!(recent_meta(&it, 1000.0 + 9e7), "Song \u{b7} Sia \u{b7} Yesterday");
        assert_eq!(recent_meta(&it, 1000.0 + 3.0 * 8.64e7), "Song \u{b7} Sia \u{b7} 3 days ago");
    }
}
