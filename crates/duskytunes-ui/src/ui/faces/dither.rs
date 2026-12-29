//! Dither: two colours and nothing in between. Every shade is a number of square dots, and pictures
//! only show their colours when they are pointed at.

use super::*;
use crate::face::{GRAIN, SHADE};
use crate::widgets::cover::Cover;
use crate::widgets::dots::Dots;
use crate::widgets::drawn::{drawn, Moment};
use crate::widgets::scene::{scene, Kind as Pic};
use iced::widget::{column, sensor};
use iced::{Padding, Size};
use iced_wgpu::dotting::{self, Fades};

fn quiet(app: &App) -> Color {
    app.look.p.ink_dim
}
fn wide(app: &App) -> (f32, f32) {
    let w = super::super::home::full_width(app);
    (w, side(w))
}
/// A field of dots from one shade to another. The way: 0 right, 1 up, 2 left, 3 down, 4 outwards.
pub fn shade(cell: f32, (a, b): (f32, f32), way: u8, c: Color) -> Scene {
    scene(Pic::Shade, &[cell, a, b, way as f32, 1.0], &[c])
}
/// A line that ends in dots.
pub fn trail<'a>(h: f32, c: Color) -> El<'a> {
    shade(2.0, (1.35, 0.0), 0, c).size(Fill, h).into()
}
/// A line between two rows.
pub fn dotted<'a>(l: &Look) -> El<'a> {
    shade(2.0, (0.3, 0.3), 0, alpha(l.p.ink, 0.62)).size(Fill, 2.0).into()
}
fn title<'a>(app: &App, s: &str) -> El<'a> {
    let size = if slim(app) { 32.0 } else { 42.0 };
    label(s).font(GRAIN).size(size).line_height(1.05).color(app.look.p.ink).fill().into()
}
/// The largest size at which this fits into `lines` lines.
fn fits(s: &str, w: f32, lines: f32, most: f32) -> f32 {
    let chars = s.chars().count().max(1) as f32;
    let word = s.split_whitespace().map(|w| w.chars().count()).max().unwrap_or(1) as f32;
    let room = if lines > 1.0 { lines * 0.8 } else { 1.0 };
    (w * room / (chars * 0.43)).min(w / (word * 0.47)).min(most)
}

// ---- pictures ----

/// How far below the upper edge the large pictures begin, so that the names of the pages stay clear.
const UP: f32 = 74.0;

/// How large the dots of a picture are. Small ones need fine dots, or nothing can be recognised.
fn cell(px: f32) -> f32 {
    match px {
        p if p >= 480.0 => 5.0,
        p if p >= 270.0 => 4.0,
        p if p >= 150.0 => 3.0,
        p if p >= 64.0 => 2.0,
        _ => 1.0,
    }
}
/// Where the dots of a picture begin, how much brighter it is made, and how it is bent. Without this
/// dark covers would be nothing but black, and pale ones nothing but dots.
fn levels([low, mean, high]: [f32; 3], negative: bool) -> (f32, f32, f32) {
    let wide = (high - low).clamp(0.33, 1.0);
    // How much of the picture is bright, and how much of it should be.
    let at = ((mean - low) / wide).clamp(0.05, 0.95);
    let want: f32 = if negative { 0.56 } else { 0.42 };
    // Not all the way: a dark cover may stay a dark one.
    let bend: f32 = 1.0 + (want.ln() / at.ln() - 1.0) * 0.8;
    (low.min(0.6), 1.0 / wide, bend.clamp(0.5, 1.9))
}
fn dots_of(app: &App, url: &str, px: f32, clear: bool, fades: Fades) -> dotting::Dots {
    let l = &app.look;
    let negative = !l.paper_dark();
    let own = app.art.get(&cover_key(app, url, px)).map(|a| a.tones);
    // A video has bright and dark moments, so nothing of it is cut off.
    let (black, gain, bend) = match own.filter(|_| !(app.film.showing() && px >= 64.0)) {
        Some(tones) => levels(tones, negative),
        None => (0.03, 1.2, 0.85),
    };
    let (paper, ink) = (l.p.paper, l.p.ink);
    let clear = f32::from(clear);
    dotting::Dots { paper, ink, negative, cell: cell(px), clear, black, gain, bend, fades }
}
/// What tells everything that draws this cover to use dots.
pub fn corners(app: &App, url: &str, px: f32) -> iced::border::Radius {
    dots_of(app, url, px, px <= 66.0, Fades::Nowhere).corners()
}
struct Way {
    fades: Fades,
    near: Padding,
    clear: bool,
    live: bool,
}
const PLAIN: Way = Way { fades: Fades::Nowhere, near: Padding::ZERO, clear: false, live: false };

fn picture<'a>(app: &App, url: &str, (w, h): (f32, f32), way: Way, sign: &str) -> El<'a> {
    let px = w.max(h);
    let key = cover_key(app, url, px);
    if let Some(a) = app.art.get(&key) {
        let dots = Dots {
            handle: a.handle.clone(),
            size: Size::new(w, h),
            dots: dots_of(app, url, px, way.clear, way.fades),
            near: way.near,
            live: way.live,
        };
        return crate::widgets::shown(&a.seen, dots).into();
    }
    let c = alpha(app.look.p.ink, 0.55);
    let sign = container(icon(sign, (w.min(h) * 0.3).round()).color(c)).center(Fill);
    let ground: El = match way.fades {
        Fades::Nowhere => shade(cell(px).max(2.0), (0.02, 0.3), 3, c).into(),
        _ => space().into(),
    };
    let empty = container(stack![ground, sign]).width(w).height(h);
    if key.is_empty() {
        return empty.into();
    }
    let want = key.clone();
    sensor(empty).key(key).anticipate(200).on_show(move |_| Message::WantArt(want.clone())).into()
}
/// Any cover. People come out of the dots around them.
pub fn print<'a>(app: &App, url: &str, px: f32, round: bool, sign: &str) -> El<'a> {
    let fades = if round && px >= 64.0 { Fades::Round(0.4) } else { Fades::Nowhere };
    let now = app.pb.now.as_ref().is_some_and(|n| Track(n).thumbnail() == url && !url.is_empty());
    picture(app, url, (px, px), Way { fades, clear: now && px <= 66.0, ..PLAIN }, sign)
}
/// The cover of the song that plays, for `bare_cover`.
pub fn own<'a>(app: &App, url: &str, px: f32) -> El<'a> {
    picture(app, url, (px, px), Way { clear: px <= 66.0, ..PLAIN }, "music")
}
/// The same as a large picture that thins out.
fn front<'a>(app: &App, name: &'static str, url: &str, size: (f32, f32), fades: Fades) -> El<'a> {
    let px = size.0.max(size.1);
    let radius = dots_of(app, url, px, false, fades).corners();
    if app.film.showing() {
        return film::cut_screen(app, name, url, size, radius);
    }
    let live = app.playing() && app.size.width >= 700.0;
    let (handle, rough, which) = cover_now(app, name, url, px);
    Cover {
        name,
        base: picture(app, url, size, Way { fades, live, ..PLAIN }, "music"),
        handle,
        rough,
        which,
        radius,
        filter: iced::widget::image::FilterMethod::Linear,
        flies: name != spot::MINI && app.route().media.scroll < 4.0,
        film: false,
    }
    .into()
}

pub fn ridge(app: &App) -> (Rail, [Color; 3]) {
    let l = &app.look;
    let id = app.pb.now.as_ref().map(|n| Track(n).id()).unwrap_or_default();
    (Rail::Ridge { seed: (number(&id) % 977) as f32 }, [l.accent, l.p.ink, l.p.ink])
}
fn rule(app: &App, h: f32) -> El<'_> {
    let (rail, inks) = ridge(app);
    seek(app, rail, h, inks)
}
/// On pages that all interfaces share.
pub fn line(app: &App, h: f32) -> El<'_> {
    rule(app, h.min(64.0))
}

/// The eight things that can be lit.
const SOLIDS: usize = 8;
fn solid_of<'a>(l: &Look, n: usize, px: f32, near: Padding, late: f32, runs: bool) -> El<'a> {
    let (ink, hot) = (l.p.ink, l.accent);
    let size = cell(px * 1.4);
    let paint = move |m: Moment, _: &[Size]| {
        let p = [n as f32, m.turned, m.hot, size, m.loud, m.drawn];
        scene(Pic::Solid, &p, &[mix(ink, hot, m.hot)])
    };
    drawn(Pic::Solid, paint).size(px, px).near(near).turns(runs).when(late, 0.9).into()
}
/// The mark of dialogs and choices: a small ball.
pub fn ball<'a>(size: f32, c: Color) -> El<'a> {
    scene(Pic::Solid, &[0.0, 0.6, 0.0, 1.0, 0.0, 1.0], &[c]).size(size, size).into()
}

// ---- pages ----

pub fn nav(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let small = w < 600.0;
    let mut r = row![].align_y(Center).spacing(match w {
        w if w < 600.0 => 15.0,
        w if w < 900.0 => 22.0,
        _ => 38.0,
    });
    if !tight(app) {
        let brand = label("Duskytunes").font(GRAIN).size(33.0).line_height(1.0);
        r = r.push(link(brand, l.p.ink, l.accent, go(app, Page::Home)));
        r = r.push(space::horizontal());
    }
    for (name, _, page) in PAGES {
        let on = here(app, page);
        let c = if on { l.p.ink } else { quiet(app) };
        let word = label(name).font(SHADE).size(if small { 16.0 } else { 17.5 });
        let word = link(word, c, l.p.ink, go(app, page));
        // The line below it runs out into dots.
        let accent = l.accent;
        let paint = move |m: Moment, _: &[Size]| {
            shade(2.0, (1.7 * m.drawn, 1.7 * m.drawn - 1.4), 0, accent)
        };
        let under: El = match on {
            true => drawn(Pic::Shade, paint).size(Fill, 4.0).key(1).when(0.0, 0.5).into(),
            false => space().width(Fill).height(4).into(),
        };
        r = r.push(column![word, under].spacing(4).width(Length::Shrink));
    }
    if tight(app) {
        r = r.push(space::horizontal());
    }
    let r = r.push(corner(app, l.p.ink, l.accent));
    container(r).padding([0.0, edge]).height(top()).width(Fill).align_y(Center).into()
}

pub fn bar(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = (app.size.width, side(app.size.width));
    let t = small(app);
    let (ink, hot) = (l.p.ink, l.accent);
    let open = if app.stage { Message::Stage(false) } else { Message::Poster };
    let one = w >= 1080.0;
    let px = if one { 64.0 } else { 58.0 };
    let pic = bare_cover(app, spot::BAR, &t.art, px, 0.0);
    let words = column![
        label(t.title).font(GRAIN).size(24.0).line_height(1.1).color(ink).fill(),
        label(t.by).size(15.0).color(quiet(app)).fill()
    ]
    .spacing(1);
    let words = to_stage(rolled(app, words), open.clone());
    let clock = |s: f64, c: Color| label(time(s)).font(SHADE).size(15.5).color(c);
    let keys = row![
        back_key(app, 20.0, ink, hot),
        play_key(app, t.icon, if one { 58.0 } else { 46.0 }, toggle_play()),
        sign("next", 20.0, ink, hot, call("next_track")),
    ]
    .spacing(if w < 740.0 { 3 } else { 10 })
    .align_y(Center);
    let more = extras_in(app, w, ink, hot);
    let all: El = if one {
        let part = (w * 0.17).clamp(170.0, 290.0);
        row![
            to_stage(pic, open),
            container(words).width(part),
            keys,
            clock(app.pb.shown_position(), ink),
            rule(app, 52.0),
            clock(app.pb.duration, quiet(app)),
            more
        ]
        .spacing(18)
        .align_y(Center)
        .into()
    } else {
        let low = row![container(words).width(Fill), keys, more]
            .spacing(if w < 740.0 { 6 } else { 14 })
            .align_y(Center);
        let right = column![rule(app, 28.0), low.height(48)].width(Fill).spacing(2);
        row![to_stage(pic, open), right]
            .spacing(if w < 740.0 { 14 } else { 22 })
            .align_y(Center)
            .into()
    };
    let r = container(all).padding([0.0, edge]).height(foot()).width(Fill).align_y(Center);
    floor(app, l.p.paper, 0.0, r)
}

fn keys<'a>(app: &'a App, t: &Top, d: f32, room: f32) -> El<'a> {
    let l = &app.look;
    let play = play_key(app, t.icon, d, t.play.clone());
    if app.pb.now.is_none() {
        return play;
    }
    let key = |n: &'static str, msg| sign(n, 24.0, l.p.ink, l.accent, msg);
    let mut r = row![key("previous", call("prev_track")), play, key("next", call("next_track"))]
        .spacing(if room < 360.0 { 8 } else { 18 })
        .align_y(Center)
        .push(like(app, 23.0, (l.p.ink, l.accent, l.accent)));
    if app.pb.duration > 0.0 && room >= 420.0 {
        r = r.push(clock(app, 18.0));
    }
    r.into()
}
fn clock<'a>(app: &App, size: f32) -> El<'a> {
    let l = &app.look;
    let one = |s: f64, c| label(time(s)).font(SHADE).size(size).color(c);
    row![one(app.pb.shown_position(), l.p.ink), one(app.pb.duration, quiet(app))]
        .spacing(size * 0.7)
        .align_y(Center)
        .into()
}
fn name<'a>(app: &App, s: &str, size: f32, lines: f32) -> El<'a> {
    // Large letters have some room before them, so that they begin where everything else does.
    let out = size * 0.035;
    let words = big(s.to_string(), size, GRAIN, 0.94, app.look.p.ink, lines);
    container(words).padding(pad(0.0, 0.0, 0.0, -out)).into()
}

/// The picture fills one side of the window and thins out towards the words.
fn hero<'a>(app: &'a App, full: f32, edge: f32) -> El<'a> {
    let l = &app.look;
    let t = top_song(app);
    let w = full - 2.0 * edge;
    let plays = app.pb.now.is_some();
    let room = (app.size.height - if plays { foot() } else { 0.0 }).max(320.0);
    let own = chosen(app, 64.0);
    let open = if plays { Message::Poster } else { t.play.clone() };
    let by = |size: f32| label(t.by.clone()).size(size).color(l.p.ink).fill();
    if full < 860.0 {
        let size = fits(&t.title, w, 2.0, (w * 0.16).clamp(44.0, 84.0)).max(32.0);
        let lines = if t.title.chars().count() as f32 * size * 0.42 > w { 2.0 } else { 1.0 };
        let choose = film::switch(app, 260.0);
        let rest = lines * size + 30.0 + 80.0 + 3.0 * 14.0;
        let rest = rest + if choose.is_some() { 50.0 } else { 0.0 };
        let high = (room - rest - 20.0).clamp(top() + 90.0, full * 1.0);
        let pic = front(app, spot::FRONT, &t.art, (full, high - top()), Fades::Down(0.5));
        let words = column![name(app, &t.title, size, 2.0), by(19.0)].spacing(6);
        let words = column![rolled(app, words), keys(app, &t, 74.0, w)]
            .push(choose)
            .push(own)
            .spacing(14)
            .padding(pad(0.0, edge, 0.0, edge));
        return column![nav(app), to_stage(pic, open), words].into();
    }
    // The next row should be seen below it.
    let high = if room >= 640.0 { (room - 96.0).min(820.0) } else { room };
    let pic_w = (full * 0.64).round();
    let pic = front(app, spot::FRONT, &t.art, (pic_w, high - UP), Fades::Left(0.7));
    let switch = film::switch(app, 260.0).filter(|_| high >= 420.0);
    let spare = high - top() - 30.0 - 60.0 - 104.0 - 50.0
        + if switch.is_some() { -50.0 } else { 0.0 }
        + if own.is_some() { -80.0 } else { 0.0 };
    let left_w = w * 0.52;
    let most = (spare / 1.9).clamp(44.0, 190.0);
    let size = fits(&t.title, left_w, 2.0, most).max(40.0);
    let words = column![name(app, &t.title, size, 2.0), by((size * 0.19).clamp(19.0, 27.0))]
        .spacing((size * 0.09).max(6.0));
    let hello = label(t.hello).size(20.0).color(quiet(app));
    let d = if high < 400.0 { 70.0 } else { 92.0 };
    let left = column![hello, rolled(app, words), keys(app, &t, d, left_w)]
        .push(switch)
        .push(own)
        .spacing(if high < 460.0 { 10 } else { 22 })
        .width(left_w);
    let left = container(left).height(Fill).align_y(Center).padding([0.0, edge]);
    let pic = container(to_stage(pic, open)).width(Fill).align_x(iced::Right);
    let pic = pic.padding(pad(UP, 0.0, 0.0, 0.0));
    stack![pic, column![nav(app), left]].height(high).into()
}

fn below<'a>(app: &App, it: &Value, w: f32) -> El<'a> {
    let l = &app.look;
    column![
        label(text(it, "title")).font(GRAIN).size(23.0).line_height(1.1).color(l.p.ink).fill(),
        label(text(it, "subtitle")).size(15.0).color(quiet(app)).fill()
    ]
    .spacing(2)
    .width(w)
    .into()
}
fn below_it(h: f32) -> Padding {
    pad(0.0, 0.0, h, 0.0)
}
fn covers<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let gap = 28.0;
    let (n, cell) = columns(w, 178.0, gap, 6);
    let some = if n >= 4 { n } else { (n * 2).max(2) };
    let cards = all.iter().take(some).map(|it| {
        let person = text(it, "kind") == "artist";
        let way = Way { near: below_it(64.0), ..PLAIN };
        let sign = if person { "user" } else { "music" };
        let pic = picture(app, text(it, "thumbnail"), (cell, cell), way, sign);
        tap(app, it, column![pic, below(app, it, cell)].spacing(12).width(cell))
    });
    table(cards.collect(), n, cell, gap, 30.0)
}
/// Playlists stand side by side like the strips of a contact sheet.
fn strips<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let gap = 6.0;
    let n = columns(w, 172.0, gap, 7).0.min(all.len().max(1));
    let cell = ((w - gap * (n - 1) as f32) / n as f32).min(360.0).floor();
    let some = if n >= 4 { n } else { (n * 2).max(2) };
    let high = (cell * 1.62).clamp(250.0, 390.0).round();
    let cards = all.iter().take(some).enumerate().map(|(i, it)| {
        let way = Way { near: below_it(66.0), ..PLAIN };
        let pic = picture(app, text(it, "thumbnail"), (cell, high), way, "playlist");
        let line = shade(2.0, (1.2, 0.1), 0, l.accent).size(Fill, 3.0);
        let line: El = if i == 0 { line.into() } else { dotted(l) };
        let words = container(below(app, it, cell - 10.0)).padding(pad(0.0, 0.0, 0.0, 2.0));
        tap(app, it, column![pic, line, words].spacing(8).width(cell))
    });
    table(cards.collect(), n, cell, gap, 30.0)
}
fn faces<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let gap = 14.0;
    let n = columns(w, 150.0, gap, 8).0.min(all.len().max(1));
    let cell = ((w - gap * (n - 1) as f32) / n as f32).min(230.0).floor();
    let gap = if n > 1 { ((w - cell * n as f32) / (n - 1) as f32).min(60.0) } else { gap };
    let cards = all.iter().take(n).map(|a| {
        let way = Way { fades: Fades::Round(0.4), near: below_it(40.0), ..PLAIN };
        let pic = picture(app, text(a, "thumbnail"), (cell, cell), way, "user");
        let name = label(text(a, "title")).font(GRAIN).size(23.0).line_height(1.1);
        let name = container(name.color(l.p.ink)).center_x(Fill).clip(true);
        tap(app, a, column![pic, name].spacing(4).width(cell))
    });
    table(cards.collect(), n, cell, gap, 20.0)
}

/// One song: its number, cover, name, who made it, and how long it is.
fn song<'a>(app: &App, t: &Track, n: Option<usize>, w: f32, plays: bool, h: f32) -> El<'a> {
    let l = &app.look;
    let ink = if plays { l.accent } else { l.p.ink };
    let name = label(t.title()).font(GRAIN).size(22.0).line_height(1.1).color(ink).fill();
    let by = label(t.artists()).size(15.0).color(quiet(app)).fill();
    let words: El = if w < 620.0 {
        column![name, by].width(Fill).into()
    } else {
        row![container(name).width(Fill), container(by).width(Fill)]
            .spacing(24)
            .align_y(Center)
            .into()
    };
    let px = (h - 14.0).min(46.0);
    let nr = n.map(|n| {
        let on: El = if plays {
            sounding(app, 20.0, l.accent)
        } else {
            label((n + 1).to_string()).font(GRAIN).size(22.0).color(quiet(app)).into()
        };
        container(on).width(if slim(app) { 30 } else { 44 })
    });
    let way = Way { clear: plays, near: pad(8.0, w, 8.0, 60.0), ..PLAIN };
    let pic = picture(app, &t.thumbnail(), (px, px), way, "music");
    let length = label(t.duration()).font(SHADE).size(15.0).color(quiet(app));
    let r = row![].push(nr).push(pic).push(container(words).width(Fill)).push(length);
    container(r.spacing(14).align_y(Center))
        .padding([0, 10])
        .height(h)
        .width(Fill)
        .clip(true)
        .into()
}
fn songs<'a>(app: &'a App, d: &Day, w: f32) -> El<'a> {
    let gap = 56.0;
    let two = w >= 900.0;
    let cell = if two { ((w - gap) / 2.0).floor() } else { w };
    let n = d.songs.1.len().min(if two { 10 } else { 6 });
    let half = if two { n.div_ceil(2) } else { n };
    let part = |from: usize, to: usize| {
        let mut all = column![].width(cell);
        for i in from..to {
            let it = crate::ids::as_song(&d.songs.1[i]);
            let t = Track(&it);
            let plays = app.pb.now.as_ref().is_some_and(|n| Track(n).id() == t.id());
            all = all.push(tap_song(
                app,
                &d.songs,
                i,
                wave(song(app, &t, Some(i), cell, plays, 62.0)),
            ));
            if i + 1 < to {
                all = all.push(dotted(&app.look));
            }
        }
        all
    };
    row![part(0, half)].push((half < n).then(|| part(half, n))).spacing(gap).into()
}

/// Every mood is something round, sharp or wavy in the light.
fn moods<'a>(app: &'a App, d: &Day, w: f32) -> El<'a> {
    let l = &app.look;
    let gap = 18.0;
    let (n, cell) = columns(w, 128.0, gap, 8);
    let some = if n >= 6 { n } else { n * 2 };
    let all: Vec<_> = d.moods.iter().take(some).collect();
    let which = apart(all.iter().map(|m| number(&m.0) as usize % SOLIDS), SOLIDS);
    let px = (cell * 0.8).min(150.0).round();
    let edge = (cell - px) / 2.0;
    let cards = all.into_iter().zip(which).enumerate().map(|(i, (m, which))| {
        let near = pad(0.0, edge, 44.0, edge);
        let pic = solid_of(l, which, px, near, 0.07 * i as f32, false);
        let word = label(m.0.clone()).font(GRAIN).size(23.0).line_height(1.1).color(l.p.ink);
        let word = container(word).center_x(Fill).clip(true);
        let r = column![pic, word].spacing(10).align_x(Center).width(cell);
        let r = mouse_area(r).on_press(mood_msg(d, i));
        wave(r.interaction(iced::mouse::Interaction::Pointer)).into()
    });
    table(cards.collect(), n, cell, gap, 26.0)
}
/// The moods as words, on the page of one of them.
fn mood_words<'a>(app: &'a App, d: &Day) -> El<'a> {
    let l = &app.look;
    let all = d.moods.iter().enumerate().map(|(i, (name, key))| {
        let on = !d.mood.is_empty() && *key == d.mood;
        let word = label(name.clone()).font(GRAIN).size(27.0).line_height(1.1);
        let word = link(word, if on { l.accent } else { quiet(app) }, l.p.ink, mood_msg(d, i));
        let under: El =
            if on { trail(4.0, l.accent) } else { space().width(Fill).height(4).into() };
        column![word, under].spacing(3).width(Length::Shrink).into()
    });
    row(all.collect::<Vec<_>>()).spacing(28).wrap().vertical_spacing(12).into()
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let head = |name: &str, about: About, way: &Option<Message>, body: El<'a>| -> El<'a> {
        let all = column![led(app, title(app, name), about, way), body].spacing(22);
        container(all).padding([0.0, edge]).into()
    };
    let mut all = column![].spacing(66).width(Fill);
    if !d.mood.is_empty() {
        let all = column![mood_words(app, d)].push(d.has_more(app).then(|| d.more(app)));
        let all = container(all.spacing(40)).padding(pad(22.0, edge, 0.0, edge));
        return column![nav(app), all].into();
    }
    if !d.recent.is_empty() {
        let body = covers(app, &d.recent, w);
        all = all.push(head("Recently played", About::Things, &d.ways.recent, body));
    }
    if !d.mixes.1.is_empty() {
        let own = d.mixes.0 == "Your playlists";
        let name = if own { "Your playlists" } else { "Mixed for you" };
        all = all.push(head(name, About::Lists, &d.ways.mixes, strips(app, &d.mixes.1, w)));
    }
    if !d.artists.is_empty() {
        let body = faces(app, &d.artists, w);
        all = all.push(head("Faces you know", About::People, &d.ways.artists, body));
    }
    if d.songs.1.len() >= 3 {
        all = all.push(head("Songs for now", About::Things, &d.ways.songs, songs(app, d, w)));
    }
    if !d.moods.is_empty() {
        all = all.push(head("In what light", About::Things, &None, moods(app, d, w)));
    }
    if d.fresh.1.len() >= 2 {
        let body = covers(app, &d.fresh.1, w);
        all = all.push(head("New releases", About::Things, &d.ways.fresh, body));
    }
    if d.has_more(app) {
        all = all.push(container(d.more(app)).padding([0.0, edge]));
    }
    column![hero(app, full, edge), space().height(30), all].into()
}

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let room = app.size.height - top() - if app.pb.now.is_some() { foot() } else { 0.0 };
    let left_w = (full * 0.27).clamp(240.0, 420.0).round();
    // The keys below must be there without scrolling.
    let high = (left_w * 1.12).min(room - 250.0).round();
    let pic = (high >= 90.0).then(|| {
        let way = Way { fades: Fades::Down(0.4), ..PLAIN };
        picture(app, list.art, (left_w, high), way, "playlist")
    });
    let size = fits(list.title, left_w, 2.0, 58.0).max(30.0);
    let words = column![
        name(app, list.title, size, 2.0),
        label(list.meta.clone()).size(16.0).color(quiet(app)).fill()
    ]
    .spacing(6);
    let mix_ = Message::PlayFrom(None, Some(true));
    let keys = row![
        play_key(app, "play", 76.0, Message::PlayFrom(None, Some(false))),
        sign("shuffle", 23.0, l.p.ink, l.accent, mix_),
        list.more(app),
    ]
    .spacing(12)
    .align_y(Center);
    let filter = super::super::media::filter(app, "Find a song");
    let left = column![].push(pic).push(words).push(keys).push(filter).spacing(14).width(left_w);
    let gap = (full * 0.045).clamp(26.0, 72.0);
    let w = full - 2.0 * edge - left_w - gap;
    let h = 62.0;
    let right = list.rows(app, h, |i| {
        let t = list.song(i);
        let on = list.plays(app, i);
        let heart = row_heart(app, &t, (quiet(app), l.accent));
        let r = row![song(app, &t, Some(i), w - 36.0, on, h - 2.0), heart].align_y(Center);
        let line = (i > 0).then(|| dotted(l));
        list.press(app, i, column![].push(line).push(hovered_row(l, r)).height(h))
    });
    beside(app, &list, left_w, gap, 20.0, left.into(), right)
}

pub fn search(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let size = (w * 0.062).clamp(38.0, 82.0);
    let head = column![ask(app, size, GRAIN, "What do you want to hear?"), trail(5.0, l.accent)];
    let head = container(head.spacing(6)).padding(pad(6.0, edge, 0.0, edge));
    let body: El = match found(app) {
        Err(e) => container(e).padding(pad(24.0, edge, 0.0, edge)).height(Fill).into(),
        Ok(f) => {
            let gap = (w * 0.05).clamp(26.0, 72.0);
            let left = (w * 0.28).clamp(230.0, 380.0).round();
            let two = w >= 780.0 && f.top.is_some();
            let mut r = row![].spacing(gap);
            if let Some(t) = f.top.as_ref().filter(|_| two) {
                r = r.push(best(app, t, left));
            }
            let inside = if two { w - left - gap } else { w };
            let mut songs = column![].width(Fill);
            for (i, s) in f.songs.iter().take(7).enumerate() {
                let t = Track(s);
                let on = app.pb.now.as_ref().is_some_and(|n| Track(n).id() == t.id());
                let heart = row_heart(app, &t, (quiet(app), l.accent));
                let one = song(app, &t, None, inside - 36.0, on, 60.0);
                songs = songs.push((i > 0).then(|| dotted(l)));
                songs = songs.push(song_press(app, s, row![one, heart].align_y(Center)));
            }
            r = r.push(songs.push(more_songs(app, &f)));
            let mut all = column![r].spacing(56);
            if !f.albums.is_empty() {
                let way = found_all(&f.albums, "albums");
                let head = led(app, title(app, "Albums"), About::Things, &way);
                all = all.push(column![head, covers(app, &f.albums, w)].spacing(22));
            }
            if !f.playlists.is_empty() {
                let way = found_all(&f.playlists, "playlists");
                let head = led(app, title(app, "Playlists"), About::Lists, &way);
                all = all.push(column![head, strips(app, &f.playlists, w)].spacing(22));
            }
            scrolled(app, all.push(space().height(under(app))).padding(pad(28.0, edge, 0.0, edge)))
        }
    };
    column![head, answer(app, (edge, edge), body)].into()
}
fn best<'a>(app: &'a App, t: &Value, w: f32) -> El<'a> {
    let title = text(t, "title").to_string();
    let size = fits(&title, w, 2.0, 50.0).max(30.0);
    let person = text(t, "kind") == "artist";
    let fades = if person { Fades::Round(0.4) } else { Fades::Down(0.4) };
    let way = Way { fades, near: below_it(size * 2.0 + 30.0), ..PLAIN };
    let sign = if person { "user" } else { "music" };
    let pic = picture(app, text(t, "thumbnail"), (w, w), way, sign);
    let words = column![
        name(app, &title, size, 2.0),
        label(text(t, "subtitle")).size(16.0).color(quiet(app)).fill()
    ];
    tap(app, t, column![pic, words.spacing(6)].spacing(8).width(w))
}

pub fn lyrics(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let h = app.size.height - foot() - top();
    let t = top_song(app);
    let tools = container(lyric_tools(app, l.p.ink, l.accent)).width(Fill).align_x(iced::Right);
    let alone = full < 900.0;
    let pic_w = if alone { 0.0 } else { (full * 0.42).min(h * 1.15).round() };
    let inside = w - if alone { 0.0 } else { pic_w - edge - pic_w * 0.16 };
    let body: El = if sings(app) {
        let size = (inside * 0.105).min(h * 0.14).clamp(34.0, 104.0);
        let less = (size * 0.42).clamp(20.0, 36.0);
        let near = |step: i32, a: f32| {
            let c = alpha(l.p.ink, a);
            sung(app, step, less, GRAIN, (c, c)).leading(1.16).within(h * 0.15)
        };
        let now = sung(app, 0, size, GRAIN, (l.accent, l.p.ink))
            .leading(1.02)
            .voice(Voice::Develops(l.p.paper))
            .within(h * 0.5);
        column![
            space().height(Fill),
            container(near(-1, 0.42)).width(Fill),
            container(now).width(Fill),
            container(near(1, 0.75)).width(Fill),
            container(near(2, 0.5)).width(Fill),
            space().height(Fill)
        ]
        .spacing(size * 0.34)
        .width(Fill)
        .into()
    } else {
        container(verses(app)).height(Fill).into()
    };
    if alone {
        let all = column![tools, container(body).height(Fill).clip(true)];
        return container(all).padding(pad(0.0, edge, 0.0, edge)).height(Fill).into();
    }
    // The picture stands on the right and thins out towards the words.
    let pic = front(app, spot::FRONT, &t.art, (pic_w, h - 44.0), Fades::Left(0.6));
    let pic = container(to_stage(pic, Message::Poster)).width(Fill).align_x(iced::Right);
    let pic = pic.padding(pad(44.0, 0.0, 0.0, 0.0));
    let choose = film::switch(app, 260.0).map(|f| {
        let f = container(f).width(Fill).height(Fill).align_x(iced::Right).align_y(iced::Bottom);
        f.padding(pad(0.0, edge, 20.0, 0.0))
    });
    let words = container(body).width(inside).height(Fill).clip(true);
    let words = container(words).padding(pad(0.0, 0.0, 0.0, edge));
    let tools = container(tools).padding(pad(0.0, edge, 0.0, 0.0));
    stack![container(space()).width(Fill).height(Fill), pic, words].push(choose).push(tools).into()
}

pub fn player(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let h = app.size.height;
    let t = top_song(app);
    let open = Message::Stage(false);
    let more = |d: f32, room: f32| {
        let key = |n: &'static str, size: f32, msg| sign(n, size, l.p.ink, l.accent, msg);
        row![
            key("previous", 25.0, call("prev_track")),
            play_key(app, t.icon, d, toggle_play()),
            key("next", 25.0, call("next_track")),
            like(app, 23.0, (l.p.ink, l.accent, l.accent)),
            key("mic", 22.0, Message::Stage(true)),
            key("chevron-down", 24.0, Message::Stage(false)),
        ]
        .spacing(if room < 420.0 { 2 } else { 14 })
        .align_y(Center)
    };
    let choose = film::switch(app, 260.0);
    let low = h < 600.0;
    let times = || {
        row![
            label(time(app.pb.shown_position())).font(SHADE).size(17.0).color(l.p.ink),
            space::horizontal(),
            label(time(app.pb.duration)).font(SHADE).size(17.0).color(quiet(app))
        ]
    };
    if w < 620.0 || w < 1000.0 && !low {
        let d = if low { 60.0 } else { 82.0 };
        let long = if low { 44.0 } else { 74.0 };
        let lines = if w < 480.0 && !low { 2.0 } else { 1.0 };
        let size = fits(&t.title, w, lines, if lines > 1.0 { 54.0 } else { 76.0 }).max(30.0);
        let words = column![
            name(app, &t.title, size, lines),
            label(t.by.clone()).size(18.0).color(quiet(app)).fill()
        ]
        .spacing(4);
        let rest =
            d + long + size * lines + 26.0 + 24.0 + if choose.is_some() { 46.0 } else { 0.0 };
        let gaps = if low { 34.0 } else { 80.0 };
        let high = (h - rest - gaps).clamp(top() + 60.0, full * 1.15);
        let pic = front(app, spot::FRONT, &t.art, (full, high - top()), Fades::Down(0.4));
        let all = column![rolled(app, words)]
            .push(column![rule(app, long), times()].spacing(4))
            .push(more(d, w))
            .push(choose)
            .spacing(if low { 6 } else { 14 })
            .padding(pad(0.0, edge, 0.0, edge));
        return column![nav(app), to_stage(pic, open), all].into();
    }
    // The song lies along the whole lower edge.
    let long = if low { 66.0 } else { (h * 0.16).clamp(84.0, 170.0) };
    let foot = if low { 34.0 } else { 54.0 };
    let high = h - long - foot;
    let pic_w = (full * 0.66).round();
    let pic = front(app, spot::FRONT, &t.art, (pic_w, high - UP), Fades::Left(0.7));
    let left_w = w * 0.56;
    let lines = if low { 1.0 } else { 2.0 };
    let size = fits(&t.title, left_w, lines, ((high - top() - 230.0) / 1.9).clamp(44.0, 230.0));
    let size = size.max(if low { 36.0 } else { 44.0 });
    let words = column![
        name(app, &t.title, size, 2.0),
        label(t.by.clone()).size(if low { 19.0 } else { 27.0 }).color(l.p.ink).fill()
    ]
    .push(
        (!t.album.is_empty() && !low)
            .then(|| label(t.album.clone()).size(18.0).color(quiet(app)).fill()),
    )
    .spacing(if low { 6 } else { 12 });
    let left = column![rolled(app, words), more(if low { 62.0 } else { 96.0 }, left_w)]
        .push(choose)
        .push(chosen(app, 60.0).filter(|_| !low))
        .spacing(if low { 10 } else { 26 })
        .width(left_w);
    let left = container(left).height(Fill).align_y(Center).padding([0.0, edge]);
    let pic = container(to_stage(pic, open)).width(Fill).align_x(iced::Right);
    let pic = pic.padding(pad(UP, 0.0, 0.0, 0.0));
    let up = stack![pic, column![nav(app), left]].height(high);
    let song = column![rule(app, long), times()].spacing(5).padding([0.0, edge]);
    column![up, song].into()
}

pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let l = &app.look;
    let t = small(app);
    let low = s.height < 400.0;
    let beside = low && s.width >= 440.0;
    let names = |room: f32, most: f32| {
        let size = fits(&t.title, room, 1.0, most).max(24.0);
        let name = label(t.title.clone()).font(GRAIN).size(size).line_height(1.05).color(l.p.ink);
        let by = label(t.by.clone()).size(if low { 14.5 } else { 16.0 }).color(quiet(app)).fill();
        column![name.fill(), by].spacing(2)
    };
    let keys = |d: f32| {
        row![
            sign("previous", 22.0, l.p.ink, l.accent, call("prev_track")),
            play_key(app, t.icon, d, toggle_play()),
            sign("next", 22.0, l.p.ink, l.accent, call("next_track"))
        ]
        .spacing(18)
        .align_y(Center)
    };
    let open = container(enlarge(l.p.ink, l.accent)).width(Fill).align_x(iced::Right).padding(6);
    if beside {
        let px = mini_px(s);
        let room = s.width - px - 34.0;
        let pic = front(app, spot::MINI, &t.art, (px, s.height), Fades::Nowhere);
        let right = column![
            grip(names(room - 40.0, 38.0)),
            rule(app, 44.0),
            container(keys(54.0)).center_x(Fill),
            tools
        ]
        .spacing(6)
        .padding(pad(0.0, 16.0, 0.0, 0.0));
        let all = row![grip(pic), right].spacing(18).align_y(Center);
        return stack![container(all).height(Fill).align_y(Center), open].into();
    }
    let edge = 18.0;
    let w = s.width - 2.0 * edge;
    let there = app.film.there() && !low;
    let rest = small::TOOLS + if low { 142.0 } else { 224.0 } + if there { 46.0 } else { 0.0 };
    let choose = there.then(|| film::switch(app, 170.0)).flatten();
    let mut all = column![].spacing(if low { 6 } else { 10 });
    let high = s.height - rest;
    let head: Option<El> = if high >= 100.0 {
        all = all.push(grip(names(w, 46.0)));
        let pic = front(app, spot::MINI, &t.art, (s.width, high + 8.0), Fades::Down(0.4));
        Some(grip(pic))
    } else {
        // Too low for a picture above, so it stands beside the name.
        let px = 56.0;
        let pic = bare_cover(app, spot::MINI, &t.art, px, 0.0);
        let head = row![pic, names(w - px - 60.0, 32.0)].spacing(14).align_y(Center);
        all = all.push(grip(head));
        None
    };
    let all = all
        .push(rule(app, if low { 40.0 } else { 50.0 }))
        .push(container(keys(if low { 52.0 } else { 66.0 })).center_x(Fill))
        .push(choose.map(|f| container(f).center_x(Fill)))
        .push(tools);
    let up = if head.is_some() { 0.0 } else { edge };
    let all = container(all).padding(pad(up, edge, 6.0, edge)).width(Fill);
    let all = column![].push(head).push(all.height(Fill).align_y(iced::Bottom));
    stack![all, open].into()
}
/// How wide the row of small keys is in a small window.
pub fn mini_tools(s: Size) -> f32 {
    if s.height < 400.0 && s.width >= 440.0 {
        s.width - mini_px(s) - 34.0
    } else {
        s.width - 20.0
    }
}
fn mini_px(s: Size) -> f32 {
    s.height.min(s.width - 270.0).max(100.0).round()
}

/// The next song sends a wave of dots through the window.
pub fn swells(app: &App, song: &str) -> flourish::Flourish {
    let foot = if app.stage && app.poster { 0.0 } else { foot() / 2.0 };
    flourish::swells(song, foot, [app.look.accent, app.look.p.ink, app.look.p.paper])
}

/// A plate for dialogs and boxes: its lower edge runs out into dots.
pub fn based<'a>(l: &Look, content: impl Into<El<'a>>) -> El<'a> {
    let line = shade(2.0, (1.3, 0.05), 0, l.accent).size(Fill, 5.0);
    column![line, content.into()].into()
}
/// A song to come: its number, and the cover in fine dots.
pub fn place<'a>(app: &App, url: &str, n: usize) -> El<'a> {
    let l = &app.look;
    let nr = label(n.to_string()).font(GRAIN).size(if n > 99 { 15.0 } else { 20.0 });
    let nr = container(nr.line_height(1.0).color(l.p.ink_dim)).center_x(26);
    row![nr, print(app, url, 42.0, false, "music")].spacing(4).align_y(Center).into()
}
