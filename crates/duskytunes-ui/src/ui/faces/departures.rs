//! Departures: an airport. The song stands on a split-flap board, what comes next is listed below it,
//! and a plane taxis down the runway for as long as the song lasts.

use super::super::flaps::{self, flaps, Skin};
use super::*;
use crate::face::{Airport, FLAP, GATE, GATE_BOLD};
use crate::widgets::carry::carried;
use crate::widgets::drawn::{drawn, Drawn, Moment, Word};
use crate::widgets::scene::{scene, Kind as Pic};
use iced::widget::column;
use iced::{Padding, Point, Size};

/// The shadow of the board, its frame, and its corners.
const ROOM: f32 = 26.0;
const FRAME: f32 = 8.0;
const ROUND: f32 = 12.0;
/// How thick the white line along the asphalt is.
const EDGE: f32 = 7.0;

pub fn port(l: &Look) -> Airport {
    face::airport(l.p.paper, l.p.ink, l.accent)
}
/// The colours for everything that is on the board.
pub fn aboard(l: &Look) -> Look {
    let g = port(l);
    let mut w = l.clone();
    w.t.p.paper = g.board;
    w.t.p.paper_lift = g.upper;
    w.t.p.ink = g.letter;
    w.t.p.ink_dim = mix(g.letter, g.board, 0.3);
    w.t.p.sun = g.bright;
    w.accent = g.bright;
    w
}
/// The colours for everything that is on the asphalt.
pub fn outside(l: &Look) -> Look {
    let g = port(l);
    let mut w = aboard(l);
    w.t.p.paper = g.asphalt;
    w.t.p.paper_lift = mix(g.asphalt, Color::WHITE, 0.07);
    w.t.p.ink = g.line;
    w.t.p.ink_dim = pale(&g);
    w
}
fn pale(g: &Airport) -> Color {
    mix(g.line, g.asphalt, 0.2)
}
pub fn skin(l: &Look) -> Skin {
    let g = port(l);
    Skin { upper: g.upper, lower: g.lower, gap: g.gap, ink: g.letter, hot: g.bright }
}
/// The key that plays, and the sign on it.
pub fn key(l: &Look) -> (Color, Color) {
    let g = port(l);
    (g.sign, g.on_sign)
}
/// A sign that is on: the page that is open, and what is chosen.
pub fn plate(l: &Look) -> (Color, Color) {
    sign_bar(l).2
}
fn play<'a>(app: &App, name: &'static str, d: f32, msg: Message) -> El<'a> {
    sealed(&app.look, name, d, Some(key(&app.look)), msg)
}
fn quiet(app: &App) -> Color {
    app.look.p.ink_dim
}
fn wide(app: &App) -> (f32, f32) {
    let w = super::super::home::full_width(app);
    (w, side(w))
}
fn title<'a>(app: &App, s: &str, ink: Color) -> El<'a> {
    let size = if slim(app) { 28.0 } else { 38.0 };
    label(s).font(FLAP).size(size).line_height(1.1).color(ink).fill().into()
}
/// The largest size at which this fits, and in how many lines.
fn fits(s: &str, (w, h): (f32, f32), lines: usize, most: f32) -> (f32, f32) {
    let chars = s.chars().count().max(1) as f32;
    let word = s.split_whitespace().map(|w| w.chars().count()).max().unwrap_or(1) as f32;
    (1..=lines.max(1))
        .map(|n| {
            let n = n as f32;
            let room = if n > 1.0 { n * 0.8 } else { 1.0 };
            let size = (w * room / (chars * 0.42)).min(w / (word * 0.46));
            (size.min(h / n).min(most), n)
        })
        .fold((0.0, 1.0), |best, one| if one.0 > best.0 + 1.0 { one } else { best })
}
fn name<'a>(s: &str, size: f32, lines: f32, ink: Color) -> El<'a> {
    big(s.to_string(), size, FLAP, 1.04, ink, lines)
}

/// A lamp of a runway.
pub fn lamp<'a>(l: &Look, d: f32) -> El<'a> {
    let g = port(l);
    let inner = d * 0.62;
    let light = container(space()).width(inner).height(inner).style(plate_bare(g.sign, inner));
    container(light).center(d).style(plate_bare(g.frame, d / 2.0)).into()
}
/// In a thin black frame.
pub fn black<'a>(l: &Look, pic: El<'a>, e: f32) -> El<'a> {
    container(pic).padding(e).style(plate_bare(port(l).gap, 3.0)).into()
}

// ---- walls, ground and boards ----

/// The wall of the hall behind every page.
pub fn hall(app: &App) -> El<'_> {
    let g = port(&app.look);
    let p = [392.0, 236.0, 420.0];
    scene(Pic::Terminal, &p, &[app.look.p.paper, g.joint, g.day]).into()
}
/// Asphalt. `line`: where its white edge is, below 0 none. `worn`: where the wheels run.
pub fn ground(app: &App, line: f32, worn: f32) -> Scene {
    let g = port(&app.look);
    let lamps = if app.pb.now.is_some() { 0.8 } else { 0.35 };
    let p = [line, EDGE, lamps, f32::from(g.night), worn];
    let joint = Color { a: 0.3, ..Color::BLACK };
    scene(Pic::Tarmac, &p, &[g.asphalt, g.line, g.bright, joint]).live(app.playing())
}
/// The view of the lyrics and of the whole screen.
pub fn apron(app: &App) -> El<'_> {
    ground(app, -1.0, 0.0).into()
}
fn hull(l: &Look, room: f32, thick: f32, round: f32) -> Scene {
    let g = port(l);
    let shade = Color { a: if g.night { 0.6 } else { 0.42 }, ..Color::BLACK };
    let light = Color { a: 1.0, ..Color::WHITE };
    scene(Pic::Hull, &[room, thick, round, 1.0], &[g.board, g.frame, shade, light])
}
/// A board with something on it. Its shadow is part of its size.
fn board<'a>(l: &Look, all: impl Into<El<'a>>, inner: f32) -> El<'a> {
    let all = container(all).padding(ROOM + FRAME + inner).width(Fill);
    stack![all].push_under(hull(l, ROOM, FRAME, ROUND)).into()
}
fn heading<'a>(l: &Look, s: &str) -> El<'a> {
    label(s).font(GATE_BOLD).size(18.0).line_height(1.2).color(port(l).bright).into()
}

/// The cover in a frame of the board, or the video.
pub fn shown<'a>(app: &App, place: &'static str, url: &str, (w, h): (f32, f32)) -> (El<'a>, f32) {
    let e = (w.min(h) * 0.02).clamp(3.0, 7.0).round();
    let black = port(&app.look).gap;
    let framed = |pic: El<'a>| container(pic).padding(e).style(plate_bare(black, 4.0)).into();
    if app.film.showing() {
        let long = w.min((h - 2.0 * e) * 16.0 / 9.0 + 2.0 * e).max(60.0).round();
        let size = (long - 2.0 * e, ((long - 2.0 * e) * 9.0 / 16.0).round());
        return (framed(film::cut_screen(app, place, url, size, 0.0.into())), long);
    }
    let px = w.min(h).max(40.0).round();
    (framed(bare_cover(app, place, url, px - 2.0 * e, 1.0)), px)
}
/// The same for rows and other small places.
pub fn shown_small<'a>(app: &App, place: &'static str, url: &str, px: f32) -> El<'a> {
    let e = (px * 0.045).clamp(2.0, 6.0).round();
    let pic = playing_cover(app, place, url, px - 2.0 * e, 1.0);
    container(pic).padding(e).style(plate_bare(port(&app.look).gap, 3.0)).into()
}

// ---- the song ----

/// `plane`: how long the plane is for the height of its lane.
pub fn rail(l: &Look, plane: f32, strip: bool) -> (Rail, [Color; 3]) {
    let g = port(l);
    (Rail::Runway { port: g, plane, strip }, [g.sign, g.line, g.plane])
}
fn runway(app: &App, h: f32) -> El<'_> {
    let (rail, inks) = rail(&app.look, 1.0, false);
    seek(app, rail, h, inks)
}
/// On pages that all interfaces share.
pub fn line(app: &App, h: f32) -> El<'_> {
    let outside = app.stage || app.theatre || app.focus || app.mini.is_some();
    let (rail, inks) = rail(&app.look, 0.96, !outside);
    seek(app, rail, h.min(76.0), inks)
}
/// How far the song is, on flaps.
fn clock<'a>(app: &App, tall: f32) -> El<'a> {
    let one = |s: f64, hot: bool| {
        let s = time(s);
        let n = s.chars().count().max(4);
        flaps(s, skin(&app.look), app.density()).cells(tall, n).right().loud(hot)
    };
    row![one(app.pb.shown_position(), true), one(app.pb.duration, false)]
        .spacing((tall * 0.4).round())
        .align_y(Center)
        .into()
}
fn keys<'a>(app: &'a App, t: &Top, d: f32, room: f32) -> El<'a> {
    let g = port(&app.look);
    let main = play(app, t.icon, d, t.play.clone());
    if app.pb.now.is_none() {
        return main;
    }
    let key = |n: &'static str, msg| sign(n, 25.0, g.letter, g.bright, msg);
    let mut r = row![key("previous", call("prev_track")), main, key("next", call("next_track"))]
        .spacing(if room < 360.0 { 8 } else { 16 })
        .align_y(Center)
        .push(like(app, 23.0, (g.letter, g.bright, g.bright)));
    if app.pb.duration > 0.0 && room >= 470.0 {
        r = r.push(clock(app, 32.0));
    }
    r.into()
}

/// What comes next, as on every board: when, where to, with whom, and whether it is on time.
fn table_of<'a>(app: &'a App, w: f32, tall: f32, rows: usize) -> El<'a> {
    let l = &app.look;
    let k = skin(l);
    let gap = (tall * 0.9).round();
    let (by, status) = (w >= 620.0, w >= 900.0);
    let left = w - gap * f32::from(1 + u8::from(by) + u8::from(status));
    let cells = flaps::room(tall, left);
    let free = cells.saturating_sub(5 + if status { 8 } else { 0 });
    let there = if by { (free as f32 * 0.57) as usize } else { free };
    let with = free - there;
    let size = |n: usize| flaps::wide(tall, n);
    let one = |s: String, n: usize| flaps(s, k, app.density()).cells(tall, n);
    let head = |s: &str, n: usize| container(heading(l, s)).width(size(n));
    let line = |a: El<'a>, b: El<'a>, c: Option<El<'a>>, d: Option<El<'a>>| {
        let right = d.map(|d| container(d).width(Fill).align_x(iced::Right));
        row![a, b].push(c).push(right).spacing(gap).align_y(Center)
    };
    let top = line(
        head("Length", 5).into(),
        head("Next", there).into(),
        by.then(|| head("Artist", with).into()),
        status.then(|| head("Status", 8).into()),
    );
    let all = coming(app, rows).into_iter().enumerate().map(|(j, (i, it))| {
        let t = Track(it);
        let late = 0.25 + 0.14 * j as f32;
        let word = match j {
            0 if app.pb.paused => "Delayed",
            0 => "Boarding",
            _ => "On time",
        };
        let all = line(
            one(t.duration(), 5).right().late(late).into(),
            one(plain(&t.title()), there).late(late).into(),
            by.then(|| one(t.artists(), with).late(late).into()),
            status.then(|| one(word.into(), 8).loud(true).late(late + 0.2).into()),
        );
        tap_next(app, i, container(all).padding([3, 0]))
    });
    let all = iced::widget::Column::with_children(all.collect::<Vec<_>>());
    column![top, all].spacing(7).into()
}

/// The large board: the cover, the title on flaps, and what comes next. `w` and `h` are its whole size.
fn departing<'a>(app: &'a App, t: &Top, (w, h): (f32, f32), open: Message, keyed: bool) -> El<'a> {
    let l = &app.look;
    let k = skin(l);
    let g = port(l);
    let inner = if w < 760.0 { 14.0 } else { 24.0 };
    let off = 2.0 * (ROOM + FRAME + inner);
    let (iw, ih) = (w - off, h - off);
    let tall = (ih * 0.066).clamp(26.0, 36.0).round();
    let one = tall + 6.0;
    let room = ((ih * 0.38 - 28.0) / one).floor().max(0.0) as usize;
    let rows = if iw >= 420.0 { coming(app, 3).len().min(room) } else { 0 };
    let below = if rows > 0 { 30.0 + rows as f32 * one + 24.0 } else { 0.0 };
    let up = ih - below;
    let hello = match (&app.pb.now, app.pb.paused) {
        (None, _) => "Last departure",
        (_, true) => "Waiting for departure",
        _ => "Now departing",
    };
    let small = if iw < 560.0 { 26.0 } else { tall };
    let choose = film::switch(app, 260.0);
    let d = if up < 330.0 { 56.0 } else { 70.0 };
    let words = |rw: f32, high: f32, lines: usize, choose: Option<El<'a>>| {
        let near = keyed && rw >= 640.0;
        let own = chosen_in(app, 52.0, (g.letter, g.bright))
            .filter(|_| near && (choose.is_none() || rw >= 760.0));
        let foot = if keyed { d + 20.0 } else { 0.0 };
        let rest = high - 32.0 - small - 14.0 - foot;
        // Where a row of its own would push something out, the switch stands next to the heading.
        let above = choose.is_some() && !near && rest < 130.0;
        let more = match choose {
            Some(_) if above => 14.0,
            Some(_) if !near => 52.0,
            _ => 0.0,
        };
        let there = (rest - more).max(34.0);
        let gap = 6.0;
        let most = ((there - gap * (lines as f32 - 1.0)) / lines as f32).clamp(30.0, 190.0);
        let name = flaps(t.title.clone(), k, app.density()).fits(lines, there, most).plays();
        let by = flaps(t.by.clone(), k, app.density()).row(small).late(0.3);
        let (mut beside, mut under, mut over) = (None, None, None);
        match choose {
            Some(c) if near => beside = Some(c),
            Some(c) if above => over = Some(c),
            c => under = c,
        }
        let low = keyed.then(|| {
            row![keys(app, t, d, rw)]
                .push(beside)
                .push(own.map(|o| container(o).width(Fill).max_width(340)))
                .spacing(26)
                .align_y(Center)
        });
        let hello = row![heading(l, hello)]
            .push(over.map(|o| container(o).width(Fill).align_x(iced::Right)))
            .align_y(Center);
        column![hello, name, by]
            .spacing(12)
            .push(low.map(|r| container(r).padding(pad(8.0, 0.0, 0.0, 0.0))))
            .push(under)
            .width(Fill)
    };
    let upper: El = if iw < 660.0 {
        // The cover stands above the title.
        let least = 26.0 + 14.0 + small + 2.0 * 44.0 + if keyed { d + 26.0 } else { 0.0 };
        let least = least + if choose.is_some() { 52.0 } else { 0.0 } + 26.0;
        let (pic, px) = shown(app, spot::FRONT, &t.art, (iw, (up - least).max(90.0)));
        let high = if app.film.showing() { px * 9.0 / 16.0 } else { px };
        let words = words(iw, up - high - 18.0, 2, choose);
        column![container(to_stage(pic, open)).center_x(Fill), words].spacing(18).into()
    } else {
        let most = if app.film.showing() { iw * 0.5 } else { iw * 0.36 };
        let (pic, px) = shown(app, spot::FRONT, &t.art, (most, up));
        let words = words(iw - px - 34.0, up, 2, choose);
        row![to_stage(pic, open), words].spacing(34).align_y(Center).height(up).into()
    };
    let table = (rows > 0).then(|| table_of(app, iw, tall, rows));
    board(l, column![upper].push(table).spacing(24), inner)
}

// ---- pages ----

/// The sign over the hall. At night it is a dark one with letters that shine.
fn sign_bar(l: &Look) -> (Color, Color, (Color, Color)) {
    let g = port(l);
    if g.night {
        (g.frame, g.bright, (g.sign, g.on_sign))
    } else {
        (g.sign, g.on_sign, (g.gap, g.bright))
    }
}
pub fn nav(app: &App) -> El<'_> {
    let l = &app.look;
    let (ground, ink, (plate, on)) = sign_bar(l);
    let (w, edge) = wide(app);
    let small = w < 600.0;
    let mut r = row![].align_y(Center).spacing(match w {
        w if w < 600.0 => 0.0,
        w if w < 900.0 => 6.0,
        _ => 14.0,
    });
    let faint = mix(ink, ground, 0.24);
    if !tight(app) {
        let brand = label("Duskytunes").font(FLAP).size(33.0).line_height(1.0);
        r = r.push(link(brand, ink, faint, go(app, Page::Home)));
        r = r.push(space::horizontal());
    }
    for (name, _, page) in PAGES {
        let taken = here(app, page);
        let word =
            label(name).font(GATE_BOLD).size(if small { 18.0 } else { 21.0 }).line_height(1.1);
        let (c, hot) = if taken { (on, on) } else { (ink, faint) };
        let word = container(link(word, c, hot, go(app, page)));
        let word = word.padding([9.0, if small { 10.0 } else { 15.0 }]);
        let word = if taken { word.style(plate_bare(plate, 5.0)) } else { word };
        r = r.push(word);
    }
    if tight(app) {
        r = r.push(space::horizontal());
    }
    let r = r.push(space().width(if small { 0 } else { 8 })).push(corner(app, ink, faint));
    let shade = iced::Shadow {
        color: Color { a: 0.28, ..Color::BLACK },
        offset: iced::Vector::new(0.0, 2.0),
        blur_radius: 14.0,
    };
    container(r)
        .padding([0.0, edge])
        .height(top())
        .width(Fill)
        .align_y(Center)
        .style(move |_| iced::widget::container::Style {
            background: Some(ground.into()),
            shadow: shade,
            ..Default::default()
        })
        .into()
}

/// The runway along the lower edge of the window.
pub fn bar(app: &App) -> El<'_> {
    let l = &app.look;
    let g = port(l);
    let (w, edge) = (app.size.width, side(app.size.width));
    let t = small(app);
    let (ink, hot) = (g.line, g.bright);
    let open = if app.stage { Message::Stage(false) } else { Message::Poster };
    let few = w < 740.0;
    let px = if few { 46.0 } else { 52.0 };
    let art = bare_cover(app, spot::BAR, &t.art, px - 4.0, 1.0);
    let pic = container(art).padding(2).style(plate_bare(g.gap, 3.0));
    let words = column![
        label(t.title).font(GATE_BOLD).size(18.0).line_height(1.22).color(ink).fill(),
        label(t.by).size(16.0).line_height(1.22).color(pale(&g)).fill()
    ];
    let words = to_stage(rolled(app, words), open.clone());
    let keys = row![
        back_key(app, 21.0, ink, hot),
        play(app, t.icon, if few { 46.0 } else { 52.0 }, toggle_play()),
        sign("next", 21.0, ink, hot, call("next_track")),
    ]
    .spacing(if few { 3 } else { 12 })
    .align_y(Center);
    let more = extras_in(app, w, ink, hot);
    let low: El = if w >= 1000.0 {
        let left = row![to_stage(pic, open), container(words).width(Fill), clock(app, 25.0)];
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
    let lane = 62.0;
    let song = container(runway(app, lane)).padding([0.0, edge]);
    let low = container(low).padding([0.0, edge]).height(Fill).align_y(Center);
    let front = column![space().height(EDGE), song, low, space().height(4)];
    let front = front.height(foot()).width(Fill);
    stack![front].push_under(ground(app, 0.0, EDGE + lane / 2.0)).into()
}

fn below(h: f32) -> Padding {
    pad(0.0, 0.0, h, 0.0)
}
fn words_of<'a>(it: &Value, ink: Color, dim: Color, w: f32) -> El<'a> {
    let person = text(it, "kind") == "artist";
    let by = if person { "Artist" } else { text(it, "subtitle") };
    let name = label(text(it, "title")).font(GATE_BOLD).size(18.0).line_height(1.24);
    column![
        name.color(ink).fill(),
        label(by.to_string()).size(16.0).line_height(1.24).color(dim).fill()
    ]
    .width(w)
    .into()
}
fn grid<'a>(
    all: &[Value],
    w: f32,
    (least, under): (f32, f32),
    one: impl Fn(&Value, f32, f32) -> El<'a>,
) -> El<'a> {
    let gap = 32.0;
    let (n, cell) = columns(w, least, gap, 6);
    let some = if n >= 4 { n } else { (n * 2).max(2) };
    let cards = all.iter().take(some).enumerate();
    let cards = cards.map(|(i, it)| one(it, cell, 0.08 * (i % n) as f32));
    table(cards.collect(), n, cell, gap, under)
}
/// The colour that belongs to a name.
fn paint(l: &Look, name: &str) -> Color {
    // Cloth and leather are never as bright as light is.
    let c = face::chord(&l.t, l.accent)[number(name) as usize % 6];
    let c = mix(c, mix(c, Color::BLACK, 0.4), 0.2);
    let c = mix(c, crate::theme::hex("#6b6660"), 0.24);
    if l.paper_dark() {
        mix(c, Color::BLACK, 0.28)
    } else {
        c
    }
}

/// A cover as a suitcase. `standing`: it can be taken by its handle.
fn suitcase<'a>(app: &App, pic: El<'a>, px: f32, name: &str, near: Padding) -> Drawn<'a> {
    let l = &app.look;
    let g = port(l);
    let round = (px * 0.075).clamp(6.0, 20.0);
    let thick = rim(px);
    let room = 30.0;
    let seed = (number(name) % 61) as f32;
    let shade = Color { a: if g.night { 0.6 } else { 0.36 }, ..Color::BLACK };
    let inks = [paint(l, name), g.steel, shade];
    let paint = move |m: Moment, _: &[Size]| {
        scene(Pic::Trunk, &[room, thick, m.hot, m.drawn, px, px, round, seed], &inks)
    };
    drawn(Pic::Trunk, paint)
        .size(px, px)
        .holds(container(pic).padding(thick), Point::ORIGIN)
        .near(near)
        .room(room)
}
fn rim(px: f32) -> f32 {
    (px * 0.052).clamp(5.0, 13.0).round()
}
/// A large cover on the pages that all interfaces share.
pub fn print<'a>(app: &App, url: &str, px: f32, kind: &str) -> El<'a> {
    let pic = plain_art(app, url, px - 2.0 * rim(px), 2.0, kind);
    suitcase(app, pic, px, url, Padding::ZERO).when(-1.0, 0.5).into()
}
/// Suitcases that come in on their belt.
fn claim<'a>(app: &'a App, all: &[Value], full: f32, edge: f32) -> El<'a> {
    let l = &app.look;
    let g = port(l);
    let gap = 34.0;
    let (n, px) = columns(full - 2.0 * edge, 168.0, gap, 6);
    let some = if n >= 4 { n } else { (n * 2).max(2) };
    let (up, high) = (26.0, 38.0);
    let rows = all[..all.len().min(some)].chunks(n).enumerate().map(|(i, part)| {
        let cards = part.iter().map(|it| {
            let who = text(it, "kind") == "artist";
            let kind = if who { "user" } else { "music" };
            let pic = plain_art(app, text(it, "thumbnail"), px - 2.0 * rim(px), 2.0, kind);
            let case = suitcase(app, pic, px, text(it, "title"), below(100.0)).when(-1.0, 0.5);
            let words = words_of(it, l.p.ink, quiet(app), px);
            tap_still(app, it, column![case, words].spacing(high - 2.0).width(px))
        });
        let cards = row(cards.collect::<Vec<_>>()).spacing(gap);
        let cards = container(cards).padding(pad(up, edge, 0.0, edge)).width(Fill);
        let inks = [g.rubber, g.gap, g.steel, Color::BLACK];
        let belt = move |far: f32| scene(Pic::Belt, &[far, 46.0], &inks);
        carried(cards, belt, (up + px - 9.0, high)).late(0.12 * i as f32).into()
    });
    column(rows.collect::<Vec<El>>()).spacing(20).into()
}
/// Boarding passes with the cover on them.
fn passes<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let g = port(l);
    grid(all, w, (184.0, 30.0), |it, cell, late| {
        let margin = 11.0;
        let px = cell - 2.0 * margin;
        let pic = plain_art(app, text(it, "thumbnail"), px, 3.0, "playlist");
        let tear = 9.0 + margin + px + margin;
        let low = 70.0;
        let seed = (number(text(it, "title")) % 97) as f32;
        let shade = Color { a: if g.night { 0.55 } else { 0.24 }, ..Color::BLACK };
        let strip = paint(l, text(it, "title"));
        let inks = [g.paper, strip, g.print, shade, Color::from_rgb(0.95, 0.16, 0.12)];
        let room = 22.0;
        let card = drawn(Pic::Pass, move |m: Moment, _: &[Size]| {
            scene(Pic::Pass, &[room, tear, m.hot, m.drawn, 9.0, seed, m.turned], &inks)
        });
        let card = card.size(cell, tear + low).room(room).turns(false).when(late, 0.6);
        let words = words_of(it, g.print, mix(g.print, g.paper, 0.34), cell - 2.0 * margin - 30.0);
        let front = column![
            container(pic).padding(pad(9.0 + margin, margin, 0.0, margin)),
            container(words).height(low + margin).align_y(Center).padding([0.0, margin])
        ];
        tap_still(app, it, stack![card, front])
    })
}
/// Labels as they hang on suitcases.
fn labels<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let g = port(l);
    grid(all, w, (168.0, 30.0), |it, cell, late| {
        let head = (cell * 0.2).clamp(28.0, 42.0).round();
        let px = cell - 14.0;
        let name = text(it, "title");
        let angle = ((number(name) % 100) as f32 / 99.0 - 0.5) * 0.05;
        let shade = Color { a: if g.night { 0.55 } else { 0.26 }, ..Color::BLACK };
        let inks = [g.paper, paint(l, name), mix(g.steel, g.gap, 0.35), shade];
        let high = head + px + 7.0;
        let room = 30.0;
        let turned = move |m: Moment| {
            angle * (1.0 - 0.6 * m.hot) + 0.03 * m.hot * (m.turned * 2.6).sin()
                - 0.12 * (1.0 - m.drawn).powi(2) * (m.drawn * 9.0).cos()
        };
        let label = drawn(Pic::Luggage, move |m: Moment, _: &[Size]| {
            scene(Pic::Luggage, &[room, m.hot, m.drawn, turned(m), cell, high, head], &inks)
        });
        let pic = plain_art(app, text(it, "thumbnail"), px, 2.0, "music");
        let label = label
            .size(cell, high)
            .holds(pic, Point::new(7.0, head))
            .near(below(60.0))
            .room(room)
            .tilts(turned)
            .turns(false)
            .when(late, 0.9);
        let words = words_of(it, l.p.ink, quiet(app), cell);
        tap_still(app, it, column![label, words].spacing(12).width(cell))
    })
}
/// As high as a window of a cabin, so that the sides of the picture are cut off.
fn portrait<'a>(app: &App, url: &str, (w, h): (f32, f32), round: f32) -> El<'a> {
    let src = cover_key(app, url, h);
    if let Some(a) = app.art.get(&src) {
        let pic = iced::widget::image(a.handle.clone()).width(w).height(h).border_radius(round);
        return crate::widgets::shown(&a.seen, pic.content_fit(iced::ContentFit::Cover)).into();
    }
    let g = port(&app.look);
    let sign = icon("user", (w * 0.4).round()).color(Color { a: 0.45, ..Color::WHITE });
    let empty = container(sign).center_x(w).center_y(h).style(plate_bare(g.upper, round));
    if src.is_empty() {
        return empty.into();
    }
    let want = src.clone();
    let empty = iced::widget::sensor(empty).key(src).anticipate(200);
    empty.on_show(move |_| Message::WantArt(want.clone())).into()
}
/// Somebody behind the window of a cabin.
fn window<'a>(app: &App, it: &Value, w: f32, late: f32) -> El<'a> {
    let g = port(&app.look);
    let thick = (w * 0.085).round();
    let (iw, ih) = (w - 2.0 * thick, ((w - 2.0 * thick) * 1.36).round());
    let room = 18.0;
    let shade = Color { a: if g.night { 0.55 } else { 0.24 }, ..Color::BLACK };
    let line = Color { a: 0.22, ..Color::BLACK };
    let inks = [g.cabin, mix(g.cabin, Color::BLACK, 0.07), shade, line];
    let paint = move |m: Moment, _: &[Size]| {
        scene(Pic::Porthole, &[iw, ih, room, m.hot, m.drawn, thick], &inks)
    };
    let pic = portrait(app, text(it, "thumbnail"), (iw, ih), iw * 0.43);
    drawn(Pic::Porthole, paint)
        .size(w, ih + 2.0 * thick)
        .holds(pic, Point::new(thick, thick))
        .near(below(34.0))
        .room(room)
        .when(late, 1.1)
        .into()
}
fn crew<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let n = columns(w, 132.0, 18.0, 8).0.min(all.len().max(1));
    let pitch = (w / n as f32).min(240.0).floor();
    let px = (pitch * 0.74).min(164.0).round();
    let cards = all.iter().take(n).enumerate().map(|(i, a)| {
        let pic = container(window(app, a, px, 0.09 * i as f32)).center_x(pitch);
        let name = label(text(a, "title")).font(GATE_BOLD).size(18.0).line_height(1.24);
        let name = container(name.color(l.p.ink)).center_x(Fill).padding([0, 8]).clip(true);
        tap_still(app, a, column![pic, name].spacing(16).width(pitch))
    });
    container(row(cards.collect::<Vec<_>>())).center_x(Fill).into()
}

/// One line of a list. `on`: the look it has, which is another one on a board.
fn song<'a>(
    app: &App,
    on: &Look,
    t: &Track,
    n: Option<usize>,
    (w, h): (f32, f32),
    plays: bool,
) -> El<'a> {
    let dim = on.p.ink_dim;
    let ink = if plays { on.accent } else { on.p.ink };
    let name = label(t.title()).font(GATE_BOLD).size(18.0).line_height(1.24).color(ink).fill();
    let by = label(t.artists()).size(16.5).line_height(1.24).color(dim).fill();
    let words: El = if w < 620.0 {
        column![name, by].width(Fill).into()
    } else {
        row![container(name).width(Fill), container(by).width(Fill)]
            .spacing(24)
            .align_y(Center)
            .into()
    };
    let nr = n.map(|n| {
        let on: El = if plays {
            sounding(app, 22.0, on.accent)
        } else {
            let nr = label((n + 1).to_string()).font(GATE_BOLD).size(18.0).line_height(1.0);
            nr.color(dim).into()
        };
        container(on).center_x(if slim(app) { 28 } else { 40 })
    });
    let pic = artwork(app, &t.thumbnail(), (h - 16.0).min(46.0), 3.0, "music");
    let length: El = if w >= 520.0 {
        let s = t.duration();
        let n = s.chars().count().max(4);
        flaps(s, skin(on), app.density()).cells(25.0, n).right().into()
    } else {
        label(t.duration()).size(16.0).color(dim).into()
    };
    let r = row![].push(nr).push(pic).push(container(words).width(Fill)).push(length);
    container(r.spacing(15).align_y(Center))
        .padding([0, 12])
        .height(h)
        .width(Fill)
        .clip(true)
        .into()
}
fn songs<'a>(app: &'a App, d: &Day, w: f32) -> El<'a> {
    let l = &app.look;
    let on = aboard(l);
    let inner = 14.0;
    let w = w - 2.0 * (FRAME + inner);
    let gap = 34.0;
    let two = w >= 900.0;
    let cell = if two { ((w - gap) / 2.0).floor() } else { w };
    let n = d.songs.1.len().min(if two { 10 } else { 6 });
    let half = if two { n.div_ceil(2) } else { n };
    let part = |from: usize, to: usize| {
        let mut all = column![].width(cell).spacing(2);
        for i in from..to {
            let it = crate::ids::as_song(&d.songs.1[i]);
            let t = Track(&it);
            let plays = app.pb.now.as_ref().is_some_and(|n| Track(n).id() == t.id());
            let one = wave(song(app, &on, &t, Some(i), (cell, 60.0), plays));
            all = all.push(tap_song(app, &d.songs, i, one));
        }
        all
    };
    let all = row![part(0, half)].push((half < n).then(|| part(half, n))).spacing(gap);
    container(board(l, all, inner)).padding(-ROOM).into()
}

/// The sign of a gate: its letter, its number, and an arrow that shows the way.
fn gates<'a>(app: &'a App, d: &Day, w: f32) -> El<'a> {
    let l = &app.look;
    let g = port(l);
    let gap = 26.0;
    let (n, cell) = columns(w, 178.0, gap, 6);
    let some = if n >= 5 { n } else { n * 2 };
    let all: Vec<_> = d.moods.iter().take(some).collect();
    let which = apart(all.iter().map(|m| number(&m.0) as usize % 8), 8);
    let cards = all.into_iter().zip(which).enumerate().map(|(i, (m, way))| {
        let shade = Color { a: if g.night { 0.55 } else { 0.28 }, ..Color::BLACK };
        // Every third one is a dark sign.
        let (plate, on) = if i % 3 == 1 { (g.frame, g.bright) } else { (g.sign, g.on_sign) };
        let inks = [plate, on, shade, g.steel];
        let room = 20.0;
        let paint = move |m: Moment, _: &[Size]| {
            let p = [way as f32, m.hot, m.drawn, m.turned, room, 14.0];
            scene(Pic::Gate, &p, &inks)
        };
        let high = (cell * 0.46).clamp(78.0, 104.0).round();
        let code = format!("{}{}", char::from(b'A' + (i % 6) as u8), i * 7 % 9 + 1);
        let size = high * 0.62;
        let at = ((0.0, 0.5), (18.0 + size * 0.46, 7.0));
        let pic = drawn(Pic::Gate, paint)
            .size(cell, high + 14.0)
            .word(Word { text: code, size, font: FLAP, ink: on, at })
            .near(below(34.0))
            .room(room)
            .turns(false)
            .when(0.1 * i as f32, 0.8);
        let word = label(m.0.clone()).font(GATE_BOLD).size(18.0).line_height(1.24);
        let word = container(word.color(l.p.ink).fill()).width(Fill).padding([0, 4]);
        let r = mouse_area(column![pic, word].spacing(10).width(cell)).on_press(mood_msg(d, i));
        wave(r.interaction(iced::mouse::Interaction::Pointer)).into()
    });
    table(cards.collect(), n, cell, gap, 26.0)
}
/// The moods in a row, on the page of one of them.
fn mood_words<'a>(app: &'a App, d: &Day) -> El<'a> {
    let g = port(&app.look);
    let all = d.moods.iter().enumerate().map(|(i, (name, key))| {
        let on = !d.mood.is_empty() && *key == d.mood;
        let (ground, ink) = if on { (g.sign, g.on_sign) } else { (g.frame, g.letter) };
        let word = label(name.clone()).font(GATE_BOLD).size(17.0).line_height(1.22);
        let word = link(word, ink, if on { ink } else { g.bright }, mood_msg(d, i));
        container(word).padding([9, 15]).style(plate_bare(ground, 5.0)).into()
    });
    row(all.collect::<Vec<_>>()).spacing(9).wrap().vertical_spacing(9).into()
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let named = |name: &str, about: About, way: &Option<Message>| {
        container(led(app, title(app, name, l.p.ink), about, way)).padding([0.0, edge])
    };
    let head = |name: &str, about: About, way: &Option<Message>, body: El<'a>| -> El<'a> {
        let body = container(body).padding([0.0, edge]);
        column![named(name, about, way), body].spacing(26).into()
    };
    if !d.mood.is_empty() {
        let more = d.has_more(app).then(|| d.more(app));
        let all = column![mood_words(app, d)].push(more).push(space().height(60)).spacing(36);
        return container(all).padding(pad(30.0, edge, 0.0, edge)).into();
    }
    let t = top_song(app);
    let plays = app.pb.now.is_some();
    let open = if plays { Message::Poster } else { t.play.clone() };
    let there = app.size.height - top() - if plays { foot() } else { 0.0 };
    // The board reaches further out than everything else, and the title below it can be seen.
    let out = (edge * 0.4).min(30.0);
    let bw = full - 2.0 * (edge - out) + 2.0 * ROOM;
    let least = if full < 760.0 { 560.0 } else { 430.0 };
    let bh = (there - if there > 620.0 { 56.0 } else { 0.0 }).clamp(least, 760.0);
    let hero = departing(app, &t, (bw, bh), open, true);
    let hero = container(hero).width(bw).height(bh);
    let mut page = column![container(hero).center_x(Fill)].spacing(64).width(Fill);
    if !d.recent.is_empty() {
        let body = claim(app, &d.recent, full, edge);
        page = page.push(column![named("Baggage claim", About::Things, &d.ways.recent), body]);
    }
    if !d.mixes.1.is_empty() {
        let own = d.mixes.0 == "Your playlists";
        let name = if own { "Your playlists" } else { "Boarding passes" };
        page = page.push(head(name, About::Lists, &d.ways.mixes, passes(app, &d.mixes.1, w)));
    }
    if !d.artists.is_empty() {
        let body = crew(app, &d.artists, w);
        page = page.push(head("Window seats", About::People, &d.ways.artists, body));
    }
    if d.songs.1.len() >= 3 {
        let body = songs(app, d, w);
        page = page.push(head("More departures", About::Things, &d.ways.songs, body));
    }
    if !d.moods.is_empty() {
        page = page.push(head("Pick a gate", About::Things, &None, gates(app, d, w)));
    }
    if d.fresh.1.len() >= 2 {
        let body = labels(app, &d.fresh.1, w);
        page = page.push(head("New arrivals", About::Things, &d.ways.fresh, body));
    }
    if d.has_more(app) {
        page = page.push(container(d.more(app)).padding([0.0, edge]));
    }
    page.push(space().height(20)).into()
}

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    let l = &app.look;
    let on = aboard(l);
    let (full, edge) = wide(app);
    let room = app.size.height - top() - if app.pb.now.is_some() { foot() } else { 0.0 };
    let left_w = (full * 0.26).clamp(230.0, 380.0).round();
    let gap = (full * 0.055).clamp(40.0, 76.0);
    let h = 60.0;
    let alone = full - 2.0 * edge < left_w + gap + 420.0;
    let w = full - 2.0 * edge - left_w - gap;
    let look = if alone { l } else { &on };
    let right = list.rows(app, h, |i| {
        let t = list.song(i);
        let plays = list.plays(app, i);
        let heart = row_heart(app, &t, (look.p.ink_dim, look.accent));
        let r = row![song(app, look, &t, Some(i), (w - 36.0, h), plays), heart].align_y(Center);
        list.press(app, i, container(hovered_row(look, r)).height(h))
    });
    if alone {
        let all = beside(app, &list, left_w, gap, 20.0, space().into(), right);
        return container(all).height(Fill).width(Fill).into();
    }
    // The keys below must be there without scrolling.
    let px = left_w.min(room - 296.0).round();
    let pic = (px >= 90.0).then(|| {
        let art = plain_art(app, list.art, px - 2.0 * rim(px), 2.0, "playlist");
        let case = suitcase(app, art, px, list.title, Padding::ZERO).when(-1.0, 0.5);
        container(case).padding(pad(22.0, 0.0, 18.0, 0.0))
    });
    let (size, lines) = fits(list.title, (left_w, 104.0), 3, 54.0);
    let words = column![
        name(list.title, size.max(27.0), lines, l.p.ink),
        label(list.meta.clone()).size(17.0).color(quiet(app)).fill()
    ]
    .spacing(8);
    let mix_ = Message::PlayFrom(None, Some(true));
    let keys = row![
        play(app, "play", 64.0, Message::PlayFrom(None, Some(false))),
        sign("shuffle", 23.0, l.p.ink, l.accent, mix_),
        list.more(app),
    ]
    .spacing(12)
    .align_y(Center);
    let filter = super::super::media::filter(app, "Find a song");
    let left = column![space().height(8)].push(pic);
    let left = left.push(words).push(keys).push(filter).spacing(14).width(left_w);
    // The board stays, and the lines move on it.
    let (up, inner) = (22.0, FRAME + 8.0);
    let all = beside(app, &list, left_w, gap, 10.0, left.into(), right);
    let all = container(all).padding(pad(up + FRAME, 0.0, up + FRAME, 0.0)).height(Fill);
    let from = edge + left_w + gap - inner - ROOM;
    let hull = container(hull(l, ROOM, FRAME, ROUND)).padding(pad(
        up - ROOM + 4.0,
        edge - inner - ROOM,
        up - ROOM + 4.0,
        from,
    ));
    stack![all].push_under(hull).into()
}

pub fn search(app: &App) -> El<'_> {
    let l = &app.look;
    let on = aboard(l);
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let size = (w * 0.046).clamp(30.0, 60.0);
    let line = container(ask(app, size, FLAP, "Where to?")).height(size * 1.36);
    let line = container(line).align_y(Center);
    let out = 2.0 * ROOM - 2.0 * FRAME;
    let head = container(board(l, line, 12.0)).width(w + out).padding(pad(2.0, 0.0, 0.0, 0.0));
    let head = container(head).center_x(Fill);
    let body: El = match found(app) {
        Err(e) => container(e).padding(pad(4.0, edge, 0.0, edge)).height(Fill).into(),
        Ok(f) => {
            let gap = (w * 0.05).clamp(26.0, 72.0);
            let left = (w * 0.27).clamp(220.0, 340.0).round();
            let two = w >= 780.0 && f.top.is_some();
            let mut r = row![].spacing(gap);
            if let Some(t) = f.top.as_ref().filter(|_| two) {
                r = r.push(best(app, t, left));
            }
            let inside = if two { w - left - gap } else { w } - 2.0 * (FRAME + 12.0);
            let mut songs = column![].width(Fill).spacing(2);
            for s in f.songs.iter().take(7) {
                let t = Track(s);
                let plays = app.pb.now.as_ref().is_some_and(|n| Track(n).id() == t.id());
                let heart = row_heart(app, &t, (on.p.ink_dim, on.accent));
                let one = song(app, &on, &t, None, (inside - 36.0, 60.0), plays);
                songs = songs.push(song_press(app, s, row![one, heart].align_y(Center)));
            }
            let songs = container(board(l, songs, 12.0)).padding(-ROOM);
            r = r.push(column![songs].push(more_songs(app, &f)).spacing(16));
            let mut all = column![r].spacing(58);
            let name = |s: &str| title(app, s, l.p.ink);
            if !f.artists.is_empty() {
                let way = found_all(&f.artists, "artists");
                let head = led(app, name("Artists"), About::People, &way);
                all = all.push(column![head, crew(app, &f.artists, w)].spacing(24));
            }
            if !f.albums.is_empty() {
                let way = found_all(&f.albums, "albums");
                let head = led(app, name("Albums"), About::Things, &way);
                all = all.push(column![head, labels(app, &f.albums, w)].spacing(34));
            }
            if !f.playlists.is_empty() {
                let way = found_all(&f.playlists, "playlists");
                let head = led(app, name("Playlists"), About::Lists, &way);
                all = all.push(column![head, passes(app, &f.playlists, w)].spacing(26));
            }
            scrolled(app, all.push(space().height(under(app))).padding(pad(12.0, edge, 0.0, edge)))
        }
    };
    column![head, answer(app, (edge, edge), body)].into()
}
fn best<'a>(app: &'a App, t: &Value, w: f32) -> El<'a> {
    let l = &app.look;
    let title = text(t, "title").to_string();
    let (size, lines) = fits(&title, (w, 104.0), 2, 48.0);
    let pic: El = if text(t, "kind") == "artist" {
        container(window(app, t, w * 0.7, 0.0)).center_x(w).into()
    } else {
        let art = plain_art(app, text(t, "thumbnail"), w - 2.0 * rim(w), 2.0, "music");
        let case = suitcase(app, art, w, &title, below(90.0)).when(-1.0, 0.6);
        container(case).padding(pad(20.0, 0.0, 8.0, 0.0)).into()
    };
    let words = column![
        name(&title, size.max(26.0), lines, l.p.ink),
        label(text(t, "subtitle")).size(17.0).color(quiet(app)).fill()
    ];
    tap_still(app, t, column![pic, words.spacing(6)].spacing(16).width(w))
}

/// The line that is sung on the large board, and the next ones below it.
fn sung_board<'a>(app: &'a App, (w, h): (f32, f32)) -> El<'a> {
    let l = &app.look;
    let k = skin(l);
    let verse = |step: i32| {
        let v = Verse::new(
            l,
            app.lyrics.song.clone(),
            app.lyric_pos_ms(),
            app.playing() && app.pb.seek_drag.is_none(),
            false,
            Sing::Stage,
        );
        flaps::sung(v.pace(app.pb.speed()), step, k, app.density())
    };
    let inner = if w < 640.0 { 12.0 } else { 22.0 };
    let off = 2.0 * (ROOM + FRAME + inner);
    let ih = h - off;
    let quiet_ = mix(k.ink, k.lower, 0.42);
    let soon = Skin { ink: quiet_, hot: quiet_, ..k };
    let next = ih >= 250.0;
    let low = if next { ((ih * 0.24) / 2.0).clamp(26.0, 44.0).round() } else { 0.0 };
    let under = if next { 2.0 * low + 3.0 + 28.0 + 22.0 } else { 0.0 };
    let rows = if ih < 300.0 { 3 } else { 5 };
    let now = verse(0).fits(rows, ih - under, 150.0);
    let all = column![now].spacing(22).push(next.then(|| {
        let next = flaps::sung(
            Verse::new(
                l,
                app.lyrics.song.clone(),
                app.lyric_pos_ms(),
                app.playing(),
                false,
                Sing::Stage,
            )
            .pace(app.pb.speed()),
            1,
            soon,
            app.density(),
        );
        column![heading(l, "Next"), next.fits(2, 2.0 * low + 3.0, low)].spacing(8)
    }));
    board(l, all, inner)
}

pub fn lyrics(app: &App) -> El<'_> {
    let l = &app.look;
    let g = port(l);
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let h = app.size.height - foot() - top();
    let t = top_song(app);
    let tools = container(lyric_tools(app, g.line, g.bright)).width(Fill).align_x(iced::Right);
    let tools = container(tools).height(46).align_y(Center).padding([0.0, edge]);
    let alone = full < 900.0;
    let low = h < 330.0;
    let choose = film::switch(app, 260.0).filter(|_| !low);
    let space_ = h - 46.0 - 24.0 - if choose.is_some() { 60.0 } else { 0.0 };
    let most = if app.film.showing() { w * 0.4 } else { w * 0.27 };
    let size = (most, space_ - if low { 6.0 } else { 78.0 });
    let (pic, px) = shown(app, spot::FRONT, &t.art, size);
    let gap = 40.0;
    let inside = w - if alone { 0.0 } else { px + gap };
    let words: El = if sings(app) {
        let size = (inside + 2.0 * ROOM - 12.0, (h - 46.0 + 6.0).max(150.0));
        let all = container(sung_board(app, size)).width(size.0);
        container(all).padding([0.0, 6.0 - ROOM]).height(Fill).align_y(Center).into()
    } else {
        container(verses(app)).height(Fill).into()
    };
    if alone {
        let words = container(words).padding([0.0, edge]).height(Fill);
        return column![tools, words].into();
    }
    let one = |s: &str, font, c| {
        label(s.to_string()).font(font).size(19.0).line_height(1.25).color(c).fill()
    };
    let named = column![one(&t.title, GATE_BOLD, g.line), one(&t.by, GATE, pale(&g))];
    let named = (!low).then(|| named.width(px));
    let pic = column![to_stage(pic, Message::Poster)].push(named).push(choose).spacing(18);
    let pic = container(pic).height(Fill).align_y(Center).padding(pad(0.0, 0.0, 14.0, 0.0));
    let words = container(words).width(inside).height(Fill);
    let all = row![words, pic].spacing(gap);
    column![tools, container(all).padding([0.0, edge]).height(Fill)].into()
}

pub fn player(app: &App) -> El<'_> {
    let l = &app.look;
    let g = port(l);
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let h = app.size.height - top();
    let t = top_song(app);
    let open = Message::Stage(false);
    let low = h < 520.0;
    let key = |n: &'static str, size: f32, msg| sign(n, size, g.line, g.bright, msg);
    let lane = (h * 0.2).clamp(56.0, 170.0).round();
    let d = if low { 52.0 } else { 74.0 };
    let foot = d + if low { 10.0 } else { 30.0 };
    let main = row![
        key("previous", 26.0, call("prev_track")),
        play(app, t.icon, d, toggle_play()),
        key("next", 26.0, call("next_track")),
    ]
    .spacing(if w < 420.0 { 4 } else { 18 })
    .align_y(Center);
    let left = like(app, 23.0, (g.line, g.bright, g.bright));
    let right = row![
        key("mic", 22.0, Message::Stage(true)),
        key("chevron-down", 24.0, Message::Stage(false)),
    ]
    .spacing(if w < 420.0 { 0 } else { 10 })
    .align_y(Center);
    let tall = if w < 520.0 { 24.0 } else { 32.0 };
    let at = |s: f64, hot: bool| {
        let s = time(s);
        let n = s.chars().count().max(4);
        flaps(s, skin(l), app.density()).cells(tall, n).right().loud(hot)
    };
    let (from, to) = (at(app.pb.shown_position(), true), at(app.pb.duration, false));
    let one = |r| container(r).width(Fill);
    let keys = if w < 420.0 {
        row![one(row![left]), main, one(row![right]).align_x(iced::Right)]
    } else {
        row![
            one(row![from, left].spacing(16).align_y(Center)),
            main,
            one(row![right, to].spacing(16).align_y(Center)).align_x(iced::Right)
        ]
    };
    let keys = container(keys.align_y(Center)).height(foot).align_y(Center).padding([0.0, edge]);
    let out = (edge * 0.4).min(30.0);
    let size = (full - 2.0 * (edge - out) + 2.0 * ROOM, h - lane - foot - 4.0);
    let all = container(departing(app, &t, size, open, false)).width(size.0).height(size.1);
    let song = container(runway(app, lane)).padding([0.0, edge]);
    column![container(all).center_x(Fill), song, keys, space().height(4)].into()
}

pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let l = &app.look;
    let g = port(l);
    let k = skin(l);
    let t = small(app);
    let low = s.height < 400.0;
    let beside = low && s.width >= 440.0;
    let names = |rows: usize, high: f32, most: f32| {
        let name = flaps(t.title.clone(), k, app.density()).fits(rows, high, most);
        let by = label(t.by.clone()).size(16.0).line_height(1.2).color(pale(&g)).fill();
        column![name, by].spacing(6).width(Fill)
    };
    let keys = |d: f32| {
        row![
            sign("previous", 22.0, g.line, g.bright, call("prev_track")),
            play(app, t.icon, d, toggle_play()),
            sign("next", 22.0, g.line, g.bright, call("next_track"))
        ]
        .spacing(16)
        .align_y(Center)
    };
    let open = container(enlarge(g.line, g.bright)).width(Fill).align_x(iced::Right).padding(6);
    if beside {
        let px = mini_px(s);
        let (pic, _) = shown(app, spot::MINI, &t.art, (px, s.height - 40.0));
        let high = (s.height - 214.0).clamp(26.0, 92.0);
        let right = column![
            grip(
                container(names(if high > 60.0 { 2 } else { 1 }, high, 44.0))
                    .padding(pad(0.0, 34.0, 0.0, 0.0))
            ),
            runway(app, 42.0),
            container(keys(50.0)).center_x(Fill),
            tools
        ]
        .spacing(5)
        .padding(pad(0.0, 16.0, 0.0, 0.0));
        let all = row![grip(container(pic).center_x(px)), right].spacing(18).align_y(Center);
        let all = container(all).height(Fill).align_y(Center).padding(pad(0.0, 0.0, 0.0, 20.0));
        return stack![all, open].into();
    }
    let edge = 20.0;
    let w = s.width - 2.0 * edge;
    let there = app.film.there() && !low;
    let (d, tall) = if low { (48.0, 42.0) } else { (60.0, 60.0) };
    let under = 6.0 + small::TOOLS + 6.0 + d + if low { 4.0 } else { 10.0 };
    let choose = there.then(|| film::switch(app, 170.0)).flatten();
    let title_h = if s.height >= 520.0 { 74.0 } else { 38.0 };
    let words_h = title_h + 28.0;
    let rest = tall + words_h + 16.0 + if choose.is_some() { 48.0 } else { 0.0 };
    let high = s.height - under - rest - 28.0;
    let gap = if low { 8.0 } else { 14.0 };
    let head: El = if high >= 100.0 {
        let (pic, _) = shown(app, spot::MINI, &t.art, (w, high));
        let pic = grip(container(pic).center_x(Fill));
        let rows = if title_h > 60.0 { 2 } else { 1 };
        column![pic, grip(names(rows, title_h, 40.0))].spacing(gap).into()
    } else {
        // Too low for a large picture, so a small one stands beside the name.
        let pic = shown_small(app, spot::MINI, &t.art, 62.0);
        let names = container(names(1, 34.0, 34.0)).padding(pad(0.0, 26.0, 0.0, 0.0));
        grip(row![pic, names].spacing(14).align_y(Center))
    };
    let head = column![head].push(choose.map(|f| container(f).center_x(Fill))).spacing(gap);
    let all = column![
        container(head).height(Fill).align_y(Center),
        runway(app, tall),
        space().height(if low { 4 } else { 10 }),
        container(keys(d)).center_x(Fill),
        space().height(6),
        tools
    ];
    let all = container(all).padding(pad(14.0, edge, 6.0, edge)).height(Fill).width(Fill);
    stack![all, open].into()
}
/// How wide the row of small keys is in a small window.
pub fn mini_tools(s: Size) -> f32 {
    if s.height < 400.0 && s.width >= 440.0 {
        s.width - mini_px(s) - 54.0
    } else {
        s.width - 20.0
    }
}
fn mini_px(s: Size) -> f32 {
    (s.height - 40.0).min(s.width - 270.0).max(100.0).round()
}

/// The plane of the new song takes off.
pub fn takes_off(app: &App, song: &str) -> flourish::Flourish {
    let g = port(&app.look);
    let y = 1.0 - (foot() - EDGE - 31.0) / app.size.height.max(1.0);
    let shade = Color { a: 0.34, ..Color::BLACK };
    flourish::takes_off(song, (0.02, y), [g.plane, g.sign, shade])
}
