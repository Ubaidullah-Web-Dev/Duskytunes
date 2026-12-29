//! Mercury: liquid metal on quiet paper. It holds the cover, it is the song, and it gathers wherever
//! something is touched.

use super::*;
use crate::face::{metal, CHROME, CHROME_LIGHT, SHADE};
use crate::widgets::drawn::{drawn, Moment};
use crate::widgets::scene::{scene, Kind as Pic};
use iced::widget::column;
use iced::{Padding, Point, Size};

/// How round the corners of covers are.
const ROUND: f32 = 26.0;
/// How much room the ring needs around its cover, in radii of the cover.
const WIDE: f32 = 4.0;
const HIGH: f32 = 3.36;

fn quiet(app: &App) -> Color {
    app.look.p.ink_dim
}
fn wide(app: &App) -> (f32, f32) {
    let w = super::super::home::full_width(app);
    (w, side(w))
}
fn shade(l: &Look) -> f32 {
    if l.paper_dark() {
        0.62
    } else {
        0.24
    }
}
fn title<'a>(app: &App, s: &str) -> El<'a> {
    let size = if slim(app) { 23.0 } else { 30.0 };
    label(s).font(CHROME_LIGHT).size(size).line_height(1.15).color(app.look.p.ink).fill().into()
}
/// The largest size at which this fits, and in how many lines.
fn fits(s: &str, (w, h): (f32, f32), lines: usize, most: f32) -> (f32, f32) {
    let chars = s.chars().count().max(1) as f32;
    let word = s.split_whitespace().map(|w| w.chars().count()).max().unwrap_or(1) as f32;
    (1..=lines.max(1))
        .map(|n| {
            let n = n as f32;
            let room = if n > 1.0 { n * 0.8 } else { 1.0 };
            let size = (w * room / (chars * 0.77)).min(w / (word * 0.8));
            (size.min(h / (n * 1.0)).min(most), n)
        })
        .fold((0.0, 1.0), |best, one| if one.0 > best.0 + 1.0 { one } else { best })
}
fn name<'a>(app: &App, s: &str, size: f32, lines: f32) -> El<'a> {
    let words = big(s.to_string(), size, CHROME, 0.98, app.look.p.ink, lines);
    container(words).padding(pad(0.0, 0.0, 0.0, -size * 0.04)).into()
}

// ---- what is made of metal ----

/// The cover of the song in a ring of metal. A video gets a frame of it instead.
/// `size`: the room for all of it.
pub fn ringed<'a>(app: &App, place: &'static str, url: &str, (w, h): (f32, f32)) -> El<'a> {
    let l = &app.look;
    let [dark, bright] = metal(l.accent);
    let plays = app.playing();
    let inside: El = if app.film.showing() {
        let fw = (w * 0.94).min((h - 60.0) * 16.0 / 9.0).max(40.0).round();
        let size = (fw, (fw * 9.0 / 16.0).round());
        let round = (size.1 * 0.1).clamp(14.0, 34.0);
        let film = film::cut_screen(app, place, url, size, round.into());
        let (inks, room) = ([dark, bright], (fw * 0.026).clamp(9.0, 18.0));
        let paint =
            move |m: Moment, _: &[Size]| scene(Pic::Rim, &[room, round, m.drawn, m.turned], &inks);
        let all = drawn(Pic::Rim, paint).holds(film, Point::ORIGIN).size(size.0, size.1);
        all.room(room).turns(plays).when(0.0, 1.1).into()
    } else {
        let c = (w / WIDE).min(h / HIGH).round();
        let (bw, bh) = ((c * WIDE).min(w), (c * HIGH).min(h));
        let cover = bare_cover(app, place, url, 2.0 * c, c);
        let inks = [dark, bright, Color::BLACK];
        let under = shade(l);
        let paint = move |m: Moment, _: &[Size]| {
            let p = [c, m.drawn, m.hot, m.pace, 0.0, under * m.drawn, 1.0, m.turned];
            scene(Pic::Ring, &p, &inks).live(m.pace > 0.0)
        };
        let ring = drawn(Pic::Ring, paint).size(bw, bh).flows(plays).when(0.0, 1.2);
        stack![container(cover).center(Fill), ring].width(bw).height(bh).into()
    };
    container(inside).center_x(w).center_y(h).into()
}
/// A cover that metal closes around while it is pointed at. `least`: how much of it is there anyway.
fn rimmed<'a>(l: &Look, pic: El<'a>, px: f32, round: f32, near: Padding, least: f32) -> El<'a> {
    let inks = metal(l.accent);
    let room = (px * 0.045).clamp(5.0, 14.0);
    let paint = move |m: Moment, _: &[Size]| {
        let k = least * m.drawn + (1.0 - least) * m.hot;
        scene(Pic::Rim, &[room, round, k, m.turned], &inks)
    };
    let all = drawn(Pic::Rim, paint).holds(pic, Point::ORIGIN).size(px, px);
    all.near(near).room(room).turns(false).when(0.1, 1.0).into()
}
const SHAPES: usize = 8;
fn shape<'a>(l: &Look, n: usize, px: f32, near: Padding, late: f32) -> El<'a> {
    let [dark, bright] = metal(l.accent);
    let inks = [dark, bright, alpha(Color::BLACK, shade(l))];
    let paint = move |m: Moment, _: &[Size]| {
        scene(Pic::Blob, &[n as f32, m.turned, m.hot, m.drawn, m.loud], &inks)
    };
    drawn(Pic::Blob, paint).size(px, px).near(near).turns(false).when(late, 0.8).into()
}
/// A small piece of metal for dialogs, notes and choices.
pub fn drop<'a>(l: &Look, n: usize, size: f32) -> El<'a> {
    let [dark, bright] = metal(l.accent);
    scene(Pic::Blob, &[n as f32, 0.0, 0.0, 1.0, 0.0], &[dark, bright]).size(size, size).into()
}
pub fn rail(l: &Look) -> (Rail, [Color; 3]) {
    let [dark, bright] = metal(l.accent);
    // By day it would be as light as the page.
    let bright = if l.paper_dark() { bright } else { mix(bright, l.accent, 0.34) };
    (Rail::Stream, [dark, bright, alpha(Color::BLACK, shade(l) * 0.8)])
}
fn stream(app: &App, h: f32) -> El<'_> {
    let (rail, inks) = rail(&app.look);
    seek(app, rail, h, inks)
}
/// On pages that all interfaces share.
pub fn line(app: &App, h: f32) -> El<'_> {
    stream(app, h.min(48.0))
}

// ---- pages ----

pub fn nav(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let small = w < 600.0;
    let mut r = row![].align_y(Center).spacing(match w {
        w if w < 600.0 => 16.0,
        w if w < 900.0 => 24.0,
        _ => 40.0,
    });
    if !tight(app) {
        let brand = label("Duskytunes").font(CHROME_LIGHT).size(24.0).line_height(1.0);
        r = r.push(link(brand, l.p.ink, l.accent, go(app, Page::Home)));
        r = r.push(space::horizontal());
    }
    let [dark, bright] = metal(l.accent);
    for (name, _, page) in PAGES {
        let on = here(app, page);
        let c = if on { l.p.ink } else { quiet(app) };
        let word = label(name).font(SHADE).size(if small { 16.0 } else { 17.5 });
        let word = link(word, c, l.p.ink, go(app, page));
        // A drop runs along below it and draws a line of metal behind it.
        let paint = move |m: Moment, _: &[Size]| {
            let k = 1.0 - (1.0 - m.drawn).powi(3);
            let p = [3.0, 3.0 + 26.0 * k, 5.0 * m.drawn.min(0.2) * 5.0, 2.0];
            scene(Pic::Flow, &p, &[dark, bright])
        };
        let under: El = match on {
            true => drawn(Pic::Flow, paint).size(38.0, 12.0).key(1).when(0.0, 0.6).into(),
            false => space().height(12).into(),
        };
        r = r.push(column![space().height(14), word, under].spacing(2).align_x(Center));
    }
    if tight(app) {
        r = r.push(space::horizontal());
    }
    let r = r.push(corner(app, l.p.ink, l.accent));
    container(r).padding([0.0, edge]).height(top()).width(Fill).align_y(Center).into()
}

/// The song flows along the whole upper edge of the player.
pub fn bar(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = (app.size.width, side(app.size.width));
    let t = small(app);
    let (ink, hot) = (l.p.ink, l.accent);
    let open = if app.stage { Message::Stage(false) } else { Message::Poster };
    let few = w < 740.0;
    let px = if few { 50.0 } else { 58.0 };
    let pic = bare_cover(app, spot::BAR, &t.art, px, px / 2.0);
    let words = column![
        label(t.title).font(CHROME_LIGHT).size(17.0).line_height(1.2).color(ink).fill(),
        label(t.by).size(15.0).color(quiet(app)).fill()
    ]
    .spacing(1);
    let words = to_stage(rolled(app, words), open.clone());
    let keys = row![
        back_key(app, 21.0, ink, hot),
        play_key(app, t.icon, if few { 48.0 } else { 58.0 }, toggle_play()),
        sign("next", 21.0, ink, hot, call("next_track")),
    ]
    .spacing(if few { 3 } else { 12 })
    .align_y(Center);
    let more = extras_in(app, w, ink, hot);
    let low: El = if w >= 1000.0 {
        let left = row![to_stage(pic, open), container(words).width(Fill), clock(app, 15.0)];
        let left = container(left.spacing(14).align_y(Center)).width(Fill);
        let left = left.padding(pad(0.0, 26.0, 0.0, 0.0));
        let right = container(more).width(Fill).align_x(iced::Right);
        row![left, keys, right].align_y(Center).into()
    } else {
        row![to_stage(pic, open), container(words).width(Fill), keys, more]
            .spacing(if few { 10 } else { 16 })
            .align_y(Center)
            .into()
    };
    let song = container(stream(app, 34.0)).padding([0.0, edge - 22.0]);
    let low = container(low).padding([0.0, edge]).height(Fill).align_y(Center);
    let r = column![song, low, space().height(8)].height(foot()).width(Fill);
    floor(app, l.p.paper, 0.0, r)
}

fn clock<'a>(app: &App, size: f32) -> El<'a> {
    let l = &app.look;
    let one = |s: f64, c| label(time(s)).font(SHADE).size(size).color(c);
    row![one(app.pb.shown_position(), l.p.ink), one(app.pb.duration, quiet(app))]
        .spacing(size * 0.6)
        .align_y(Center)
        .into()
}
fn keys<'a>(app: &'a App, t: &Top, d: f32, room: f32) -> El<'a> {
    let l = &app.look;
    let play = play_key(app, t.icon, d, t.play.clone());
    if app.pb.now.is_none() {
        return play;
    }
    let key = |n: &'static str, msg| sign(n, 25.0, l.p.ink, l.accent, msg);
    let mut r = row![key("previous", call("prev_track")), play, key("next", call("next_track"))]
        .spacing(if room < 360.0 { 8 } else { 18 })
        .align_y(Center)
        .push(like(app, 23.0, (l.p.ink, l.accent, l.accent)));
    if app.pb.duration > 0.0 && room >= 420.0 {
        r = r.push(clock(app, 17.0));
    }
    r.into()
}

fn hero<'a>(app: &'a App, full: f32, edge: f32) -> El<'a> {
    let l = &app.look;
    let t = top_song(app);
    let w = full - 2.0 * edge;
    let plays = app.pb.now.is_some();
    let room = (app.size.height - if plays { foot() } else { 0.0 }).max(320.0);
    let own = chosen(app, 56.0);
    let open = if plays { Message::Poster } else { t.play.clone() };
    let by = |size: f32| label(t.by.clone()).size(size).color(l.p.ink).fill();
    if full < 860.0 {
        let (size, lines) = fits(&t.title, (w, 150.0), 2, 68.0);
        let size = size.max(26.0);
        let choose = film::switch(app, 260.0);
        let rest = lines * size + 30.0 + 80.0 + 3.0 * 16.0 + 24.0;
        let rest = rest + if choose.is_some() { 50.0 } else { 0.0 };
        let high = (room - rest - top()).clamp(170.0, full * 0.84);
        let pic = ringed(app, spot::FRONT, &t.art, (full, high));
        let words = column![name(app, &t.title, size, lines), by(18.0)].spacing(6);
        let words = column![rolled(app, words), keys(app, &t, 74.0, w)]
            .push(choose)
            .push(own)
            .spacing(16)
            .padding(pad(0.0, edge, 0.0, edge));
        return column![nav(app), to_stage(pic, open), words].into();
    }
    // The next row should be seen below it.
    let high = if room >= 640.0 { (room - 92.0).min(860.0) } else { room };
    // The ring may reach up beside the names of the pages, there is nothing on that side.
    let pic_w = (w * 0.5).round();
    let pic_h = high - top() * 0.72;
    let pic = ringed(app, spot::FRONT, &t.art, (pic_w, pic_h));
    let switch = film::switch(app, 260.0).filter(|_| high >= 420.0);
    let d = if high < 400.0 { 68.0 } else { 90.0 };
    let spare = high - top() - d - 28.0 - 34.0 - 72.0
        + if switch.is_some() { -54.0 } else { 0.0 }
        + if own.is_some() { -78.0 } else { 0.0 };
    let left_w = w - pic_w - 20.0;
    let (size, lines) = fits(&t.title, (left_w, spare), 3, 132.0);
    let size = size.max(32.0);
    let words = column![name(app, &t.title, size, lines), by((size * 0.24).clamp(19.0, 27.0))]
        .spacing((size * 0.16).max(8.0));
    let hello = label(t.hello).size(20.0).color(quiet(app));
    let left = column![hello, rolled(app, words), keys(app, &t, d, left_w)]
        .push(switch)
        .push(own)
        .spacing(if high < 460.0 { 10 } else { 24 })
        .width(left_w);
    let left = container(left).height(Fill).align_y(Center).padding([0.0, edge]);
    let pic = container(to_stage(pic, open)).width(Fill).align_x(iced::Right);
    let pic = pic.padding(pad(top() * 0.72, edge - 10.0, 0.0, 0.0));
    stack![pic, column![nav(app), left]].height(high).into()
}

fn below<'a>(app: &App, it: &Value, w: f32) -> El<'a> {
    let l = &app.look;
    column![
        label(text(it, "title"))
            .font(CHROME_LIGHT)
            .size(16.0)
            .line_height(1.2)
            .color(l.p.ink)
            .fill(),
        label(text(it, "subtitle")).size(15.0).color(quiet(app)).fill()
    ]
    .spacing(2)
    .width(w)
    .into()
}
fn below_it(h: f32) -> Padding {
    pad(0.0, 0.0, h, 0.0)
}
fn card<'a>(app: &'a App, it: &Value, px: f32, least: f32) -> El<'a> {
    let person = text(it, "kind") == "artist";
    let round = if person { px / 2.0 } else { ROUND.min(px * 0.16) };
    let pic = rimmed(&app.look, cover(app, it, px, round), px, round, below_it(60.0), least);
    tap(app, it, column![pic, below(app, it, px)].spacing(14).width(px))
}
fn covers<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let gap = 26.0;
    let (n, cell) = columns(w, 172.0, gap, 6);
    let some = if n >= 4 { n } else { (n * 2).max(2) };
    let cards = all.iter().take(some).map(|it| card(app, it, cell, 0.0));
    table(cards.collect(), n, cell, gap, 30.0)
}
/// One large playlist in metal, and small ones beside it that end where it ends.
fn poured<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let (gap, low, words) = (26.0, 26.0, 56.0);
    let most = match w {
        w if w >= 1500.0 => 4,
        w if w >= 960.0 => 3,
        w if w >= 720.0 => 2,
        _ => 0,
    };
    let n = most.min(all.len().saturating_sub(1) / 2);
    if n < 2 {
        return covers(app, all, w);
    }
    let k = n as f32;
    // Two small ones with their words are as high as the large one with its own.
    let less = (low + words) / 2.0;
    let large = ((w + k * (less - gap)) / (1.0 + k / 2.0)).min(620.0).floor();
    let little = (large / 2.0 - less).floor();
    let rest = all[1..].iter().take(n * 2).map(|it| card(app, it, little, 0.0));
    row![card(app, &all[0], large, 0.72), table(rest.collect(), n, little, gap, low)]
        .spacing(gap)
        .into()
}
/// Everybody hangs on one string of metal.
fn strung<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let n = columns(w, 142.0, 14.0, 8).0.min(all.len().max(1));
    let pitch = (w / n as f32).min(260.0).floor();
    let px = (pitch * 0.74).min(176.0).round();
    let inks = metal(l.accent);
    let cards = all.iter().take(n).enumerate().map(|(i, a)| {
        let paint = move |m: Moment, _: &[Size]| {
            let (first, last) = (f32::from(i == 0), f32::from(i + 1 == n));
            let k = 1.0 - (1.0 - m.drawn).powi(3);
            let p = [px / 2.0, m.hot, k, m.turned, first, last, i as f32];
            scene(Pic::Strand, &p, &inks)
        };
        let high = px + 34.0;
        let pic = container(cover(app, a, px, px / 2.0)).center(Fill);
        let pic = drawn(Pic::Strand, paint)
            .holds(pic, Point::ORIGIN)
            .size(pitch, high)
            .near(below_it(30.0))
            .turns(false)
            .when(0.09 * i as f32, 0.7);
        let name = label(text(a, "title")).font(CHROME_LIGHT).size(16.0).line_height(1.2);
        let name = container(name.color(l.p.ink)).center_x(Fill).padding([0, 8]).clip(true);
        tap_still(app, a, column![pic, name].width(pitch))
    });
    let one = row(cards.collect::<Vec<_>>());
    container(one).center_x(Fill).into()
}

/// One song: its number, a round cover, its name, who made it, and how long it is.
fn song<'a>(app: &App, t: &Track, n: Option<usize>, w: f32, plays: bool, h: f32) -> El<'a> {
    let l = &app.look;
    let ink = if plays { l.accent } else { l.p.ink };
    let name = label(t.title()).font(CHROME_LIGHT).size(16.0).line_height(1.2).color(ink).fill();
    let by = label(t.artists()).size(15.0).color(quiet(app)).fill();
    let words: El = if w < 620.0 {
        column![name, by].spacing(1).width(Fill).into()
    } else {
        row![container(name).width(Fill), container(by).width(Fill)]
            .spacing(24)
            .align_y(Center)
            .into()
    };
    let px = (h - 16.0).min(46.0);
    let nr = n.map(|n| {
        let on: El = if plays {
            sounding(app, 21.0, l.accent)
        } else {
            label((n + 1).to_string()).font(SHADE).size(15.5).color(quiet(app)).into()
        };
        container(on).center_x(if slim(app) { 26 } else { 34 })
    });
    let pic = artwork(app, &t.thumbnail(), px, px / 2.0, "music");
    let length = label(t.duration()).font(SHADE).size(15.0).color(quiet(app));
    let r = row![].push(nr).push(pic).push(container(words).width(Fill)).push(length);
    container(r.spacing(14).align_y(Center))
        .padding([0, 14])
        .height(h)
        .width(Fill)
        .clip(true)
        .into()
}
fn songs<'a>(app: &'a App, d: &Day, w: f32) -> El<'a> {
    let gap = 44.0;
    let two = w >= 900.0;
    let cell = if two { ((w - gap) / 2.0).floor() } else { w };
    let n = d.songs.1.len().min(if two { 10 } else { 6 });
    let half = if two { n.div_ceil(2) } else { n };
    let part = |from: usize, to: usize| {
        let all = (from..to).map(|i| {
            let it = crate::ids::as_song(&d.songs.1[i]);
            let t = Track(&it);
            let plays = app.pb.now.as_ref().is_some_and(|n| Track(n).id() == t.id());
            tap_song(app, &d.songs, i, wave(song(app, &t, Some(i), cell, plays, 64.0)))
        });
        iced::widget::Column::with_children(all).spacing(4).width(cell)
    };
    row![part(0, half)].push((half < n).then(|| part(half, n))).spacing(gap).into()
}

/// Every mood is another shape that metal takes.
fn moods<'a>(app: &'a App, d: &Day, w: f32) -> El<'a> {
    let l = &app.look;
    let gap = 18.0;
    let (n, cell) = columns(w, 132.0, gap, 8);
    let some = if n >= 6 { n } else { n * 2 };
    let all: Vec<_> = d.moods.iter().take(some).collect();
    let which = apart(all.iter().map(|m| number(&m.0) as usize % SHAPES), SHAPES);
    let px = (cell * 0.84).min(156.0).round();
    let edge = (cell - px) / 2.0;
    let cards = all.into_iter().zip(which).enumerate().map(|(i, (m, which))| {
        let pic = shape(l, which, px, pad(0.0, edge, 44.0, edge), 0.07 * i as f32);
        let word = label(m.0.clone()).font(CHROME_LIGHT).size(16.0).line_height(1.2);
        let word = container(word.color(l.p.ink)).center_x(Fill).clip(true);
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
        let (ground, ink) = if on { (l.p.ink, l.p.paper) } else { (alpha(l.p.ink, 0.07), l.p.ink) };
        let word = label(name.clone()).font(CHROME_LIGHT).size(16.0).line_height(1.2);
        let word = link(word, ink, if on { ink } else { l.accent }, mood_msg(d, i));
        container(word).padding([10, 18]).style(plate_bare(ground, 20.0)).into()
    });
    row(all.collect::<Vec<_>>()).spacing(10).wrap().vertical_spacing(10).into()
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let head = |name: &str, about: About, way: &Option<Message>, body: El<'a>| -> El<'a> {
        let all = column![led(app, title(app, name), about, way), body].spacing(24);
        container(all).padding([0.0, edge]).into()
    };
    let mut all = column![].spacing(68).width(Fill);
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
        all = all.push(head(name, About::Lists, &d.ways.mixes, poured(app, &d.mixes.1, w)));
    }
    if !d.artists.is_empty() {
        let body = strung(app, &d.artists, w);
        all = all.push(head("On your string", About::People, &d.ways.artists, body));
    }
    if d.songs.1.len() >= 3 {
        all = all.push(head("Songs for now", About::Things, &d.ways.songs, songs(app, d, w)));
    }
    if !d.moods.is_empty() {
        all = all.push(head("Take any shape", About::Things, &None, moods(app, d, w)));
    }
    if d.fresh.1.len() >= 2 {
        let body = covers(app, &d.fresh.1, w);
        all = all.push(head("Freshly poured", About::Things, &d.ways.fresh, body));
    }
    if d.has_more(app) {
        all = all.push(container(d.more(app)).padding([0.0, edge]));
    }
    column![hero(app, full, edge), space().height(26), all].into()
}

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let room = app.size.height - top() - if app.pb.now.is_some() { foot() } else { 0.0 };
    let left_w = (full * 0.27).clamp(240.0, 400.0).round();
    // The keys below must be there without scrolling.
    let px = left_w.min(room - 260.0).round();
    let pic = (px >= 90.0).then(|| {
        let round = ROUND.min(px * 0.16);
        let art = artwork(app, list.art, px - 20.0, round, "playlist");
        let art = rimmed(l, art, px - 20.0, round, Padding::ZERO, 0.72);
        container(art).padding(10)
    });
    let (size, lines) = fits(list.title, (left_w, 96.0), 3, 46.0);
    let words = column![
        name(app, list.title, size.max(23.0), lines),
        label(list.meta.clone()).size(16.0).color(quiet(app)).fill()
    ]
    .spacing(8);
    let mix_ = Message::PlayFrom(None, Some(true));
    let keys = row![
        play_key(app, "play", 74.0, Message::PlayFrom(None, Some(false))),
        sign("shuffle", 23.0, l.p.ink, l.accent, mix_),
        list.more(app),
    ]
    .spacing(12)
    .align_y(Center);
    let filter = super::super::media::filter(app, "Find a song");
    let left = column![].push(pic).push(words).push(keys).push(filter).spacing(14).width(left_w);
    let gap = (full * 0.045).clamp(26.0, 72.0);
    let w = full - 2.0 * edge - left_w - gap;
    let h = 64.0;
    let right = list.rows(app, h, |i| {
        let t = list.song(i);
        let on = list.plays(app, i);
        let heart = row_heart(app, &t, (quiet(app), l.accent));
        let r = row![song(app, &t, Some(i), w - 36.0, on, h), heart].align_y(Center);
        list.press(app, i, container(hovered_row(l, r)).height(h))
    });
    beside(app, &list, left_w, gap, 20.0, left.into(), right)
}

pub fn search(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let size = (w * 0.044).clamp(24.0, 56.0);
    let [dark, bright] = metal(l.accent);
    let long = w.min(1600.0);
    // What is typed lets the metal below it run further.
    let typed = app.search.query.chars().count() as f32;
    let far = (typed * size * 0.62 + size).min(long - 24.0);
    let paint = move |m: Moment, _: &[Size]| {
        let p = [12.0, 12.0 + (far - 12.0).max(0.0) * m.drawn, 8.0, 2.4];
        scene(Pic::Flow, &p, &[dark, bright, alpha(bright, 0.0)])
    };
    let under_it = drawn(Pic::Flow, paint).size(long, 24.0).when(0.0, 0.6);
    let head = column![ask(app, size, CHROME, "What should flow?"), under_it];
    let head = container(head.spacing(2)).padding(pad(8.0, edge, 0.0, edge));
    let body: El = match found(app) {
        Err(e) => container(e).padding(pad(24.0, edge, 0.0, edge)).height(Fill).into(),
        Ok(f) => {
            let gap = (w * 0.05).clamp(26.0, 72.0);
            let left = (w * 0.27).clamp(220.0, 360.0).round();
            let two = w >= 780.0 && f.top.is_some();
            let mut r = row![].spacing(gap);
            if let Some(t) = f.top.as_ref().filter(|_| two) {
                r = r.push(best(app, t, left));
            }
            let inside = if two { w - left - gap } else { w };
            let mut songs = column![].width(Fill).spacing(3);
            for s in f.songs.iter().take(7) {
                let t = Track(s);
                let on = app.pb.now.as_ref().is_some_and(|n| Track(n).id() == t.id());
                let heart = row_heart(app, &t, (quiet(app), l.accent));
                let one = song(app, &t, None, inside - 36.0, on, 60.0);
                songs = songs.push(song_press(app, s, row![one, heart].align_y(Center)));
            }
            r = r.push(songs.push(more_songs(app, &f)));
            let mut all = column![r].spacing(56);
            if !f.artists.is_empty() {
                let way = found_all(&f.artists, "artists");
                let head = led(app, title(app, "Artists"), About::People, &way);
                all = all.push(column![head, strung(app, &f.artists, w)].spacing(22));
            }
            if !f.albums.is_empty() {
                let way = found_all(&f.albums, "albums");
                let head = led(app, title(app, "Albums"), About::Things, &way);
                all = all.push(column![head, covers(app, &f.albums, w)].spacing(22));
            }
            if !f.playlists.is_empty() {
                let way = found_all(&f.playlists, "playlists");
                let head = led(app, title(app, "Playlists"), About::Lists, &way);
                all = all.push(column![head, covers(app, &f.playlists, w)].spacing(22));
            }
            scrolled(app, all.push(space().height(under(app))).padding(pad(26.0, edge, 0.0, edge)))
        }
    };
    column![head, answer(app, (edge, edge), body)].into()
}
fn best<'a>(app: &'a App, t: &Value, w: f32) -> El<'a> {
    let title = text(t, "title").to_string();
    let (size, lines) = fits(&title, (w, 100.0), 2, 40.0);
    let person = text(t, "kind") == "artist";
    let px = w - 20.0;
    let round = if person { px / 2.0 } else { ROUND };
    let pic = rimmed(&app.look, cover(app, t, px, round), px, round, below_it(90.0), 0.72);
    let words = column![
        name(app, &title, size.max(22.0), lines),
        label(text(t, "subtitle")).size(16.0).color(quiet(app)).fill()
    ];
    let all = column![container(pic).padding(10), words.spacing(6)].spacing(8).width(w);
    tap(app, t, all)
}

pub fn lyrics(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let h = app.size.height - foot() - top();
    let t = top_song(app);
    let tools = container(lyric_tools(app, l.p.ink, l.accent)).width(Fill).align_x(iced::Right);
    let alone = full < 900.0;
    let pic_w = if alone { 0.0 } else { (w * 0.4).min(h * 1.15).round() };
    let inside = w - if alone { 0.0 } else { pic_w + 24.0 };
    let body: El = if sings(app) {
        let size = (inside * 0.074).min(h * 0.12).clamp(27.0, 76.0);
        let less = (size * 0.46).clamp(18.0, 32.0);
        let near = |step: i32, a: f32| {
            let c = alpha(l.p.ink, a);
            sung(app, step, less, CHROME_LIGHT, (c, c)).leading(1.2).within(h * 0.15)
        };
        let now = sung(app, 0, size, CHROME, (l.p.ink, alpha(l.p.ink, 0.26)))
            .leading(1.08)
            .voice(poured_voice(l))
            .within(h * 0.5);
        column![
            space().height(Fill),
            container(near(-1, 0.4)).width(Fill),
            container(now).width(Fill),
            container(near(1, 0.75)).width(Fill),
            container(near(2, 0.5)).width(Fill),
            space().height(Fill)
        ]
        .spacing(size * 0.42)
        .width(Fill)
        .into()
    } else {
        container(verses(app)).height(Fill).into()
    };
    if alone {
        let all = column![tools, container(body).height(Fill).clip(true)];
        return container(all).padding(pad(0.0, edge, 0.0, edge)).height(Fill).into();
    }
    let room = h - 44.0;
    let choose = film::switch(app, 260.0);
    let pic_h = (room - if choose.is_some() { 60.0 } else { 0.0 }).min(pic_w * 1.1);
    let pic = to_stage(ringed(app, spot::FRONT, &t.art, (pic_w, pic_h)), Message::Poster);
    let pic = column![pic].push(choose).spacing(10).align_x(Center);
    let words = container(body).width(Fill).height(Fill).clip(true);
    let all = row![words, container(pic).height(Fill).align_y(Center)].spacing(24);
    container(column![tools.height(44), all]).padding([0.0, edge]).height(Fill).into()
}
/// The tones of the letters that are sung: dark metal on bright paper, and the other way around.
fn poured_voice(l: &Look) -> Voice {
    let [dark, bright] = metal(l.accent);
    if l.paper_dark() {
        Voice::Pours(mix(dark, bright, 0.42), bright)
    } else {
        Voice::Pours(dark, mix(dark, bright, 0.46))
    }
}

pub fn player(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let h = app.size.height;
    let t = top_song(app);
    let open = Message::Stage(false);
    let key = |n: &'static str, size: f32, msg| sign(n, size, l.p.ink, l.accent, msg);
    let low = h < 600.0;
    let choose = film::switch(app, 260.0);
    let times = || {
        row![
            label(time(app.pb.shown_position())).font(SHADE).size(16.5).color(l.p.ink),
            space::horizontal(),
            label(time(app.pb.duration)).font(SHADE).size(16.5).color(quiet(app))
        ]
    };
    let song = |high: f32| {
        let line = container(stream(app, high)).padding([0.0, edge - 22.0]);
        column![line, container(times()).padding([0.0, edge])]
    };
    let main = |d: f32| {
        row![
            key("previous", 26.0, call("prev_track")),
            play_key(app, t.icon, d, toggle_play()),
            key("next", 26.0, call("next_track")),
        ]
        .align_y(Center)
    };
    let rest = || {
        row![
            like(app, 23.0, (l.p.ink, l.accent, l.accent)),
            key("mic", 22.0, Message::Stage(true)),
            key("chevron-down", 24.0, Message::Stage(false)),
        ]
        .align_y(Center)
    };
    if w < 860.0 {
        let d = if low { 58.0 } else { 80.0 };
        let long = if low { 38.0 } else { 52.0 };
        let (size, lines) = fits(&t.title, (w, 96.0), if low { 1 } else { 2 }, 56.0);
        let size = size.max(24.0);
        let words = column![
            name(app, &t.title, size, lines),
            label(t.by.clone()).size(17.0).color(quiet(app)).fill()
        ]
        .spacing(5);
        let below =
            d + long + size * lines + 28.0 + 24.0 + if choose.is_some() { 46.0 } else { 0.0 };
        let gaps = if low { 34.0 } else { 74.0 };
        let high = (h - below - gaps - top()).clamp(110.0, full);
        let pic = ringed(app, spot::FRONT, &t.art, (full, high));
        let keys = if w < 420.0 {
            row![main(d).spacing(4), space::horizontal(), rest()]
        } else {
            row![main(d).spacing(14), space::horizontal(), rest().spacing(8)]
        };
        let all = column![container(rolled(app, words)).padding([0.0, edge]), song(long)]
            .push(container(keys.align_y(Center)).padding([0.0, edge]))
            .push(choose.map(|c| container(c).padding([0.0, edge])))
            .spacing(if low { 6 } else { 14 });
        return column![nav(app), to_stage(pic, open), all].into();
    }
    // The ring stands in the middle, and the song flows through below it from edge to edge.
    let long = if low { 44.0 } else { 62.0 };
    let foot = if low { 84.0 } else { 128.0 };
    let high = h - long - 22.0 - foot;
    let up = top() * if low { 0.3 } else { 0.5 };
    let pic = ringed(app, spot::FRONT, &t.art, (w * 0.6, high - up));
    let pic = container(to_stage(pic, open)).center_x(Fill).padding(pad(up, 0.0, 0.0, 0.0));
    let choose = choose.map(|c| {
        let c = container(c).width(Fill).height(Fill).align_x(iced::Right).align_y(iced::Bottom);
        c.padding(pad(0.0, edge, 8.0, 0.0))
    });
    let own = chosen(app, 56.0).filter(|_| !low).map(|c| {
        let c = container(container(c).width(w * 0.2)).height(Fill).align_y(iced::Bottom);
        c.padding(pad(0.0, 0.0, 8.0, edge))
    });
    let up = stack![pic, nav(app)].push(own).push(choose).width(Fill).height(high);
    let side_w = (w - 260.0) / 2.0;
    let (size, lines) = fits(&t.title, (side_w, foot - 50.0), if low { 1 } else { 2 }, 44.0);
    let words = column![
        name(app, &t.title, size.max(20.0), lines),
        label(t.by.clone()).size(17.0).color(quiet(app)).fill()
    ]
    .spacing(5);
    let keys = main(if low { 62.0 } else { 88.0 }).spacing(20);
    let under = row![
        container(rolled(app, words)).width(side_w),
        container(keys).center_x(Fill),
        container(rest().spacing(16)).width(side_w).align_x(iced::Right)
    ]
    .align_y(Center);
    let under = container(under).padding([0.0, edge]).height(foot).align_y(Center);
    column![up, song(long), under].into()
}

pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let l = &app.look;
    let t = small(app);
    let low = s.height < 400.0;
    let beside = low && s.width >= 440.0;
    let names = |room: f32, most: f32, middle: bool| {
        let size = fits(&t.title, (room, most), 1, most).0.max(18.0);
        let name = label(t.title.clone()).font(CHROME_LIGHT).size(size).line_height(1.15);
        let name = name.color(l.p.ink);
        let by = label(t.by.clone()).size(if low { 14.5 } else { 15.5 }).color(quiet(app));
        let one = |e: Label| match middle {
            true => container(e).center_x(Fill).clip(true),
            false => container(e.fill()).width(Fill),
        };
        column![one(name), one(by)].spacing(2)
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
        let pic = ringed(app, spot::MINI, &t.art, (px, s.height - 12.0));
        let right = column![
            grip(names(s.width - px - 70.0, 28.0, false)),
            stream(app, 34.0),
            container(keys(54.0)).center_x(Fill),
            tools
        ]
        .spacing(6)
        .padding(pad(0.0, 16.0, 0.0, 0.0));
        let all = row![grip(pic), right].spacing(6).align_y(Center);
        return stack![container(all).height(Fill).align_y(Center), open].into();
    }
    let edge = 18.0;
    let w = s.width - 2.0 * edge;
    let there = app.film.there() && !low;
    let rest = small::TOOLS + if low { 150.0 } else { 212.0 } + if there { 46.0 } else { 0.0 };
    let choose = there.then(|| film::switch(app, 170.0)).flatten();
    let mut all = column![].spacing(if low { 6 } else { 10 });
    let high = s.height - rest;
    let head: Option<El> = if high >= 120.0 {
        all = all.push(grip(names(w, 32.0, true)));
        Some(grip(ringed(app, spot::MINI, &t.art, (s.width, high))))
    } else {
        // Too low for the ring, so the cover stands beside the name.
        let px = 56.0;
        let pic = bare_cover(app, spot::MINI, &t.art, px, px / 2.0);
        let head = row![pic, names(w - px - 60.0, 24.0, false)].spacing(14).align_y(Center);
        all = all.push(grip(head));
        None
    };
    let all = all
        .push(stream(app, if low { 32.0 } else { 38.0 }))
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
        s.width - mini_px(s) - 22.0
    } else {
        s.width - 20.0
    }
}
fn mini_px(s: Size) -> f32 {
    (s.height * 1.1).min(s.width - 250.0).max(100.0).round()
}

/// The next song runs out from the player and breaks into drops.
pub fn splashes(app: &App, song: &str) -> flourish::Flourish {
    let up = if app.stage && app.poster { app.size.height * 0.56 } else { foot() * 0.42 };
    flourish::splashes(song, up, metal(app.look.accent))
}
