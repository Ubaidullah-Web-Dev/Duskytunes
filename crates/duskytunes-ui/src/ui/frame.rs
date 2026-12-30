//! The window around the pages: title bar, navigation, queue, player bar and notices.

use super::faces::side;
use super::kit::*;
use super::{home, lab, search};
use crate::app::{text, App, Dialog, MenuFor, Message, Page};
use crate::face::{self, Face};
use crate::playback::{fmt_time, ToastKind, Track};
use crate::theme::{self, alpha, fs, mix, size};
use crate::widgets::{arrive, button, icon, label, reveal};
use iced::widget::{
    button as looks, center, column, container, image, mouse_area, row, scrollable, space, stack,
};
use iced::{Border, Center, Color, Fill, Shadow};
use serde_json::json;

pub fn view(app: &App) -> El<'_> {
    let Some(w) = &app.welcome else { return layered(app, rooms(app)) };
    // The app itself appears behind the welcome only when that leaves.
    let behind = if w.leaving { rooms(app) } else { space().into() };
    layered(app, stack![behind, super::welcome::view(app, w)].width(Fill).height(Fill).into())
}

fn rooms(app: &App) -> El<'_> {
    if app.theatre {
        return super::theatre::view(app);
    }
    if app.focus {
        return crate::widgets::wheel(app.prefs.scroll_factor(), super::stage::focus(app)).into();
    }
    column![super::offline::strip(app), room(app)].into()
}

fn room(app: &App) -> El<'_> {
    if face::now() != Face::Lithic {
        return super::faces::view(app);
    }
    let l = &app.look;
    let nav = if nav_width(app) == size::SIDEBAR_W { sidebar(app) } else { compact_nav(app) };
    let mut middle = row![nav, page_area(app)];
    if app.panel_shown() {
        middle = middle.push(arrive("panel", (28.0, 0.0), None, panel(app)));
    }
    let middle = crate::widgets::wheel(app.prefs.scroll_factor(), middle.height(Fill));
    let mut frame = column![title_bar(app), middle];
    if app.pb.now.is_some() {
        frame = frame.push(player_bar(app));
    }
    container(frame).width(Fill).height(Fill).style(bg(l.p.paper)).into()
}

fn layered<'a>(app: &'a App, frame: El<'a>) -> El<'a> {
    let l = &app.look;
    let toast: El = match &app.toast {
        Some((msg, kind)) => {
            let from = (0.0, super::float::toast_way());
            arrive(app.toast_id, from, None, toast(app, msg, *kind))
                .leaves(app.toast_time() - crate::widgets::fade::EASY)
                .into()
        }
        None => space().into(),
    };
    crate::widgets::press(
        app.pressed.clone(),
        stack![
            frame,
            super::film::floating(app).unwrap_or_else(|| space().into()),
            loading(app),
            crate::widgets::cover::flights(),
            super::overlay::view(app),
            ghost(app),
            toast,
            crate::widgets::tap::taps(tap_inks(l))
        ]
        .push(app.shed.as_ref().map(|(shot, at)| {
            let f = face::now();
            let ink = if l.paper_dark() && f == Face::Comic { l.p.paper } else { l.p.ink };
            let rim = if matches!(f, Face::Comic | Face::Ink) { ink } else { l.accent };
            let done = Message::ShedDone;
            crate::widgets::shed::Shed { shot: shot.clone(), at: *at, face: f, rim, done }
        })),
    )
    .into()
}

pub fn tap_inks(l: &Look) -> [Color; 3] {
    let loud = face::chord(&l.t, l.accent)[2];
    let line = if face::now() == Face::Comic && l.paper_dark() { l.p.paper } else { l.p.ink };
    [l.accent, loud, line]
}

fn ghost(app: &App) -> El<'_> {
    let l = &app.look;
    let Some(d) = &app.drag else { return space().into() };
    let title = app.pb.queue_items.get(d.from).map(|v| Track(v).title()).unwrap_or_default();
    let w = size::PANEL_W - 24.0;
    let card = container(label(title).size(fs::MD).color(l.p.ink).fill())
        .padding([0, 12])
        .width(w)
        .center_y(56)
        .style(plate(alpha(l.p.paper_lift, 0.95), l.line_strong(), l.radius()));
    let y = (d.at.y - 28.0).clamp(0.0, (app.size.height - 56.0).max(0.0));
    container(card).padding(pad(y, 0.0, 0.0, (app.size.width - w - 12.0).max(0.0))).into()
}

/// How far above the edge of the window something floats, clear of the player.
fn above(app: &App) -> f32 {
    match super::faces::foot() {
        bar if face::now() == Face::Desktop => bar,
        _ if app.pb.now.is_none() => 20.0,
        _ if face::now() == Face::Summit => super::faces::summit::bar_height(app),
        _ if face::now() == Face::Piano => super::faces::piano::bar_height(app),
        // These bars float over the page.
        0.0 => 120.0,
        bar => bar,
    }
}

fn loading(app: &App) -> El<'_> {
    if app.theatre || app.focus || app.welcome.is_some() {
        return space().into();
    }
    let lithic = face::now() == Face::Lithic;
    let beside = if lithic { nav_width(app) } else { super::faces::rail(app.size.width) };
    container(super::downloads::pill(app))
        .width(Fill)
        .height(Fill)
        .align_y(iced::Bottom)
        .padding(pad(0.0, 0.0, above(app) + 20.0, beside + 20.0))
        .into()
}

fn toast<'a>(app: &App, msg: &str, kind: ToastKind) -> El<'a> {
    let l = &app.look;
    let (name, c) = match kind {
        ToastKind::Error => ("alert", l.p.alert),
        ToastKind::Success => ("check-circle", l.p.sun),
        ToastKind::Info => ("info", l.ink_muted()),
    };
    let mut words = row![icon(name, fs::MD).color(c), label(msg).size(fs::MD).color(l.p.ink)];
    let mut edge = [10, 16];
    if app.toast_undo {
        let undo = btn(l, Some("undo"), "Undo", true, Message::Undo);
        words = words.push(space().width(8)).push(undo);
        edge = [8, 12];
    }
    let words = container(words.spacing(8).align_y(Center)).padding(edge);
    let pill = super::float::frame(l, false, words).width(iced::Shrink);
    container(pill)
        .width(Fill)
        .height(Fill)
        .align_x(Center)
        .align_y(iced::Bottom)
        .padding(pad(0.0, 0.0, above(app) + 20.0, 0.0))
        .into()
}

fn page_area(app: &App) -> El<'_> {
    let strip = app.lab_on();
    let area_h = super::stage::area_height(app);
    let lab_h = (area_h * 0.3).round().clamp(120.0, 200.0);

    let page: El = match app.page() {
        Page::Home => home::view(app),
        Page::Search => search::view(app),
        Page::Playlist => super::media::playlist(app),
        Page::Album => super::media::album(app),
        Page::Artist => super::media::artist(app),
        Page::List => super::media::list(app),
        Page::Library => super::media::library(app),
        Page::Radio => super::radio::view(app),
        Page::Downloads => super::downloads::view(app),
        Page::Settings => super::settings::view(app),
    };
    let body = if app.stage && app.pb.now.is_some() {
        let side = nav_width(app);
        let (w, taken) = (app.size.width - side, if strip { lab_h + 20.0 } else { 0.0 });
        let mut c = column![];
        if strip {
            c = c.push(container(lab::view(app, lab_h)).padding(pad(8.0, 32.0, 12.0, 32.0)));
        }
        c.push(super::stage::now_playing(app, w, area_h - taken))
    } else if strip {
        // Home brings its own edges, because its picture runs to the side of the window.
        let edges = if app.page() == Page::Home { [0.0; 4] } else { [12.0, 32.0, 32.0, 32.0] };
        let [top, right, bottom, left] = edges;
        let page = container(page).padding(pad(top, right, bottom, left)).width(Fill).height(Fill);
        column![container(lab::view(app, lab_h)).padding(pad(8.0, 32.0, 0.0, 32.0)), page]
    } else if app.page() == Page::Home {
        column![page]
    } else {
        let edge = if app.size.width < 820.0 { 16.0 } else { 32.0 };
        let page = container(page).max_width(super::home::WIDEST).height(Fill);
        let page = container(page).center_x(Fill).height(Fill);
        column![page.padding(pad(20.0, edge, edge, edge))]
    };
    let body = body.width(Fill).height(Fill);
    let way = if app.stage { (0.0, 40.0) } else { (44.0 * app.way, 0.0) };
    let key = (app.route().uid, app.stage);
    crate::widgets::wave::begin((key, app.page_ready()));
    let l = &app.look;
    let body = arrive(key, (way.0 * 0.5, way.1), None, body);
    let doors = crate::widgets::flourish::opened(key, [l.p.paper, l.accent, l.p.ink]);
    let body = stack![body, doors];
    match app.room.as_ref().filter(|_| app.stage) {
        Some(h) => {
            let room = image(h.clone()).width(Fill).height(Fill);
            stack![room.content_fit(iced::ContentFit::Fill), body].width(Fill).height(Fill).into()
        }
        None => body.into(),
    }
}

pub fn nav_width(app: &App) -> f32 {
    if face::now() != Face::Lithic {
        super::faces::rail(app.size.width)
    } else if app.sidebar_open && app.size.width >= 820.0 {
        size::SIDEBAR_W
    } else {
        size::RAIL_W
    }
}

/// Where the music comes from on the left, the search in the middle, the tools on the right.
fn title_bar(app: &App) -> El<'_> {
    let l = &app.look;
    let w = app.size.width;
    let left =
        row![ib("arrow-left").on(l, (app.stack.len() > 1).then_some(Message::Back)), sources(app)]
            .spacing(8)
            .align_y(Center);

    let mut tools = row![].spacing(2).align_y(Center);
    let tool = |b: IconBtn, on: bool| if on { b.active(true).plated() } else { b }.dia(30.0);
    if w >= 860.0 {
        let discord = text(&app.pb.settings, "discord_rpc") == "true";
        let set = json!({ "key": "discord_rpc", "value": if discord { "false" } else { "true" } });
        tools = tools
            .push(
                tool(ib("group"), super::together::in_room(&app.pb.lt))
                    .tip("Listen Together")
                    .on(l, Some(Message::Together(super::together::T::Open))),
            )
            .push(
                tool(ib("discord"), discord)
                    .tip("Discord status")
                    .on(l, Some(Message::Call("set_setting", set))),
            )
            .push(container(vline(l.line(), 16)).padding([0, 4]));
    }
    if w >= 1100.0 {
        tools = tools.push(
            tool(ib("panel"), app.panel_shown())
                .tip("Side panel")
                .on(l, Some(Message::TogglePanel)),
        );
    }
    if w >= 760.0 {
        tools = tools.push(
            tool(ib("dashboard"), app.lab_on())
                .tip(crate::keys::hint("Audio lab", crate::keys::Act::Lab))
                .on(l, Some(Message::ToggleLab)),
        );
    }
    tools = tools
        .push(
            tool(ib("sound"), false)
                .tip(crate::keys::hint("Sound", crate::keys::Act::Sound))
                .on(l, Some(Message::Sound(super::sound::Snd::Open))),
        )
        .push(
            tool(ib("minimize"), false)
                .tip(crate::keys::hint("Mini player", crate::keys::Act::Mini))
                .on(l, Some(Message::Mini(super::mini::M::Toggle))),
        );
    let avatar = text(&app.pb.auth, "thumbnail");
    let account: El = if avatar.is_empty() {
        ib("account").dia(36.0).outlined().on(l, Some(Message::AccountMenu))
    } else {
        let face = mouse_area(container(artwork(app, avatar, 30.0, 15.0, "account")).center(36))
            .on_press(Message::AccountMenu)
            .interaction(iced::mouse::Interaction::Pointer);
        crate::widgets::anchor(face).into()
    };
    let slab = container(tools).padding(3).height(36).align_y(Center).style(plate(
        l.p.paper_lift,
        l.line(),
        l.radius(),
    ));
    let right = row![slab, account].spacing(8).align_y(Center);

    // The search has the same room on both sides, so it stays in the middle of the window.
    let roomy = w >= 1100.0;
    let find = (app.page() != Page::Home).then(|| {
        let wide = if roomy { (w - 760.0).clamp(240.0, 460.0) } else { (w * 0.2).max(110.0) };
        let query = field(
            l,
            "bar-search",
            "Search\u{2026}",
            &app.home.query,
            fs::MD,
            Message::HeroQuery,
            Message::HeroSubmit,
        );
        let line = row![icon("search", fs::MD).color(l.accent), query];
        typed(
            l,
            container(line.spacing(10).align_y(Center))
                .padding([0, 12])
                .width(wide)
                .height(36)
                .align_y(Center)
                .style(plate(l.p.paper_lift, l.line(), l.radius())),
        )
    });
    let bar = if roomy {
        row![container(left).width(Fill), find, container(right).width(Fill).align_x(iced::Right)]
    } else {
        row![left, space::horizontal(), find, right]
    };
    let bar = container(bar.spacing(12).align_y(Center)).padding([0, 14]).center_y(Fill);
    container(column![bar, hline(l.line_soft())]).width(Fill).height(size::TITLE_BAR_H).into()
}

/// The chosen source is written out, the others are marks. The slab under it slides along.
fn sources(app: &App) -> El<'_> {
    let l = &app.look;
    let named = app.size.width >= 700.0;
    let cells = [
        ("youtube", "youtube-music", "YouTube"),
        ("spotify", "spotify", "Spotify"),
        ("soundcloud", "soundcloud", "SoundCloud"),
        ("tidal", "tidal", "TIDAL"),
    ]
    .map(|(id, glyph, name)| -> El<'_> {
        let on = app.pb.provider == id;
        let (t, brand) = (l.t.clone(), theme::provider_color(id));
        let words = container(label(name).size(fs::SM).font(theme::bold()))
            .padding(pad(0.0, 4.0, 0.0, 8.0));
        let mut face = row![icon(glyph, fs::LG)].align_y(Center);
        if named {
            face = face.push(crate::widgets::unfold(on, words));
        }
        // On light stone a bright brand colour is too weak for words.
        let ink = if l.paper_dark() { brand } else { mix(brand, l.p.ink, 0.35) };
        let b = button(container(face).center_y(Fill))
            .padding([0, 8])
            .height(30)
            .on_press(Message::SetProvider(id))
            .style(move |_, st| looks::Style {
                background: (!on && st != looks::Status::Active).then(|| t.tint5().into()),
                text_color: match (on, st) {
                    (true, _) => ink,
                    (_, looks::Status::Active) => t.ink_muted(),
                    _ => brand,
                },
                border: border(Color::TRANSPARENT, 0.0, t.inner()),
                shadow: Shadow::default(),
                snap: true,
            });
        if !on {
            return b.into();
        }
        let edge = border(alpha(brand, 0.5), 1.0, l.inner());
        stack![b].push_under(crate::widgets::pill::pill("source", alpha(brand, 0.18), edge)).into()
    });
    container(row(cells).spacing(2))
        .padding(3)
        .height(36)
        .style(plate(l.p.paper_lift, l.line(), l.radius()))
        .into()
}

fn destination<'a>(app: &App, name: &'static str, title: &str, page: Page) -> El<'a> {
    let l = &app.look;
    let on = app.page() == page && !app.stage;
    let (t, accent) = (l.t.clone(), l.accent);
    let face = column![icon(name, 21.0), label(title).size(fs::XS)].spacing(6).align_x(Center);
    let mut face: El = center(face).into();
    let busy = if page == Page::Downloads { app.downloads.busy() } else { 0 };
    if busy > 0 {
        let n = label(busy.to_string()).size(fs::MICRO).color(l.on_accent(l.accent));
        let n = container(n).padding([0, 6]).style(plate_bare(l.accent, -4.0));
        face = over(face, container(n).width(Fill).align_x(iced::Right).padding(5));
    }
    let params = if page == Page::Library { json!({ "tab": "playlists" }) } else { json!({}) };
    button(face)
        .width(68)
        .height(60)
        .on_press(if on { Message::Noop } else { Message::Nav(page, params) })
        .style(move |_, st| {
            let hot = matches!(st, looks::Status::Hovered | looks::Status::Pressed);
            looks::Style {
                background: match (on, hot) {
                    (true, _) => Some(accent.into()),
                    (_, true) => Some(t.tint10().into()),
                    _ => None,
                },
                text_color: match (on, hot) {
                    (true, _) => t.on_accent(accent),
                    (_, true) => t.p.ink,
                    _ => t.ink_muted(),
                },
                border: border(Color::TRANSPARENT, 0.0, t.radius()),
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into()
}

fn initial<'a>(l: &Look) -> El<'a> {
    let t = l.t.clone();
    let accent = l.accent;
    let d = button(center(label("D").font(theme::display()).size(38.0)))
        .width(52)
        .height(48)
        .on_press(Message::ToggleSidebar)
        .style(move |_, st| looks::Style {
            background: None,
            text_color: if st == looks::Status::Active { t.p.ink } else { accent },
            ..looks::Style::default()
        });
    tipped(l, d, crate::keys::hint("Navigation", crate::keys::Act::Sidebar))
}

fn compact_nav(app: &App) -> El<'_> {
    let l = &app.look;
    let col = column![
        initial(l),
        space().height(2),
        destination(app, "home", "Home", Page::Home),
        destination(app, "search", "Search", Page::Search),
        destination(app, "library", "Library", Page::Library),
        destination(app, "radio", "Radio", Page::Radio),
        destination(app, "download", "Saved", Page::Downloads),
        rail_playlists(app),
        destination(app, "settings", "Settings", Page::Settings),
    ]
    .spacing(6)
    .align_x(Center)
    .width(Fill);
    container(col).padding([10, 0]).width(size::RAIL_W).height(Fill).into()
}

fn rail_playlists(app: &App) -> El<'_> {
    let l = &app.look;
    if app.playlists.is_empty() {
        return space::vertical().into();
    }
    let covers = app.playlists.iter().map(|p| {
        let (id, title) = (text(p, "id"), text(p, "title"));
        let open = app.page() == Page::Playlist && text(&app.route().params, "id") == id;
        let cover = artwork(app, text(p, "thumbnail"), 48.0, l.radius(), "playlist");
        let edge = if open { l.accent } else { Color::TRANSPARENT };
        let cover =
            container(cover).padding(3).style(plate(Color::TRANSPARENT, edge, l.radius() - 2.0));
        let go = Message::Nav(Page::Playlist, json!({ "id": id, "title": title }));
        let cover = mouse_area(cover).on_press(go).interaction(iced::mouse::Interaction::Pointer);
        tipped(l, cover, title)
    });
    let list = column(covers).spacing(4).width(size::RAIL_W).align_x(Center);
    let list = vscroll(l, "rail", container(list).padding([6, 0]));
    column![container(hline(l.line_soft())).padding([4, 20]), list].height(Fill).into()
}

fn section_label<'a>(l: &Look, s: &str) -> El<'a> {
    container(eyebrow(s, l.ink_faint())).padding(pad(16.0, 12.0, 4.0, 12.0)).into()
}

fn nav_row<'a>(app: &App, name: &'static str, title: &str, page: Page) -> El<'a> {
    let l = &app.look;
    let on = app.page() == page;
    let ink = l.on_accent(l.accent);
    let mut r = row![].spacing(12).align_y(Center).width(Fill);
    r = r.push(icon(name, fs::LG).color(if on { ink } else { l.ink_muted() }));
    r = r.push(label(title).size(fs::MD).color(if on { ink } else { l.p.ink }).fill());
    let busy = if page == Page::Downloads { app.downloads.busy() } else { 0 };
    if busy > 0 {
        let n = label(busy.to_string()).size(fs::MICRO).color(l.on_accent(l.accent));
        r = r.push(container(n).padding([1, 6]).style(plate_bare(l.accent, -4.0)));
    }
    let msg = if on { Message::Noop } else { Message::Nav(page, json!({})) };
    row_btn(l, container(r).padding([0, 12]), 40.0, on.then_some(l.accent), None, msg)
}

fn library_tabs(app: &App) -> El<'_> {
    let l = &app.look;
    if app.page() != Page::Library {
        return space().into();
    }
    let rows = super::media::LIBRARY_TABS[..5].iter().map(|(k, name)| {
        let on = app.library_tab() == *k;
        let c = if on { l.accent } else { l.line_strong() };
        let dot = container(space())
            .width(4)
            .height(if on { 14 } else { 4 })
            .style(move |_| fill_style(c, border(c, 0.0, 2.0)));
        let r = row![
            dot,
            label(*name).size(fs::SM).color(if on { l.accent } else { l.ink_muted() }).fill()
        ]
        .spacing(8)
        .align_y(Center);
        let go = Message::Nav(Page::Library, json!({ "tab": k }));
        row_btn(l, container(r).padding(pad(0.0, 12.0, 0.0, 28.0)), 32.0, None, None, go)
    });
    column(rows).spacing(2).into()
}

fn sidebar(app: &App) -> El<'_> {
    let l = &app.look;
    let name =
        label("Duskytunes").font(theme::display()).size(theme::head(28.0)).color(l.p.ink).fill();
    let header = container(
        row![name, ib("rail-collapse").on(l, Some(Message::ToggleSidebar))]
            .spacing(8)
            .align_y(Center),
    )
    .padding(pad(0.0, 4.0, 0.0, 12.0))
    .height(48)
    .align_y(Center);

    let mut nav = column![
        nav_row(app, "home", "Home", Page::Home),
        nav_row(app, "search", "Search", Page::Search),
        nav_row(app, "radio", "Radio", Page::Radio),
        nav_row(app, "library", "Library", Page::Library),
        library_tabs(app),
        nav_row(app, "download", "Downloads", Page::Downloads),
        nav_row(app, "settings", "Settings", Page::Settings),
        section_label(l, "Playlists"),
        container(wide_btn(
            l,
            Some("add"),
            "New playlist",
            false,
            Message::OpenDialog(Dialog::NewPlaylist { name: String::new(), songs: Vec::new() })
        ))
        .padding([4, 0]),
    ]
    .spacing(4);
    for p in &app.playlists {
        let sub = match text(p, "subtitle") {
            "" => "Playlist",
            s => s,
        };
        let content = row![
            artwork(app, text(p, "thumbnail"), 40.0, l.radius(), "playlist"),
            column![
                label(text(p, "title")).size(fs::SM).color(l.p.ink).fill(),
                label(sub).size(fs::XS).color(l.ink_muted()).fill(),
            ]
            .spacing(2)
            .width(Fill)
        ]
        .spacing(8)
        .align_y(Center);
        nav = nav.push(row_btn(
            l,
            container(content).padding([0, 8]),
            48.0,
            None,
            None,
            Message::Nav(Page::Playlist, json!({ "id": text(p, "id"), "title": text(p, "title") })),
        ));
    }
    let col = column![header, vscroll(l, "nav", nav)].spacing(8);
    row![
        container(col).padding(pad(8.0, 10.0, 8.0, 10.0)).width(size::SIDEBAR_W - 1.0).height(Fill),
        vline(l.line_soft(), Fill)
    ]
    .into()
}

pub fn panel(app: &App) -> El<'_> {
    let l = &app.look;
    let tab = |title: &'static str, on: bool, lyrics: bool| -> El<'_> {
        let (t, accent) = (l.t.clone(), l.accent);
        let word = if on {
            label(title).font(theme::display()).size(theme::head(28.0))
        } else {
            label(title).size(fs::MD)
        };
        button(container(word).height(Fill).align_y(Center))
            .height(44)
            .on_press(if on { Message::Noop } else { Message::Panel(lyrics) })
            .style(move |_, st| looks::Style {
                text_color: match (on, st) {
                    (true, _) => t.p.ink,
                    (_, looks::Status::Active) => t.ink_muted(),
                    _ => accent,
                },
                ..looks::Style::default()
            })
            .into()
    };
    let (queue_tab, lyrics_tab) =
        (tab("Queue", !app.panel_lyrics, false), tab("Lyrics", app.panel_lyrics, true));
    let both =
        if app.panel_lyrics { row![lyrics_tab, queue_tab] } else { row![queue_tab, lyrics_tab] };
    let head = container(
        row![
            both.spacing(18).align_y(Center),
            space::horizontal(),
            ib("chevron-right").on(l, Some(Message::TogglePanel))
        ]
        .align_y(Center),
    )
    .padding(pad(4.0, 8.0, 0.0, 16.0))
    .height(48)
    .align_y(Center);
    row![
        vline(l.line_soft(), Fill),
        container(column![
            head,
            if app.panel_lyrics {
                super::lyrics::view(app, super::verse::Sing::Panel)
            } else {
                queue(app)
            }
        ])
        .width(size::PANEL_W - 1.0)
        .height(Fill)
    ]
    .into()
}

fn queue_row<'a>(app: &App, item: &serde_json::Value, index: usize, movable: bool) -> El<'a> {
    let l = &app.look;
    let t = Track(item);
    let time = label(t.duration())
        .font(theme::mono())
        .size(fs::XS)
        .color(l.ink_faint())
        .width(36)
        .align_right();
    let held = app.drag.as_ref().is_some_and(|d| d.from == index);
    let away = index.saturating_sub(app.pb.current_index);
    let song = reachable(app, item, side::song(app, &t, away, time.into()));
    let base = container(song).padding(pad(0.0, 28.0, 0.0, 0.0));
    let base = row_btn(
        l,
        base,
        // The line of Metro runs on from row to row.
        if face::now() == Face::Metro { 60.0 } else { 56.0 },
        held.then(|| l.tint10()),
        None,
        Message::Call("play_index", json!({ "index": index })),
    );
    let close = ib("close")
        .size(fs::SM)
        .dia(28.0)
        .tip("Remove from queue")
        .on(l, Some(Message::Unqueue(index)));
    let mut tools =
        row![container(close).center_x(36).style(plate_bare(l.p.paper_lift, l.inner()))]
            .align_y(Center);
    if !movable {
        tools = tools.push(space().width(28));
    }
    if movable {
        let line = || container(space()).width(14).height(2).style(plate_bare(l.ink_muted(), 1.0));
        let grip = container(column![line(), line(), line()].spacing(3)).center_x(28).center_y(56);
        tools = tools.push(
            mouse_area(grip)
                .on_press(Message::Grab(index))
                .interaction(iced::mouse::Interaction::Grab),
        );
    }
    let remove = container(tools).width(Fill).height(56).align_x(iced::Right).align_y(Center);
    let menu = MenuFor::Track { song: item.clone(), source: String::new(), remove: None };
    mouse_area(reveal(base, remove).from(14.0, 0.0)).on_right_press(Message::OpenMenu(menu)).into()
}

pub fn queue(app: &App) -> El<'_> {
    let l = &app.look;
    let pb = &app.pb;
    let q = app.queue_query.trim().to_lowercase();
    let search = row![
        icon("search", fs::SM).color(l.ink_muted()),
        field(
            l,
            "queue-search",
            "Search queue",
            &app.queue_query,
            fs::SM,
            Message::QueueQuery,
            Message::Noop
        )
    ]
    .spacing(8)
    .align_y(Center);
    let search = typed(l, boxed(l, search.into()).width(Fill));
    let search = container(search).padding(pad(12.0, 12.0, 4.0, 12.0));
    let head = |s: &str| side::part(l, s);

    let mut col = column![search];
    if q.is_empty() {
        if let Some(now) = &pb.now {
            let t = Track(now);
            let content = row![
                artwork(app, &t.thumbnail(), 48.0, l.radius(), "music"),
                column![
                    label(t.title()).size(fs::MD).color(l.accent).fill(),
                    label(t.artists()).size(fs::SM).color(l.ink_muted()).fill()
                ]
                .width(Fill),
                label(t.duration()).font(theme::mono()).size(fs::XS).color(l.ink_faint())
            ]
            .spacing(8)
            .align_y(Center);
            col = col.push(head("Now playing"));
            col = col.push(if face::now() != Face::Lithic {
                side::now(app, &t)
            } else {
                container(
                    mouse_area(
                        container(content)
                            .padding(pad(0.0, 8.0, 0.0, 12.0))
                            .height(56)
                            .align_y(Center)
                            .style(plate_bare(l.tint10(), l.radius())),
                    )
                    .on_right_press(Message::NowMenu),
                )
                .padding([0, 8])
                .into()
            });
            col = col.push(container(head("Up next")).padding(pad(8.0, 0.0, 0.0, 0.0)));
        }
    }
    let hit = |v: &serde_json::Value| {
        let t = Track(v);
        t.title().to_lowercase().contains(&q) || t.artists().to_lowercase().contains(&q)
    };
    let rows: Vec<_> = pb
        .queue_items
        .iter()
        .enumerate()
        .filter(
            |(i, v)| if q.is_empty() { *i > pb.current_index || pb.now.is_none() } else { hit(v) },
        )
        .collect();
    if !q.is_empty() {
        col = col.push(head(&format!("{} matches", rows.len())));
    }
    if rows.is_empty() {
        let msg =
            if pb.queue_items.is_empty() { "The queue is empty." } else { "Nothing up next." };
        let msg = if q.is_empty() { msg } else { "Nothing in the queue matches." };
        col = col.push(
            container(label(msg).size(fs::SM).color(l.ink_muted())).padding([8, 12]).height(Fill),
        );
    } else {
        // Only build the rows near the visible part. A radio queue can have hundreds.
        const H: f32 = crate::app::QUEUE_ROW;
        let shown = super::tracks::window(rows.len(), H, app.queue_scroll, app.size.height);
        let mut list = column![space().height(shown.start as f32 * H)];
        for (i, v) in &rows[shown.clone()] {
            let r = queue_row(app, v, *i, q.is_empty());
            let target = app.drag.as_ref().filter(|d| d.to == *i && d.from != *i);
            let r = match target {
                // Moving down it lands after this row, moving up before it.
                Some(d) => {
                    let bar = container(space()).width(Fill).height(2).style(bg(l.accent));
                    let at = if d.to > d.from { iced::Bottom } else { iced::Top };
                    over(r, container(bar).width(Fill).height(H - 2.0).align_y(at))
                }
                None => r,
            };
            let r = match side::between(l) {
                Some(line) => stack![container(r)].push_under(line).into(),
                None => r,
            };
            list = list.push(container(r).height(H));
        }
        let list = list.push(space().height((rows.len() - shown.end) as f32 * H));
        let list =
            vscroll(l, "queue", list).on_scroll(|v| Message::QueueScrolled(v.absolute_offset().y));
        col = col.push(container(list).padding([0, 12]).height(Fill));
    }
    let on = |v: &serde_json::Value, k: &str| {
        v.get(k).and_then(serde_json::Value::as_bool).unwrap_or(false)
    };
    let queued = pb
        .queue_items
        .iter()
        .skip(pb.current_index + 1)
        .any(|v| on(v, "queued") || on(v, "queued_end"));
    let stop = wide_btn(
        l,
        None,
        if pb.stop_after_current { "Stopping after this track" } else { "Stop after current" },
        pb.stop_after_current,
        Message::Call("set_stop_after_current", json!({ "enabled": !pb.stop_after_current })),
    );
    let mut foot = row![stop].spacing(8);
    if queued {
        foot = foot.push(btn(l, None, "Clear", false, Message::ClearQueue));
    }
    col.push(
        container(column![hline(l.line_soft()), foot].spacing(12))
            .padding(pad(8.0, 12.0, 12.0, 12.0)),
    )
    .into()
}

const SIDE: f32 = 320.0;

fn player_bar(app: &App) -> El<'_> {
    let l = &app.look;
    let pb = &app.pb;
    let Some(now) = &pb.now else { return space().into() };
    let t = Track(now);
    let id = t.id();

    let (side, width) = bar_zones(app.size.width);
    let name = label(t.title()).size(fs::MD).color(l.p.ink).fill();
    let fits = t.title().chars().count() as f32 * fs::MD * 0.52 < side - 190.0;
    let name: El = if fits { name.into() } else { tipped_above(l, name, t.title()) };
    let mut title = row![name].spacing(6).align_y(Center);
    let autoplay = pb
        .queue_items
        .get(pb.current_index)
        .and_then(|i| i.get("autoplay"))
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    if autoplay {
        title = title.push(icon("infinity", fs::SM).color(l.ink_muted()));
    }
    let mut artists = row![].spacing(4).align_y(Center);
    let glyph = crate::ids::source_glyph(&id);
    if !glyph.is_empty() {
        artists = artists.push(icon(glyph, 14.0).color(l.ink_muted()));
    }
    artists = artists.push(label(t.artists()).size(fs::SM).color(l.ink_muted()).fill());
    let song = row![
        artwork(app, &t.thumbnail(), 52.0, l.radius(), "music"),
        arrive(&id, (0.0, 8.0), Some(l.p.paper), column![title, artists].spacing(3).width(Fill))
    ]
    .spacing(12)
    .align_y(Center);
    let song = mouse_area(song).on_right_press(Message::NowMenu);
    let mut left = row![song].spacing(12).align_y(Center).width(side);
    if crate::ids::provider_of(&id) == "youtube" && app.size.width >= 460.0 {
        left = left
            .push(like_btn(&id, pb.rating == "like").size(fs::MD).on(l, Some(Message::ToggleLike)));
    }
    let slim = app.size.width < 520.0;
    if !slim {
        left = left.push(super::downloads::button(app, &id));
    }
    if app.film.there() && !slim {
        left = left.push(
            ib("film")
                .size(fs::MD)
                .active(app.film.showing())
                .tip(crate::keys::hint("Video", crate::keys::Act::Video))
                .on(l, Some(Message::Film(super::film::F::Toggle))),
        );
    }

    let call = |m: &'static str| Some(Message::Call(m, json!({})));
    let plate = |b: IconBtn, m: &'static str| b.dia(38.0).plated().on(l, call(m));
    let buttons = row![
        ib("shuffle").size(fs::MD).active(pb.shuffle).on(l, call("toggle_shuffle")),
        plate(ib("previous"), "prev_track"),
        ib(if pb.paused { "play" } else { "pause" })
            .dia(38.0)
            .wide(68.0)
            .primary()
            .on(l, call("toggle_pause")),
        plate(ib("next"), "next_track"),
        ib(if pb.repeat == "one" { "repeat-one" } else { "repeat" })
            .size(fs::MD)
            .active(pb.repeat != "off")
            .on(l, Some(Message::CycleRepeat)),
    ]
    .spacing(6)
    .align_y(Center);
    let time = |s: f64| label(fmt_time(s)).font(theme::mono()).size(fs::XS).color(l.ink_faint());
    if app.size.width < 940.0 {
        // Too narrow for three columns: the timeline goes on top, the song and buttons below.
        let sleep = ib("moon")
            .active(app.sleep_left().is_some())
            .tip("Sleep timer")
            .on(l, Some(Message::SleepMenu));
        let mini = row![
            ib(if pb.paused { "play" } else { "pause" })
                .dia(38.0)
                .wide(56.0)
                .primary()
                .on(l, call("toggle_pause")),
            plate(ib("next"), "next_track"),
            if slim { space().into() } else { sleep },
            ib("expand").active(app.stage).on(l, Some(Message::Stage(!app.stage))),
        ]
        .spacing(6)
        .align_y(Center);
        let row_h = size::PLAYER_BAR_H - 1.0 - 24.0;
        let low = if slim {
            row![left.width(Fill), mini]
        } else {
            row![left.width(Fill), plate(ib("previous"), "prev_track"), mini]
        };
        let low = low.spacing(6);
        let line = row![time(pb.shown_position()), timeline(app, 20.0), time(pb.duration)]
            .spacing(8)
            .align_y(Center);
        return column![
            hline(l.line_soft()),
            container(line).padding([0, 16]).height(24).align_y(Center),
            container(low.align_y(Center)).padding([0, 16]).height(row_h).align_y(Center)
        ]
        .into();
    }
    let seek = row![time(pb.shown_position()), timeline(app, 24.0), time(pb.duration)]
        .spacing(8)
        .align_y(Center);
    let centre = column![buttons, seek].spacing(2).align_x(Center).width(width);

    let volume = mouse_area(
        row![
            ib(if pb.volume <= 0.0 { "volume-mute" } else { "volume" })
                .size(fs::MD)
                .on(l, Some(Message::ToggleMute)),
            container(track(l, 100.0, pb.volume, Message::Volume, Message::VolumeDone)).width(96)
        ]
        .spacing(4)
        .align_y(Center),
    )
    .on_scroll(|d| {
        let y = match d {
            iced::mouse::ScrollDelta::Lines { y, .. }
            | iced::mouse::ScrollDelta::Pixels { y, .. } => y,
        };
        Message::VolumeStep(5.0 * y.signum() as f64)
    });
    let right = row![
        container(volume).padding(pad(0.0, 4.0, 0.0, 0.0)),
        sound_button(app),
        ib("mic").active(app.panel_shown() && app.panel_lyrics).on(l, Some(Message::Panel(true))),
        ib("queue")
            .active(app.panel_shown() && !app.panel_lyrics)
            .on(l, Some(Message::Panel(false))),
        sleep_button(app),
        ib("expand").active(app.stage).on(l, Some(Message::Stage(!app.stage))),
    ]
    .spacing(4)
    .align_y(Center);
    let right = container(right).width(side).align_x(iced::Right);

    let sides = container(row![left, space::horizontal(), right].align_y(Center))
        .padding([0, 24])
        .width(Fill)
        .height(Fill)
        .align_y(Center);
    let body = stack![sides, container(centre).center_x(Fill).center_y(Fill)]
        .width(Fill)
        .height(size::PLAYER_BAR_H - 1.0);
    let body = super::faces::floor(app, Color::TRANSPARENT, 0.0, body);
    column![hline(l.line_soft()), body].into()
}

fn sound_button(app: &App) -> El<'_> {
    use super::sound::Snd;
    let name = app.sound_name();
    let on = name.is_some();
    let tip = crate::keys::hint(
        &name.map_or("Sound".into(), |n| format!("Sound: {n}")),
        crate::keys::Act::Sound,
    );
    let b = ib("sound").active(on).on(&app.look, Some(Message::Sound(Snd::Open)));
    tipped(&app.look, mouse_area(b).on_right_press(Message::Sound(Snd::Menu)), tip)
}

fn sleep_button(app: &App) -> El<'_> {
    let l = &app.look;
    let left = app.sleep_left();
    let on = left.is_some() || app.pb.stop_after_current;
    let moon = ib("moon").active(on).tip("Sleep timer").on(l, Some(Message::SleepMenu));
    match left {
        Some(m) => {
            let m = label(format!("{m} min")).font(theme::mono()).size(fs::XS).color(l.accent);
            row![moon, m].spacing(2).align_y(Center).into()
        }
        None => moon,
    }
}

/// Keeps the middle part centred. The song name and the buttons share what is left.
fn bar_zones(w: f32) -> (f32, f32) {
    let middle = (w * 0.42).clamp(300.0, 760.0);
    let side = ((w - middle) / 2.0 - 40.0).max(SIDE);
    (side, (w - 2.0 * (side + 40.0)).max(120.0))
}

pub fn vscroll<'a>(
    l: &Look,
    id: &'static str,
    content: impl Into<El<'a>>,
) -> scrollable::Scrollable<'a, Message> {
    let mut content = content.into();
    if id == "page" && face::now() == Face::Desktop {
        // The page fills its window up to the edge, only what is on it keeps away from there.
        content = container(content).padding(pad(16.0, 12.0, 16.0, 0.0)).into();
        return scroll_bare(l, id, content).spacing(0);
    }
    scroll_bare(l, id, content)
}
pub fn scroll_bare<'a>(
    l: &Look,
    id: &'static str,
    content: impl Into<El<'a>>,
) -> scrollable::Scrollable<'a, Message> {
    scrollable(content)
        .id(id)
        .width(Fill)
        .height(Fill)
        .direction(scrollable::Direction::Vertical({
            let (wide, _) = scroller();
            let bar = scrollable::Scrollbar::new().width(wide).scroller_width(wide);
            // An old one is always there, so nothing may lie under it.
            if face::now() == Face::Desktop {
                bar.spacing(10)
            } else {
                bar
            }
        }))
        .style(bar_style(l))
}

pub fn hscroll<'a>(l: &Look, content: impl Into<El<'a>>) -> El<'a> {
    crate::widgets::near(
        scrollable(content)
            .width(Fill)
            .direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::hidden()))
            .style(bar_style(l)),
    )
    .into()
}

/// How wide the scroll bar is, and how round.
fn scroller() -> (f32, f32) {
    match face::now() {
        Face::Lithic => (5.0, 0.0),
        Face::Minimal => (1.0, 0.0),
        Face::Material => (8.0, 4.0),
        Face::Glass => (6.0, 3.0),
        Face::Magazine => (3.0, 0.0),
        Face::Arcade => (10.0, 0.0),
        Face::Comic => (9.0, 0.0),
        Face::Ink => (4.0, 2.0),
        Face::Metro => (7.0, 3.5),
        Face::Cosmos => (2.0, 1.0),
        Face::Scrapbook => (4.0, 2.0),
        Face::Deco => (3.0, 0.0),
        Face::Cinema => (5.0, 1.5),
        Face::Summit => (5.0, 2.5),
        Face::Piano => (5.0, 2.5),
        Face::Departures => (6.0, 3.0),
        Face::Pool => (7.0, 3.5),
        Face::Gallery => (6.0, 3.0),
        Face::Mercury => (6.0, 3.0),
        Face::Dither => (6.0, 0.0),
        Face::Blueprint => (7.0, 0.0),
        Face::Cards => (4.0, 2.0),
        Face::Prix => (6.0, 0.0),
        Face::Chrono => (3.5, 1.0),
        Face::Desktop => (15.0, face::RAISED),
    }
}

fn bar_style(l: &Look) -> impl Fn(&iced::Theme, scrollable::Status) -> scrollable::Style {
    let quiet = l.t.line_strong();
    let (hot, ink) = (l.accent, l.p.ink);
    let grey = super::faces::desktop::grey(l);
    let track = if theme::luma(l.p.paper) < 0.3 {
        mix(grey, l.p.paper, 0.45)
    } else {
        mix(grey, Color::WHITE, 0.35)
    };
    let held = |st: &scrollable::Status| match st {
        scrollable::Status::Hovered {
            is_vertical_scrollbar_hovered: v,
            is_horizontal_scrollbar_hovered: h,
            ..
        } => *v || *h,
        scrollable::Status::Dragged { .. } => true,
        scrollable::Status::Active { .. } => false,
    };
    move |theme, st| {
        let face = face::now();
        let old = face == Face::Desktop;
        let shown = old || !matches!(st, scrollable::Status::Active { .. });
        let color = match face {
            Face::Metro | Face::Cosmos | Face::Arcade | Face::Deco => hot,
            Face::Comic | Face::Minimal | Face::Magazine => ink,
            Face::Desktop => grey,
            _ if held(&st) => hot,
            _ => quiet,
        };
        // Only the comic has a line around everything. On a drawing it is nothing but a line.
        let plan = face == Face::Blueprint && shown;
        let line = if face == Face::Comic && shown { 2.0 } else { f32::from(old || plan) };
        let color = if plan && !held(&st) { alpha(ink, 0.16) } else { color };
        let color = if face == Face::Comic && held(&st) { hot } else { color };
        let rail = scrollable::Rail {
            background: old.then(|| track.into()),
            border: Border::default(),
            scroller: scrollable::Scroller {
                background: if shown { color } else { Color::TRANSPARENT }.into(),
                border: border(if plan { alpha(ink, 0.8) } else { ink }, line, scroller().1),
            },
        };
        scrollable::Style {
            container: container::Style::default(),
            vertical_rail: rail,
            horizontal_rail: rail,
            gap: None,
            ..scrollable::default(theme, st)
        }
    }
}
