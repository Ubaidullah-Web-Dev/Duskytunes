//! Cosmos: a clear night over an old star atlas. The song is a light that travels once around its
//! cover, the next songs are planets on their way to the middle.

use super::*;
use crate::face::{ORBIT, ORBIT_BOLD, STARS};
use crate::widgets::heavens::Heavens;
use crate::widgets::orbit::{self, Orbit, Planet};
use crate::widgets::scene::figure;
use iced::widget::{column, pin};
use iced::Point;

fn quiet(app: &App) -> Color {
    app.look.p.ink_dim
}
fn wide(app: &App) -> (f32, f32) {
    let w = super::super::home::full_width(app);
    (w, side(w))
}
/// Thin lines between things.
fn hair(app: &App) -> Color {
    alpha(app.look.accent, 0.3)
}
fn inks(app: &App) -> [Color; 3] {
    [app.look.accent, app.look.p.ink, alpha(app.look.accent, 0.5)]
}
/// The stars and the band of light across the sky.
fn lights(app: &App) -> [Color; 2] {
    let l = &app.look;
    let band = if l.paper_dark() {
        alpha(face::chord(&l.t, l.accent)[1], 0.26)
    } else {
        alpha(mix(l.p.paper_lift, Color::WHITE, 0.6), 0.9)
    };
    [l.p.ink, band]
}
pub fn sky(app: &App, live: bool) -> El<'_> {
    let page = match app.page() {
        Page::Home => 0.0,
        Page::Search => 1.0,
        Page::Library => 2.0,
        Page::Radio => 3.0,
        _ => 4.0,
    };
    let x = page * 230.0 + app.stack.len() as f32 * 110.0;
    let up = if app.stage { -360.0 } else { app.route().media.scroll * 0.1 };
    let open = app.stage || app.theatre || app.focus || app.page() == Page::Home;
    let bright = match app.page() {
        _ if open => 1.0,
        Page::Search | Page::Playlist | Page::Album => 0.45,
        _ => 0.34,
    };
    // Dark stars on a pale sky are louder than the other way round.
    let bright = if app.look.paper_dark() { bright } else { bright * 0.72 };
    let sky = Heavens { at: (x, up), many: 0.78, band: 1.0, inks: lights(app), live, bright };
    sky.into()
}

/// A star, `r` from its middle to its points.
pub fn star<'a>(r: f32, c: Color) -> El<'a> {
    let d = (r * 2.4).ceil();
    scene(Pic::Star, &[r, 0.0, 0.22], &[c, c]).size(d, d).into()
}
fn circle<'a>(d: f32, c: Color) -> El<'a> {
    let line = iced::Border { color: c, width: 1.0, radius: (d / 2.0).into() };
    container(space())
        .width(d)
        .height(d)
        .style(move |_| fill_style(Color::TRANSPARENT, line))
        .into()
}
/// A round picture with a thin ring around it, `d` wide with it.
pub fn ringed<'a>(l: &Look, pic: impl Into<El<'a>>, d: f32, gap: f32) -> El<'a> {
    let line = iced::Border { color: alpha(l.accent, 0.8), width: 1.2, radius: (d / 2.0).into() };
    let paper = l.p.paper;
    container(pic).padding(gap).style(move |_| fill_style(paper, line)).into()
}
/// The double frame of a plate in an atlas.
pub fn framed<'a>(l: &Look, content: impl Into<El<'a>>) -> El<'a> {
    let c = l.accent;
    let inside =
        container(content).padding(1).style(plate(Color::TRANSPARENT, alpha(c, 0.28), 0.0));
    container(inside).padding(7).style(plate(alpha(l.p.paper, 0.4), alpha(c, 0.55), 0.0)).into()
}
const FIGURES: usize = 16;
thread_local! {
    /// The constellations on the home page. A list opened from there has the same one.
    static SKY: std::cell::RefCell<Vec<(String, usize)>> = const { std::cell::RefCell::new(Vec::new()) };
}
fn chart(app: &App, name: &str, w: f32, h: f32) -> Scene {
    let l = &app.look;
    let n = number(name);
    let own = SKY.with_borrow(|all| all.iter().find(|a| a.0 == name).map(|a| a.1));
    let own = own.unwrap_or(n as usize % FIGURES);
    let ground = mix(l.p.paper_lift, l.p.paper, 0.2);
    let [stars, band] = lights(app);
    let band = alpha(band, if l.paper_dark() { 0.42 } else { 0.8 });
    let p = [own as f32, (n / 6 % 2) as f32, (n % 61) as f32, 1.0];
    scene(Pic::Plate, &p, &[l.accent, stars, band, ground]).size(w, h)
}
fn title<'a>(app: &App, s: &str) -> El<'a> {
    label(s).font(STARS).size(43.0).line_height(1.1).color(app.look.p.ink).fill().into()
}

/// The dial. `n`: how many planets it has.
fn dial<'a>(
    app: &'a App,
    radius: f32,
    thick: f32,
    n: usize,
    live: bool,
    spot: &'static str,
) -> El<'a> {
    let (l, pb) = (&app.look, &app.pb);
    let t = top_song(app);
    let msg = match () {
        _ if spot == spot::MINI => Message::Noop,
        _ if app.stage => Message::Stage(true),
        _ => Message::Poster,
    };
    let cover = playing_cover(app, spot, &t.art, radius * 2.0, radius);
    let middle = if spot == spot::MINI { grip(cover) } else { to_stage(cover, msg) };
    let planets = coming(app, if pb.now.is_some() { n } else { 0 }).into_iter().map(|(i, song)| {
        let t = Track(song);
        Planet {
            key: t.id(),
            cover: artwork(app, &t.thumbnail(), orbit::PLANET, orbit::PLANET / 2.0, "music"),
            name: t.title(),
            by: t.artists(),
            index: i,
        }
    });
    let known = pb.duration > 0.0;
    Orbit {
        key: pb.now.as_ref().map(|n| Track(n).id()).unwrap_or_default(),
        radius,
        thick,
        middle,
        planets: planets.collect(),
        max: if known { pb.duration } else { 0.001 },
        value: if known { pb.shown_position() } else { 0.0 },
        run: if app.playing() && known { pb.speed() } else { 0.0 },
        live,
        inks: [l.accent, l.p.ink, l.p.ink, l.p.paper],
        font: ORBIT,
    }
    .into()
}
/// The largest dial that fits, as the radius of its cover and how thick its lines are.
fn fits(w: f32, h: f32) -> (f32, f32) {
    let r = (w.min(h) / 4.74).clamp(38.0, 210.0);
    (r, (r / 166.0).clamp(0.45, 1.15))
}
/// The timeline on pages that all interfaces share.
pub fn scale(app: &App, h: f32) -> El<'_> {
    seek(app, Rail::Ruler, h.min(56.0), inks(app))
}
/// While the video plays it has the place of the dial, with the scale below.
fn screen(app: &App, w: f32) -> El<'_> {
    let t = top_song(app);
    let px = ((w - 20.0) / 1.42).max(120.0);
    let pic = framed(&app.look, playing_cover(app, spot::FRONT, &t.art, px, 0.0));
    column![pic, seek(app, Rail::Ruler, 34.0, inks(app))].spacing(18).width(w).into()
}

pub fn nav(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let small = w < 860.0;
    let sign =
        stack![circle(34.0, alpha(l.accent, 0.9)), iced::widget::center(star(12.0, l.accent))]
            .width(34)
            .height(34);
    let mut brand = row![sign].spacing(14).align_y(Center);
    if !tight(app) {
        let name = label("Duskytunes").font(STARS).size(if small { 25.0 } else { 30.0 });
        brand = brand.push(name.color(l.p.ink));
    }
    let brand = mouse_area(brand)
        .on_press(go(app, Page::Home))
        .interaction(iced::mouse::Interaction::Pointer);
    let gap = if slim(app) {
        10
    } else if small {
        20
    } else {
        40
    };
    let mut r = row![brand, space::horizontal()].spacing(gap).align_y(Center);
    for (name, _, page) in PAGES {
        let on = here(app, page);
        let ink = if on { l.accent } else { quiet(app) };
        let word = link(
            label(name).size(if slim(app) { 17.0 } else { 19.0 }),
            ink,
            l.p.ink,
            go(app, page),
        );
        // A small planet stands below the page that is open.
        let round = iced::Border { radius: 3.0.into(), ..Default::default() };
        let dot: El = if on {
            container(mark_of("nav", l.accent, round)).width(6).height(6).into()
        } else {
            space().width(6).height(6).into()
        };
        r = r.push(column![space().height(11), word, dot].spacing(5).align_x(Center));
    }
    let r = r.push(corner(app, l.p.ink, l.accent));
    container(r).padding([0.0, edge]).height(top()).align_y(Center).into()
}

pub fn bar(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = (app.size.width, side(app.size.width));
    let t = small(app);
    let words = column![
        label(t.title).size(18.0).color(l.p.ink).fill(),
        label(t.by).size(16.0).color(quiet(app)).fill()
    ]
    .spacing(1);
    let pic = ringed(l, playing_cover(app, spot::BAR, &t.art, 62.0, 31.0), 72.0, 5.0);
    let song = row![pic, rolled(app, words)].spacing(18).align_y(Center);
    let open = if app.stage { Message::Stage(false) } else { Message::Poster };
    let mut r = row![
        container(to_stage(song, open)).width(Length::FillPortion(if w < 1100.0 { 6 } else { 3 })),
        back_key(app, 22.0, l.p.ink, l.accent),
        play_key(app, t.icon, 54.0, toggle_play()),
        sign("next", 22.0, l.p.ink, l.accent, call("next_track")),
    ]
    .spacing(12)
    .align_y(Center);
    if w >= 820.0 {
        let clock = |s: f64| label(time(s)).size(17.0).color(quiet(app));
        r = r
            .push((w >= 1100.0).then(|| clock(app.pb.shown_position())))
            .push(container(seek(app, Rail::Ruler, 38.0, inks(app))).width(Length::FillPortion(6)))
            .push((w >= 1100.0).then(|| clock(app.pb.duration)));
    }
    let r = container(r.push(extras(app, w))).padding([0.0, edge]).height(Fill).align_y(Center);
    let ground = alpha(l.p.paper, 0.82);
    floor(app, ground, 0.0, column![hline(hair(app)), r.width(Fill)].height(foot()))
}

fn hero(app: &App, full: f32, edge: f32) -> El<'_> {
    let l = &app.look;
    let t = top_song(app);
    let w = full - 2.0 * edge;
    let room =
        (app.size.height - top() - if app.pb.now.is_some() { foot() } else { 0.0 }).max(300.0);
    let plays = app.pb.now.is_some();
    let film = app.film.showing();
    let tall = full < 780.0;
    // In a narrow window the dial leaves room for the words below it.
    let title = (w * 0.15).clamp(40.0, 96.0);
    let below = if tall { (room - 246.0 - title * 1.1).max(room * 0.42) } else { room - 8.0 };
    let (r, k) = fits(if tall { w } else { w * 0.55 }, below);
    let d = if film && !tall { w * 0.52 } else { orbit::room(r, k).min(w) };
    let gap = (w * 0.03).clamp(18.0, 60.0);
    let inside = if tall { w } else { w - d - gap };
    let size = if tall { title } else { (inside * 0.21).clamp(44.0, 128.0) };
    let head = if tall { big_middle } else { big };
    let hello = label(t.hello).size(22.0).color(l.accent);
    let by = label(t.by).size(26.0).color(l.p.ink).fill();
    let mut keys = row![play_key(app, t.icon, 82.0, t.play)].spacing(18).align_y(Center);
    if plays {
        keys = keys.push(sign("next", 29.0, l.p.ink, l.accent, call("next_track"))).push(like(
            app,
            27.0,
            (l.p.ink, l.accent, l.accent),
        ));
        if app.pb.duration > 0.0 && inside >= 360.0 {
            let clock = format!("{} of {}", time(app.pb.shown_position()), time(app.pb.duration));
            keys = keys.push(label(clock).size(20.0).color(quiet(app)));
        }
    }
    let mut words = column![
        hello,
        head(t.title, size, STARS, 0.98, l.p.ink, if tall { 2.0 } else { 3.0 }),
        if tall { by.center() } else { by },
        space().height(8),
        keys
    ]
    .spacing(14)
    .width(Fill);
    if tall {
        words = words.align_x(Center);
    }
    if let Some(p) = chosen(app, 84.0) {
        words = words.push(p);
    }
    let pic = if film { screen(app, d) } else { dial(app, r, k, 3, app.hero_live(), spot::FRONT) };
    let all: El = if tall {
        column![pic, words].spacing(14).align_x(Center).width(Fill).into()
    } else {
        row![container(words).width(Fill), pic].spacing(gap).align_y(Center).into()
    };
    let all = container(all).padding([0.0, edge]).width(Fill);
    if tall {
        all.into()
    } else {
        all.height(room).align_y(Center).into()
    }
}

/// How far down each cover of a row hangs.
const HANGS: [f32; 8] = [16.0, 62.0, 0.0, 52.0, 8.0, 64.0, 12.0, 48.0];

fn recent<'a>(app: &'a App, d: &Day, w: f32) -> El<'a> {
    let l = &app.look;
    let gap = 26.0;
    let (n, cell) = columns(w, 158.0, gap, d.recent.len().min(7));
    let ring = cell.min(196.0);
    let x = |i: usize| i as f32 * (cell + gap) + cell / 2.0;
    let places: Vec<Point> = (0..n).map(|i| Point::new(x(i), HANGS[i % 8] + ring / 2.0)).collect();
    let line = figure(&places, [n as f32, 0.0, 1.2, 0.0, 0.0, 0.0, 0.0], [l.accent, l.p.ink]);
    let cards = d.recent.iter().take(n).enumerate().map(|(i, it)| {
        let pic = ringed(l, cover(app, it, ring - 16.0, ring / 2.0 - 8.0), ring, 8.0);
        let words = column![
            label(text(it, "title")).size(18.5).color(l.p.ink).fill().center(),
            label(text(it, "subtitle")).size(16.0).color(quiet(app)).fill().center()
        ];
        let card = column![pic, words.spacing(1)].spacing(15).width(cell).align_x(Center);
        container(tap(app, it, card)).padding(pad(HANGS[i % 8], 0.0, 0.0, 0.0)).into()
    });
    let cards = row(cards.collect::<Vec<_>>()).spacing(gap);
    stack![cards].push_under(line).into()
}

fn mixes<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let gap = 22.0;
    let (n, cell) = columns(w, 190.0, gap, 6);
    let some = if n >= 4 { n } else { (n * 2).max(2) }.min(12);
    let names = || all.iter().take(some).map(|m| text(m, "title"));
    let own = apart(names().map(|n| number(n) as usize), FIGURES);
    SKY.set(names().map(String::from).zip(own).collect());
    let cards = all.iter().take(some).map(|m| {
        let name = text(m, "title");
        let pic = framed(l, chart(app, name, cell - 16.0, (cell * 1.24).round()));
        let card = column![
            pic,
            space().height(14),
            label(name).font(STARS).size(25.0).color(l.p.ink).fill(),
            space().height(2),
            label(text(m, "subtitle")).size(16.0).color(quiet(app)).fill()
        ];
        tap(app, m, card.width(cell))
    });
    table(cards.collect(), n, cell, gap, 34.0)
}

/// Whom you hear most is a full moon, the others wane.
fn moons<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    const DARK: [f32; 10] = [0.0, 0.1, 0.2, 0.31, 0.43, 0.55, 0.66, 0.76, 0.84, 0.9];
    let l = &app.look;
    let (n, cell) = columns(w, 142.0, 24.0, all.len().min(8));
    let d = (cell - 6.0).min(172.0).round();
    let night = if l.paper_dark() { l.p.paper } else { l.p.ink };
    let cards = all.iter().take(n).enumerate().map(|(i, a)| {
        let dark = DARK[(i * 8 / n.max(1)).min(9)];
        let moon = scene(Pic::Moon, &[dark], &[alpha(night, 0.8), l.accent]).size(d, d);
        let pic = stack![cover(app, a, d, d / 2.0), moon].width(d).height(d);
        let name = label(text(a, "title")).size(18.0).color(l.p.ink).fill().center();
        let card = column![pic, name].spacing(15).width(cell).align_x(Center);
        tap(app, a, card)
    });
    table(cards.collect(), n, cell, 24.0, 20.0)
}

/// A row with a round cover, its name, and whom it is by.
fn line<'a>(app: &App, it: &Value, w: f32) -> El<'a> {
    let l = &app.look;
    let name = label(text(it, "title")).size(19.0).color(l.p.ink).fill();
    let by = label(text(it, "subtitle")).size(17.0).color(quiet(app)).fill();
    let pic = cover(app, it, 44.0, 22.0);
    let r: El = if w >= 460.0 {
        row![pic, name, by].spacing(18).align_y(Center).into()
    } else {
        row![pic, column![name, by].width(Fill)].spacing(18).align_y(Center).into()
    };
    let r = container(r).height(65).align_y(Center);
    column![r, hline(alpha(l.accent, 0.16))].into()
}

/// The moods as a map of stars. The chosen one stands in the middle.
fn moods<'a>(app: &'a App, d: &Day, w: f32) -> El<'a> {
    let l = &app.look;
    let chosen = d.moods.iter().position(|m| m.1 == d.mood);
    if w < 520.0 {
        let all = (0..d.moods.len()).map(|i| {
            let c = if chosen == Some(i) { l.accent } else { l.p.ink };
            let r = row![star(8.0, c), label(&d.moods[i].0).size(18.0).color(c)];
            mouse_area(container(r.spacing(8).align_y(Center)).padding([8, 10]))
                .on_press(mood_msg(d, i))
                .interaction(iced::mouse::Interaction::Pointer)
                .into()
        });
        return row(all.collect::<Vec<_>>()).wrap().into();
    }
    const AT: [(f32, f32); 12] = [
        (0.5, 0.5),
        (0.267, 0.2),
        (0.696, 0.17),
        (0.85, 0.44),
        (0.13, 0.5),
        (0.33, 0.8),
        (0.67, 0.78),
        (0.89, 0.8),
        (0.47, 0.09),
        (0.09, 0.14),
        (0.91, 0.13),
        (0.1, 0.84),
    ];
    const WAY: [usize; 12] = [9, 1, 8, 2, 10, 3, 7, 6, 0, 5, 11, 4];
    let h = (w * 0.62).clamp(330.0, 430.0);
    let n = d.moods.len().min(12);
    // The chosen one changes places with the one in the middle.
    let mut order: Vec<usize> = (0..d.moods.len()).collect();
    order.truncate(n);
    if let Some(c) = chosen {
        if c < n {
            order.swap(0, c);
        } else {
            order[0] = c;
        }
    }
    let at = |i: usize| Point::new(AT[i].0 * w, AT[i].1 * (h - 60.0) + 22.0);
    let way: Vec<Point> = WAY.iter().filter(|i| **i < n).map(|i| at(*i)).collect();
    let thin = alpha(l.accent, 0.42);
    let sky = figure(&way, [12.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0], [thin, l.p.ink]).size(w, h);
    let mid = at(0);
    let rings = [66.0f32, 132.0, 198.0].map(|r| {
        let d = (2.0 * r).min(h - 8.0);
        El::from(
            pin(circle(d, alpha(l.accent, 0.22))).x(mid.x - d / 2.0).y((mid.y - d / 2.0).max(0.0)),
        )
    });
    let names = order.iter().enumerate().map(|(place, i)| {
        let on = chosen == Some(*i);
        let c = if on || (chosen.is_none() && place == 0) { l.accent } else { l.p.ink };
        let r = if place == 0 { 20.0 } else { 11.0 };
        let words = label(&d.moods[*i].0).size(19.0).color(if on { l.accent } else { l.p.ink });
        let words = words.fill().center();
        let one = column![container(star(r, c)).center_x(150).center_y(48), words].width(150);
        let one = mouse_area(one)
            .on_press(mood_msg(d, *i))
            .interaction(iced::mouse::Interaction::Pointer);
        let p = at(place);
        let x = (p.x - 75.0).clamp(0.0, (w - 150.0).max(0.0));
        pin(reveal(one, space()).lift(4.0)).x(x).y(p.y - 24.0).into()
    });
    let all: Vec<El> = rings.into_iter().chain([El::from(sky)]).chain(names).collect();
    iced::widget::Stack::with_children(all).width(w).height(h).into()
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let part = |name: &str, about: About, way: &Option<Message>, body: El<'a>| -> El<'a> {
        container(column![led(app, title(app, name), about, way), body].spacing(28))
            .padding([0.0, edge])
            .into()
    };
    let mut all = column![].spacing(84).width(Fill);
    if !d.mood.is_empty() {
        let map = w.min(980.0);
        let map = container(moods(app, d, map)).center_x(Fill);
        let all = all.push(container(map).padding([0.0, edge]));
        let more = d.has_more(app).then(|| container(d.more(app)).padding([0.0, edge]));
        return container(all.push(more).spacing(40)).padding(pad(26.0, 0.0, 0.0, 0.0)).into();
    }
    if !d.recent.is_empty() {
        all = all.push(part("Recently played", About::Things, &d.ways.recent, recent(app, d, w)));
    }
    if !d.mixes.1.is_empty() {
        let name =
            if d.mixes.0 == "Your playlists" { "Your constellations" } else { d.mixes.0.as_str() };
        all = all.push(part(name, About::Lists, &d.ways.mixes, mixes(app, &d.mixes.1, w)));
    }
    if !d.artists.is_empty() {
        all = all.push(part(
            "Artists, by how often you listen",
            About::People,
            &d.ways.artists,
            moons(app, &d.artists, w),
        ));
    }
    let two = w >= 1060.0 && d.fresh.1.len() >= 2 && !d.moods.is_empty();
    let half = if two { (w - 90.0) / 2.0 } else { w };
    let fresh = (d.fresh.1.len() >= 2).then(|| {
        let rows = d.fresh.1.iter().take(6).map(|it| {
            let r = hovered_row(&app.look, line(app, it, half));
            mouse_area(r)
                .on_press(Message::OpenCard(it.clone()))
                .on_right_press(Message::OpenMenu(MenuFor::Card(it.clone())))
                .interaction(iced::mouse::Interaction::Pointer)
                .into()
        });
        column![led(app, title(app, &d.fresh.0), About::Things, &d.ways.fresh), column(rows)]
            .spacing(24)
    });
    let map = (!d.moods.is_empty())
        .then(|| column![title(app, "By mood"), moods(app, d, half.min(980.0))].spacing(24));
    let songs = (d.songs.1.len() >= 3).then(|| {
        let n = d.songs.1.len().min(if w >= 1060.0 { 8 } else { 6 });
        let (cols, cell) = columns(w, 470.0, 60.0, 2);
        let rows = (0..n).map(|i| tap_song(app, &d.songs, i, line(app, &d.songs.1[i], cell)));
        part(&d.songs.0, About::Things, &d.ways.songs, table(rows.collect(), cols, cell, 60.0, 0.0))
    });
    all = all.push(songs);
    if two {
        let r = row![container(fresh).width(half), container(map).width(half)].spacing(90);
        all = all.push(container(r).padding([0.0, edge]));
    } else {
        all = all.push(fresh.map(|f| container(f).padding([0.0, edge])));
        all = all.push(map.map(|m| container(m).padding([0.0, edge])));
    }
    if d.has_more(app) {
        all = all.push(container(d.more(app)).padding([0.0, edge]));
    }
    column![hero(app, full, edge), space().height(56), all].into()
}

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let left_w = (full * 0.262).clamp(240.0, 420.0).round();
    let size = (left_w * 0.16).clamp(38.0, 66.0);
    // The button below must be there without scrolling.
    let mut lines = 1;
    list.title.split_whitespace().fold(0.0, |x, word| {
        let long = word.chars().count() as f32 * size * 0.52;
        let on = x + long > left_w && x > 0.0;
        lines += usize::from(on);
        (if on { 0.0 } else { x }) + long + size * 0.25
    });
    let rest = 480.0 + lines.min(3) as f32 * size;
    let most = (app.size.height - rest).max(150.0);
    let pic: El = if list.album {
        framed(l, artwork(app, list.art, (left_w - 16.0).min(most).round(), 0.0, "playlist"))
    } else {
        let tall = ((left_w - 16.0) * 1.06).min(most).round();
        framed(l, chart(app, list.title, left_w - 16.0, tall).live(app.playing()))
    };
    let left = column![
        pic,
        big(list.title, size, STARS, 1.0, l.p.ink, 3.0),
        label(list.meta.clone()).size(19.0).color(quiet(app)).fill(),
        row![play_key(app, "play", 66.0, Message::PlayFrom(None, Some(false))), list.tools(app)]
            .spacing(14)
            .align_y(Center),
        super::super::media::filter(app, "Find in it")
    ]
    .spacing(20);
    let w = full - 2.0 * edge - left_w - 80.0;
    let right = list.rows(app, 58.0, |i| {
        let t = list.song(i);
        let on = list.plays(app, i);
        let (ink, dim) = if on { (l.accent, l.accent) } else { (l.p.ink, quiet(app)) };
        let lead: El = if on {
            sounding(app, 24.0, l.accent)
        } else {
            label((i + 1).to_string()).size(18.0).color(dim).into()
        };
        let mut r = row![
            container(lead).center_x(44),
            label(t.title()).size(19.5).color(ink).fill().font(if on { ORBIT_BOLD } else { ORBIT })
        ]
        .spacing(14)
        .align_y(Center);
        if w >= 560.0 {
            r = r.push(label(t.artists()).size(18.0).color(dim).fill());
        }
        let r = r
            .push(row_heart(app, &t, (l.p.ink, l.accent)))
            .push(label(t.duration()).size(18.0).color(dim).width(58).align_right());
        let r = container(r).height(57).align_y(Center);
        list.press(app, i, hovered_row(l, column![r, hline(alpha(l.accent, 0.16))]))
    });
    beside(app, &list, left_w, 80.0, 28.0, left.into(), right)
}

pub fn search(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let size = (w * 0.075).clamp(42.0, 104.0);
    let end = |r: f32| container(star(r, l.accent)).center_y(28);
    let line = row![end(11.0), hline(alpha(l.accent, 0.6)), end(5.0)].spacing(6).align_y(Center);
    let head = column![ask(app, size, STARS, "Search the sky"), line].spacing(4);
    let head = container(head).padding(pad(10.0, edge, 0.0, edge));
    let body: El = match found(app) {
        Err(e) => container(e).padding(pad(24.0, edge, 0.0, edge)).height(Fill).into(),
        Ok(f) => {
            let mut r = row![].spacing(70);
            let beside = f.top.as_ref().filter(|_| w >= 780.0);
            if let Some(t) = beside {
                let d = (w * 0.27).clamp(220.0, 380.0).round();
                r = r.push(best(app, t, d));
            }
            let songs = f.songs.iter().take(8).map(|s| {
                let t = Track(s);
                let mut r = row![
                    artwork(app, &t.thumbnail(), 42.0, 21.0, "music"),
                    label(t.title()).size(19.0).color(l.p.ink).fill()
                ]
                .spacing(16)
                .align_y(Center);
                if w >= 620.0 {
                    r = r.push(label(t.artists()).size(17.5).color(quiet(app)).fill());
                }
                let r = r
                    .push(row_heart(app, &t, (l.p.ink, l.accent)))
                    .push(label(t.duration()).size(17.5).color(quiet(app)));
                let r = container(r).height(57).align_y(Center);
                song_press(app, s, column![r, hline(alpha(l.accent, 0.16))])
            });
            r = r.push(container(column(songs).push(more_songs(app, &f))).width(Fill));
            let mut all = column![r].spacing(56);
            for (name, some, key) in
                [("Albums", &f.albums, "albums"), ("Playlists", &f.playlists, "playlists")]
            {
                if !some.is_empty() {
                    let cards = super::super::home::cards(app, some, 180.0, 24.0);
                    all = all.push(
                        column![
                            led(app, title(app, name), About::Things, &found_all(some, key)),
                            cards
                        ]
                        .spacing(24),
                    );
                }
            }
            scrolled(app, all.push(space().height(under(app))).padding(pad(22.0, edge, 0.0, edge)))
        }
    };
    column![head, answer(app, (edge, edge), body)].into()
}

/// The best answer, on orbits of its own.
fn best<'a>(app: &'a App, t: &Value, d: f32) -> El<'a> {
    let l = &app.look;
    let px = (d * 0.62).round();
    let mid = |x: El<'a>| -> El<'a> { iced::widget::center(x).width(d).height(d).into() };
    // Two small stars on the outer orbit.
    let on = |deg: f32, r: f32| -> El<'a> {
        let a = deg.to_radians();
        let half = (r * 2.4).ceil() / 2.0;
        let at = |v: f32| d / 2.0 + v * (d / 2.0 - 7.0) - half;
        pin(star(r, l.accent)).x(at(a.cos())).y(at(a.sin())).into()
    };
    let pic = ringed(l, cover(app, t, px, px / 2.0), px + 16.0, 8.0);
    let rings =
        [(d - 14.0, 0.5), (d * 0.83, 0.26)].map(|(d, a)| mid(circle(d, alpha(l.accent, a))));
    let [one, two] = rings;
    let pic = stack![one, two, mid(pic), on(-48.0, 10.0), on(150.0, 6.0)].width(d).height(d);
    let words = column![
        label(text(t, "title")).font(STARS).size(33.0).color(l.p.ink).fill().center(),
        label(text(t, "subtitle")).size(17.5).color(quiet(app)).fill().center()
    ];
    tap(app, t, column![pic, words.spacing(3)].spacing(14).width(d))
}

pub fn lyrics(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    if !sings(app) {
        return container(verses(app)).padding([0.0, edge]).height(Fill).into();
    }
    let area = app.size.height - foot() - top();
    let inside = w - 2.0 * edge;
    let size = (inside * 0.078).min(area * 0.15).clamp(32.0, 112.0);
    let less = (size * 0.34).clamp(19.0, 38.0);
    let near = |step: i32| {
        let a = match step {
            -2 => 0.34,
            -1 => 0.52,
            1 => 0.8,
            2 => 0.62,
            _ => 0.42,
        };
        let c = alpha(l.p.ink, a);
        sung(app, step, less, STARS, (c, c)).leading(1.24).within(less * 2.6).centred()
    };
    let now = sung(app, 0, size, STARS, (l.p.ink, alpha(l.p.ink, 0.38)))
        .leading(1.12)
        .voice(Voice::Stars(l.accent))
        .within(area * 0.38)
        .centred();
    let short = area < 520.0;
    let gap = less * 0.62;
    let before = column![].push((!short).then(|| near(-2))).push(near(-1)).spacing(gap);
    let after = column![near(1)].push((!short).then(|| near(2))).push((!short).then(|| near(3)));
    let all = column![before, now, after.spacing(gap)].spacing(size * 0.26).align_x(Center);
    let all = container(all).padding([0.0, edge]).center(Fill).clip(true);
    let tools = container(lyric_tools(app, quiet(app), l.accent))
        .width(Fill)
        .height(Fill)
        .align_x(iced::Right)
        .align_y(iced::Bottom);
    stack![all, tools.padding(pad(0.0, edge, 14.0, 0.0))].into()
}

pub fn player(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let t = top_song(app);
    let room = app.size.height - top();
    let film = app.film.showing();
    // A window that is higher than wide has the dial above the words.
    let tall = full < 780.0;
    let title = (w * 0.14).clamp(36.0, 84.0);
    let (r, k) = if tall {
        fits(w, (room - 225.0 - 2.0 * title).max(180.0))
    } else {
        fits(w * 0.6, room - 24.0)
    };
    let d = match (film, tall) {
        (true, true) => w,
        (true, false) => w * 0.56,
        _ => orbit::room(r, k).min(w),
    };
    let gap = (w * 0.03).clamp(18.0, 64.0);
    let inside = if tall { w } else { w - d - gap };
    let size = if tall { title } else { (inside * 0.24).clamp(42.0, 138.0) };
    let head = if tall { big_middle } else { big };
    let by = label(t.by).size((size * 0.21).max(20.0)).color(l.p.ink).fill();
    let keys = row![
        sign("previous", 30.0, l.p.ink, l.accent, call("prev_track")),
        play_key(app, t.icon, if tall { 74.0 } else { 96.0 }, toggle_play()),
        sign("next", 30.0, l.p.ink, l.accent, call("next_track")),
        like(app, 27.0, (l.p.ink, l.accent, l.accent)),
        sign("mic", 23.0, l.p.ink, l.accent, Message::Stage(true)),
        sign("chevron-down", 25.0, l.p.ink, l.accent, Message::Stage(false))
    ]
    .spacing(if inside < 400.0 { 5 } else { 13 })
    .align_y(Center);
    let clock = format!("{} of {}", time(app.pb.shown_position()), time(app.pb.duration));
    let clock = label(clock).size(21.0).color(quiet(app));
    let next = coming(app, 1).first().map(|(_, n)| {
        let n = Track(n);
        let next = label(format!("Next, {} by {}", n.title(), n.artists()));
        let next = next.size(19.0).color(l.p.ink).fill();
        if tall {
            next.center()
        } else {
            next
        }
    });
    let words = column![
        head(t.title, size, STARS, 0.98, l.p.ink, if tall { 2.0 } else { 3.0 }),
        if tall { by.center() } else { by },
        space().height(if tall { 0 } else { 8 }),
        keys,
        clock
    ]
    .push(next)
    .spacing(if tall { 9 } else { 15 })
    .width(Fill);
    let pic = if film { screen(app, d) } else { dial(app, r, k, 4, app.hero_live(), spot::FRONT) };
    let all: El = if tall {
        column![pic, words.align_x(Center)].spacing(6).align_x(Center).into()
    } else {
        row![container(words).width(Fill), pic].spacing(gap).align_y(Center).into()
    };
    let up = if tall { 0.0 } else { 14.0 };
    container(all).padding(pad(0.0, edge, up, edge)).center_y(Fill).into()
}

pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let l = &app.look;
    let t = small(app);
    let room = (s.height - 186.0).min(s.width + 6.0).max(120.0);
    let (r, k) = fits(room, room);
    let pic: El = if app.film.showing() {
        let px = ((s.width - 40.0) / 1.42).min((s.height - 226.0).max(60.0) * 1.2);
        framed(l, playing_cover(app, spot::MINI, &t.art, px, 0.0))
    } else {
        dial(app, r, k, 2, app.playing(), spot::MINI)
    };
    let words = column![
        label(t.title).font(STARS).size(32.0).color(l.p.ink).fill().center(),
        label(t.by).size(17.0).color(quiet(app)).fill().center()
    ]
    .spacing(1);
    let keys = row![
        sign("previous", 23.0, l.p.ink, l.accent, call("prev_track")),
        play_key(app, t.icon, 52.0, toggle_play()),
        sign("next", 23.0, l.p.ink, l.accent, call("next_track"))
    ]
    .spacing(18)
    .align_y(Center);
    let mut body = column![pic, grip(container(words).padding([0, 20]))];
    if app.film.showing() {
        body = body.push(container(seek(app, Rail::Ruler, 24.0, inks(app))).padding([0, 22]));
    }
    let body = body.push(keys).push(tools).spacing(4).align_x(Center);
    let open = container(enlarge(l.p.ink, l.accent)).width(Fill).align_x(iced::Right).padding(4);
    stack![container(body).center(Fill), open].into()
}
