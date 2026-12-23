//! The window: title bar, navigation, page area, queue panel, player bar, toast.

use super::kit::*;
use super::{home, lab, search};
use crate::app::{text, App, Dialog, MenuFor, Message, Page};
use crate::playback::{fmt_time, ToastKind, Track};
use crate::theme::{self, alpha, fs, size, Theme};
use crate::widgets::{icon, label};
use iced::widget::{
    button, center, column, container, hover, image, mouse_area, row, scrollable, space, stack,
};
use iced::{Background, Border, Center, Color, Fill, Shadow};
use serde_json::json;

pub const KANA: iced::Font = iced::Font::with_name("Noto Sans CJK JP");

pub fn view(app: &App) -> El<'_> {
    if app.focus {
        let front = crate::widgets::wheel(app.prefs.scroll_factor(), super::stage::focus(app));
        return layered(app, front.into());
    }
    let l = &app.look;
    let nav = if app.sidebar_open { sidebar(app) } else { compact_nav(app) };
    let mut middle = row![nav, page_area(app)];
    if app.panel_shown() {
        middle = middle.push(panel(app));
    }
    let middle = crate::widgets::wheel(app.prefs.scroll_factor(), middle.height(Fill));
    let mut frame = column![title_bar(app), middle];
    if app.pb.now.is_some() {
        frame = frame.push(player_bar(app));
    }
    layered(app, container(frame).width(Fill).height(Fill).style(bg(l.p.paper)).into())
}

/// Menus, dialogs and notices over the window's content.
fn layered<'a>(app: &'a App, frame: El<'a>) -> El<'a> {
    let l = &app.look;
    let toast: El = match &app.toast {
        Some((msg, kind)) => toast(l, msg, *kind),
        None => space().into(),
    };
    crate::widgets::press(
        app.pressed.clone(),
        stack![frame, super::overlay::view(app), ghost(app), toast],
    )
    .into()
}

/// The queue row under the pointer while it is dragged.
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

fn toast<'a>(l: &Look, msg: &str, kind: ToastKind) -> El<'a> {
    let (name, c) = match kind {
        ToastKind::Error => ("alert", l.p.alert),
        ToastKind::Success => ("check-circle", l.p.sun),
        ToastKind::Info => ("info", l.ink_muted()),
    };
    let pill = container(
        row![icon(name, fs::MD).color(c), label(msg).size(fs::MD).color(l.p.ink)]
            .spacing(8)
            .align_y(Center),
    )
    .padding([10, 16])
    .style(plate(l.p.paper_lift, l.line_strong(), l.radius()));
    container(pill)
        .width(Fill)
        .height(Fill)
        .align_x(Center)
        .align_y(iced::Bottom)
        .padding(pad(0.0, 0.0, 96.0, 0.0))
        .into()
}

/// The room picture, with the page over it.
fn page_area(app: &App) -> El<'_> {
    let strip = app.lab_on() && app.page() != Page::Home;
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
        let side = if app.sidebar_open { size::SIDEBAR_W } else { 56.0 };
        let (w, taken) = (app.size.width - side, if strip { lab_h + 20.0 } else { 0.0 });
        let mut c = column![];
        if strip {
            c = c.push(container(lab::view(app, lab_h)).padding(pad(8.0, 32.0, 12.0, 32.0)));
        }
        c.push(super::stage::now_playing(app, w, area_h - taken))
    } else if strip {
        let page = container(page).padding(pad(12.0, 32.0, 32.0, 32.0)).width(Fill).height(Fill);
        column![container(lab::view(app, lab_h)).padding(pad(8.0, 32.0, 0.0, 32.0)), page]
    } else {
        column![container(page).padding(pad(24.0, 32.0, 32.0, 32.0)).width(Fill).height(Fill)]
    };
    let body = body.width(Fill).height(Fill);
    let k = app.veil();
    let room = |o: f32| -> El<'_> {
        match &app.room {
            Some(h) => image(h.clone())
                .width(Fill)
                .height(Fill)
                .content_fit(iced::ContentFit::Fill)
                .opacity(o)
                .into(),
            None => container(space())
                .width(Fill)
                .height(Fill)
                .style(bg(alpha(app.look.p.paper, o)))
                .into(),
        }
    };
    // A new page fades in: its own background, laid over it, fades away.
    let veil = if k > 0.0 { room(k) } else { space().into() };
    stack![room(1.0), body, veil].width(Fill).height(Fill).into()
}

fn title_bar(app: &App) -> El<'_> {
    let l = &app.look;
    let sep = || vline(l.line(), 16);
    let mut r = row![
        ib("sidebar").active(app.sidebar_open).on(l, Some(Message::ToggleSidebar)),
        sep(),
        ib("arrow-left").on(l, (app.stack.len() > 1).then_some(Message::Back)),
        space::horizontal(),
        providers(app),
    ]
    .spacing(4)
    .align_y(Center);
    if app.page() != Page::Home {
        r = r.push(typed(
            l,
            container(
                row![
                    icon("search", fs::SM).color(l.ink_muted()),
                    field(
                        l,
                        "bar-search",
                        "Search\u{2026}",
                        &app.home.query,
                        fs::SM,
                        Message::HeroQuery,
                        Message::HeroSubmit
                    )
                ]
                .spacing(8)
                .align_y(Center),
            )
            .padding([0, 10])
            .width(280)
            .height(32)
            .align_y(Center)
            .style(plate(l.p.paper_lift, l.line(), l.radius())),
        ));
    }
    let avatar = text(&app.pb.auth, "avatar");
    let account: El = if avatar.is_empty() {
        ib("account").on(l, Some(Message::AccountMenu))
    } else {
        mouse_area(container(artwork(app, avatar, 24.0, 12.0, "account")).center(32))
            .on_press(Message::AccountMenu)
            .into()
    };
    let discord = text(&app.pb.settings, "discord_rpc") == "true";
    r = r
        .push(account)
        .push(sep())
        .push(
            ib("group")
                .active(super::together::in_room(&app.pb.lt))
                .tip("Listen Together")
                .on(l, Some(Message::Together(super::together::T::Open))),
        )
        .push(ib("discord").active(discord).tip("Discord status").on(
            l,
            Some(Message::Call(
                "set_setting",
                json!({ "key": "discord_rpc", "value": if discord { "false" } else { "true" } }),
            )),
        ))
        .push(sep())
        .push(
            ib("panel")
                .active(app.panel_shown())
                .tip("Side panel")
                .on(l, Some(Message::TogglePanel)),
        )
        .push(
            ib("dashboard")
                .active(app.lab_on())
                .tip("Audio Lab \u{b7} A")
                .on(l, Some(Message::ToggleLab)),
        )
        .push(
            ib("sound").tip("Sound \u{b7} X").on(l, Some(Message::Sound(super::sound::Snd::Open))),
        )
        .push(
            ib("minimize")
                .tip("Mini player \u{b7} I")
                .on(l, Some(Message::Mini(super::mini::M::Toggle))),
        );
    column![
        container(r).padding([0, 8]).width(Fill).height(size::TITLE_BAR_H - 1.0).align_y(Center),
        hline(l.line())
    ]
    .into()
}

fn providers(app: &App) -> El<'_> {
    let l = &app.look;
    let cells = [
        ("youtube", "youtube-music"),
        ("spotify", "spotify"),
        ("soundcloud", "soundcloud"),
        ("tidal", "tidal"),
    ]
    .map(|(id, glyph)| {
        let on = app.pb.provider == id;
        let (t, brand) = (l.t.clone(), theme::provider_color(id));
        button(center(icon(glyph, fs::LG)))
            .padding(0)
            .width(28)
            .height(26)
            .on_press(Message::SetProvider(id))
            .style(move |_, st| button::Style {
                background: if on {
                    Some(alpha(brand, 0.22))
                } else {
                    (st != button::Status::Active).then(|| t.tint5())
                }
                .map(Background::Color),
                text_color: if on { brand } else { t.ink_muted() },
                border: border(
                    if on { alpha(brand, 0.55) } else { Color::TRANSPARENT },
                    1.0,
                    t.radius() - 2.0,
                ),
                shadow: Shadow::default(),
                snap: true,
            })
            .into()
    });
    container(row(cells).spacing(3))
        .padding(3)
        .height(32)
        .style(plate(l.p.paper_lift, l.line(), l.radius()))
        .into()
}

// --- navigation ---------------------------------------------------------------------------------

fn compact_nav(app: &App) -> El<'_> {
    let l = &app.look;
    let go = |name: &'static str, page: Page, params: serde_json::Value| {
        let msg = if app.page() == page { Message::Noop } else { Message::Nav(page, params) };
        ib(name).active(app.page() == page).on(l, Some(msg))
    };
    let col = column![
        ib("sidebar").dia(36.0).on(l, Some(Message::ToggleSidebar)),
        container(hline(l.line_soft())).padding([8, 0]),
        go("home", Page::Home, json!({})),
        go("search", Page::Search, json!({})),
        go("radio", Page::Radio, json!({})),
        go("library", Page::Library, json!({ "tab": "songs" })),
        go("download", Page::Downloads, json!({})),
        space::vertical(),
        go("settings", Page::Settings, json!({})),
    ]
    .spacing(8)
    .align_x(Center)
    .width(Fill);
    let line = container(vline(l.line(), Fill)).width(Fill).align_x(iced::Right);
    container(stack![container(col).padding(12).width(Fill).height(Fill), line])
        .width(56)
        .height(Fill)
        .style(bg(l.p.paper))
        .into()
}

fn section_label<'a>(l: &Look, s: &str) -> El<'a> {
    container(eyebrow(s, l.ink_faint())).padding(pad(16.0, 12.0, 4.0, 12.0)).into()
}

fn nav_row<'a>(app: &App, name: &'static str, title: &str, kana: &str, page: Page) -> El<'a> {
    let l = &app.look;
    let on = app.page() == page;
    let kana_color = if on { alpha(l.accent, 0.9) } else { alpha(l.ink_faint(), 0.68 * 0.6) };
    let mut r = row![].spacing(12).align_y(Center).width(Fill);
    r = r.push(icon(name, fs::LG).color(if on { l.accent } else { l.ink_muted() }));
    r = r.push(label(title).size(fs::MD).color(if on { l.p.ink } else { l.ink_muted() }).fill());
    let busy = if page == Page::Downloads { app.downloads.busy() } else { 0 };
    if busy > 0 {
        let n = label(busy.to_string()).font(theme::MONO).size(fs::MICRO).color(l.p.ink_on_bone);
        r = r.push(container(n).padding([1, 6]).style(plate_bare(l.p.bone, 8.0)));
    }
    if l.decor_rich {
        r = r.push(label(kana).font(KANA).size(fs::SM).color(kana_color));
    }
    let msg = if on { Message::Noop } else { Message::Nav(page, json!({})) };
    let base = row_btn(
        l,
        container(r).padding([0, 12]),
        40.0,
        on.then(|| Theme::accent_soft(l.accent)),
        on.then(|| l.line_soft()),
        msg,
    );
    if !on {
        return base;
    }
    let a = l.accent;
    let bar =
        container(space()).width(3).height(24).style(move |_| fill_style(a, border(a, 0.0, 1.5)));
    over(base, container(bar).height(40).align_y(Center))
}

/// SubRow: the Library's tabs, shown while it is open.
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
    let tile = container(label("力").font(KANA).size(fs::XL).color(l.p.ink))
        .center(40)
        .style(plate(l.p.paper_lift, l.line_soft(), l.radius()));
    let brand = column![
        label("DUSKYTUNES").size(fs::MD).tracking(2.0).color(l.p.ink),
        eyebrow("DUSKY // MUSIC", l.ink_faint()),
    ]
    .spacing(1)
    .width(Fill);
    let header = container(
        row![tile, brand, ib("rail-collapse").outlined().on(l, Some(Message::ToggleSidebar))]
            .spacing(8)
            .align_y(Center),
    )
    .padding(pad(0.0, 4.0, 0.0, 8.0))
    .height(48)
    .align_y(Center)
    .style(plate(Color::TRANSPARENT, l.line_soft(), l.radius()));

    let mut nav = column![
        section_label(l, "DISCOVER"),
        nav_row(app, "home", "Home", "聴", Page::Home),
        nav_row(app, "search", "Search", "探", Page::Search),
        nav_row(app, "radio", "Radio", "波", Page::Radio),
        section_label(l, "COLLECTION"),
        nav_row(app, "library", "Library", "蔵", Page::Library),
        library_tabs(app),
        nav_row(app, "download", "Downloads", "保", Page::Downloads),
        section_label(l, "SYSTEM"),
        nav_row(app, "settings", "Settings", "設", Page::Settings),
        section_label(l, "PLAYLISTS"),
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
                label(sub)
                    .font(theme::MONO)
                    .size(fs::MICRO)
                    .tracking(1.4)
                    .color(l.ink_muted())
                    .fill(),
            ]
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
    let live = app.playing();
    let dot_c = if live { l.accent } else { l.ink_faint() };
    let footer = row![
        eyebrow("DUSKY // MUSIC", l.ink_faint()),
        hline(l.line_soft()),
        container(space())
            .width(8)
            .height(8)
            .style(move |_| fill_style(dot_c, border(dot_c, 0.0, 4.0))),
        eyebrow("LIVE", if live { l.p.ink_dim } else { l.ink_faint() }),
    ]
    .spacing(8)
    .align_y(Center);
    let header = container(header).padding(pad(0.0, 0.0, 8.0, 0.0));
    let col =
        column![header, vscroll(l, "nav", nav), container(footer).padding(pad(4.0, 0.0, 0.0, 0.0))]
            .spacing(4);
    let marks: El = if l.decor_rich { super::reg::marks(0.7) } else { space().into() };
    let line = container(vline(l.line(), Fill)).width(Fill).align_x(iced::Right);
    container(stack![marks, container(col).padding(8).width(Fill).height(Fill), line])
        .width(size::SIDEBAR_W)
        .height(Fill)
        .style(bg(alpha(l.p.paper, 0.9)))
        .into()
}

// --- queue panel --------------------------------------------------------------------------------

fn panel(app: &App) -> El<'_> {
    let l = &app.look;
    let seg = |name: &'static str, title: &'static str, on: bool, msg: Message| -> El<'_> {
        let t = l.t.clone();
        button(
            center(row![icon(name, fs::SM), label(title).size(fs::SM)].spacing(6).align_y(Center))
                .height(Fill),
        )
        .padding(0)
        .width(Fill)
        .height(26)
        .on_press(msg)
        .style(move |_, _| button::Style {
            background: on.then(|| t.p.bone.into()),
            text_color: if on { t.p.ink_on_bone } else { t.ink_muted() },
            border: border(Color::TRANSPARENT, 0.0, t.radius() - 2.0),
            shadow: Shadow::default(),
            snap: true,
        })
        .into()
    };
    let tabs = container(row![
        seg(
            "queue",
            "Queue",
            !app.panel_lyrics,
            if app.panel_lyrics { Message::Panel(false) } else { Message::Noop }
        ),
        seg(
            "mic",
            "Lyrics",
            app.panel_lyrics,
            if app.panel_lyrics { Message::Noop } else { Message::Panel(true) }
        ),
    ])
    .padding(3)
    .height(32)
    .width(Fill)
    .style(plate(l.p.paper_lift, l.line(), l.radius()));
    let head = container(
        row![tabs, ib("chevron-right").on(l, Some(Message::TogglePanel))]
            .spacing(8)
            .align_y(Center),
    )
    .padding([0, 8])
    .height(43)
    .align_y(Center);
    row![
        vline(l.line(), Fill),
        container(column![
            head,
            hline(l.line()),
            if app.panel_lyrics {
                super::lyrics::view(
                    app,
                    super::lyrics::panel_height(app),
                    super::lyrics::Sing::Panel,
                )
            } else {
                queue(app)
            }
        ])
        .width(size::PANEL_W - 1.0)
        .height(Fill)
        .style(bg(alpha(l.p.paper, 0.9)))
    ]
    .into()
}

fn queue_row<'a>(app: &App, item: &serde_json::Value, index: usize, movable: bool) -> El<'a> {
    let l = &app.look;
    let t = Track(item);
    let mut title =
        row![label(t.title()).size(fs::MD).color(l.p.ink).fill()].spacing(4).align_y(Center);
    if t.explicit() {
        title = title.push(explicit(l));
    }
    let info = |tail: El<'a>| {
        row![
            artwork(app, &t.thumbnail(), 48.0, l.radius(), "music"),
            column![title, label(t.artists()).size(fs::SM).color(l.ink_muted()).fill()].width(Fill),
            tail
        ]
        .spacing(8)
        .align_y(Center)
    };
    let time = label(t.duration())
        .font(theme::MONO)
        .size(fs::XS)
        .color(l.ink_faint())
        .width(36)
        .align_right();
    let held = app.drag.as_ref().is_some_and(|d| d.from == index);
    let base = container(info(time.into())).padding(pad(0.0, 28.0, 0.0, 0.0));
    let base = row_btn(
        l,
        base,
        56.0,
        held.then(|| l.tint10()),
        None,
        Message::Call("play_index", json!({ "index": index })),
    );
    // It stands in for the length, which would show through.
    let close = ib("close")
        .size(fs::SM)
        .dia(28.0)
        .tip("Remove from queue")
        .on(l, Some(Message::Call("remove_from_queue", json!({ "index": index }))));
    let mut tools =
        row![container(close).center_x(36).style(plate_bare(l.p.paper_lift, l.radius()))]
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
    mouse_area(hover(base, remove)).on_right_press(Message::OpenMenu(menu)).into()
}

fn queue(app: &App) -> El<'_> {
    let l = &app.look;
    let pb = &app.pb;
    let q = app.queue_query.trim().to_lowercase();
    let search = container(typed(
        l,
        container(
            row![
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
            .align_y(Center),
        )
        .padding([0, 8])
        .height(size::CTL_H)
        .align_y(Center)
        .style(plate(l.tint5(), l.line_soft(), l.radius())),
    ))
    .padding(pad(12.0, 12.0, 4.0, 12.0));
    let head = |s: &str| container(eyebrow(s, l.ink_muted())).padding(pad(4.0, 12.0, 4.0, 12.0));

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
                label(t.duration()).font(theme::MONO).size(fs::XS).color(l.ink_faint())
            ]
            .spacing(8)
            .align_y(Center);
            col = col.push(head("NOW PLAYING"));
            col = col.push(
                container(
                    mouse_area(
                        container(content)
                            .padding(pad(0.0, 8.0, 0.0, 12.0))
                            .height(56)
                            .align_y(Center)
                            .style(plate(l.p.paper_lift, l.line_soft(), l.radius())),
                    )
                    .on_right_press(Message::NowMenu),
                )
                .padding([0, 8]),
            );
            col = col.push(container(head("UP NEXT")).padding(pad(8.0, 0.0, 0.0, 0.0)));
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
        col = col.push(head(&format!("{} MATCHES", rows.len())));
    }
    if rows.is_empty() {
        let msg =
            if pb.queue_items.is_empty() { "The queue is empty." } else { "Nothing up next." };
        let msg = if q.is_empty() { msg } else { "Nothing in the queue matches." };
        col = col.push(
            container(label(msg).size(fs::SM).color(l.ink_muted())).padding([8, 12]).height(Fill),
        );
    } else {
        // Only the rows near the view are built: a radio queue runs to hundreds.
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
        foot = foot.push(btn(l, None, "Clear", false, Message::Call("clear_queued", json!({}))));
    }
    col.push(
        container(column![hline(l.line_soft()), foot].spacing(12))
            .padding(pad(8.0, 12.0, 12.0, 12.0)),
    )
    .into()
}

// --- player bar ---------------------------------------------------------------------------------

const ZONE: f32 = 280.0;

fn player_bar(app: &App) -> El<'_> {
    let l = &app.look;
    let pb = &app.pb;
    let Some(now) = &pb.now else { return space().into() };
    let t = Track(now);
    let id = t.id();

    let mut title =
        row![label(t.title()).size(fs::MD).color(l.p.ink).fill()].spacing(6).align_y(Center);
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
    let mut left = row![
        artwork(app, &t.thumbnail(), 48.0, l.radius(), "music"),
        column![title, artists].spacing(2).width(Fill)
    ]
    .spacing(12)
    .align_y(Center)
    .width(ZONE);
    if crate::ids::provider_of(&id) == "youtube" {
        left = left.push(
            ib("heart").size(fs::MD).active(pb.rating == "like").on(l, Some(Message::ToggleLike)),
        );
    }
    left = left.push(super::downloads::button(app, &id));

    let call = |m: &'static str| Some(Message::Call(m, json!({})));
    let buttons = row![
        ib("shuffle").size(fs::MD).active(pb.shuffle).on(l, call("toggle_shuffle")),
        ib("previous").on(l, call("prev_track")),
        ib(if pb.paused { "play" } else { "pause" })
            .dia(40.0)
            .primary()
            .on(l, call("toggle_pause")),
        ib("next").on(l, call("next_track")),
        ib(if pb.repeat == "one" { "repeat-one" } else { "repeat" })
            .size(fs::MD)
            .active(pb.repeat != "off")
            .on(l, Some(Message::CycleRepeat)),
    ]
    .spacing(4)
    .align_y(Center);
    let time = |s: f64| label(fmt_time(s)).font(theme::MONO).size(fs::XS).color(l.ink_faint());
    let seek = row![
        time(pb.shown_position()),
        track(l, pb.duration, pb.shown_position(), 12.0, Message::Seek, Message::SeekDone),
        time(pb.duration)
    ]
    .spacing(8)
    .align_y(Center);
    let width = (app.size.width - 2.0 * (ZONE + 24.0 + 16.0)).clamp(120.0, 480.0);
    let centre = column![buttons, seek].spacing(4).align_x(Center).width(width);

    let volume = mouse_area(
        row![
            ib(if pb.volume <= 0.0 { "volume-mute" } else { "volume" })
                .size(fs::MD)
                .on(l, Some(Message::ToggleMute)),
            container(track(l, 100.0, pb.volume, 12.0, Message::Volume, Message::VolumeDone))
                .width(96)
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
        ib("sound").tip("Sound \u{b7} X").on(l, Some(Message::Sound(super::sound::Snd::Open))),
        ib("mic").active(app.panel_shown() && app.panel_lyrics).on(l, Some(Message::Panel(true))),
        ib("queue")
            .active(app.panel_shown() && !app.panel_lyrics)
            .on(l, Some(Message::Panel(false))),
        ib("expand").active(app.stage).on(l, Some(Message::Stage(!app.stage))),
    ]
    .spacing(4)
    .align_y(Center);
    let right = container(right).width(ZONE).align_x(iced::Right);

    let sides = container(row![left, space::horizontal(), right].align_y(Center))
        .padding([0, 24])
        .width(Fill)
        .height(Fill)
        .align_y(Center);
    let body = stack![sides, container(centre).center_x(Fill).center_y(Fill)]
        .width(Fill)
        .height(size::PLAYER_BAR_H - 1.0);
    column![hline(l.line()), container(body).style(bg(alpha(l.p.paper, 0.9)))].into()
}

/// A vertical scroll area with the client's thin bar.
pub fn vscroll<'a>(
    l: &Look,
    id: &'static str,
    content: impl Into<El<'a>>,
) -> scrollable::Scrollable<'a, Message> {
    scrollable(content)
        .id(id)
        .width(Fill)
        .height(Fill)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new().width(4).scroller_width(4),
        ))
        .style(bar_style(l))
}

/// A horizontal shelf: scrolled by wheel or drag, no bar.
pub fn hscroll<'a>(l: &Look, content: impl Into<El<'a>>) -> El<'a> {
    crate::widgets::near(
        scrollable(content)
            .width(Fill)
            .direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::hidden()))
            .style(bar_style(l)),
    )
    .into()
}

fn bar_style(l: &Look) -> impl Fn(&iced::Theme, scrollable::Status) -> scrollable::Style {
    let t = l.t.clone();
    move |theme, st| {
        let shown = !matches!(st, scrollable::Status::Active { .. });
        let rail = scrollable::Rail {
            background: None,
            border: Border::default(),
            scroller: scrollable::Scroller {
                background: if shown { t.line_strong() } else { Color::TRANSPARENT }.into(),
                border: border(Color::TRANSPARENT, 0.0, 2.0),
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
