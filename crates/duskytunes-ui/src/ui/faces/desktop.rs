//! Desktop: a computer of the nineties. Every part of a page is a window on the wall, playlists are
//! folders, the song plays in a media player with a green display, and the taskbar holds the rest.

use super::*;
use crate::face::{FIELD, PRESS, RAISED, SUNK, SYSTEM, SYSTEM_BOLD};
use crate::widgets::pane::{pane, Inks, Pane, Sign, BAR, EDGE};
use crate::widgets::thing::{thing, Clock, Pic as What, Thing, Ticker};
use crate::widgets::wave::wave;
use iced::widget::column;
use iced::Border;

/// The things that are drawn, by their number in the book.
const HOME: u8 = 0;
const FIND: u8 = 1;
const FOLDER: u8 = 2;
const RADIO: u8 = 3;
pub const DISC: u8 = 4;
pub const NOTE: u8 = 5;
const COG: u8 = 6;
const PEOPLE: u8 = 7;

/// What a window has around its content, from top to bottom.
const CHROME: f32 = 2.0 * EDGE + BAR;
const MENU: f32 = 34.0;
const STATUS: f32 = 40.0;
const GAP: f32 = 24.0;

// ---- colours ----

/// The windows and keys. Some skins have one colour for everything, so it is kept apart from the
/// fields in them.
pub fn grey(l: &Look) -> Color {
    let (paper, lift) = (l.p.paper, l.p.paper_lift);
    if (theme::luma(paper) - theme::luma(lift)).abs() >= 0.1 {
        lift
    } else {
        mix(lift, l.p.ink, if l.paper_dark() { 0.12 } else { 0.16 })
    }
}
/// The wall is dark enough for white words on it.
pub fn wall(l: &Look) -> Color {
    let c = theme::deep(face::chord(&l.t, l.accent)[1], 4.6);
    if l.paper_dark() {
        mix(c, Color::BLACK, 0.42)
    } else {
        c
    }
}
/// The ground of what is selected, for white words.
pub fn select(l: &Look) -> Color {
    theme::deep(l.accent, 6.5)
}
pub fn bars(l: &Look, awake: bool) -> [Color; 2] {
    if !awake {
        let c = theme::deep(mix(grey(l), l.p.ink, 0.3), 4.6);
        return [c, mix(c, Color::WHITE, 0.16)];
    }
    let c = select(l);
    [c, mix(c, face::chord(&l.t, l.accent)[5], 0.46)]
}
fn things(l: &Look) -> [Color; 8] {
    let c = face::chord(&l.t, l.accent);
    let dark = l.paper_dark();
    let line = if dark { mix(l.p.paper, Color::BLACK, 0.4) } else { l.p.ink };
    [
        line,
        c[2],
        mix(l.p.paper, Color::WHITE, if dark { 0.93 } else { 0.8 }),
        wall(l),
        c[3],
        mix(grey(l), Color::WHITE, if dark { 0.62 } else { 0.4 }),
        mix(c[5], Color::WHITE, 0.45),
        mix(select(l), c[5], 0.3),
    ]
}
/// The ground of the display and what glows on it.
pub fn lamps(l: &Look) -> (Color, Color) {
    let c = face::chord(&l.t, l.accent)[4];
    let c = if theme::luma(c) < 0.55 { mix(c, Color::WHITE, 0.4) } else { c };
    (mix(Color::BLACK, c, 0.09), c)
}

// ---- parts ----

fn bevel(color: Color, width: f32, radius: f32) -> Border {
    Border { color, width, radius: radius.into() }
}
/// A small drawn thing, as tall as a line of words.
pub fn drawn<'a>(l: &Look, n: u8, h: f32) -> El<'a> {
    scene(Pic::Thing, &[n as f32, 0.0, 0.0], &things(l)).size((h * 1.18).round(), h).into()
}
fn inks(l: &Look, awake: bool) -> Inks {
    Inks { face: grey(l), ink: things(l)[0], bar: bars(l, awake) }
}
pub fn window<'a>(
    app: &App,
    (pic, name, awake): (u8, &str, bool),
    body: impl Into<El<'a>>,
    size: (impl Into<Length>, impl Into<Length>),
) -> Pane<'a> {
    let l = &app.look;
    let words = label(name).font(SYSTEM_BOLD).size(17.0).color(Color::WHITE).fill();
    let head = row![drawn(l, pic, 22.0), words].spacing(9).align_y(Center);
    pane(head, body, size, inks(l, awake))
}
/// The white part of a window, a little deeper than the rest.
pub fn field<'a>(l: &Look, content: impl Into<El<'a>>) -> container::Container<'a, Message> {
    let (paper, ink) = (l.p.paper, l.p.ink);
    container(content)
        .padding(4)
        .clip(true)
        .width(Fill)
        .style(move |_| fill_style(paper, bevel(ink, 2.0, FIELD)))
}
/// A key, standing out or pressed in.
fn key<'a>(
    l: &Look,
    pic: impl Into<El<'a>>,
    size: (impl Into<Length>, f32),
    down: bool,
    msg: Message,
) -> El<'a> {
    let (face, ink) = (grey(l), l.p.ink);
    let lit = mix(face, Color::WHITE, if l.paper_dark() { 0.08 } else { 0.4 });
    button(container(pic).center_y(Fill))
        .height(size.1)
        .width(size.0)
        .on_press(msg)
        .style(move |_, st| looks::Style {
            background: Some(if down || st != looks::Status::Active { lit } else { face }.into()),
            text_color: ink,
            border: bevel(ink, 1.0, if down { SUNK } else { RAISED }),
            ..looks::Style::default()
        })
        .into()
}
fn sign_key<'a>(
    l: &Look,
    name: &'static str,
    (w, h): (f32, f32),
    down: bool,
    msg: Message,
) -> El<'a> {
    let pic = icon(name, (h * 0.5).round().min(26.0));
    key(l, container(pic).center_x(Fill), (w, h), down, msg)
}
/// A key with a sign and a word on it.
fn word_key<'a>(l: &Look, name: &'static str, word: &str, down: bool, msg: Message) -> El<'a> {
    let r = row![icon(name, 18.0), label(word).size(16.0)].spacing(9).align_y(Center);
    key(l, container(r).padding([0, 14]), (iced::Shrink, 38.0), down, msg)
}
/// The key that closes a dialog, at the end of its bar.
pub fn cross<'a>(l: &Look, msg: Message) -> El<'a> {
    let (face, ink) = (grey(l), l.p.ink);
    button(container(icon("close", 14.0).color(ink)).center(Fill))
        .width(27)
        .height(24)
        .on_press(msg)
        .style(move |_, _| looks::Style {
            background: Some(face.into()),
            text_color: ink,
            border: bevel(ink, 1.0, RAISED),
            ..looks::Style::default()
        })
        .into()
}
/// The three keys of a small player.
pub fn small_keys<'a>(app: &App, h: f32) -> El<'a> {
    main_keys(app, &top_song(app), ((h * 1.16).round(), (h * 0.84).round()))
}
/// The words under the bar of a window. The first letter of each has a line below it.
fn menu<'a>(l: &Look, all: Vec<(&'static str, Message)>) -> El<'a> {
    let (ink, on) = (l.p.ink, select(l));
    let one = |(word, msg): (&'static str, Message)| -> El<'a> {
        let set = |s: &str| label(s).size(16.0).line_height(1.2);
        let line = container(space()).width(Fill).height(1).style(bg(ink));
        let first = stack![set(&word[..1]), container(line).height(20).align_y(iced::Bottom)];
        button(row![first, set(&word[1..])])
            .padding([4, 8])
            .on_press(msg)
            .style(move |_, st| {
                let hot = st != looks::Status::Active;
                looks::Style {
                    background: Some(if hot { on } else { alpha(on, 0.0) }.into()),
                    text_color: if hot { Color::WHITE } else { ink },
                    ..looks::Style::default()
                }
            })
            .into()
    };
    container(row(all.into_iter().map(one)).spacing(4))
        .padding([0, 3])
        .height(MENU)
        .align_y(Center)
        .into()
}
/// The line at the foot of a window: what is in it, and the key that opens all of it.
fn status<'a>(app: &App, words: String, about: About, way: &Option<Message>) -> El<'a> {
    let l = &app.look;
    let words = label(words).size(15.0).color(l.p.ink).fill();
    let r = row![words].push(way.clone().map(|m| further(l, about, m)));
    container(r.spacing(12).align_y(Center))
        .padding(pad(3.0, 2.0, 0.0, 9.0))
        .height(STATUS)
        .align_y(Center)
        .into()
}
fn objects(n: usize) -> String {
    format!("{n} object{}", if n == 1 { "" } else { "s" })
}
/// The key that makes a window large opens the page with all of it.
fn opens<'a>(p: Pane<'a>, way: &Option<Message>) -> El<'a> {
    let p = p.key(Sign::Low, None);
    match way {
        Some(m) => p.key(Sign::Large, Some(m.clone())).into(),
        None => p.into(),
    }
}
/// The keys of a window that is a whole page.
fn whole<'a>(app: &App, p: Pane<'a>) -> El<'a> {
    let mut p = p.key(Sign::Low, Some(Message::Mini(super::super::mini::M::Toggle)));
    if app.pb.now.is_some() {
        p = p.key(Sign::Large, Some(Message::Theatre(true)));
    }
    p.key(Sign::Cross, Some(shut(app))).into()
}
fn shut(app: &App) -> Message {
    match () {
        () if app.stage => Message::Stage(false),
        () if app.stack.len() > 1 => Message::Back,
        () => go(app, Page::Home),
    }
}
fn wide(app: &App) -> (f32, f32) {
    let w = super::super::home::full_width(app);
    (w, side(w))
}
/// The room between the rail and the taskbar.
fn room(app: &App) -> f32 {
    app.size.height - foot()
}
fn small_words<'a>(s: &str, c: Color) -> El<'a> {
    label(s).size(15.0).color(c).into()
}
/// A thing with its name: something a window holds.
fn named<'a>(app: &'a App, it: &Value, pic: What<'a>, strong: bool) -> Thing<'a> {
    let l = &app.look;
    let font = if strong { SYSTEM_BOLD } else { SYSTEM };
    let name = |c: Color| label(text(it, "title")).font(font).size(16.0).color(c).into();
    let t = thing(pic, [name(l.p.ink), name(Color::WHITE)], things(l), select(l));
    match text(it, "subtitle") {
        "" => t,
        s => t.below(small_words(s, l.p.ink_dim)),
    }
}
fn pressed<'a>(app: &App, it: &Value, t: Thing<'a>) -> El<'a> {
    let pale = !app.pb.within_reach(it);
    let base = mouse_area(crate::widgets::dim::dim(pale, t).veil(app.look.p.paper))
        .on_press(Message::OpenCard(it.clone()))
        .on_right_press(Message::OpenMenu(MenuFor::Card(it.clone())))
        .interaction(iced::mouse::Interaction::Pointer);
    wave(base).into()
}
/// Covers with their names, `n` in a row.
fn covers<'a>(app: &'a App, all: &[Value], (n, cell, d): (usize, f32, f32), gap: f32) -> El<'a> {
    let cells = all.iter().map(|it| {
        let pic = What::Cover(cover(app, it, d, 0.0), d);
        pressed(app, it, named(app, it, pic, false))
    });
    table(cells.collect(), n, cell, 0.0, gap)
}
/// How many things fit beside each other, and how much room each has.
fn fits(w: f32, least: f32, most: usize) -> (usize, f32) {
    let n = ((w / least).floor() as usize).clamp(1, most.max(1));
    (n, (w / n as f32).floor())
}

// ---- the wall ----

pub fn back(app: &App, live: bool) -> El<'_> {
    let inks = [wall(&app.look), Color::WHITE];
    scene(Pic::Wall, &[1.0], &inks).live(live && app.playing()).into()
}

/// A window over everything with nothing in it, as when something is set up.
pub fn empty(app: &App) -> El<'_> {
    let nothing = container(space()).width(Fill).height(Fill);
    window(app, (HOME, "Duskytunes", true), nothing, (Fill, Fill)).into()
}
/// The bar of a window with the new song flies into its key in the taskbar.
pub fn arrives(app: &App, song: &str) -> flourish::Flourish {
    let l = &app.look;
    let [from, to] = bars(l, true);
    let x = if app.size.width >= 700.0 { 130.0 } else { 76.0 };
    let x = x + if app.stack.len() > 1 { 50.0 } else { 0.0 };
    let wide = (app.size.width * 0.24).clamp(90.0, 340.0);
    let key = iced::Rectangle { x, y: 53.0, width: wide, height: 44.0 };
    flourish::lands(song, small(app).title, SYSTEM_BOLD, key, [from, to, Color::WHITE])
}
fn loads(app: &App) -> bool {
    app.downloads.jobs.iter().any(|j| text(j, "status") == "downloading")
}

/// What stands down the left side of the wall.
pub fn rail(app: &App) -> El<'_> {
    let l = &app.look;
    let w = super::rail(app.size.width);
    let all = [
        ("Home", HOME, Page::Home),
        ("Search", FIND, Page::Search),
        ("Library", FOLDER, Page::Library),
        ("Radio", RADIO, Page::Radio),
        ("Downloads", DISC, Page::Downloads),
        ("Settings", COG, Page::Settings),
    ];
    let cell = ((room(app) - 24.0) / (all.len() + 1) as f32).min(106.0);
    let words = cell >= 76.0 && w >= 80.0;
    let h = if words { (cell - 44.0).min(46.0) } else { (cell - 14.0).min(40.0) };
    let size = Size::new((h * 1.18).round(), h);
    let one = |name: &str, n: u8, on: bool, msg: Message| -> El<'_> {
        let word = || -> El<'_> {
            if words {
                label(name).size(15.5).color(Color::WHITE).into()
            } else {
                space().into()
            }
        };
        let t = thing(What::Drawn(n, size), [word(), word()], things(l), select(l));
        let t = t.chosen(on).busy(n == HOME && app.playing() || n == DISC && loads(app));
        let t = container(t).width(w).height(cell);
        let b = button(t).on_press(msg).style(|_, _| looks::Style::default());
        if words {
            b.into()
        } else {
            let mark = Color { a: if on { 1.0 } else { 0.0 }, ..select(l) };
            tipped(l, container(b).style(bg(mark)), name)
        }
    };
    let mut c = column![];
    for (name, n, page) in all {
        let on = here(app, page.clone());
        c = c.push(one(name, n, on, go(app, page)));
    }
    let c = c.push(one("Account", PEOPLE, false, Message::AccountMenu));
    container(c).padding(pad(18.0, 0.0, 0.0, 6.0)).width(w).height(Fill).into()
}

// ---- the taskbar ----

fn dusky<'a>(app: &App, words: bool) -> El<'a> {
    let l = &app.look;
    let c = face::chord(&l.t, l.accent);
    let dot = |c: Color| container(space()).width(10).height(10).style(plate_bare(c, 5.0));
    let mark = row![
        column![dot(c[3]), dot(bars(l, true)[1])].spacing(2),
        column![dot(c[4]), dot(c[2])].spacing(2)
    ];
    let word = words.then(|| label("Dusky").font(SYSTEM_BOLD).size(18.0));
    let r = row![mark.spacing(2)].push(word).spacing(9).align_y(Center);
    let r = container(r).padding([0, 12]);
    key(l, r, (iced::Shrink, 44.0), false, Message::OpenMenu(MenuFor::App))
}
fn track(app: &App, h: f32) -> El<'_> {
    let l = &app.look;
    seek(app, Rail::Groove, h, [select(l), l.p.ink, grey(l)])
}
/// The timeline on pages that all interfaces share.
pub fn line(app: &App, h: f32) -> El<'_> {
    track(app, h.min(36.0))
}
fn split<'a>(l: &Look) -> El<'a> {
    let ink = l.p.ink;
    container(space())
        .width(4)
        .height(40)
        .style(move |_| fill_style(Color::TRANSPARENT, bevel(ink, 1.0, SUNK)))
        .into()
}

pub fn bar(app: &App) -> El<'_> {
    let l = &app.look;
    let w = app.size.width;
    let plays = app.pb.now.is_some();
    let t = small(app);
    let mut r = row![dusky(app, w >= 700.0)].spacing(6).align_y(Center);
    if app.stack.len() > 1 {
        let b = sign_key(l, "arrow-left", (44.0, 44.0), false, Message::Back);
        r = r.push(tipped_above(l, b, crate::keys::hint("Back", crate::keys::Act::Back)));
    }
    r = r.push(split(l));
    if plays {
        let open = app.stage && app.poster;
        let msg = if open { Message::Stage(false) } else { Message::Poster };
        let pic = playing_cover(app, spot::BAR, &t.art, 34.0, 0.0);
        let words = column![
            label(t.title).font(SYSTEM_BOLD).size(16.0).color(l.p.ink).fill(),
            label(t.by).size(14.0).color(l.p.ink_dim).fill()
        ];
        let song = row![pic, rolled(app, words)].spacing(10).align_y(Center);
        let song = container(song).padding(pad(0.0, 10.0, 0.0, 6.0));
        let song = mouse_area(key(l, song, (Fill, 44.0), open, msg));
        let song = song.on_right_press(Message::NowMenu);
        r = r.push(container(song).width(Length::FillPortion(3)).max_width(360));
        let size = (if w < 700.0 { 38.0 } else { 46.0 }, 44.0);
        let on = !app.pb.paused;
        let keys = row![
            sign_key(l, "previous", size, false, call("prev_track")),
            sign_key(l, t.icon, size, on, toggle_play()),
            sign_key(l, "next", size, false, call("next_track")),
        ];
        r = r.push(keys.spacing(3));
        if w >= 900.0 {
            let clock = |s: f64| label(time(s)).size(15.0).color(l.p.ink);
            let line = row![
                clock(app.pb.shown_position()),
                container(track(app, 34.0)).width(Fill),
                clock(app.pb.duration)
            ];
            r = r.push(
                container(line.spacing(9).align_y(Center))
                    .padding([0, 8])
                    .width(Length::FillPortion(4)),
            );
        }
    } else {
        r = r.push(space::horizontal());
    }
    let mut tray = row![].align_y(Center);
    if plays {
        tray = tray.push(extras(app, w));
    }
    if w >= 560.0 {
        let tip = crate::keys::hint("Mini player", crate::keys::Act::Mini);
        let small = Message::Mini(super::super::mini::M::Toggle);
        tray = tray.push(tipped_above(l, sign("minimize", 18.0, l.p.ink, l.accent, small), tip));
        let clock = Clock { size: 16.0, font: SYSTEM, ink: l.p.ink };
        tray = tray.push(container(clock).padding(pad(0.0, 8.0, 0.0, 4.0)));
    }
    let ink = l.p.ink;
    let tray = container(tray)
        .padding([0, 4])
        .height(44)
        .align_y(Center)
        .style(move |_| fill_style(Color::TRANSPARENT, bevel(ink, 1.0, SUNK)));
    let r = container(r.push(tray)).padding([0, 8]).height(Fill).align_y(Center);
    let light = mix(grey(l), Color::WHITE, if l.paper_dark() { 0.28 } else { 0.85 });
    let edge = container(space()).width(Fill).height(2).style(bg(light));
    floor(app, grey(l), 0.0, column![edge, r.width(Fill)].height(foot()))
}

// ---- the player ----

/// The time and the song in green letters on a dark display.
fn display<'a>(app: &'a App, t: &Top, h: f32, large: f32) -> El<'a> {
    let l = &app.look;
    let (ground, lamp) = lamps(l);
    // A low display has smaller letters, and a very low one only the name of the song.
    let both = h >= 92.0;
    let large = large.min(h / if both { 4.0 } else { 3.2 }).round();
    let less = (large * 0.44).round().clamp(11.0, 20.0);
    let now = label(time(app.pb.shown_position())).font(PRESS).size(large).color(lamp);
    let state = match () {
        () if app.pb.now.is_none() => "READY",
        () if app.pb.paused => "PAUSE",
        () => "PLAY",
    };
    let state = label(state).font(PRESS).size((less * 0.8).round()).color(alpha(lamp, 0.62));
    let run =
        |words: String, k: f32| Ticker { words, size: less, font: PRESS, ink: alpha(lamp, k) };
    let by = if t.album.is_empty() { t.by.clone() } else { format!("{}, {}", t.by, t.album) };
    let all = column![
        row![now, space::horizontal(), state].align_y(iced::Alignment::Start),
        space::vertical(),
        run(t.title.clone(), 1.0)
    ]
    .push(both.then(|| run(by, 0.62)));
    let ink = l.p.ink;
    container(all.spacing((less * 0.5).round()))
        .padding([(large * 0.45).round(), (large * 0.6).round()])
        .width(Fill)
        .height(h)
        .clip(true)
        .style(move |_| fill_style(ground, bevel(ink, 2.0, FIELD)))
        .into()
}
/// Columns of lamps, or the picture that was chosen for it.
fn meter(app: &App, h: f32) -> El<'_> {
    let l = &app.look;
    let (ground, lamp) = lamps(l);
    let c = face::chord(&l.t, l.accent);
    let live = app.playing();
    let own = chosen_in(app, h - 16.0, (lamp, Color::WHITE));
    let pic = own.unwrap_or_else(|| {
        let g = [(h * 0.13).clamp(9.0, 16.0), (h * 0.062).clamp(5.0, 9.0)];
        let glow = |c: Color| if theme::luma(c) < 0.4 { mix(c, Color::WHITE, 0.3) } else { c };
        scene(Pic::Meter, &g, &[lamp, glow(c[2]), glow(c[3])])
            .live(live)
            .size(Fill, h - 16.0)
            .into()
    });
    let ink = l.p.ink;
    container(pic)
        .padding([8, 10])
        .width(Fill)
        .height(h)
        .style(move |_| fill_style(ground, bevel(ink, 2.0, FIELD)))
        .into()
}
fn main_keys<'a>(app: &App, t: &Top, size: (f32, f32)) -> El<'a> {
    let l = &app.look;
    if app.pb.now.is_none() {
        return sign_key(l, t.icon, size, false, t.play.clone());
    }
    row![
        sign_key(l, "previous", size, false, call("prev_track")),
        sign_key(l, t.icon, size, !app.pb.paused, toggle_play()),
        sign_key(l, "next", size, false, call("next_track")),
    ]
    .spacing(4)
    .into()
}
fn more_keys<'a>(app: &App, size: (f32, f32)) -> El<'a> {
    let (l, pb) = (&app.look, &app.pb);
    let again = if pb.repeat == "one" { "repeat-one" } else { "repeat" };
    let id = pb.now.as_ref().map(|n| Track(n).id()).unwrap_or_default();
    let heart = heart_now(app, (size.1 * 0.46).round().min(24.0), face::chord(&l.t, l.accent)[3]);
    let liked = pb.rating == "like";
    let heart = (crate::ids::provider_of(&id) == "youtube")
        .then(|| key(l, container(heart).center_x(Fill), size, liked, Message::ToggleLike));
    row![]
        .push(heart)
        .push(sign_key(l, "shuffle", size, pb.shuffle, call("toggle_shuffle")))
        .push(sign_key(l, again, size, pb.repeat != "off", Message::CycleRepeat))
        .spacing(4)
        .into()
}
/// The picture of the song, let into the window.
fn sunk<'a>(l: &Look, pic: impl Into<El<'a>>) -> El<'a> {
    let (back, ink) = (l.p.paper, l.p.ink);
    container(pic).padding(4).style(move |_| fill_style(back, bevel(ink, 2.0, FIELD))).into()
}
fn song_menu<'a>(app: &App) -> El<'a> {
    let mut all = Vec::new();
    if app.pb.now.is_some() {
        all.push(("Song", Message::NowMenu));
        all.push(("Lyrics", Message::Stage(true)));
        all.push(("Queue", Message::Panel(false)));
    }
    all.push(("Equalizer", Message::Sound(super::super::sound::Snd::Open)));
    all.push(("Timer", Message::SleepMenu));
    menu(&app.look, all)
}
/// `h`: how high the part between the menu and the timeline is.
fn machine<'a>(app: &'a App, w: f32, h: f32, place: &'static str) -> El<'a> {
    let l = &app.look;
    let t = top_song(app);
    let film = film::size(app, 1.0);
    // The picture never takes more than its part of the width.
    let px = ((h - 8.0) / film.1).min((w * 0.62 - 8.0) / film.0).floor().max(60.0);
    let (pw, ph) = film::size(app, px);
    let msg = if app.stage { Message::Stage(true) } else { Message::Poster };
    let pic = to_stage(sunk(l, playing_cover(app, place, &t.art, px, 0.0)), msg);
    let pic = container(pic).height(h).align_y(Center);
    let side = w - pw - 8.0 - 18.0;
    let tall = (h * 0.14).clamp(36.0, 60.0);
    let kw = ((side - 8.0) / 3.0).min(tall * 1.35);
    // The second group is narrower where there is less room.
    let less = ((side - 3.0 * kw - 40.0) / 3.0).min(kw);
    let keys: El = if less >= 38.0 && app.pb.now.is_some() {
        row![main_keys(app, &t, (kw, tall)), space::horizontal(), more_keys(app, (less, tall))]
            .into()
    } else {
        main_keys(app, &t, (kw, tall))
    };
    let left = h - tall - 24.0;
    let show = (left * 0.58).round();
    let large = (show * 0.22).min(side * 0.1).round().clamp(14.0, 46.0);
    let right = column![display(app, &t, show, large), meter(app, left - show), keys].spacing(12);
    let _ = ph;
    row![pic, right.width(Fill)].spacing(18).into()
}
fn player_window(app: &App, w: f32, h: f32) -> El<'_> {
    let t = top_song(app);
    let name = match (app.pb.now.is_some(), t.by.is_empty()) {
        (true, false) => format!("{}, {}", t.title, t.by),
        _ => t.title.clone(),
    };
    let inside = w - 2.0 * EDGE - 24.0;
    let middle = h - CHROME - MENU - 52.0;
    let body = column![
        song_menu(app),
        container(machine(app, inside, middle, spot::FRONT)).padding([0, 12]),
        container(track(app, 40.0)).padding(pad(6.0, 12.0, 6.0, 12.0)),
    ];
    let p = window(app, (DISC, &name, true), body, (w, h)).key(Sign::Low, None);
    match app.pb.now.is_some() {
        true => p.key(Sign::Large, Some(Message::Poster)).into(),
        false => p.into(),
    }
}

// ---- home ----

fn recent<'a>(app: &'a App, d: &Day, (w, h): (f32, Option<f32>)) -> El<'a> {
    let inside = w - 2.0 * EDGE - 24.0;
    let fixed = h.map(|h| h - CHROME - STATUS - 36.0);
    let rows = fixed.map_or(2, |f| ((f + 12.0) / 172.0).floor().max(1.0) as usize);
    let cell_h = fixed.map_or(190.0, |f| (f + 12.0) / rows as f32 - 12.0);
    let pic = (cell_h - 53.0).clamp(70.0, 190.0).min(inside / 3.0 - 28.0).round();
    let (n, cell) = fits(inside, (pic + 28.0).max(124.0), 6);
    let all = &d.recent[..d.recent.len().min(n * rows)];
    let body =
        container(covers(app, all, (n, cell, pic), 14.0)).padding(pad(16.0, 10.0, 8.0, 10.0));
    let body = field(&app.look, body);
    let body = match h {
        Some(_) => body.height(Fill),
        None => body,
    };
    let foot = status(app, objects(all.len()), About::Things, &d.ways.recent);
    let tall = h.map_or(iced::Shrink, Length::Fixed);
    let p = window(app, (FOLDER, "Recently played", true), column![body, foot], (w, tall));
    opens(p, &d.ways.recent)
}
fn folders<'a>(app: &'a App, d: &Day, w: f32, h: f32) -> El<'a> {
    let inside = w - 2.0 * EDGE - 24.0;
    let (n, cell) = fits(inside, 158.0, 8);
    let rows = if n >= 5 { 1 } else { 2 };
    let all: Vec<Value> = d.mixes.1.iter().take(n * rows).cloned().collect();
    // Few folders in a wide window get larger.
    let big = (cell * 0.74).clamp(104.0, 176.0).round();
    let cells = all.iter().map(|it| {
        let d = (big * 0.62).round();
        let size = Size::new(big, (big * 0.68).round());
        let pic = What::Folder(cover(app, it, d, 0.0), d, size);
        pressed(app, it, named(app, it, pic, true))
    });
    let body = table(cells.collect(), n, cell, 0.0, 18.0);
    let body = container(body).padding(pad(20.0, 10.0, 12.0, 10.0));
    let body = field(&app.look, container(body).center_y(Fill)).height(Fill);
    let foot = status(app, objects(all.len()), About::Lists, &d.ways.mixes);
    let name = if d.mixes.0 == "Your playlists" { "Your playlists" } else { "Made for you" };
    let p = window(app, (FOLDER, name, true), column![body, foot], (w, h));
    opens(p, &d.ways.mixes)
}
fn folders_h(w: f32) -> f32 {
    let (n, cell) = fits(w - 2.0 * EDGE - 24.0, 158.0, 8);
    let big = (cell * 0.74).clamp(104.0, 176.0).round();
    let one = big * 0.68 + big * 0.62 * 0.42 + 54.0;
    let rows = if n >= 5 { 1.0 } else { 2.0 };
    (CHROME + STATUS + rows * one + (rows - 1.0) * 18.0 + 52.0).round()
}
/// The words of the song in a small text window, where they are selected as they are sung.
fn note(app: &App, w: f32, h: f32) -> El<'_> {
    let l = &app.look;
    let inside = h - CHROME - 8.0;
    let sings = sings(app);
    let body: El = if sings {
        let size = (inside * 0.1).clamp(18.0, 24.0);
        let step = size * 1.75;
        let after = (((inside - 24.0) / step).floor() as i32 - 3).clamp(1, 6);
        let line = |i: i32| {
            let c = if i < 0 { alpha(l.p.ink, 0.5) } else { l.p.ink };
            let s = sung(app, i, size * if i == 0 { 1.12 } else { 0.94 }, SYSTEM, (c, c));
            if i == 0 {
                s.voice(Voice::Select(select(l))).within(step * 2.0)
            } else {
                s.within(step)
            }
        };
        let all = (-1..=after).map(|i| line(i).leading(1.36).into());
        let all = column(all.collect::<Vec<El>>()).spacing((size * 0.36).round());
        let all = container(all).padding([16, 20]).height(Fill).clip(true);
        to_stage(all, Message::Stage(true))
    } else {
        let words = match () {
            () if app.lyrics.loading => "Looking for the words\u{2026}",
            () => "There are no timed words for this song.",
        };
        container(para(words).size(17.0).color(l.p.ink_dim)).padding([18, 20]).into()
    };
    let body = field(l, body).height(Fill);
    window(app, (NOTE, "Lyrics", sings && app.playing()), body, (w, h))
        .key(Sign::Low, None)
        .key(Sign::Large, Some(Message::Stage(true)))
        .into()
}

/// The keys over a list, which name what is below them.
fn heads<'a>(l: &Look, all: &[(&str, Length)]) -> El<'a> {
    let (face, ink) = (grey(l), l.p.ink);
    let one = |(name, w): &(&str, Length)| -> El<'a> {
        container(label(*name).size(15.0).color(ink))
            .padding([0, 12])
            .width(*w)
            .height(30)
            .align_y(Center)
            .style(move |_| fill_style(face, bevel(ink, 1.0, RAISED)))
            .into()
    };
    row(all.iter().map(one)).into()
}
const TIME: f32 = 78.0;
const LINE: f32 = 40.0;
/// One line of such a list. `on`: it plays now.
fn entry<'a>(
    app: &App,
    pic: El<'a>,
    words: [&str; 3],
    tail: Option<El<'a>>,
    (cols, on): ([Length; 2], bool),
) -> El<'a> {
    let l = &app.look;
    let (ink, dim) = if on { (Color::WHITE, Color::WHITE) } else { (l.p.ink, l.p.ink_dim) };
    let cell =
        |s: &str, c: Color, w: Length| container(label(s).size(16.0).color(c).fill()).width(w);
    let mut name = label(words[0]).size(16.0).color(ink).fill();
    if on {
        name = name.font(SYSTEM_BOLD);
    }
    let first = row![pic, name].spacing(12).align_y(Center);
    let mut r = row![container(first).padding(pad(0.0, 12.0, 0.0, 10.0)).width(cols[0])];
    r = r.push(cell(words[1], dim, cols[1]).padding(pad(0.0, 8.0, 0.0, 12.0)));
    r = r.push(tail);
    if !words[2].is_empty() {
        r = r.push(cell(words[2], dim, Length::Fixed(TIME)).padding([0, 12]));
    }
    let back = Color { a: if on { 1.0 } else { 0.0 }, ..select(l) };
    container(r.align_y(Center)).height(LINE).align_y(Center).width(Fill).style(bg(back)).into()
}
const COLS: [Length; 2] = [Length::FillPortion(3), Length::FillPortion(2)];

fn details<'a>(
    app: &'a App,
    (name, all): &(String, Vec<Value>),
    way: &Option<Message>,
    (w, h): (f32, f32),
    songs: bool,
) -> El<'a> {
    let l = &app.look;
    let n = ((h - CHROME - STATUS - 30.0 - 16.0) / LINE).floor().max(1.0) as usize;
    let n = n.min(all.len());
    let long = songs && all.iter().any(|s| !Track(s).duration().is_empty());
    let rows = (0..n).map(|i| {
        let it = &all[i];
        let id = text(it, "id");
        let on =
            songs && app.pb.now.as_ref().is_some_and(|p| !id.is_empty() && Track(p).id() == id);
        let pic: El = if on {
            container(sounding(app, 22.0, Color::WHITE)).center(28).into()
        } else {
            cover(app, it, 28.0, 0.0)
        };
        let time = Track(it).duration();
        let time = if long { time.as_str() } else { "" };
        let r = entry(app, pic, [text(it, "title"), text(it, "subtitle"), time], None, (COLS, on));
        if songs {
            return tap_song(app, &(name.clone(), all.clone()), i, wave(r));
        }
        mouse_area(hovered_row(l, wave(r)))
            .on_press(Message::OpenCard(it.clone()))
            .on_right_press(Message::OpenMenu(MenuFor::Card(it.clone())))
            .interaction(iced::mouse::Interaction::Pointer)
            .into()
    });
    let mut head = vec![("Name", COLS[0]), ("Artist", COLS[1])];
    if long {
        head.push(("Length", Length::Fixed(TIME)));
    }
    let body = column![heads(l, &head), column(rows).padding(pad(4.0, 0.0, 0.0, 0.0))];
    let about = if songs { About::Things } else { About::Things };
    let foot = status(app, objects(n), about, way);
    let body = column![field(l, body).height(Fill), foot];
    let pic = if songs { DISC } else { FOLDER };
    opens(window(app, (pic, name, true), body, (w, h)), way)
}
fn people<'a>(app: &'a App, d: &Day, (w, h): (f32, f32)) -> El<'a> {
    let inside = w - 2.0 * EDGE - 24.0;
    let tall = h - CHROME - STATUS - 34.0;
    let rows = ((tall + 14.0) / 150.0).floor().max(1.0) as usize;
    let pic = ((tall + 14.0) / rows as f32 - 14.0 - 36.0).clamp(70.0, 140.0).round();
    let (n, cell) = fits(inside, pic + 22.0, 8);
    let all: Vec<Value> = d.artists.iter().take(n * rows).cloned().collect();
    let body = covers(app, &all, (n, cell, pic), 14.0);
    let body = field(&app.look, container(body).padding(pad(16.0, 10.0, 8.0, 10.0))).height(Fill);
    let foot = status(app, objects(all.len()), About::People, &d.ways.artists);
    let p = window(app, (PEOPLE, "Artists", true), column![body, foot], (w, h));
    opens(p, &d.ways.artists)
}

/// One of several choices: a round hole, with a dot in the one that is taken.
fn choice<'a>(l: &Look, name: &str, on: bool, msg: Message) -> El<'a> {
    let (paper, ink) = (l.p.paper, l.p.ink);
    let round = |r: f32| Border { radius: r.into(), ..Border::default() };
    let dot: El = if on { mark_of("mood", ink, round(4.5)).into() } else { space().into() };
    let hole = container(container(dot).width(9).height(9)).center(20).style(move |_| {
        fill_style(paper, Border { color: alpha(ink, 0.6), width: 1.6, radius: 10.0.into() })
    });
    let r = row![hole, label(name).size(17.0).color(ink).fill()].spacing(11).align_y(Center);
    mouse_area(container(r).height(34).align_y(Center))
        .on_press(msg)
        .interaction(iced::mouse::Interaction::Pointer)
        .into()
}
fn moods<'a>(app: &'a App, d: &Day, w: f32, h: Option<f32>) -> El<'a> {
    let l = &app.look;
    let inside = w - 2.0 * EDGE - 48.0;
    let pic = inside >= 460.0;
    let room = if pic { inside - 124.0 } else { inside };
    let (n, cell) = fits(room, 158.0, 4);
    let rows = h.map_or(99, |h| ((h - CHROME - 158.0) / 34.0).floor().max(1.0) as usize);
    let most = d.moods.len().min(n * rows);
    let mut all: Vec<usize> = (0..most).collect();
    let taken = d.moods.iter().position(|m| m.1 == d.mood && !d.mood.is_empty());
    if let Some(c) = taken.filter(|c| *c >= most && most > 0) {
        all[most - 1] = c;
    }
    let cells = all.iter().map(|i| choice(l, &d.moods[*i].0, taken == Some(*i), mood_msg(d, *i)));
    let any = crate::clock::now_ms() as usize / 977 % d.moods.len().max(1);
    let words = |s: &str, m: Message| {
        let c = container(label(s).size(16.0)).center_x(Fill);
        key(l, c, (140.0, 38.0), false, m)
    };
    let back = taken.map(|_| words("Everything", Message::HomeChip(String::new())));
    let keys = row![space::horizontal()].push(back).push(words("Surprise me", mood_msg(d, any)));
    let ask = para("Pick one, and the page fills up with it.").size(17.0).color(l.p.ink);
    let right = column![ask, table(cells.collect(), n, cell, 0.0, 0.0)]
        .push(h.map(|_| space::vertical()))
        .push(keys.spacing(8))
        .spacing(16)
        .width(Fill);
    let big = pic.then(|| container(drawn(l, RADIO, 84.0)).width(100));
    let body = row![].push(big).push(right).spacing(24);
    let body = container(body).padding(pad(24.0, 24.0, 18.0, 24.0));
    let tall = h.map_or(iced::Shrink, Length::Fixed);
    let name = "What are you in the mood for?";
    window(app, (RADIO, name, true), body, (w, tall)).key(Sign::Low, None).into()
}
/// A row of the home page that has no window of its own kind.
fn shelf<'a>(app: &'a App, s: &Value, w: f32) -> El<'a> {
    let all = items(s, "items");
    let way = super::super::home::whole(s);
    let inside = w - 2.0 * EDGE - 24.0;
    let (n, cell) = fits(inside, 168.0, 9);
    let pic = (cell - 30.0).clamp(90.0, 150.0).round();
    let some = &all[..all.len().min(if n < 4 { n * 2 } else { n })];
    let folder = some.iter().all(|i| text(i, "kind") == "playlist");
    let body: El = if folder {
        let big = pic;
        let cells = some.iter().map(|it| {
            let d = (big * 0.62).round();
            let pic = What::Folder(cover(app, it, d, 0.0), d, Size::new(big, (big * 0.68).round()));
            pressed(app, it, named(app, it, pic, false))
        });
        table(cells.collect(), n, cell, 0.0, 18.0)
    } else {
        covers(app, some, (n, cell, pic), 18.0)
    };
    let body = field(&app.look, container(body).padding(pad(18.0, 10.0, 12.0, 10.0)));
    let foot = status(app, objects(some.len()), About::Things, &way);
    let p = window(app, (FOLDER, text(s, "title"), true), column![body, foot], (w, iced::Shrink));
    opens(p, &way)
}
/// Two windows beside each other, or below each other when there is no room.
fn pair<'a>(a: Option<El<'a>>, b: Option<El<'a>>, two: bool) -> El<'a> {
    if two {
        row![].push(a).push(b).spacing(GAP).into()
    } else {
        column![].push(a).push(b).spacing(GAP).into()
    }
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let two = w >= 940.0;
    let mut all = column![].spacing(GAP).width(Fill);
    let part = |k: f32| if two { ((w - GAP) * k).round() } else { w };
    if !d.mood.is_empty() {
        all = all.push(moods(app, d, w, None));
    } else {
        // The first row is as high as the window lets it be, so that the next one can be seen.
        let a = part(0.57);
        let tall = (room(app) - 150.0).min(a * 0.62).clamp(330.0, 620.0).round();
        let first = player_window(app, a, tall);
        let last = (!d.recent.is_empty()).then(|| {
            if two {
                recent(app, d, (w - GAP - a, Some(tall)))
            } else {
                recent(app, d, (w, None))
            }
        });
        all = all.push(match (two, &last) {
            (true, None) => player_window(app, w, tall),
            _ => pair(Some(first), last, two),
        });
        let sings = app.pb.now.is_some();
        let a = if sings { part(0.64) } else { w };
        let h = folders_h(a);
        let left = (!d.mixes.1.is_empty()).then(|| folders(app, d, a, h));
        let b = if left.is_some() && two { w - GAP - a } else { w };
        let right = sings.then(|| note(app, b, if two { h } else { 280.0 }));
        all = all.push(pair(left, right, two));

        let tall = CHROME + STATUS + 30.0 + 16.0 + 8.0 * LINE;
        let list = |x: &(String, Vec<Value>)| {
            let n = x.1.len().min(8) as f32;
            CHROME + STATUS + 46.0 + n * LINE
        };
        let new = d.fresh.1.len() >= 2;
        let faces = !d.artists.is_empty();
        if new || faces {
            let both = two && new && faces;
            let a = if both { part(0.48) } else { w };
            let h = if new { list(&d.fresh).max(if both { 400.0 } else { 0.0 }) } else { tall };
            let left = new.then(|| details(app, &d.fresh, &d.ways.fresh, (a, h), false));
            let b = if both { w - GAP - a } else { w };
            let h = if both { h } else { CHROME + STATUS + 34.0 + 176.0 };
            all = all.push(pair(left, faces.then(|| people(app, d, (b, h))), both));
        }
        let songs = d.songs.1.len() >= 3;
        if songs || !d.moods.is_empty() {
            let both = two && songs && !d.moods.is_empty();
            let a = if both { part(0.54) } else { w };
            let h = list(&d.songs);
            let left = songs.then(|| details(app, &d.songs, &d.ways.songs, (a, h), true));
            let b = if both { w - GAP - a } else { w };
            let right =
                (!d.moods.is_empty()).then(|| moods(app, d, b, both.then_some(h.max(360.0))));
            all = all.push(pair(left, right, both));
        }
    }
    let bare = app.home.sections.is_empty() && d.recent.is_empty();
    if app.home.loading || !app.home.error.is_empty() || bare {
        let wait = app.home.loading;
        let body: El = if wait {
            busy("Opening\u{2026}", app.look.p.ink)
        } else {
            let day = Day { recent: d.recent.clone(), ..Day::default() };
            day.more(app)
        };
        let body = container(body).padding(24).width(Fill);
        let name = if wait { "Please wait" } else { "Duskytunes" };
        let p = window(app, (HOME, name, true), body, (w.min(620.0), iced::Shrink));
        all = all.push(container(p).center_x(Fill));
    }
    for s in d.rest.iter().filter(|s| !items(s, "items").is_empty()) {
        all = all.push(shelf(app, s, w));
    }
    if app.home.loading_more {
        let wait = container(busy("Opening more\u{2026}", app.look.p.ink)).padding([14, 22]);
        let (face, ink) = (grey(&app.look), app.look.p.ink);
        let wait = wait.style(move |_| fill_style(face, bevel(ink, 2.0, RAISED)));
        all = all.push(container(wait).center_x(Fill));
    }
    container(all).padding(pad(22.0, edge, 0.0, edge)).into()
}

// ---- a playlist ----

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let play = Message::PlayFrom(None, Some(false));
    let mix_ = Message::PlayFrom(None, Some(true));
    let mut tools = row![
        word_key(l, "play", "Play", false, play),
        word_key(l, "shuffle", "Shuffle", false, mix_)
    ]
    .spacing(6)
    .align_y(Center)
    .push(list.more(app));
    if w >= 700.0 {
        tools = tools.push(space::horizontal());
        tools = tools.push(super::super::media::filter(app, "Find in it"));
    }
    let tools = container(tools).padding([7, 5]);
    let left_w = (w * 0.24).clamp(220.0, 340.0).round();
    let two = w >= 860.0;
    let chars = list.title.chars().count() as f32;
    let shade = {
        let [from, to] = bars(l, true);
        container(space()).width(Fill).height(4).style(move |_| {
            let g = iced::gradient::Linear::new(iced::Radians(std::f32::consts::FRAC_PI_2))
                .add_stop(0.0, from)
                .add_stop(0.6, to)
                .add_stop(1.0, alpha(to, 0.0));
            fill_style(g, Border::default())
        })
    };
    let head: El = if two {
        let px = (left_w - 48.0).min(room(app) - 420.0).max(120.0);
        let size = ((left_w - 48.0) / (chars * 0.58)).clamp(24.0, 38.0);
        let all = column![
            artwork(app, list.art, px, 0.0, "playlist"),
            big(list.title, size, SYSTEM_BOLD, 1.12, l.p.ink, 3.0),
            shade,
            para(list.meta.clone()).size(16.0).color(l.p.ink)
        ]
        .spacing(16);
        field(l, container(all).padding(20)).width(left_w).height(Fill).into()
    } else {
        let words = column![
            big(list.title, 26.0, SYSTEM_BOLD, 1.12, l.p.ink, 2.0),
            label(list.meta.clone()).size(15.0).color(l.p.ink_dim).fill()
        ]
        .spacing(6);
        let r = row![artwork(app, list.art, 84.0, 0.0, "playlist"), words.width(Fill)];
        container(r.spacing(16).align_y(Center)).padding(pad(4.0, 8.0, 12.0, 8.0)).into()
    };
    let inner = if two { w - left_w - 40.0 } else { w - 40.0 };
    let by = inner >= 460.0;
    let cols = if by { COLS } else { [Fill, Length::Fixed(0.0)] };
    let rows = list.rows(app, LINE + 4.0, |i| {
        let t = list.song(i);
        let on = list.plays(app, i);
        let pic: El = if on {
            container(sounding(app, 24.0, Color::WHITE)).center(32).into()
        } else {
            artwork(app, &t.thumbnail(), 32.0, 0.0, "music")
        };
        let ink = if on { Color::WHITE } else { l.p.ink };
        let red = face::chord(&l.t, l.accent)[3];
        let heart = row_heart(app, &t, (ink, if on { Color::WHITE } else { red }));
        let (title, artists, time) = (t.title(), t.artists(), t.duration());
        let words = [title.as_str(), if by { artists.as_str() } else { "" }, time.as_str()];
        let r = entry(app, pic, words, Some(heart), (cols, on));
        list.press(app, i, hovered_row(l, container(r).height(LINE + 4.0).align_y(Center)))
    });
    let mut head_ = vec![("Name", cols[0])];
    if by {
        head_.push(("Artist", cols[1]));
    }
    head_.push(("", Length::Fixed(36.0)));
    head_.push(("Length", Length::Fixed(TIME)));
    let body = field(l, column![heads(l, &head_), scrolled(app, rows)]).height(Fill);
    let middle: El =
        if two { row![head, body].spacing(6).into() } else { column![head, body].into() };
    let foot = status(app, objects(list.len()), About::Things, &None);
    let body = column![tools, container(middle).height(Fill), foot];
    let pic = if list.album { DISC } else { FOLDER };
    let p = window(app, (pic, list.title, true), body, (Fill, Fill));
    container(whole(app, p)).padding(pad(22.0, edge, 22.0, edge)).into()
}

// ---- find ----

pub fn search(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let size = if w >= 700.0 { 26.0 } else { 20.0 };
    let line = field(l, ask(app, size, SYSTEM, "An artist, a song, an album"));
    let mut head = row![].spacing(18).align_y(Center);
    if w >= 620.0 {
        head = head.push(drawn(l, FIND, 58.0));
        head = head.push(label("Look for:").size(17.0).color(l.p.ink));
    }
    let head = container(head.push(line)).padding([16, 14]);
    let inside = w - 2.0 * EDGE - 40.0;
    let (body, foot): (El, String) = match found(app) {
        Err(e) => (container(e).padding([6, 18]).height(Fill).into(), "Ready".into()),
        Ok(f) => {
            let n = f.songs.len() + f.albums.len() + f.artists.len() + f.playlists.len();
            (scrolled(app, results(app, &f, inside)), format!("{} found", objects(n)))
        }
    };
    let body = field(l, body).height(Fill);
    let body = answer(app, (14.0, 14.0), body);
    let foot = status(app, foot, About::Things, &None);
    let all = column![head, container(body).height(Fill), foot];
    let p = window(app, (FIND, "Find", true), all, (Fill, Fill));
    container(whole(app, p)).padding(pad(22.0, edge, 22.0, edge)).into()
}
fn results<'a>(app: &'a App, f: &Found, w: f32) -> El<'a> {
    let l = &app.look;
    let name = |s: &str, way: Option<Message>| -> El<'a> {
        let words = label(s).font(SYSTEM_BOLD).size(20.0).color(l.p.ink).fill();
        let r = row![words].push(way.map(|m| further(l, About::Things, m)));
        container(r.align_y(Center)).height(42).align_y(Center).into()
    };
    let songs = f.songs.iter().take(8).map(|s| {
        let t = Track(s);
        let pic = artwork(app, &t.thumbnail(), 28.0, 0.0, "music");
        let heart = row_heart(app, &t, (l.p.ink, face::chord(&l.t, l.accent)[3]));
        let (a, b, c) = (t.title(), t.artists(), t.duration());
        song_press(app, s, entry(app, pic, [&a, &b, &c], Some(heart), (COLS, false)))
    });
    let songs = column![name("Songs", found_all(&f.songs, "songs")), column(songs)];
    let best = f.top.as_ref().filter(|_| w >= 760.0).map(|t| {
        let d = 150.0;
        let pic = What::Cover(cover(app, t, d, 0.0), d);
        let t = pressed(app, t, named(app, t, pic, true));
        column![name("Best match", None), container(t).width(200)].width(200)
    });
    let mut all = column![row![].push(best).push(songs.width(Fill)).spacing(26)].spacing(22);
    let (n, cell) = fits(w, 160.0, 9);
    for (what, some, key) in [
        ("Artists", &f.artists, "artists"),
        ("Albums", &f.albums, "albums"),
        ("Playlists", &f.playlists, "playlists"),
    ] {
        if !some.is_empty() {
            let d = (cell - 32.0).clamp(80.0, 140.0).round();
            let part = &some[..some.len().min(if n < 4 { n * 2 } else { n })];
            let grid = covers(app, part, (n, cell, d), 16.0);
            all = all.push(column![name(what, found_all(some, key)), grid].spacing(8));
        }
    }
    container(all).padding(pad(6.0, 18.0, 20.0, 18.0)).into()
}

/// The pages that all interfaces share, in a window.
pub fn around<'a>(app: &'a App, page: El<'a>) -> El<'a> {
    let edge = side(super::super::home::full_width(app));
    let of = |k: &str| app.route().media.data.as_ref().map(|d| text(d, k)).unwrap_or("");
    let (pic, name) = match app.page() {
        Page::Artist => (PEOPLE, if of("name").is_empty() { of("title") } else { of("name") }),
        Page::List => (FOLDER, text(&app.route().params, "title")),
        Page::Library => (FOLDER, "Library"),
        Page::Radio => (RADIO, "Radio"),
        Page::Downloads => (DISC, "Downloads"),
        Page::Settings => (COG, "Settings"),
        _ => (FIND, "Find"),
    };
    let name = if name.is_empty() { "Open" } else { name };
    // The head of the library stays where it is, the other pages scroll as a whole.
    let still = if app.page() == Page::Library {
        pad(14.0, 12.0, 0.0, 18.0)
    } else {
        pad(0.0, 0.0, 0.0, 18.0)
    };
    let body = field(&app.look, container(page).padding(still)).height(Fill);
    let p = window(app, (pic, name, true), body, (Fill, Fill));
    container(whole(app, p)).padding(pad(22.0, edge, 22.0, edge)).into()
}
/// What the window takes from the width of such a page.
pub const AROUND: f32 = 2.0 * EDGE + 8.0 + 18.0 + 27.0;

/// The queue or the words beside the page.
pub fn beside_page<'a>(app: &'a App, name: &str, tabs: El<'a>, content: El<'a>) -> El<'a> {
    let pic = if app.panel_lyrics { NOTE } else { DISC };
    let body = column![container(tabs).padding([8, 6]), field(&app.look, content).height(Fill)];
    window(app, (pic, name, true), body, (Fill, Fill))
        .key(Sign::Cross, Some(Message::TogglePanel))
        .into()
}

// ---- the words, and the large player ----

pub fn lyrics(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let area = room(app) - 44.0 - CHROME - MENU - STATUS;
    let across = full - 2.0 * edge - 2.0 * EDGE - 8.0;
    let body: El = if !sings(app) {
        container(verses(app)).padding([0, 20]).height(Fill).into()
    } else {
        let m = (across * 0.05).clamp(18.0, 84.0);
        let size = (across * 0.062).min(area * 0.15).clamp(28.0, 84.0);
        let less = (size * 0.44).clamp(19.0, 36.0);
        let near = |i: i32| {
            let a = [0.36, 0.52, 1.0, 0.84, 0.7, 0.58][(i + 2) as usize];
            let c = alpha(l.p.ink, a);
            sung(app, i, less, SYSTEM, (c, c)).leading(1.24).within(less * 2.6)
        };
        let now = sung(app, 0, size, SYSTEM_BOLD, (l.p.ink, l.p.ink))
            .leading(1.24)
            .voice(Voice::Select(select(l)))
            .within(area * 0.46);
        let short = area < 420.0;
        let gap = less * 0.62;
        let mut all = column![].spacing(gap);
        if !short {
            all = all.push(near(-2));
        }
        all = all.push(near(-1)).push(container(now).padding([gap * 0.5, 0.0])).push(near(1));
        if !short {
            all = all.push(near(2)).push(near(3));
        }
        container(all).padding([0.0, m]).center_y(Fill).clip(true).into()
    };
    let t = small(app);
    let head = menu(
        l,
        vec![
            ("Song", Message::NowMenu),
            ("Queue", Message::Panel(false)),
            ("Moving", Message::Theatre(true)),
            ("Player", Message::Poster),
        ],
    );
    let tools = container(lyric_tools(app, l.p.ink, l.accent)).width(Fill).align_x(iced::Right);
    let tools = container(tools).height(STATUS).align_y(Center).padding([0, 6]);
    let body = column![head, field(l, body).height(Fill), tools];
    let p = window(app, (NOTE, &format!("{}, lyrics", t.title), true), body, (Fill, Fill));
    container(whole(app, p)).padding(pad(22.0, edge, 22.0, edge)).into()
}

pub fn player(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let h = room(app) - 44.0;
    let t = top_song(app);
    let next = w >= 1080.0 && !app.panel_shown() && app.pb.queue_items.len() > 1;
    let side_w = if next { (w * 0.27).clamp(290.0, 420.0).round() } else { 0.0 };
    let mine = if next { w - side_w - GAP } else { w };
    let inside = mine - 2.0 * EDGE - 40.0;
    let middle = h - CHROME - MENU - 82.0;
    let slim = inside < 620.0;
    let front: El = if slim {
        // Picture above, display below.
        let film = film::size(app, 1.0);
        let tall = 46.0;
        let show = (middle * 0.24).clamp(92.0, 150.0);
        let px = ((middle - show - tall - 40.0) / film.1).min(inside / film.0).max(80.0).floor();
        let pic = sunk(l, playing_cover(app, spot::FRONT, &t.art, px, 0.0));
        let pic = to_stage(pic, Message::Stage(true));
        let kw = ((inside - 40.0) / 6.0).min(64.0);
        let keys =
            row![main_keys(app, &t, (kw, tall)), space::horizontal(), more_keys(app, (kw, tall))];
        let large = (show * 0.24).round().clamp(16.0, 34.0);
        column![
            container(pic).center_x(Fill),
            space::vertical(),
            display(app, &t, show, large),
            keys
        ]
        .spacing(12)
        .height(middle)
        .into()
    } else {
        machine(app, inside, middle, spot::FRONT)
    };
    let clock = |s: f64| label(time(s)).size(17.0).color(l.p.ink);
    let line = row![
        clock(app.pb.shown_position()),
        container(track(app, 46.0)).width(Fill),
        clock(app.pb.duration)
    ];
    let line = container(line.spacing(14).align_y(Center)).height(82).align_y(Center);
    let body = column![song_menu(app), front, line].padding([0, 20]);
    let name = format!("{}, {}", t.title, t.by);
    let p = whole(app, window(app, (DISC, &name, true), body, (mine, h)));
    let list = next.then(|| {
        let n = ((h - CHROME - 24.0) / 56.0).floor() as usize;
        let rows = coming(app, n).into_iter().map(|(i, song)| {
            let t = Track(song);
            let words = column![
                label(t.title()).size(16.0).color(l.p.ink).fill(),
                label(t.artists()).size(14.0).color(l.p.ink_dim).fill()
            ];
            let r = row![artwork(app, &t.thumbnail(), 40.0, 0.0, "music"), words.spacing(1)];
            let r = container(r.spacing(12).align_y(Center)).padding([0, 10]).height(56);
            tap_next(app, i, r.align_y(Center))
        });
        let body = field(l, column(rows).padding([6, 0])).height(Fill);
        window(app, (FOLDER, "Up next", false), body, (side_w, h)).key(Sign::Low, None)
    });
    container(row![p].push(list).spacing(GAP)).padding(pad(22.0, edge, 22.0, edge)).into()
}

// ---- small ----

pub fn mini_ground(app: &App) -> El<'_> {
    let (face, ink) = (grey(&app.look), app.look.p.ink);
    container(space())
        .width(Fill)
        .height(Fill)
        .style(move |_| fill_style(face, bevel(ink, 2.0, RAISED)))
        .into()
}
/// How large the cover of the small player is, how much is left for the display, and whether that
/// is beside the cover and not below it.
fn mini_parts(app: &App, s: Size) -> (f32, f32, bool) {
    let low = s.height < 400.0;
    let film = film::size(app, 1.0);
    let rest = if low { 102.0 } else { 132.0 };
    let rest = CHROME + rest + small::TOOLS + 34.0 + 46.0;
    let inside = s.width - 2.0 * EDGE - 20.0;
    if s.width > s.height * 1.35 && s.width >= 440.0 {
        let px = ((s.height - CHROME - 30.0) / film.1).min(inside * 0.42 / film.0).max(56.0);
        return (px.floor(), inside - px.floor() * film.0 - 20.0, true);
    }
    let px = ((s.height - rest) / film.1).min((inside - 8.0) / film.0).max(56.0);
    (px.floor(), inside, false)
}
/// The room for the keys below the display.
pub fn mini_tools(app: &App, s: Size) -> f32 {
    match mini_parts(app, s) {
        (_, inside, true) => inside + 48.0,
        _ => s.width - 20.0,
    }
}
pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let l = &app.look;
    let t = small(app);
    let low = s.height < 400.0;
    let show = if low { 62.0 } else { 84.0 };
    let tall = if low { 40.0 } else { 48.0 };
    let (px, inside, broad) = mini_parts(app, s);
    let pic = grip(sunk(l, playing_cover(app, spot::MINI, &t.art, px, 0.0)));
    let (ground, lamp) = lamps(l);
    let ink = l.p.ink;
    let size = if low { 11.0 } else { 13.0 };
    let run = |words: String, a: f32| Ticker { words, size, font: PRESS, ink: alpha(lamp, a) };
    let now = label(time(app.pb.shown_position())).font(PRESS).size(size).color(lamp);
    let words = column![row![run(t.title.clone(), 1.0), now].spacing(12), run(t.by.clone(), 0.62)];
    let words = container(words.spacing(size * 0.6))
        .padding([0, 14])
        .width(Fill)
        .height(show)
        .align_y(Center)
        .style(move |_| fill_style(ground, bevel(ink, 2.0, FIELD)));
    let kw = ((inside - 8.0) / 3.0).min(72.0);
    let words = column![words, track(app, 30.0), main_keys(app, &t, (kw, tall)), tools]
        .spacing(if low { 5 } else { 8 })
        .align_x(Center);
    let body: El = if broad {
        let words = container(words).width(inside).center_y(Fill);
        row![pic, words].spacing(12).align_y(Center).into()
    } else {
        column![pic, words].spacing(if low { 5 } else { 8 }).align_x(Center).into()
    };
    let name = label(t.title).font(SYSTEM_BOLD).size(16.0).color(Color::WHITE).fill();
    let head = grip(row![drawn(l, DISC, 20.0), name].spacing(8).align_y(Center));
    let body = container(body).padding(pad(8.0, 10.0, 0.0, 10.0)).center_x(Fill);
    pane(head, body, (Fill, Fill), inks(l, true))
        .key(Sign::Large, Some(Message::Mini(super::super::mini::M::Toggle)))
        .into()
}
