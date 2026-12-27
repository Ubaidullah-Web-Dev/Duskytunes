//! Lithic's Home page.

use super::frame::{hscroll, vscroll};
use super::kit::*;
use super::viz::Shape;
use crate::app::{text, App, Message};
use crate::playback::{fmt_time, Track};
use crate::theme::{self, alpha, fs, size};
use crate::widgets::further::About;
use crate::widgets::{arrive, button, icon, label, reveal};
use iced::widget::text as para;
use iced::widget::{button as looks, column, container, image, mouse_area, row, space, stack};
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

const SIDE: f32 = 40.0;
/// Wider than this the page stops growing and stays centred.
pub const WIDEST: f32 = 1480.0;
const TOP: f32 = 16.0;
const SEARCH_H: f32 = 44.0;

pub fn full_width(app: &App) -> f32 {
    let panel = if app.panel_shown() { size::PANEL_W } else { 0.0 };
    (app.size.width - super::frame::nav_width(app) - panel).max(200.0)
}
pub fn page_width(app: &App) -> f32 {
    if crate::face::now() != crate::face::Face::Lithic {
        return super::faces::shared_width(app);
    }
    (full_width(app) - 2.0 * side(app)).clamp(200.0, WIDEST)
}
fn side(app: &App) -> f32 {
    if full_width(app) < 700.0 {
        20.0
    } else {
        SIDE
    }
}

pub fn hero_height(app: &App) -> f32 {
    (super::stage::area_height(app) * 0.7).round().clamp(380.0, 660.0)
}
pub fn statue_height(app: &App) -> f32 {
    (hero_height(app) * 0.97).round()
}

pub fn view(app: &App) -> El<'_> {
    let l = &app.look;
    let h = &app.home;
    let mut bar = row![
        icon("search", fs::MD).color(l.ink_muted()),
        field(
            l,
            "hero-search",
            "Search your music",
            &h.query,
            fs::MD,
            Message::HeroQuery,
            Message::Quick(super::quick::Q::Enter)
        )
    ]
    .spacing(10)
    .align_y(Center);
    if h.query.is_empty() && full_width(app) >= 700.0 {
        bar = bar.push(eyebrow(&crate::keys::key_of(crate::keys::Act::Search), l.ink_faint()));
    }
    let bar = container(bar)
        .padding([0, 14])
        .height(SEARCH_H)
        .align_y(Center)
        .style(plate_bare(l.tint10(), l.radius()));
    let shape = app.hero_shape();
    let style = button(
        row![icon("dashboard", fs::MD), label(shape.name()).size(fs::SM)]
            .spacing(8)
            .align_y(Center),
    )
    .padding([8, 12])
    .on_press(Message::HeroStyle(app.hero_step(false)))
    .style({
        let t = l.t.clone();
        move |_, st| looks::Style {
            background: (st != looks::Status::Active).then(|| t.tint10().into()),
            text_color: if st == looks::Status::Active { t.ink_muted() } else { t.p.ink },
            border: border(Color::TRANSPARENT, 0.0, t.radius()),
            ..looks::Style::default()
        }
    });
    let figure = ib("statue")
        .tip(crate::keys::hint("Next statue", crate::keys::Act::Statue(false)))
        .on(l, Some(Message::StatueNext(false)));
    let head = row![
        container(typed(l, bar)).max_width(420).width(Fill),
        space::horizontal(),
        figure,
        tipped(l, style, crate::keys::hint("Next visualizer", crate::keys::Act::Style(false)))
    ]
    .align_y(Center);

    let mut col = column![].spacing(28).width(Fill);
    if h.selected.is_empty() {
        let recents = recents_of(&app.personal, Some(&app.pb.provider), 14);
        if !recents.is_empty() {
            let rail = cards(app, &recents, 148.0, 16.0);
            let all = (recents.len() >= 5).then(|| on_a_page("@recent", "Recently played"));
            col = col.push(column![section_head(l, "Jump back in", all), rail].spacing(14));
        }
        if let Some(tiles) = super::shortcuts::grid(app) {
            col = col.push(tiles);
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
    if h.loading && h.sections.is_empty() {
        col = col.push(waiting(app));
    } else if !h.error.is_empty() {
        let again = btn(l, None, "Try again", false, Message::HomeChip(h.selected.clone()));
        col = col.push(row![status(&h.error, l.p.alert), again].spacing(16).align_y(Center));
    } else if h.sections.is_empty() && h.again.is_none() && h.forgotten.is_none() {
        col = col.push(empty(app));
    }
    let mut shelves = column![].spacing(32).width(Fill);
    if h.selected.is_empty() {
        if !h.picked.is_empty() {
            let why = para(h.why.as_str()).size(fs::SM).color(l.ink_muted()).width(Fill);
            shelves = shelves.push(
                column![
                    section_head(l, "Picked for you", Some(on_a_page("@picked", "Picked for you"))),
                    cards(app, &h.picked, size::CARD_W, 16.0),
                    why
                ]
                .spacing(14),
            );
        }
        if h.familiar.len() >= 3 {
            shelves = shelves.push(familiar(app));
        }
    }
    if let Some(s) = &h.again {
        shelves = shelves.push(song_grid(app, s, "on-repeat", 10));
    }
    if let Some(s) = &h.forgotten {
        shelves = shelves.push(song_grid(app, s, "jump-back", 15));
    }
    for s in &h.sections {
        shelves = shelves.push(home_shelf(app, s));
    }
    if h.loading_more {
        shelves = shelves.push(busy("Loading more\u{2026}", l.ink_muted()));
    }
    let hero_h = hero_height(app);
    let words = container(hero(app)).height(hero_h - TOP - SEARCH_H).align_y(Center);
    let rest = column![words, column![col, shelves].spacing(32)];
    let rest = super::quick::under(app, super::quick::Place::Home, rest);
    let front = container(column![head, rest].spacing(4)).max_width(WIDEST + 2.0 * side(app));
    let front = container(front.padding(pad(TOP, side(app), 40.0, side(app)))).center_x(Fill);
    vscroll(l, "page", stack![front].push_under(picture(app, hero_h)))
        .on_scroll(|v| {
            let y = v.absolute_offset().y;
            Message::Scrolled(y, v.content_bounds().height - y - v.bounds().height)
        })
        .into()
}

fn picture(app: &App, h: f32) -> El<'_> {
    let l = &app.look;
    let w = full_width(app);
    let light = !l.paper_dark();
    let page = w.min(WIDEST + 2.0 * SIDE);
    let at = (w - page) / 2.0 + if w < 760.0 { page * 0.84 } else { page * 0.76 };
    let mut pic = app.viz.picture(app.hero_live(), l.accent, l.p.sun, None);
    pic.shape = app.hero_shape();
    let r = if pic.shape == Shape::Radial { h * 0.27 } else { h * 0.38 };
    pic.ring = Some((iced::Point::new(at, h * if light { 0.44 } else { 0.42 }), r));
    if !pic.shape.stands() {
        pic.strength = 0.8;
    }
    let pic_shape = pic.shape;
    let pic = pic.view(h);
    let paper = l.p.paper;
    // Wide pictures are dimmed more than the sun, because text runs over them.
    let (edge, words) = if pic_shape == Shape::Helios { (0.82, 0.62) } else { (0.94, 0.84) };
    let small = w < 760.0;
    let (edge, words, far) = if small { (0.95, 0.88, 0.45) } else { (edge, words, 0.0) };
    let (from, to) = if small { (0.55, 1.0) } else { (0.36, 0.62) };
    let veil = container(space()).width(Fill).height(h).style(move |_| {
        let g = gradient::Linear::new(Radians(std::f32::consts::FRAC_PI_2))
            .add_stop(0.0, alpha(paper, edge))
            .add_stop(from, alpha(paper, words))
            .add_stop(to, alpha(paper, far));
        fill_style(g, iced::Border::default())
    });
    let cover = app.pb.now.as_ref().filter(|_| app.statue_choice() == "cover" && !small);
    let statue: El = match (&app.statue, cover) {
        (_, Some(now)) => {
            let px = (h * 0.6).min(page * 0.36);
            let pic = playing_cover(
                app,
                crate::widgets::cover::FRONT,
                &Track(now).thumbnail(),
                px,
                l.slab(),
            );
            let pic = super::faces::to_stage(pic, Message::Stage(true));
            let wide = super::film::size(app, px).0;
            container(on_plinth(l, pic, wide))
                .padding(pad(0.0, 0.0, 0.0, (at - wide / 2.0 - MAT).min(w - wide - 60.0).max(0.0)))
                .width(Fill)
                .height(h)
                .align_y(iced::Bottom)
                .into()
        }
        (Some(s), _) => {
            let tall = statue_height(app).min(page * 0.44 / s.aspect);
            let wide = tall * s.aspect;
            let img = image(s.handle.clone()).width(wide).height(tall);
            container(img.opacity(if small { 0.22_f32 } else { 1.0 }))
                .padding(pad(0.0, 0.0, 0.0, (at - wide / 2.0).max(0.0)))
                .width(Fill)
                .height(h)
                .align_y(iced::Bottom)
                .clip(true)
                .into()
        }
        _ => space().into(),
    };
    stack![pic, veil, statue].width(Fill).height(h).into()
}

pub const MAT: f32 = 12.0;
/// The cover in a cut stone frame, standing on two steps where the statue would be.
pub fn on_plinth<'a>(l: &Look, pic: El<'a>, wide: f32) -> El<'a> {
    let slab = |w: f32, h: f32, top: Color, foot: Color| {
        container(space()).width(w).height(h).style(move |_| {
            let g = gradient::Linear::new(Radians(std::f32::consts::PI))
                .add_stop(0.0, top)
                .add_stop(1.0, foot);
            fill_style(g, iced::Border::default())
        })
    };
    let (lift, ink, paper) = (l.p.paper_lift, l.p.ink, l.p.paper);
    let stone = crate::theme::mix(lift, ink, 0.12);
    let lit = crate::theme::mix(lift, ink, 0.24);
    let frame = container(pic).padding(MAT).style(plate(lift, l.line_strong(), l.slab() - 4.0));
    let w = wide + 2.0 * MAT;
    column![
        frame,
        space().height(10),
        slab(w + 26.0, 2.0, lit, lit),
        slab(w + 26.0, 20.0, stone, lift),
        slab(w + 74.0, 2.0, lit, lit),
        slab(w + 74.0, 30.0, lift, paper)
    ]
    .align_x(Center)
    .into()
}

fn hero(app: &App) -> El<'_> {
    let l = &app.look;
    let w = page_width(app);
    let wide = if w < 680.0 { w } else { w * 0.56 };
    let largest = (w * 0.1).clamp(46.0, if l.paper_dark() { 124.0 } else { 108.0 });
    let big = |s: String| -> El<'_> {
        let (s, z) = super::stage::two_lines(&s, largest, wide);
        let tight = if l.paper_dark() { 0.88 } else { 0.94 };
        para(s).font(theme::display()).size(z).line_height(tight).color(l.p.ink).width(Fill).into()
    };
    let Some(now) = &app.pb.now else {
        let mut hello = greeting(crate::clock::hour()).to_string();
        if app.pb.auth.get("signedIn").and_then(Value::as_bool).unwrap_or(false) {
            let name = text(&app.pb.auth, "name").split(' ').next().unwrap_or_default();
            if !name.is_empty() {
                hello = format!("{hello}, {name}");
            }
        }
        let guest = app.pb.provider == "soundcloud"
            && !app.pb.soundcloud.get("signedIn").and_then(Value::as_bool).unwrap_or(false);
        let sub = if guest {
            "SoundCloud, listening as a guest"
        } else {
            "Pick up where you left off, or find the next thing worth hearing."
        };
        let mut c = column![big(hello), label(sub).size(fs::LG).color(l.ink_muted()).fill()];
        let last = recents_of(&app.personal, Some(&app.pb.provider), 1);
        if let Some(it) = last.into_iter().find(|i| text(i, "kind") != "artist") {
            let name = format!("Play {}", text(&it, "title"));
            c = c.push(space().height(6)).push(pill(
                l,
                Some("play"),
                &name,
                true,
                Some(Message::PlayCard(it)),
            ));
        }
        return c.spacing(14).width(wide).into();
    };
    let t = Track(now);
    let paused = app.pb.paused;
    let album = app.pb.queue_items.get(app.pb.current_index).map_or("", |i| text(i, "album"));
    let over = if album.is_empty() {
        if paused { "Paused" } else { "Now playing" }.to_string()
    } else {
        album.to_string()
    };
    let song = column![
        label(over).size(fs::MD).color(l.ink_muted()).fill(),
        big(t.title()),
        label(t.artists()).size(fs::XL).color(l.p.ink).fill()
    ]
    .spacing(12);
    let song = arrive(t.id(), (-18.0, 0.0), None, song);
    let call = |m: &'static str| Some(Message::Call(m, json!({})));
    let mut acts = row![
        ib(if paused { "play" } else { "pause" })
            .size(26.0)
            .dia(56.0)
            .wide(118.0)
            .primary()
            .on(l, call("toggle_pause")),
        ib("previous").size(21.0).dia(56.0).plated().on(l, call("prev_track")),
        ib("next").size(21.0).dia(56.0).plated().on(l, call("next_track")),
        space().width(8),
    ]
    .spacing(8)
    .align_y(Center);
    if crate::ids::provider_of(&t.id()) == "youtube" {
        let liked = app.pb.rating == "like";
        acts = acts.push(like_btn(&t.id(), liked).dia(42.0).on(l, Some(Message::ToggleLike)));
    }
    if wide >= 420.0 {
        acts = acts
            .push(ib("mic").dia(42.0).on(l, Some(Message::Panel(true))))
            .push(ib("expand").dia(42.0).on(l, Some(Message::Stage(true))))
            .push(
                ib("theatre")
                    .dia(42.0)
                    .tip(crate::keys::hint("Whole screen", crate::keys::Act::Whole))
                    .on(l, Some(Message::Theatre(true))),
            )
            .push(
                ib("music")
                    .dia(42.0)
                    .tip(crate::keys::hint("Focus mode", crate::keys::Act::Focus))
                    .on(l, Some(Message::Focus(true))),
            );
    }
    let song = mouse_area(song).on_right_press(Message::NowMenu);
    let time = |s: f64| label(fmt_time(s)).font(theme::mono()).size(fs::SM).color(l.ink_muted());
    let line = row![time(app.pb.shown_position()), timeline(app, 58.0), time(app.pb.duration)]
        .spacing(12)
        .align_y(Center);
    column![song, line, acts].spacing(22).width(wide).into()
}

/// Placeholders for the shelves. They stand still, so a waiting page uses no CPU.
pub fn waiting(app: &App) -> El<'_> {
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

pub fn empty(app: &App) -> El<'_> {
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

fn song_grid<'a>(app: &'a App, s: &'a Value, glyph: &'static str, most: usize) -> El<'a> {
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
            label(text(it, "duration")).font(theme::mono()).size(fs::XS).color(l.ink_faint())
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
    let title = text(s, "title").to_string();
    column![
        row![
            icon(glyph, fs::LG).color(l.accent),
            container(section_head(l, &title, whole(s))).width(Fill)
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
            .font(theme::mono())
            .size(fs::MICRO)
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
            icon("chevron-right", fs::SM).color(if on { l.accent } else { Color::TRANSPARENT })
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
        label(text(a, "name"))
            .font(theme::display())
            .size(theme::head(fs::HERO))
            .color(l.p.ink)
            .fill(),
    )
    .on_press(open)
    .interaction(iced::mouse::Interaction::Pointer);
    let what = meta(a);
    let what = if what.is_empty() {
        "Selected artist".into()
    } else {
        format!("Selected artist \u{b7} {what}")
    };
    let songs = a.get("topSongs").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let mut side = column![
        label(what).font(theme::mono()).size(fs::MICRO).color(l.ink_faint()).fill(),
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
            label(text(s, "duration")).font(theme::mono()).size(fs::XS).color(l.ink_faint())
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
    let head = container(heading(l, Some("group"), "Familiar artists")).width(Fill);
    let all = all_artists(app).map(|m| further(l, About::People, m));
    column![row![head].push(all).align_y(Center), panel].spacing(16).into()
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

fn see_all(s: &Value) -> Option<Message> {
    let more = text(s, "moreBrowseId");
    let p = json!({ "id": more, "title": text(s, "title"), "params": s.get("moreParams") });
    (!more.is_empty()).then(|| Message::Nav(crate::app::Page::List, p))
}

/// A row of the home page on a page of its own. `row`: its name, or "@" and what it is.
pub fn on_a_page(row: &str, title: &str) -> Message {
    Message::Nav(crate::app::Page::List, json!({ "title": title, "row": row }))
}
/// The page a row of the home page leads to: what the service has for it, or else all we have.
pub fn whole(s: &Value) -> Option<Message> {
    let n = s.get("items").and_then(Value::as_array).map_or(0, Vec::len);
    let title = text(s, "title");
    see_all(s).or_else(|| (n >= 5 && !title.is_empty()).then(|| on_a_page(title, title)))
}
/// Whom the listener follows, or without an account whom they hear most.
pub fn all_artists(app: &App) -> Option<Message> {
    if app.signed_in() && app.pb.provider == "youtube" {
        return Some(Message::Nav(crate::app::Page::Library, json!({ "tab": "artists" })));
    }
    (app.home.familiar.len() >= 3).then(|| on_a_page("@artists", "Your artists"))
}

pub fn shelf<'a>(app: &'a App, s: &'a Value) -> El<'a> {
    let l = &app.look;
    let items = s.get("items").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    column![section_head(l, text(s, "title"), see_all(s)), cards(app, items, size::CARD_W, 16.0)]
        .spacing(16)
        .into()
}

fn home_shelf<'a>(app: &'a App, s: &'a Value) -> El<'a> {
    let items = s.get("items").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let head = section_head(&app.look, text(s, "title"), whole(s));
    column![head, cards(app, items, size::CARD_W, 16.0)].spacing(16).into()
}

pub fn section_head<'a>(l: &Look, title: &str, more: Option<Message>) -> El<'a> {
    let r = row![container(heading(l, None, title)).width(Fill)].spacing(12).align_y(Center);
    r.push(more.map(|m| further(l, About::Things, m))).into()
}

pub fn cards<'a>(app: &'a App, items: &[Value], w: f32, gap: f32) -> El<'a> {
    let rail = row(items.iter().map(|i| card(app, i, w))).spacing(gap);
    hscroll(&app.look, container(rail).padding(pad(8.0, 3.0, 4.0, 0.0)))
}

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
        let at = if round { (w * 0.146 - 12.0).max(0.0) } else { 8.0 };
        art = over(art, container(mark).padding(at));
    }
    let mut col = column![art, line(text(it, "title"), fs::MD, l.p.ink)].spacing(8).width(w);
    if !text(it, "subtitle").is_empty() {
        col = col.push(line(text(it, "subtitle"), fs::SM, l.ink_muted()));
    }
    let base = mouse_area(reachable(app, it, col))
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
    let corner =
        container(play).width(w).height(w).padding(8).align_x(iced::Right).align_y(iced::Bottom);
    let whole = reveal(base, corner).from(0.0, 22.0).lift(4.0).ring(border(accent, 2.0, radius));
    crate::widgets::wave(whole).into()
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
            recents_of(&p, Some("youtube"), 6).iter().map(|r| text(r, "id").to_string()).collect();
        assert_eq!(ids, ["b", "a"]);
    }
}
