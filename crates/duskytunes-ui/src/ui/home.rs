//! HomePage.qml: greeting, search, Audio Lab, the playing hero, recents, chips and shelves.

use super::frame::{hscroll, vscroll};
use super::kit::*;
use super::lab;
use crate::app::{text, App, Message};
use crate::playback::Track;
use crate::theme::{self, alpha, fs, size};
use crate::widgets::{icon, label};
use iced::widget::text as para;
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
        field(
            l,
            "hero-search",
            "Search tracks, albums, artists\u{2026}",
            &h.query,
            fs::MD,
            Message::HeroQuery,
            Message::Quick(super::quick::Q::Enter)
        )
    ]
    .spacing(8)
    .align_y(Center);
    if h.query.is_empty() {
        bar = bar.push(
            container(eyebrow("Ctrl+K", l.ink_muted())).padding([0, 6]).center_y(24).style(plate(
                l.tint5(),
                l.line(),
                l.radius(),
            )),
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
        container(typed(l, bar)).padding(pad(8.0, 0.0, 0.0, 0.0)),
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
        if let Some(tiles) = super::shortcuts::grid(app) {
            col = col.push(tiles);
        }
        let recents = recents(&app.personal, &app.pb.provider);
        if !recents.is_empty() {
            col = col.push(recent_grid(app, &recents));
        }
    }
    if !h.chips.is_empty() || h.selected.is_empty() {
        let mut chips = row![].spacing(8);
        if !h.chips.is_empty() {
            chips =
                chips.push(chip(l, "All", h.selected.is_empty(), Message::HomeChip(String::new())));
        }
        for c in &h.chips {
            let p = text(c, "params");
            chips =
                chips.push(chip(l, text(c, "title"), h.selected == p, Message::HomeChip(p.into())));
        }
        if h.selected.is_empty() {
            chips =
                chips.push(chip(l, "+ Shortcut", false, Message::Pins(super::shortcuts::P::Open)));
        }
        col = col.push(hscroll(l, chips));
    }
    let status = |s: &str, c: Color| label(s).size(fs::MD).color(c);
    if h.loading {
        col = col.push(waiting(app));
    } else if !h.error.is_empty() {
        let again = btn(l, None, "Try again", false, Message::HomeChip(h.selected.clone()));
        col = col.push(row![status(&h.error, l.p.alert), again].spacing(16).align_y(Center));
    } else if h.sections.is_empty() && h.again.is_none() && h.forgotten.is_none() {
        col = col.push(empty(app));
    }
    let mut shelves = column![].spacing(28).width(Fill);
    if h.selected.is_empty() {
        if !h.picked.is_empty() {
            let why = para(h.why.as_str()).size(fs::SM).color(l.ink_muted()).width(Fill);
            shelves = shelves.push(
                column![
                    section_head(l, "Picked for you", "薦", None),
                    cards(app, &h.picked, size::CARD_W, 16.0),
                    why
                ]
                .spacing(16),
            );
        }
        if h.familiar.len() >= 3 {
            shelves = shelves.push(familiar(app));
        }
    }
    if let Some(s) = &h.again {
        shelves = shelves.push(song_grid(app, s, "on-repeat", "再", 10));
    }
    if let Some(s) = &h.forgotten {
        shelves = shelves.push(song_grid(app, s, "jump-back", "忘", 15));
    }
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
    let (h, art, margin, gap) =
        if compact { (192.0, 136.0, 16.0, 12.0) } else { (236.0, 192.0, 20.0, 28.0) };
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
        label(t.title())
            .font(theme::DISPLAY)
            .size(if compact { fs::XL } else { fs::HERO })
            .color(l.p.ink)
            .fill(),
        label(t.artists()).size(fs::MD).color(l.ink_muted()).fill(),
        space::vertical(),
        buttons
    ]
    .spacing(8)
    .width(Fill)
    .height(Fill);
    let front = container(
        row![words, artwork(app, &t.thumbnail(), art, l.radius(), "music")]
            .spacing(gap)
            .align_y(Center),
    )
    .padding(margin)
    .width(Fill)
    .height(h);
    let under = container(container(cover).width(Fill).align_x(iced::Right))
        .width(Fill)
        .height(h)
        .style(plate(lift, l.line_soft(), l.radius()));
    stack![under, veil, front].width(Fill).height(h).into()
}

/// Grey shapes where the shelves will be. They do not move: a waiting page costs nothing.
fn waiting(app: &App) -> El<'_> {
    let l = &app.look;
    let block = |w: f32, h: f32| {
        container(space()).width(w).height(h).style(plate_bare(l.tint5(), l.radius()))
    };
    let n = (page_width(app) / (size::CARD_W + 16.0)).ceil() as usize;
    let shelf = || {
        let card = |_| -> El<'_> {
            column![block(size::CARD_W, size::CARD_W), block(120.0, 12.0), block(80.0, 10.0)]
                .spacing(8)
                .into()
        };
        column![
            block(180.0, 20.0),
            container(row((0..n).map(card)).spacing(16)).width(Fill).clip(true)
        ]
        .spacing(16)
    };
    column![shelf(), shelf(), shelf()].spacing(28).into()
}

fn empty(app: &App) -> El<'_> {
    let l = &app.look;
    if super::library::gated(app) {
        return container(super::library::spotify_gate(app)).height(260).into();
    }
    let on = |v: &Value| v.get("signedIn").and_then(Value::as_bool).unwrap_or(false);
    let (words, name, go) = if app.pb.provider == "tidal" && !on(&app.pb.tidal) {
        (
            "Sign in to TIDAL and home fills up with your playlists, albums and tracks.",
            "Sign in to TIDAL",
            Message::Call("tidal_sign_in", json!({})),
        )
    } else if app.signed_in() || app.pb.provider != "youtube" {
        (
            "Your home feed came back empty this time.",
            "Try again",
            Message::HomeChip(app.home.selected.clone()),
        )
    } else {
        let go = Message::Call("sign_in", json!({}));
        (
            "Sign in and home fills up with mixes and playlists built from what you listen to.",
            "Sign in with Google",
            go,
        )
    };
    let col = column![
        icon("music", fs::HERO).color(l.ink_faint()),
        para(words).size(fs::MD).color(l.ink_muted()).align_x(Center),
        chip(l, name, true, go)
    ];
    container(col.spacing(12).max_width(360).align_x(Center))
        .padding(pad(48.0, 0.0, 0.0, 0.0))
        .center_x(Fill)
        .into()
}

/// A shelf of songs as two columns of rows, filled downwards; a click plays the whole shelf from there.
fn song_grid<'a>(
    app: &'a App,
    s: &'a Value,
    glyph: &'static str,
    mark: &'static str,
    most: usize,
) -> El<'a> {
    let l = &app.look;
    let all = s.get("items").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let songs: Vec<&Value> = all.iter().filter(|i| text(i, "kind") == "song").take(most).collect();
    let items: Vec<Value> = songs.iter().map(|i| crate::ids::as_song(i)).collect();
    let playing = app.pb.now.as_ref().map(|n| text(n, "videoId")).unwrap_or_default();
    let cell = |i: usize| -> El<'a> {
        let it = songs[i];
        let on = text(it, "id") == playing;
        let r = row![
            artwork(app, text(it, "thumbnail"), 40.0, l.radius(), "music"),
            column![
                label(text(it, "title"))
                    .size(fs::MD)
                    .color(if on { l.accent } else { l.p.ink })
                    .fill(),
                label(text(it, "subtitle")).size(fs::SM).color(l.ink_muted()).fill()
            ]
            .spacing(1)
            .width(Fill),
            label(text(it, "duration")).font(theme::MONO).size(fs::XS).color(l.ink_faint())
        ];
        let play = Message::Call(
            "play_playlist",
            json!({ "items": items, "start": i, "sourceName": text(s, "title") }),
        );
        let base = row_btn(
            l,
            container(r.spacing(12).align_y(Center)).padding([0, 8]),
            size::ROW_H,
            None,
            None,
            play,
        );
        mouse_area(base)
            .on_right_press(Message::OpenMenu(crate::app::MenuFor::Card(it.clone())))
            .into()
    };
    let cols = if page_width(app) >= 600.0 { 2 } else { 1 };
    let per = songs.len().div_ceil(cols);
    let mut grid = row![].spacing(32);
    for c in 0..cols {
        grid = grid.push(column((c * per..((c + 1) * per).min(songs.len())).map(cell)).width(Fill));
    }
    let title = format!("// {}", text(s, "title"));
    column![
        row![
            icon(glyph, fs::MD).color(l.ink_muted()),
            container(section_head(l, &title, mark, see_all(s))).width(Fill)
        ]
        .spacing(8)
        .align_y(Center),
        grid
    ]
    .spacing(16)
    .into()
}

fn familiar(app: &App) -> El<'_> {
    let l = &app.look;
    let all = &app.home.familiar;
    let at = app.home.familiar_at.min(all.len() - 1);
    let a = &all[at];
    let meta = |a: &Value| {
        [text(a, "monthlyListeners"), text(a, "subscribers")]
            .into_iter()
            .find(|s| !s.is_empty())
            .unwrap_or_default()
            .to_string()
    };
    let count = |i: usize| {
        label(format!("{:02}", i + 1))
            .font(theme::MONO)
            .size(fs::MICRO)
            .tracking(1.4)
            .color(l.ink_faint())
            .width(20)
    };
    let list = column(all.iter().enumerate().map(|(i, a)| {
        let on = i == at;
        let what = meta(a);
        let r = row![
            count(i),
            artwork(app, text(a, "thumbnail"), 36.0, 18.0, "user"),
            column![
                label(text(a, "name")).size(fs::MD).color(l.p.ink).fill(),
                label(if what.is_empty() { "Artist".into() } else { what })
                    .size(fs::SM)
                    .color(l.ink_muted())
                    .fill()
            ]
            .spacing(2)
            .width(Fill),
            label(if on { "//" } else { "聴" }).size(fs::SM).color(if on {
                l.p.ink
            } else {
                l.ink_faint()
            })
        ];
        let back = on.then_some(l.p.paper_lift);
        let line = on.then(|| l.line());
        row_btn(
            l,
            container(r.spacing(10).align_y(Center)).padding([0, 8]),
            48.0,
            back,
            line,
            Message::Familiar(i),
        )
    }))
    .spacing(4);
    let h = all.len() as f32 * 52.0 + 20.0;
    let h = h.max(260.0);
    let open = Message::Nav(
        crate::app::Page::Artist,
        json!({ "id": text(a, "channelId"), "title": text(a, "name") }),
    );
    let name = mouse_area(
        label(text(a, "name")).font(theme::DISPLAY).size(fs::HERO).color(l.p.ink).fill(),
    )
    .on_press(open)
    .interaction(iced::mouse::Interaction::Pointer);
    let what = meta(a).to_uppercase();
    let what = if what.is_empty() {
        "SELECTED ARTIST".into()
    } else {
        format!("SELECTED ARTIST \u{b7} {what}")
    };
    let songs = a.get("topSongs").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let mut side = column![
        label(what).font(theme::MONO).size(fs::MICRO).tracking(1.4).color(l.ink_faint()).fill(),
        name,
        space::vertical()
    ]
    .spacing(4)
    .width(Fill)
    .height(Fill);
    for (i, s) in songs.iter().take(4).enumerate() {
        let r = row![
            count(i),
            label(text(s, "title")).size(fs::MD).color(l.p.ink).fill(),
            label(text(s, "duration")).font(theme::MONO).size(fs::XS).color(l.ink_faint())
        ];
        let play = Message::Call(
            "play_playlist",
            json!({ "items": songs, "start": i, "sourceName": text(a, "name") }),
        );
        side = side.push(row_btn(
            l,
            container(r.spacing(12).align_y(Center)).padding([0, 8]),
            36.0,
            None,
            None,
            play,
        ));
    }
    let w = page_width(app);
    let mut panel = row![container(list).padding(12).width(if w >= 900.0 {
        iced::Length::Fixed(380.0)
    } else {
        Fill
    })];
    if w >= 900.0 {
        // Its inner corners are square: the picture runs edge to edge between two lines.
        let photo = container(artwork(app, text(a, "thumbnail"), h, 0.0, "user"))
            .width(h.min(w * 0.26))
            .height(h)
            .clip(true);
        panel = panel.push(vline(l.line(), h)).push(photo);
    }
    if w >= 620.0 {
        panel =
            panel.push(vline(l.line(), h)).push(container(side).padding(16).width(Fill).height(h));
    }
    let panel =
        container(panel).width(Fill).height(h).style(plate(l.p.paper, l.line(), l.radius()));
    column![heading(l, Some("group"), "// Familiar artists", "馴"), panel].spacing(16).into()
}

/// Personal.recent(100) for this provider, newest first, six of them.
pub fn recents(personal: &Value, provider: &str) -> Vec<Value> {
    recents_of(personal, Some(provider), 6)
}
pub fn recents_of(personal: &Value, provider: Option<&str>, most: usize) -> Vec<Value> {
    let mut v: Vec<Value> = personal
        .get("recent")
        .and_then(Value::as_object)
        .map(|o| o.values().cloned().collect())
        .unwrap_or_default();
    v.sort_by_key(|r| std::cmp::Reverse(r.get("at").and_then(Value::as_f64).unwrap_or(0.0) as i64));
    v.retain(|r| provider.is_none_or(|p| crate::ids::provider_of(text(r, "id")) == p));
    v.truncate(most);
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
    [kind, text(it, "subtitle"), &when]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

fn recent_grid<'a>(app: &'a App, items: &[Value]) -> El<'a> {
    let l = &app.look;
    let now = crate::clock::now_ms();
    let cell = |it: &Value| -> El<'a> {
        let round = text(it, "kind") == "artist";
        let content = row![
            artwork(
                app,
                text(it, "thumbnail"),
                48.0,
                if round { 24.0 } else { l.radius() },
                if round { "user" } else { "music" }
            ),
            column![
                label(text(it, "title")).size(fs::MD).color(l.p.ink).fill(),
                label(recent_meta(it, now)).size(fs::SM).color(l.ink_muted()).fill()
            ]
            .spacing(2)
            .width(Fill)
        ]
        .spacing(12)
        .align_y(Center);
        let base = row_btn(
            l,
            container(content).padding([0, 8]),
            56.0,
            None,
            None,
            Message::OpenCard(it.clone()),
        );
        let base: El = mouse_area(base)
            .on_right_press(Message::OpenMenu(crate::app::MenuFor::Card(it.clone())))
            .into();
        if round {
            return base;
        }
        let play = ib("play").size(fs::SM).on(l, Some(Message::PlayCard(it.clone())));
        hover(
            base,
            container(play)
                .padding([0, 8])
                .width(Fill)
                .height(56)
                .align_x(iced::Right)
                .align_y(Center),
        )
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

fn see_all(s: &Value) -> Option<Message> {
    let more = text(s, "moreBrowseId");
    let p = json!({ "id": more, "title": text(s, "title"), "params": s.get("moreParams") });
    (!more.is_empty()).then(|| Message::Nav(crate::app::Page::List, p))
}

pub fn shelf<'a>(app: &'a App, s: &'a Value) -> El<'a> {
    let l = &app.look;
    let items = s.get("items").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    column![
        section_head(l, text(s, "title"), "章", see_all(s)),
        cards(app, items, size::CARD_W, 16.0)
    ]
    .spacing(16)
    .into()
}

/// A heading with the "SEE ALL" link.
pub fn section_head<'a>(l: &Look, title: &str, mark: &str, more: Option<Message>) -> El<'a> {
    let mut r =
        row![container(heading(l, None, title, mark)).width(Fill)].spacing(12).align_y(Center);
    if let Some(m) = more {
        r = r.push(
            mouse_area(
                row![
                    eyebrow("SEE ALL", l.ink_muted()),
                    icon("arrow-right", fs::SM).color(l.ink_muted())
                ]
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
    let mut art =
        artwork(app, text(it, "thumbnail"), w, radius, if round { "user" } else { "music" });
    let source = crate::ids::source_glyph(text(it, "id"));
    if !source.is_empty() {
        let c = theme::provider_color(crate::ids::provider_of(text(it, "id")));
        let mark = container(icon(source, 16.0).color(c)).center(24).style(plate(
            Color { a: 0.6, ..Color::BLACK },
            Color { a: 0.14, ..Color::WHITE },
            12.0,
        ));
        // On a round picture it sits on the rim.
        let at = if round { (w * 0.146 - 12.0).max(0.0) } else { 8.0 };
        art = over(art, container(mark).padding(at));
    }
    let mut col = column![art, line(text(it, "title"), fs::MD, l.p.ink)].spacing(8).width(w);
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
        let ids: Vec<_> =
            recents(&p, "youtube").iter().map(|r| text(r, "id").to_string()).collect();
        assert_eq!(ids, ["b", "a"]);
    }
    #[test]
    fn recent_meta_says_when() {
        let it = json!({ "kind": "song", "subtitle": "Sia", "at": 1000.0 });
        assert_eq!(recent_meta(&it, 1000.0 + 9e7), "Song \u{b7} Sia \u{b7} Yesterday");
        assert_eq!(recent_meta(&it, 1000.0 + 3.0 * 8.64e7), "Song \u{b7} Sia \u{b7} 3 days ago");
    }
}
