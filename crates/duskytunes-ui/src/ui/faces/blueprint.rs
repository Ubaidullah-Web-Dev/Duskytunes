//! Blueprint: a technical drawing. Everything is drawn with one pen on blue paper, and measured.

use super::*;
use crate::face::{PLAN, PLAN_BOLD};
use crate::widgets::drawn::{drawn, Drawn, Hub, Word};
use crate::widgets::scene::{scene, Kind as Pic};
use iced::widget::column;
use iced::{Point, Size};

fn quiet(app: &App) -> Color {
    app.look.p.ink_dim
}
fn wide(app: &App) -> (f32, f32) {
    let w = super::super::home::full_width(app);
    (w, side(w))
}
/// The line of tables and frames, and the finer one of what only helps.
pub fn line_of(l: &Look) -> Color {
    alpha(l.p.ink, 0.62)
}
fn fine(l: &Look) -> Color {
    alpha(l.p.ink, 0.5)
}
/// The strip along the lower edge.
pub fn edge_of(l: &Look) -> Color {
    l.p.paper_lift
}
/// How strong the squares are.
pub fn grid(l: &Look) -> Color {
    alpha(l.p.ink, if l.paper_dark() { 0.17 } else { 0.13 })
}
pub fn paper<'a>(l: &Look, ground: Color) -> El<'a> {
    scene(Pic::Paper, &[20.0, 100.0], &[ground, grid(l)]).into()
}

/// The mark of a middle: a circle with two lines through it.
pub fn centre<'a>(size: f32, c: Color) -> El<'a> {
    scene(Pic::Round, &[size * 0.26, 1.0], &[c, c]).size(size, size).into()
}
/// A box that is ticked with its own lines.
pub fn tick<'a>(size: f32, c: Color) -> El<'a> {
    scene(Pic::Crossed, &[3.0, 3.0, 1.0, 1.6], &[c, c]).size(size, size).into()
}
/// The song that plays has the marks of a sheet around its cover.
pub fn cornered<'a>(l: &Look, pic: El<'a>, px: f32) -> El<'a> {
    let c = l.accent;
    let paint = move |m: crate::widgets::drawn::Moment, _: &[Size]| {
        scene(Pic::Crossed, &[5.0, 5.0, m.drawn, 1.6], &[c, Color::TRANSPARENT])
    };
    let all = drawn(Pic::Crossed, paint).size(px, px).room(5.0).when(0.0, 0.5);
    container(all.holds(pic, Point::ORIGIN)).padding(5).into()
}
/// A song to come: its number in a ring, and a line that leads to the cover.
pub fn place<'a>(app: &App, url: &str, n: usize) -> El<'a> {
    let l = &app.look;
    let (line, ink) = (alpha(l.p.ink, 0.6), l.p.ink);
    let size = if n > 99 { 10.0 } else { 12.5 };
    let nr = label(n.to_string()).font(PLAN).size(size).line_height(1.0).color(ink);
    let ring = container(nr).center(23).style(plate(Color::TRANSPARENT, line, 11.5));
    let to = container(space()).width(5).height(1).style(bg(line));
    row![ring, to, cover(app, url, 40.0, "music")].align_y(Center).into()
}

pub fn ruler(l: &Look, ground: Color) -> (Rail, [Color; 3]) {
    (Rail::Minutes { ground }, [l.accent, l.p.ink, l.accent])
}
fn rule(app: &App, h: f32, ground: Color) -> El<'_> {
    let (rail, inks) = ruler(&app.look, ground);
    seek(app, rail, h, inks)
}
/// On pages that all interfaces share.
pub fn line(app: &App, h: f32) -> El<'_> {
    rule(app, h.min(56.0), app.look.p.paper)
}

fn title<'a>(app: &App, s: &str) -> El<'a> {
    let size = if slim(app) { 26.0 } else { 32.0 };
    label(s).font(PLAN).size(size).color(app.look.p.ink).fill().into()
}
/// The largest size at which this fits into `lines` lines.
fn fits(s: &str, w: f32, lines: f32, most: f32) -> f32 {
    let chars = s.chars().count().max(1) as f32;
    let word = s.split_whitespace().map(|w| w.chars().count()).max().unwrap_or(1) as f32;
    let room = if lines > 1.0 { lines * 0.8 } else { 1.0 };
    (w * room / (chars * 0.56)).min(w / (word * 0.62)).min(most)
}

/// A line with an arrow at both ends and a word in its middle.
fn measure<'a>(word: String, size: f32, c: Color, key: u64) -> Drawn<'a> {
    let paint = move |m: crate::widgets::drawn::Moment, w: &[Size]| {
        let gap = w.first().map_or(0.0, |w| w.width / 2.0 + 7.0);
        scene(Pic::Dim, &[gap, m.drawn], &[c])
    };
    let word = Word { text: word, size, font: PLAN, ink: c, at: ((0.5, 0.5), (0.0, 0.0)) };
    drawn(Pic::Dim, paint).word(word).size(Fill, size * 1.6).key(key).when(0.25, 0.6)
}
fn spoken(s: f64) -> String {
    let s = s.round().max(0.0) as u64;
    match (s / 3600, s / 60 % 60, s % 60) {
        (0, 0, s) => format!("{s} s"),
        (0, m, s) => format!("{m} min {s} s"),
        (h, m, _) => format!("{h} h {m} min"),
    }
}

/// How far the measures are away. The words on them must not touch the frame.
fn away_of(out: f32) -> f32 {
    out.max(30.0)
}
/// What a frame needs around the picture: left and above, right and below.
fn frame_room(px: f32, measured: bool) -> (f32, f32) {
    let out = if px < 200.0 { 20.0 } else { 34.0 };
    (out, if measured { away_of(out) + 26.0 } else { out })
}
/// A picture with a frame, the lines that lead away from its corners, and its two measures.
fn framed<'a>(
    app: &App,
    pic: El<'a>,
    (w, h): (f32, f32),
    says: Option<[String; 2]>,
    key: u64,
) -> El<'a> {
    let l = &app.look;
    let (out, more) = frame_room(w.min(h), says.is_some());
    let (ink, thin) = (l.p.ink, fine(l));
    let away = if says.is_some() { away_of(out) } else { 0.0 };
    let paint = move |m: crate::widgets::drawn::Moment, s: &[Size]| {
        let gap = |i: usize| match (s.get(i), i) {
            (Some(s), 0) => s.width / 2.0 + 8.0,
            (Some(s), _) => s.height / 2.0 + 4.0,
            _ => 0.0,
        };
        let p = [out, out, w, h, m.drawn, gap(0), gap(1), away];
        scene(Pic::Edges, &p, &[ink, thin])
    };
    let mut d = drawn(Pic::Edges, paint)
        .size(w + out + more, h + out + more)
        .holds(pic, Point::new(out, out))
        .key(key)
        .when(0.0, 1.0);
    let size = if w < 200.0 { 13.0 } else { 15.0 };
    let half = (w / 2.0, h / 2.0);
    let at = [(out + half.0, out + h + away), (out + w + away, out + half.1)];
    for (text, by) in says.into_iter().flatten().zip(at) {
        d = d.word(Word { text, size, font: PLAN, ink, at: ((0.0, 0.0), by) });
    }
    d.into()
}
/// The cover or the film of the song, measured, in this much room.
fn plate_of<'a>(app: &'a App, name: &'static str, url: &str, room: Size, open: Message) -> El<'a> {
    let film = app.film.showing();
    let roomy = room.width.min(room.height) >= 230.0;
    let (out, more) = frame_room(room.width.min(room.height), roomy);
    let (w, h) = (room.width - out - more, room.height - out - more);
    let px = if film { (w / 1.42).min(h / 0.8) } else { w.min(h) }.max(40.0).floor();
    let pic = bare_cover(app, name, url, px, 0.0);
    let size = if film { film::size(app, px) } else { (px, px) };
    let says = roomy.then(|| match film {
        // The shape of a film, and the size of a record.
        true => ["16".into(), "9".into()],
        false => ["12 in".into(), "12 in".into()],
    });
    let key = number(url) as u64 * 2 + u64::from(film);
    framed(app, to_stage(pic, open), size, says, key)
}

/// A box with a thin line. Under the pointer its lines run on over the corners.
fn boxed<'a>(l: &Look, (w, h): (f32, f32), below: f32) -> Drawn<'a> {
    const ROOM: f32 = 12.0;
    let (ink, hot) = (line_of(l), l.p.ink);
    let paint = move |m: crate::widgets::drawn::Moment, _: &[Size]| {
        let c = mix(ink, hot, m.hot);
        let p = [ROOM, 10.0 * m.hot, m.drawn, 1.3 + 0.5 * m.hot];
        scene(Pic::Crossed, &p, &[c, alpha(hot, 0.07 * m.hot)])
    };
    drawn(Pic::Crossed, paint).size(w, h).room(ROOM).near(pad(0.0, 0.0, below, 0.0)).when(0.0, 0.5)
}
pub fn bordered<'a>(l: &Look, pic: El<'a>, gap: f32) -> El<'a> {
    let line = line_of(l);
    container(pic).padding(gap).style(plate(Color::TRANSPARENT, line, 0.0)).into()
}
/// A cover in a box, with a little paper between them.
pub fn cover<'a>(app: &App, url: &str, px: f32, sign: &str) -> El<'a> {
    let gap = (px * 0.04).round().clamp(3.0, 9.0);
    let pic = plain_art(app, url, px - 2.0 * gap, 0.0, sign);
    bordered(&app.look, pic, gap)
}
/// The song that plays, in a room `px` wide and high.
pub fn held<'a>(app: &App, name: &'static str, px: f32) -> El<'a> {
    let url = app.pb.now.as_ref().map(|n| Track(n).thumbnail()).unwrap_or_default();
    if app.film.showing() {
        return playing_cover(app, name, &url, px, 0.0);
    }
    let (out, _) = frame_room(px, false);
    let p = (px - 2.0 * out).round();
    let pic = playing_cover(app, name, &url, p, 0.0);
    framed(app, pic, (p, p), None, number(&url) as u64)
}

/// The eight things that are drawn here, and how wide they are.
const THINGS: [&str; 8] =
    ["430 mm", "210 mm", "180 mm", "62 mm", "102 mm", "390 mm", "280 mm", "115 mm"];
fn thing_of(title: &str) -> usize {
    number(title) as usize % THINGS.len()
}
fn figure<'a>(l: &Look, n: usize, px: f32, near: iced::Padding, runs: bool, late: f32) -> El<'a> {
    let ink = l.p.ink;
    let paint = move |m: crate::widgets::drawn::Moment, _: &[Size]| {
        scene(Pic::Draft, &[n as f32, m.drawn, m.turned, m.loud], &[ink])
    };
    drawn(Pic::Draft, paint)
        .size(px, px)
        .key(n as u64)
        .near(near)
        .turns(runs)
        .when(late, 1.5)
        .into()
}
/// A sheet with a figure, how wide the thing is, and its number. The cover is a small sample.
fn sheet<'a>(
    app: &App,
    (w, h): (f32, f32),
    (n, fig): (usize, usize),
    art: &str,
    runs: bool,
    below: f32,
) -> El<'a> {
    let l = &app.look;
    let foot = if w < 150.0 { 34.0 } else { (w * 0.2).clamp(36.0, 62.0) };
    let space_ = h - foot - 30.0;
    let px = (w * 0.86).min(space_).round();
    let (x, y) = ((w - px) / 2.0, (space_ - px) / 2.0 + 4.0);
    let near = pad(y, x, h - y - px + below, x);
    let late = 0.12 * fig as f32;
    let small = foot - 12.0;
    let sample = bordered(l, plain_art(app, art, small - 6.0, 0.0, "playlist"), 2.0);
    let name = label(format!("Fig. {}", fig + 1)).font(PLAN).size(14.0).color(l.p.ink);
    let low = row![sample, space::horizontal(), name].align_y(iced::Bottom);
    let wide = measure(THINGS[n].into(), 14.0, l.p.ink, n as u64).when(late + 0.6, 0.5);
    let all = column![
        container(figure(l, n, px, near, runs, late)).center_x(Fill).padding(pad(y, 0.0, 0.0, 0.0)),
        space().height(Fill),
        container(wide).padding([0.0, w * 0.1]),
        container(low).height(foot).padding(pad(4.0, 9.0, 8.0, 8.0))
    ];
    let all = container(all).width(w).height(h);
    stack![all].push_under(boxed(l, (w, h), below)).into()
}

pub fn nav(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let small = w < 600.0;
    let mut r = row![].align_y(Center).spacing(match w {
        w if w < 600.0 => 0.0,
        w if w < 900.0 => 4.0,
        _ => 18.0,
    });
    if !tight(app) {
        let brand = label("Duskytunes").font(PLAN_BOLD).size(26.0);
        r = r.push(link(brand, l.p.ink, l.accent, go(app, Page::Home)));
        r = r.push(space::horizontal());
    }
    for (name, _, page) in PAGES {
        let on = here(app, page);
        let c = if on { l.p.ink } else { quiet(app) };
        let word = label(name).font(PLAN).size(if small { 15.5 } else { 18.0 });
        let word = container(link(word, c, l.p.ink, go(app, page)));
        let word = word.padding([7.0, if small { 7.0 } else { 13.0 }]);
        // The page that is open gets a box, whose lines cross at the corners.
        let ink = l.p.ink;
        let paint = move |m: crate::widgets::drawn::Moment, _: &[Size]| {
            scene(Pic::Crossed, &[6.0, 5.0, m.drawn, 1.6], &[ink, Color::TRANSPARENT])
        };
        let all = stack![word];
        r = r.push(match on {
            true => all.push_under(drawn(Pic::Crossed, paint).room(6.0).key(1).when(0.0, 0.4)),
            false => all.push_under(space()),
        });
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
    let px = if one { 64.0 } else { 60.0 };
    let pic = bordered(l, bare_cover(app, spot::BAR, &t.art, px - 10.0, 0.0), 5.0);
    let words = column![
        label(t.title).font(PLAN_BOLD).size(18.0).color(ink).fill(),
        label(t.by).size(15.0).color(quiet(app)).fill()
    ]
    .spacing(1);
    let words = to_stage(rolled(app, words), open.clone());
    let clock = |s: f64, c: Color| label(time(s)).font(PLAN).size(16.0).color(c);
    let keys = row![
        back_key(app, 20.0, ink, hot),
        play_key(app, t.icon, if one { 56.0 } else { 44.0 }, toggle_play()),
        sign("next", 20.0, ink, hot, call("next_track")),
    ]
    .spacing(if w < 740.0 { 4 } else { 12 })
    .align_y(Center);
    let more = extras_in(app, w, ink, hot);
    let ground = edge_of(l);
    let all: El = if one {
        // One long ruler between its two times.
        let part = (w * 0.17).clamp(170.0, 290.0);
        row![
            to_stage(pic, open),
            container(words).width(part),
            keys,
            clock(app.pb.shown_position(), ink),
            rule(app, 56.0, ground),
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
        let right = column![rule(app, 30.0, ground), low.height(46)].width(Fill).spacing(2);
        row![to_stage(pic, open), right]
            .spacing(if w < 740.0 { 14 } else { 22 })
            .align_y(Center)
            .into()
    };
    let r = container(all).padding([0.0, edge]).height(foot()).width(Fill).align_y(Center);
    let line = container(space()).width(Fill).height(1.5).style(bg(line_of(l)));
    floor(app, ground, 0.0, stack![r, line])
}

/// The start, stop and time of the song.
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
    let one = |s: f64, c| label(time(s)).font(PLAN).size(size).color(c);
    let slash = label("/").font(PLAN).size(size).color(quiet(app));
    row![one(app.pb.shown_position(), l.p.ink), slash, one(app.pb.duration, quiet(app))]
        .spacing(size * 0.4)
        .align_y(Center)
        .into()
}
/// The empty room before the first letter, so that large words begin where everything else does.
fn before(s: &str) -> f32 {
    match s.chars().next() {
        Some('A' | 'J' | 'T' | 'V' | 'W' | 'X' | 'Y' | 'Z' | '1' | 't' | 'v' | 'w' | 'y') => 0.03,
        Some('C' | 'G' | 'O' | 'Q' | 'S' | 'c' | 'd' | 'e' | 'g' | 'o' | 'q' | 's' | '0') => 0.08,
        Some(c) if c.is_ascii_alphabetic() => 0.1,
        _ => 0.04,
    }
}
/// The name of a song with its length right below, as wide as the name is.
fn named<'a>(app: &App, t: &Top, size: f32, lines: f32) -> El<'a> {
    let l = &app.look;
    let out = before(&t.title) * size;
    let name = big(t.title.clone(), size, PLAN_BOLD, 1.1, l.p.ink, lines);
    let length = (app.pb.now.is_some() && app.pb.duration > 0.0).then(|| {
        measure(spoken(app.pb.duration), 15.0, l.p.ink, number(&t.title) as u64).wide_like(
            t.title.clone(),
            size,
            PLAN_BOLD,
            2.0 * out,
        )
    });
    let name = container(name).padding(pad(0.0, 0.0, 0.0, -out));
    column![name].push(length).spacing(4).into()
}

fn hero<'a>(app: &'a App, full: f32, edge: f32) -> El<'a> {
    let l = &app.look;
    let t = top_song(app);
    let w = full - 2.0 * edge;
    let plays = app.pb.now.is_some();
    let room = (app.size.height - top() - if plays { foot() } else { 0.0 }).max(260.0);
    let own = chosen(app, 64.0);
    let open = if plays { Message::Poster } else { t.play.clone() };
    let by = |size: f32| label(t.by.clone()).size(size).color(l.p.ink).fill();
    let line = if plays && app.pb.duration > 0.0 { 28.0 } else { 0.0 };
    if full < 860.0 {
        let size = fits(&t.title, w, 2.0, (w * 0.12).clamp(34.0, 60.0)).max(26.0);
        let lines = if t.title.chars().count() as f32 * size * 0.55 > w { 2.0 } else { 1.0 };
        let choose = film::switch(app, 260.0);
        let rest = lines * size * 1.1 + line + 30.0 + 76.0 + 3.0 * 16.0;
        let rest = rest + if choose.is_some() { 56.0 } else { 0.0 };
        let high = (w * 0.8).min(room - rest - 12.0).max(160.0);
        let pic = plate_of(app, spot::FRONT, &t.art, Size::new(w, high), open);
        let words = column![named(app, &t, size, 2.0), by(19.0)].spacing(6);
        let all =
            column![container(pic).center_x(Fill), rolled(app, words), keys(app, &t, 72.0, w)]
                .push(choose)
                .push(own)
                .spacing(16);
        return container(all).padding(pad(0.0, edge, 0.0, edge)).into();
    }
    // The next row should be seen below it.
    let low = room >= 640.0;
    let high = if low { (room - 112.0).min(680.0) } else { room };
    let right_w = (w * if app.film.showing() { 0.54 } else { 0.48 }).min(high * 1.3);
    let pic = plate_of(app, spot::FRONT, &t.art, Size::new(right_w, high), open);
    let left_w = w - right_w - (w * 0.03).clamp(18.0, 50.0);
    let switch = film::switch(app, 260.0).filter(|_| high >= 340.0);
    let spare = high - 30.0 - 44.0 - 96.0 - 40.0 - line
        + if switch.is_some() { -52.0 } else { 0.0 }
        + if own.is_some() { -80.0 } else { 0.0 };
    let most = (spare / 2.3).clamp(38.0, 112.0);
    let size = fits(&t.title, left_w, 2.0, most).max(32.0);
    let words = column![named(app, &t, size, 2.0), by((size * 0.3).clamp(19.0, 27.0))].spacing(12);
    let d = if high < 340.0 { 68.0 } else { 86.0 };
    let hello = label(t.hello).size(21.0).color(quiet(app));
    // The marks around play reach up.
    let below = container(keys(app, &t, d, left_w)).padding(pad(6.0, 0.0, 0.0, 0.0));
    let left = column![hello, rolled(app, words), below]
        .push(switch)
        .push(own)
        .spacing(if high < 400.0 { 12 } else { 24 })
        .width(left_w);
    let left = container(left).height(Fill).align_y(Center);
    let pic = container(pic).height(Fill).align_y(Center);
    let all = row![left, space::horizontal(), pic].height(high);
    container(all).padding([0.0, edge]).height(high).align_y(Center).into()
}

fn below<'a>(app: &App, it: &Value, w: f32) -> El<'a> {
    let l = &app.look;
    column![
        label(text(it, "title")).font(PLAN_BOLD).size(17.0).color(l.p.ink).fill(),
        label(text(it, "subtitle")).size(15.0).color(quiet(app)).fill()
    ]
    .spacing(2)
    .width(w)
    .into()
}
fn cells(w: f32, least: f32, most: usize) -> (usize, f32, f32) {
    let gap = 26.0;
    let (n, cell) = columns(w, least, gap, most);
    let cell = cell.min(320.0).floor();
    let gap = if n > 1 { ((w - cell * n as f32) / (n - 1) as f32).min(48.0) } else { gap };
    (n, cell, gap)
}
/// Covers in boxes with a little paper around them.
fn covers<'a>(app: &'a App, all: &[Value], w: f32, rows: usize) -> El<'a> {
    let (n, cell, gap) = cells(w, 158.0, 7);
    let some = if n >= 4 { n * rows } else { (n * 2).max(2) };
    let cards = all.iter().take(some).enumerate().map(|(i, it)| {
        let m = (cell * 0.05).round().clamp(7.0, 11.0);
        let glyph = if text(it, "kind") == "artist" { "user" } else { "music" };
        let pic = plain_art(app, text(it, "thumbnail"), cell - 2.0 * m, 0.0, glyph);
        let late = 0.06 * i as f32;
        let pic = boxed(&app.look, (cell, cell), 62.0).holds(pic, Point::new(m, m)).when(late, 0.5);
        tap(app, it, column![Element::from(pic), below(app, it, cell)].spacing(12).width(cell))
    });
    table(cards.collect(), n, cell, gap, 32.0)
}
type Element<'a> = iced::Element<'a, Message>;

/// Every playlist is something that makes music.
fn figures<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let (n, cell, gap) = cells(w, 172.0, 7);
    let some = if n >= 4 { n } else { (n * 2).max(2) };
    let asked: Vec<usize> = all.iter().take(some).map(|it| thing_of(text(it, "title"))).collect();
    let which = apart(asked.into_iter(), THINGS.len());
    let cards = all.iter().take(some).zip(which).enumerate().map(|(i, (it, which))| {
        let size = (cell, (cell * 1.22).round());
        let pic = sheet(app, size, (which, i), text(it, "thumbnail"), false, 62.0);
        tap(app, it, column![pic, below(app, it, cell)].spacing(12).width(cell))
    });
    table(cards.collect(), n, cell, gap, 32.0)
}

/// Whoever comes first is the largest. They all stand on one line.
fn to_scale<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let gap = 24.0;
    let n = (((w + gap) / (126.0 + gap)).floor() as usize).clamp(2, 8).min(all.len().max(1));
    // Each a bit smaller than the one before, but never so small that its name has no room.
    let falls = if n > 5 { 0.075 } else { 0.1 };
    let part = |i: usize| 1.0 - falls * i as f32;
    let sum: f32 = (0..n).map(part).sum();
    let first = ((w - gap * (n - 1) as f32) / sum).min(232.0);
    let gap = if n > 1 { ((w - first * sum) / (n - 1) as f32).min(120.0) } else { gap };
    let mut up = row![].spacing(gap).align_y(iced::Bottom);
    let mut low = row![].spacing(gap);
    for (i, a) in all.iter().take(n).enumerate() {
        let cell = (first * part(i)).floor();
        let r = cell / 2.0;
        let rim = (cell * 0.036).round().clamp(4.0, 7.0);
        let px = cell - 2.0 * rim;
        let pic = plain_art(app, text(a, "thumbnail"), px, px / 2.0, "user");
        let (ink, thin, hot) = (l.p.ink, fine(l), l.accent);
        let paint = move |m: crate::widgets::drawn::Moment, _: &[Size]| {
            scene(Pic::Round, &[r - 1.0, m.drawn], &[mix(ink, hot, m.hot), alpha(thin, m.hot)])
        };
        let ring = drawn(Pic::Round, paint)
            .size(cell, cell)
            .room(18.0)
            .near(pad(0.0, 0.0, 52.0, 0.0))
            .holds(pic, Point::new(rim, rim))
            .when(0.08 * i as f32, 0.8);
        up = up.push(tap(app, a, ring));
        let tick = container(space()).width(1).height(12).style(bg(line_of(l)));
        let name = label(text(a, "title")).font(PLAN).size(16.0).color(l.p.ink);
        let name = column![tick, container(name).center_x(Fill).clip(true)];
        let name = name.spacing(6).align_x(Center).width(cell);
        low = low.push(tap(app, a, name));
    }
    column![up, hline(line_of(l)), low].into()
}

/// One song in a table: its number, name, who made it, and how long it is.
fn part<'a>(app: &App, t: &Track, n: usize, w: f32, plays: bool, h: f32) -> El<'a> {
    let l = &app.look;
    let (ink, dim) =
        if plays { (l.p.paper, mix(l.p.paper, l.p.ink, 0.2)) } else { (l.p.ink, quiet(app)) };
    let name = label(t.title()).font(PLAN_BOLD).size(17.0).color(ink).fill();
    let by = label(t.artists()).size(15.5).color(dim).fill();
    let words: El = if w < 520.0 {
        column![name, by].width(Fill).into()
    } else {
        row![container(name).width(Fill), container(by).width(Fill)]
            .spacing(20)
            .align_y(Center)
            .into()
    };
    let nr = label((n + 1).to_string()).font(PLAN).size(16.0).color(ink);
    let nr = container(nr).width(if slim(app) { 38 } else { 52 }).height(Fill).center_y(Fill);
    let line = container(space()).width(1).height(Fill).style(bg(alpha(line_of(l), 0.4)));
    let length = label(t.duration()).font(PLAN).size(15.5).color(dim).width(50).align_right();
    let r = row![
        nr.align_x(Center),
        line,
        container(words).padding([0, 16]).width(Fill),
        length,
        space().width(16)
    ];
    let r = container(r.align_y(Center)).height(h).width(Fill);
    // The song that plays is the other way round: blue on white.
    if plays {
        r.style(bg(l.p.ink)).into()
    } else {
        r.into()
    }
}
/// A table with lines around it and between its rows.
fn tabled<'a>(app: &App, rows: Vec<El<'a>>) -> El<'a> {
    let l = &app.look;
    let mut all = column![].width(Fill);
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 {
            all = all.push(hline(alpha(line_of(l), 0.4)));
        }
        all = all.push(r);
    }
    container(all).padding(1).style(plate(Color::TRANSPARENT, line_of(l), 0.0)).into()
}

/// The moods as boxes in a row. The one that is open is filled.
fn boxes<'a>(app: &'a App, d: &Day) -> El<'a> {
    let l = &app.look;
    let all = d.moods.iter().enumerate().map(|(i, (name, key))| {
        let on = !d.mood.is_empty() && *key == d.mood;
        let (ink, ground) = if on { (l.p.paper, l.p.ink) } else { (l.p.ink, Color::TRANSPARENT) };
        let word = label(name.clone()).font(PLAN).size(17.0);
        let word = link(word, ink, if on { ink } else { l.accent }, mood_msg(d, i));
        let r = container(word).height(46).align_y(Center).padding([0, 20]);
        let under = container(space()).width(Fill).height(Fill);
        let under = under.style(plate(ground, line_of(l), 0.0));
        stack![r].push_under(under).into()
    });
    row(all.collect::<Vec<_>>()).spacing(12).wrap().vertical_spacing(12).into()
}
fn moods<'a>(app: &'a App, d: &Day, w: f32) -> El<'a> {
    let l = &app.look;
    let far = ((w - 2.0 * 140.0) / 2.0).min(168.0);
    let chars = d.moods.iter().map(|m| m.0.chars().count()).max().unwrap_or(0) as f32;
    if far < 118.0 || far * 2.0 + 2.0 * (chars * 9.6 + 38.0) > w + 16.0 || d.moods.len() < 4 {
        return boxes(app, d);
    }
    let all = d.moods.iter().take(12).enumerate();
    Hub {
        all: all.map(|(i, m)| (m.0.clone(), mood_msg(d, i))).collect(),
        middle: "You".into(),
        size: 17.0,
        font: PLAN,
        far,
        inks: [l.p.ink, fine(l), l.accent, l.p.paper],
    }
    .into()
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let head = |name: &str, about: About, way: &Option<Message>, body: El<'a>| -> El<'a> {
        column![led(app, title(app, name), about, way), body].spacing(22).into()
    };
    let part_ = |e: El<'a>| container(e).padding([0.0, edge]);
    let mut all = column![].spacing(64).width(Fill);
    if !d.mood.is_empty() {
        let all = all.push(part_(boxes(app, d)));
        let more = d.has_more(app).then(|| part_(d.more(app)));
        return container(all.push(more).spacing(40)).padding(pad(26.0, 0.0, 0.0, 0.0)).into();
    }
    if !d.recent.is_empty() {
        let body = covers(app, &d.recent, w, 1);
        all = all.push(part_(head("Recently played", About::Things, &d.ways.recent, body)));
    }
    if !d.mixes.1.is_empty() {
        let own = d.mixes.0 == "Your playlists";
        let name = if own { "Your drawings" } else { "Drawn up for you" };
        let body = figures(app, &d.mixes.1, w);
        all = all.push(part_(head(name, About::Lists, &d.ways.mixes, body)));
    }
    if !d.artists.is_empty() {
        let body = to_scale(app, &d.artists, w);
        all = all.push(part_(head("Artists, to scale", About::People, &d.ways.artists, body)));
    }
    let gap = (w * 0.05).clamp(30.0, 72.0);
    let two = w >= 940.0 && !d.moods.is_empty() && d.songs.1.len() >= 3;
    let left = if two { ((w - gap) * 0.52).round() } else { w };
    let parts = (d.songs.1.len() >= 3).then(|| {
        let rows = (0..d.songs.1.len().min(8)).map(|i| {
            let it = crate::ids::as_song(&d.songs.1[i]);
            let t = Track(&it);
            let plays = app.pb.now.as_ref().is_some_and(|n| Track(n).id() == t.id());
            tap_song(app, &d.songs, i, wave(part(app, &t, i, left, plays, 50.0)))
        });
        head("Parts list", About::Things, &d.ways.songs, tabled(app, rows.collect()))
    });
    let moods = (!d.moods.is_empty()).then(|| {
        let w = if two { w - left - gap } else { w };
        column![title(app, "By mood"), moods(app, d, w)].spacing(22)
    });
    if two {
        let r = row![].push(parts.map(|p| container(p).width(left)));
        all = all.push(part_(r.push(moods).spacing(gap).into()));
    } else {
        all = all.push(parts.map(part_)).push(moods.map(|m| part_(m.into())));
    }
    if d.fresh.1.len() >= 2 {
        let body = covers(app, &d.fresh.1, w, 1);
        all = all.push(part_(head("New releases", About::Things, &d.ways.fresh, body)));
    }
    if d.has_more(app) {
        all = all.push(part_(d.more(app)));
    }
    column![hero(app, full, edge), space().height(44), all].into()
}

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let room = app.size.height - top() - if app.pb.now.is_some() { foot() } else { 0.0 };
    let left_w = (full * 0.25).clamp(240.0, 370.0).round();
    // The keys below must be there without scrolling.
    let most = room - 262.0;
    let on = app.playing() && (0..list.len()).any(|i| list.plays(app, i));
    let pic: Option<El> = if most < 96.0 {
        None
    } else if list.album {
        let says = ["12 in".to_string(), "12 in".to_string()];
        let (out, more) = frame_room(left_w.min(most), true);
        let px = (left_w.min(most) - out - more).round();
        let pic = plain_art(app, list.art, px, 0.0, "playlist");
        Some(framed(app, pic, (px, px), Some(says), number(list.title) as u64))
    } else {
        let high = (left_w * 1.18).min(most).round();
        let w = left_w.min(high * 1.5);
        Some(sheet(app, (w, high), (thing_of(list.title), 0), list.art, on, 0.0))
    };
    let size = fits(list.title, left_w, 2.0, 42.0).max(24.0);
    let words = column![
        big(list.title.to_string(), size, PLAN_BOLD, 1.12, l.p.ink, 2.0),
        label(list.meta.clone()).size(16.0).color(quiet(app)).fill()
    ]
    .spacing(6);
    let mix_ = Message::PlayFrom(None, Some(true));
    let keys = row![
        play_key(app, "play", 74.0, Message::PlayFrom(None, Some(false))),
        sign("shuffle", 23.0, l.p.ink, l.accent, mix_),
        list.more(app),
    ]
    .spacing(12)
    .align_y(Center);
    let filter = super::super::media::filter(app, "Find a part");
    let left = column![].push(pic).push(words).push(keys).push(filter).spacing(16).width(left_w);
    let gap = (full * 0.045).clamp(26.0, 72.0);
    let w = full - 2.0 * edge - left_w - gap;
    let h = 56.0;
    let n = list.len();
    let right = list.rows(app, h, |i| {
        let t = list.song(i);
        let on = list.plays(app, i);
        let heart = if on { (l.p.paper, l.p.paper) } else { (quiet(app), l.accent) };
        let heart = container(row_heart(app, &t, heart)).height(Fill).align_y(Center);
        let heart = if on { heart.style(bg(l.p.ink)) } else { heart };
        let r = row![part(app, &t, i, w - 36.0, on, h - 1.0), heart].height(h - 1.0);
        // Every row has the line above it, and the last one also that below.
        let above = hline(if i == 0 { line_of(l) } else { alpha(line_of(l), 0.4) });
        let end = (i + 1 == n).then(|| hline(line_of(l)));
        let side = || container(space()).width(1).height(Fill).style(bg(line_of(l)));
        let r = row![side(), hovered_row(l, r), side()].height(Fill);
        list.press(app, i, column![above, r].push(end).height(h))
    });
    beside(app, &list, left_w, gap, 26.0, left.into(), right)
}

pub fn search(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let size = (w * 0.046).clamp(30.0, 58.0);
    // The line below is measured by what is written on it.
    let n = app.search.query.trim().chars().count();
    let says = match n {
        0 => "any length".to_string(),
        1 => "1 letter".to_string(),
        n => format!("{n} letters"),
    };
    let line = measure(says, 15.0, fine(l), 0).when(0.0, 0.7);
    let head = column![ask(app, size, PLAN, "What are you looking for?"), Element::from(line)];
    let head = container(head.spacing(2)).padding(pad(12.0, edge, 0.0, edge));
    let body: El = match found(app) {
        Err(e) => container(e).padding(pad(24.0, edge, 0.0, edge)).height(Fill).into(),
        Ok(f) => {
            let gap = (w * 0.05).clamp(26.0, 72.0);
            let mut r = row![].spacing(gap);
            let left = (w * 0.25).clamp(220.0, 330.0).round();
            let two = w >= 780.0 && f.top.is_some();
            if let Some(t) = f.top.as_ref().filter(|_| two) {
                r = r.push(best(app, t, left));
            }
            let inside = if two { w - left - gap } else { w };
            let songs = f.songs.iter().take(8).enumerate().map(|(i, s)| {
                let t = Track(s);
                let on = app.pb.now.as_ref().is_some_and(|n| Track(n).id() == t.id());
                let heart = if on { (l.p.paper, l.p.paper) } else { (quiet(app), l.accent) };
                let heart = container(row_heart(app, &t, heart)).height(Fill).align_y(Center);
                let heart = if on { heart.style(bg(l.p.ink)) } else { heart };
                song_press(
                    app,
                    s,
                    row![part(app, &t, i, inside - 36.0, on, 54.0), heart].height(54),
                )
            });
            let songs = tabled(app, songs.collect());
            r = r.push(container(column![songs].push(more_songs(app, &f)).spacing(12)).width(Fill));
            let mut all = column![r].spacing(56);
            if !f.albums.is_empty() {
                let way = found_all(&f.albums, "albums");
                let head = led(app, title(app, "Albums"), About::Things, &way);
                all = all.push(column![head, covers(app, &f.albums, w, 1)].spacing(22));
            }
            if !f.playlists.is_empty() {
                let way = found_all(&f.playlists, "playlists");
                let head = led(app, title(app, "Playlists"), About::Lists, &way);
                all = all.push(column![head, figures(app, &f.playlists, w)].spacing(22));
            }
            scrolled(app, all.push(space().height(under(app))).padding(pad(28.0, edge, 0.0, edge)))
        }
    };
    column![head, answer(app, (edge, edge), body)].into()
}
/// The best answer is measured like the song that plays.
fn best<'a>(app: &'a App, t: &Value, w: f32) -> El<'a> {
    let l = &app.look;
    let name = text(t, "title").to_string();
    let size = fits(&name, w, 2.0, 34.0).max(23.0);
    let (out, more) = frame_room(w, true);
    let px = (w - out - more).round();
    let person = text(t, "kind") == "artist";
    let pic = plain_art(app, text(t, "thumbnail"), px, 0.0, if person { "user" } else { "music" });
    let says = ["12 in".to_string(), "12 in".to_string()];
    let pic = framed(app, pic, (px, px), Some(says), number(&name) as u64);
    let words = column![
        big(name, size, PLAN_BOLD, 1.12, l.p.ink, 2.0),
        label(text(t, "subtitle")).size(16.0).color(quiet(app)).fill()
    ];
    tap(app, t, column![pic, words.spacing(4)].spacing(8).width(w))
}

pub fn lyrics(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let h = app.size.height - foot() - top();
    let t = top_song(app);
    let tools = container(lyric_tools(app, l.p.ink, l.accent)).width(Fill).align_x(iced::Right);
    let slim = full < 900.0;
    let gap = (w * 0.04).clamp(20.0, 60.0);
    let left_w = if slim { 0.0 } else { (w * 0.3).clamp(250.0, 440.0).round() };
    let inside = w - left_w - if slim { 0.0 } else { gap };
    let body: El = if sings(app) {
        let size = (inside * 0.085).min(h * 0.125).clamp(29.0, 84.0);
        let less = (size * 0.46).clamp(18.0, 32.0);
        let near = |step: i32, a: f32| {
            let c = alpha(l.p.ink, a);
            sung(app, step, less, PLAN, (c, c)).leading(1.24).within(h * 0.15)
        };
        let now = sung(app, 0, size, PLAN_BOLD, (l.accent, l.p.ink))
            .leading(1.24)
            .voice(Voice::Drafted(l.p.paper))
            .within(h * 0.46);
        column![
            space().height(Fill),
            container(near(-1, 0.42)).width(Fill),
            container(now).width(Fill),
            container(near(1, 0.75)).width(Fill),
            container(near(2, 0.5)).width(Fill),
            space().height(Fill)
        ]
        .spacing(size * 0.36)
        .width(Fill)
        .into()
    } else {
        container(verses(app)).height(Fill).into()
    };
    let right = column![tools, container(body).height(Fill).clip(true)].width(Fill).height(Fill);
    if slim {
        return container(right).padding(pad(0.0, edge, 0.0, edge)).height(Fill).into();
    }
    let room = Size::new(left_w, left_w.min(h - 170.0).max(120.0));
    let size = fits(&t.title, left_w, 1.0, 32.0).max(21.0);
    let words = column![
        label(t.title.clone()).font(PLAN_BOLD).size(size).color(l.p.ink).fill(),
        label(t.by.clone()).size(17.0).color(quiet(app)).fill()
    ]
    .spacing(2);
    let left =
        column![plate_of(app, spot::FRONT, &t.art, room, Message::Poster), rolled(app, words)]
            .push(film::switch(app, 260.0))
            .spacing(12)
            .width(left_w);
    row![container(left).height(Fill).align_y(Center), right]
        .spacing(gap)
        .padding(pad(0.0, edge, 0.0, edge))
        .height(Fill)
        .into()
}

pub fn player(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let h = app.size.height - top();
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
    let low = h < 520.0;
    let front: El = if w < 620.0 || w < 1000.0 && !low {
        let d = if low { 58.0 } else { 78.0 };
        let long = if low { 44.0 } else { 74.0 };
        let lines = if w < 480.0 && !low { 2.0 } else { 1.0 };
        let size = fits(&t.title, w, lines, if lines > 1.0 { 40.0 } else { 50.0 }).max(23.0);
        let words = column![
            big(t.title.clone(), size, PLAN_BOLD, 1.12, l.p.ink, lines),
            label(t.by.clone()).size(18.0).color(quiet(app)).fill()
        ];
        let rest =
            d + long + size * 1.12 * lines + 26.0 + if choose.is_some() { 52.0 } else { 0.0 };
        let gaps = if low { 40.0 } else { 90.0 };
        let high = (h - rest - gaps).min(w).max(100.0);
        let pic = plate_of(app, spot::FRONT, &t.art, Size::new(w, high), open);
        let mut last = row![more(d, w)].align_y(Center).spacing(24);
        if w >= 560.0 && app.pb.duration > 0.0 {
            last = last.push(space::horizontal()).push(clock(app, 19.0));
        }
        column![container(pic).center_x(Fill), rolled(app, words)]
            .push(rule(app, long, l.p.paper))
            .push(last)
            .push(choose)
            .spacing(if low { 6 } else { 16 })
            .into()
    } else {
        // The whole song is one long ruler along the lower edge.
        let long = if low { 62.0 } else { 78.0 };
        let high = h - long - if low { 26.0 } else { 54.0 };
        let pic_w = (w * 0.5).min(high * if app.film.showing() { 1.6 } else { 1.0 });
        let pic = plate_of(app, spot::FRONT, &t.art, Size::new(pic_w, high), open);
        let gap = (w * 0.045).clamp(24.0, 70.0);
        let right_w = w - pic_w - gap;
        let lines = if low { 1.0 } else { 2.0 };
        let size = fits(&t.title, right_w, lines, (h * 0.13).clamp(40.0, 112.0));
        let size = size.max(if low { 28.0 } else { 32.0 });
        let words = column![
            named(app, &t, size, 2.0),
            label(t.by.clone()).size(if low { 19.0 } else { 26.0 }).color(l.p.ink).fill()
        ]
        .push(
            (!t.album.is_empty() && !low)
                .then(|| label(t.album.clone()).size(18.0).color(quiet(app)).fill()),
        )
        .spacing(if low { 6 } else { 12 });
        let right = column![rolled(app, words), more(if low { 60.0 } else { 88.0 }, right_w)]
            .push(choose)
            .push(chosen(app, 60.0).filter(|_| !low))
            .spacing(if low { 10 } else { 26 })
            .width(right_w);
        let up = row![
            container(pic).height(Fill).align_y(Center),
            container(right).height(Fill).align_y(Center)
        ]
        .spacing(gap)
        .height(high);
        column![up, rule(app, long, l.p.paper)].spacing(if low { 4 } else { 16 }).into()
    };
    let front = container(front).padding(pad(0.0, edge, 0.0, edge));
    front.width(Fill).height(Fill).align_y(Center).into()
}

pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let l = &app.look;
    let t = small(app);
    let low = s.height < 400.0;
    let beside = low && s.width >= 440.0;
    let film = app.film.showing();
    let names = |room: f32, most: f32, mid: bool| {
        let size = fits(&t.title, room, 1.0, most).max(18.0);
        let name = label(t.title.clone()).font(PLAN_BOLD).size(size).color(l.p.ink).fill();
        let by = label(t.by.clone()).size(if low { 14.5 } else { 16.0 }).color(quiet(app)).fill();
        if mid {
            column![name.center(), by.center()]
        } else {
            column![name, by]
        }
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
    let open = container(enlarge(l.p.ink, l.accent)).width(Fill).align_x(iced::Right).padding(4);
    let card = |room: Size| -> El<'a> {
        let big_ = room.width.min(room.height);
        let measured = big_ >= 210.0;
        let (out, more) = frame_room(big_, measured);
        let (w, h) = (room.width - out - more, room.height - out - more);
        let px = if film { (w / 1.42).min(h / 0.8) } else { w.min(h) }.clamp(50.0, 460.0).floor();
        let pic = bare_cover(app, spot::MINI, &t.art, px, 0.0);
        let size = if film { film::size(app, px) } else { (px, px) };
        let says = match film {
            true => ["16".to_string(), "9".to_string()],
            false => ["12 in".to_string(), "12 in".to_string()],
        };
        let key = number(&t.art) as u64 * 2 + u64::from(film);
        framed(app, pic, size, measured.then_some(says), key)
    };
    let ground = l.p.paper;
    if beside {
        let px = mini_px(s);
        let room = s.width - px - 56.0;
        let right = column![
            grip(names(room - 30.0, 27.0, false)),
            rule(app, 40.0, ground),
            container(keys(52.0)).center_x(Fill),
            tools
        ]
        .spacing(6);
        let pic = card(Size::new(px, s.height - 24.0));
        let all = row![container(grip(pic)).center_x(px), right]
            .spacing(16)
            .padding([0, 16])
            .align_y(Center);
        return stack![container(all).height(Fill).align_y(Center), open].into();
    }
    let edge = 18.0;
    let w = s.width - 2.0 * edge;
    let there = app.film.there() && !low;
    let rest = small::TOOLS + if low { 146.0 } else { 222.0 } + if there { 46.0 } else { 0.0 };
    let choose = there.then(|| film::switch(app, 170.0)).flatten();
    let mut all = column![].spacing(if low { 6 } else { 10 });
    if s.height - rest >= 110.0 {
        let pic = card(Size::new(w, s.height - rest));
        all = all.push(container(grip(pic)).center_x(Fill)).push(grip(names(w, 27.0, true)));
    } else {
        // Too low for a picture above, so it stands beside the name.
        let px = 56.0;
        let pic = bordered(l, bare_cover(app, spot::MINI, &t.art, px - 8.0, 0.0), 4.0);
        let head = row![pic, names(w - px - 60.0, 24.0, false)].spacing(14).align_y(Center);
        all = all.push(grip(head));
    }
    let all = all
        .push(rule(app, if low { 38.0 } else { 48.0 }, ground))
        .push(container(keys(if low { 50.0 } else { 62.0 })).center_x(Fill))
        .push(choose.map(|f| container(f).center_x(Fill)))
        .push(tools);
    let all = container(all).padding(pad(edge, edge, 6.0, edge)).width(Fill).height(Fill);
    stack![all.align_y(Center), open].into()
}
/// A small sheet, with its second edge.
pub fn mini_ground(app: &App) -> El<'_> {
    let l = &app.look;
    let edge = container(space()).width(Fill).height(Fill);
    let edge = edge.style(plate(Color::TRANSPARENT, alpha(l.p.ink, 0.4), 0.0));
    let sheet = scene(Pic::Paper, &[20.0, 100.0], &[l.p.paper, grid(l)]);
    stack![sheet, container(edge).padding(5)].into()
}
/// How wide the row of small keys is in a small window.
pub fn mini_tools(s: Size) -> f32 {
    if s.height < 400.0 && s.width >= 440.0 {
        s.width - mini_px(s) - 26.0
    } else {
        s.width - 20.0
    }
}
fn mini_px(s: Size) -> f32 {
    (s.height - 24.0).min(s.width - 290.0).max(100.0).round()
}

/// The title block of a drawing is filled in for the next song.
pub fn signs(app: &App, song: &str) -> flourish::Flourish {
    let l = &app.look;
    let t = small(app);
    let up = if app.stage && app.poster { 34.0 } else { foot() + 22.0 };
    let block = flourish::Block {
        title: plain(&t.title),
        by: t.by,
        scale: spoken(app.pb.duration),
        sheet: app.pb.current_index + 1,
        up,
    };
    flourish::signs(song, block, [edge_of(l), l.p.ink, line_of(l)])
}

/// A second line inside the edge, with the small marks in its middles that sheets are aligned by.
pub fn margin<'a>(l: &Look, content: impl Into<El<'a>>, inset: f32) -> El<'a> {
    let line = plate(Color::TRANSPARENT, alpha(l.p.ink, 0.45), 0.0);
    container(container(content).padding(1).style(line)).padding(inset).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lengths_are_said_in_words() {
        assert_eq!(spoken(467.6), "7 min 48 s");
        assert_eq!(spoken(12.0), "12 s");
        assert_eq!(spoken(3900.0), "1 h 5 min");
    }
}
