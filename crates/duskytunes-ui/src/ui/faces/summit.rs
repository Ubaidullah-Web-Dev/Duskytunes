//! Summit: a mountain in the snow. The song is the way up along its ridge, and somebody climbs it.
//! Covers stand in the snow, playlists are folded maps, and boards on posts show the way.

use super::*;
use crate::face::{Alp, PEAK, TRAIL, TRAIL_BOLD};
use crate::widgets::bed::rise;
use crate::widgets::drawn::{drawn, Drawn, Moment};
use crate::widgets::scene::{scene, Kind as Pic};
use crate::widgets::slope::Slope;
use iced::widget::column;
use iced::{Padding, Point, Size};

pub fn alp(l: &Look) -> Alp {
    face::alp(l.p.paper, l.p.ink, l.accent)
}
/// The key that plays, and the sign on it.
pub fn key(l: &Look) -> (Color, Color) {
    (l.accent, l.on_accent(l.accent))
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
fn title<'a>(app: &App, s: &str) -> El<'a> {
    let size = if slim(app) { 23.0 } else { 30.0 };
    label(s).font(PEAK).size(size).line_height(1.2).color(app.look.p.ink).fill().into()
}
fn eased(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}
/// The largest size at which this fits, and in how many lines.
fn fits(s: &str, (w, h): (f32, f32), lines: usize, most: f32) -> (f32, f32) {
    let (chars, word) = letters(s, 0.56);
    (1..=lines.max(1))
        .map(|n| {
            let n = n as f32;
            let room = if n > 1.0 { n * 0.8 } else { 1.0 };
            let size = (w * room / (chars * 0.56)).min(w / (word * 0.62));
            (size.min(h / (n * 1.0)).min(most), n)
        })
        .fold((0.0, 1.0), |best, one| if one.0 > best.0 + 1.0 { one } else { best })
}
fn name<'a>(s: &str, size: f32, lines: f32, ink: Color) -> El<'a> {
    let words = big(s.to_string(), size, PEAK, 1.0, ink, lines);
    container(words).padding(pad(0.0, 0.0, 0.0, -size * 0.045)).into()
}
fn below(h: f32) -> Padding {
    pad(0.0, 0.0, h, 0.0)
}
fn dark(g: &Alp, night: f32, day: f32) -> Color {
    if g.night {
        alpha(Color::BLACK, night)
    } else {
        alpha(g.dark, day)
    }
}

// ---- the mountain ----

/// Where the ridge is in a view of this size.
fn hill(w: f32, h: f32) -> Slope {
    let k = grown(h);
    if w < 860.0 {
        return Slope { peak: 0.86, high: h * 0.685, foot: h * 0.87 };
    }
    // The flag stays clear of the words above it.
    Slope { peak: 0.8575, high: (h * 0.25).max(top() + 66.0 * k), foot: h * 0.742 }
}
/// How large somebody is who climbs there.
fn grown(h: f32) -> f32 {
    (h / 940.0).clamp(0.5, 1.15)
}
/// `much`: how much of it is lost in the mist, how strong the clouds are, how many ranges there are, and
/// from where on it runs out into the page.
fn range(app: &App, m: Slope, much: [f32; 4]) -> Scene {
    let g = alp(&app.look);
    let [lost, clouds, n, fade] = much;
    let clouds = if g.night { clouds * 0.4 } else { clouds };
    let p = [m.peak, m.high, m.foot, lost, clouds, n, fade, f32::from(g.night)];
    scene(Pic::Range, &p, &[g.sky, g.low, g.lit, g.shade, g.rock, app.look.p.paper])
}
/// Mist, flakes and stars.
fn air(app: &App, m: Slope, live: bool, snow: f32) -> Scene {
    let g = alp(&app.look);
    let p = [m.peak, m.high, m.foot, f32::from(g.night), snow, 0.62, 1.0];
    let white = if g.night { g.snow } else { Color::WHITE };
    let mist = if g.night { alpha(g.low, 0.6) } else { alpha(Color::WHITE, 0.8) };
    scene(Pic::Air, &p, &[mist, alpha(white, 0.95), alpha(Color::WHITE, 0.9)]).live(live)
}
/// Behind every page: far ranges in the mist.
pub fn ground(app: &App) -> El<'_> {
    let h = app.size.height;
    let m = Slope { peak: 0.86, high: h * 0.3, foot: h * 0.72 }.broad(app.size.width);
    range(app, m, [if app.look.paper_dark() { 0.86 } else { 0.8 }, 0.6, 3.0, 0.9]).into()
}
/// Behind the views of the music.
pub fn stage(app: &App) -> El<'_> {
    let h = app.size.height;
    let m = Slope { peak: 0.86, high: h * 0.34, foot: h * 0.86 }.broad(app.size.width);
    let live = app.playing() && !crate::widgets::fade::still();
    let lost = if app.look.paper_dark() { 0.62 } else { 0.66 };
    stack![range(app, m, [lost, 0.7, 3.0, 0.97]), air(app, m, live, 0.45)].into()
}
/// Behind the small player.
pub fn sky(app: &App, s: Size) -> El<'_> {
    let h = s.height;
    let m = Slope { peak: 0.8, high: h * 0.36, foot: h * 0.8 }.broad(s.width);
    // Words lie over it in a wide one.
    let lost = if s.width >= 560.0 || s.height < 230.0 { 0.72 } else { 0.42 };
    range(app, m, [lost, 0.8, 3.0, 0.97]).into()
}
/// A small flag.
pub fn pin<'a>(l: &Look, d: f32) -> El<'a> {
    let g = alp(l);
    let p = [1.0, 1.0, 0.0];
    scene(Pic::Pennant, &p, &[l.accent, l.p.ink, alpha(g.snow, 0.0)]).size(d, d * 1.1).into()
}

// ---- the song ----

/// The way along the ridge. `k`: how large somebody is who walks there, `snow`: with snow below it.
pub fn rail(l: &Look, m: Slope, k: f32, snow: bool) -> (Rail, [Color; 3]) {
    let g = alp(l);
    let lift = l.p.paper_lift;
    (Rail::Way { alp: g, slope: m, k, snow: snow.then_some(lift) }, [l.accent, g.track, g.dark])
}
/// On a line as high as this.
pub fn low_rail(l: &Look, h: f32, snow: bool) -> (Rail, [Color; 3]) {
    let k = (h / 116.0).clamp(0.2, 0.62);
    let high = (64.0 * k + 1.0).min(h - 4.0);
    rail(l, Slope { peak: 0.965, high, foot: (h - 3.0).max(high + 2.0) }, k, snow)
}
fn way(app: &App, m: Slope, h: f32) -> El<'_> {
    let (rail, inks) = rail(&app.look, m, grown(h), false);
    seek(app, rail, h, inks)
}
/// On pages that all interfaces share.
pub fn line(app: &App, h: f32) -> El<'_> {
    let h = h.min(84.0);
    let (rail, inks) = low_rail(&app.look, h, false);
    seek(app, rail, h, inks)
}
fn clock<'a>(app: &App, size: f32) -> El<'a> {
    let l = &app.look;
    let one = |s: String, f, c| label(s).font(f).size(size).color(c);
    row![
        one(time(app.pb.shown_position()), TRAIL_BOLD, l.p.ink),
        one("of".into(), TRAIL, l.p.ink),
        one(time(app.pb.duration), TRAIL, l.p.ink)
    ]
    .spacing(size * 0.32)
    .align_y(Center)
    .into()
}

// ---- what stands in the snow ----

/// A picture with snow at its foot and on its upper edge.
fn stood<'a>(
    app: &App,
    pic: impl Into<El<'a>>,
    (w, h): (f32, f32),
    name: &str,
    near: Padding,
) -> Drawn<'a> {
    let g = alp(&app.look);
    let room = 24.0;
    let seed = (number(name) % 97) as f32 / 97.0;
    let inks = [g.snow, g.snow_shade, dark(&g, 0.6, 0.42)];
    let paint = move |m: Moment, _: &[Size]| {
        scene(Pic::Drift, &[room, m.hot, m.drawn, seed, w, h, 2.0], &inks)
    };
    let all = drawn(Pic::Drift, paint).size(w, h).holds(pic, Point::ORIGIN);
    all.near(near).room(room).turns(false)
}
/// The cover of the song in the snow, or its video. Gives how wide it is.
pub fn shown<'a>(app: &App, place: &'static str, url: &str, (w, h): (f32, f32)) -> (El<'a>, f32) {
    if app.film.showing() {
        let long = w.min(h * 16.0 / 9.0).max(60.0).round();
        let high = (long * 9.0 / 16.0).round();
        let pic = film::cut_screen(app, place, url, (long, high), 2.0.into());
        let all = stood(app, pic, (long, high), url, Padding::ZERO).when(-1.0, 0.5);
        return (all.into(), long);
    }
    let px = w.min(h).max(40.0).round();
    let pic = bare_cover(app, place, url, px, 2.0);
    (stood(app, pic, (px, px), url, Padding::ZERO).when(-1.0, 0.5).into(), px)
}
/// The same with the switch for the video on it.
pub fn shown_large<'a>(app: &App, place: &'static str, url: &str, px: f32) -> El<'a> {
    let size = if app.film.showing() { film::size(app, px) } else { (px, px) };
    let pic = playing_cover(app, place, url, px, 2.0);
    stood(app, pic, size, url, Padding::ZERO).when(-1.0, 0.5).into()
}
/// The same for rows and other small places.
pub fn shown_small<'a>(app: &App, place: &'static str, url: &str, px: f32) -> El<'a> {
    playing_cover(app, place, url, px, 2.0)
}
/// A large cover on the pages that all interfaces share.
pub fn print<'a>(app: &App, url: &str, px: f32, kind: &str) -> El<'a> {
    let pic = plain_art(app, url, px, 2.0, kind);
    stood(app, pic, (px, px), url, Padding::ZERO).when(-1.0, 0.5).into()
}
/// Folded maps. `strip`: how high the part of the map below the cover is.
fn folded<'a>(app: &App, pic: El<'a>, px: f32, strip: f32, name: &str, near: Padding) -> Drawn<'a> {
    let g = alp(&app.look);
    let e = (px * 0.05).clamp(5.0, 13.0).round();
    let room = 26.0;
    let seed = Color { r: (number(name) % 97) as f32 / 97.0, ..Color::BLACK };
    let inks = [g.map, g.contour, dark(&g, 0.6, 0.34), g.red, seed];
    let paint = move |m: Moment, _: &[Size]| {
        scene(Pic::Fold, &[room, e, m.hot, m.drawn, px, px, m.turned, strip], &inks)
    };
    drawn(Pic::Fold, paint)
        .size(px + 2.0 * e, px + strip + 2.0 * e)
        .holds(pic, Point::new(e, e))
        .near(near)
        .room(room)
        .turns(false)
}
/// Somebody on a woven badge.
fn badge<'a>(app: &App, it: &Value, px: f32, late: f32) -> El<'a> {
    let g = alp(&app.look);
    let thick = (px * 0.06).clamp(5.0, 11.0).round();
    let r = px / 2.0;
    let inks = [g.red, dark(&g, 0.6, 0.36), g.map];
    let paint = move |m: Moment, _: &[Size]| scene(Pic::Patch, &[r, thick, m.hot], &inks);
    let inner = px - 2.0 * thick;
    drawn(Pic::Patch, paint)
        .size(px, px)
        .holds(cover(app, it, inner, inner / 2.0), Point::new(thick, thick))
        .near(below(36.0))
        .room(24.0)
        .when(late, 0.8)
        .into()
}

// ---- the frame ----

/// How much lower than the middle of the row the words are.
const UP: f32 = 34.0;
pub fn nav(app: &App) -> El<'_> {
    let l = &app.look;
    let g = alp(l);
    let (w, edge) = wide(app);
    let small = w < 600.0;
    // Nothing red is read well before a blue sky, so there only the flag has the colour.
    let bright = if nav_on_page(app) { l.p.ink } else { l.accent };
    let mut r = row![].align_y(Center).spacing(match w {
        w if w < 600.0 => 16.0,
        w if w < 900.0 => 26.0,
        _ => 42.0,
    });
    if !tight(app) {
        let brand = label("Duskytunes").font(PEAK).size(23.0).line_height(1.0);
        let brand = link(brand, l.p.ink, bright, go(app, Page::Home));
        r = r.push(container(brand).padding(pad(UP + 1.0, 0.0, 0.0, 0.0)));
        r = r.push(space::horizontal());
    }
    // Its flag is taken down.
    let last = app.stack.iter().rev().nth(1).map(|r| match r.page {
        Page::Playlist | Page::Album | Page::Artist | Page::List => Page::Library,
        p => p,
    });
    for (name, _, page) in PAGES {
        let on = here(app, page);
        let was = last == Some(page) && !app.stage;
        let font = if on { TRAIL_BOLD } else { TRAIL };
        let word = label(name).font(font).size(if small { 16.5 } else { 18.5 }).line_height(1.1);
        let word = link(word, if on { bright } else { l.p.ink }, bright, go(app, page));
        // A flag is planted over the page that is open, and looks up behind a word that is touched.
        let (kw, kh, room) = (19.0, 25.0, 6.0);
        let inks = [g.red, l.p.ink, alpha(g.snow, 0.0)];
        let paint = move |m: Moment, _: &[Size]| {
            let k = eased(m.drawn);
            let far = 1.0 + 0.1 * (m.drawn * std::f32::consts::PI).sin();
            let out = if on { k * far } else { if was { 1.0 - k } else { 0.0 }.max(m.hot * 0.62) };
            scene(Pic::Pennant, &[room, out, m.turned + m.drawn], &inks)
        };
        let wide = name.len() as f32 * 4.0;
        let mark = drawn(Pic::Pennant, paint)
            .size(kw, kh)
            .key(if on { 1 } else { 2 })
            .when(0.0, 0.5)
            .near(Padding { top: UP, right: wide, bottom: 34.0, left: wide })
            .room(room)
            .turns(false);
        r = r.push(column![space().height(3), mark, word].spacing(6).align_x(Center));
    }
    if tight(app) {
        r = r.push(space::horizontal());
    }
    let r = r.push(container(corner(app, l.p.ink, bright)).padding(pad(UP, 0.0, 0.0, 0.0)));
    container(r).padding([0.0, edge]).height(top()).width(Fill).align_y(iced::Top).into()
}

/// The ridge on top of the bar, and the row below it.
const RIDGE: f32 = 64.0;
const ROW: f32 = 80.0;
pub const BAR: f32 = RIDGE + ROW;
/// The part of the bar that nothing is seen through.
pub fn solid(app: &App) -> f32 {
    if app.page() == Page::Home && !app.stage {
        0.0
    } else {
        BAR - RIDGE + 6.0
    }
}
/// Whether the mountain at the upper end of the home page has everything that the bar has.
fn whole(app: &App) -> bool {
    app.size.height >= 560.0
}
/// How far the bar has come up: at the upper end of the home page it is not needed.
fn risen(app: &App) -> f32 {
    let home = app.page() == Page::Home && app.home.selected.is_empty() && !app.stage;
    if !home || app.theatre || !whole(app) {
        return 1.0;
    }
    let h = app.size.height;
    let k = ((app.route().media.scroll - h * 0.2) / (h * 0.24)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}
pub fn bar_height(app: &App) -> f32 {
    (BAR * risen(app)).round()
}

/// Snow along the lower edge of the window. The song walks over it.
pub fn bar(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = (app.size.width, side(app.size.width));
    let t = small(app);
    let (ink, hot) = (l.p.ink, l.accent);
    let open = if app.stage { Message::Stage(false) } else { Message::Poster };
    let few = w < 740.0;
    let px = if few { 46.0 } else { 54.0 };
    let pic = bare_cover(app, spot::BAR, &t.art, px, 2.0);
    let words = column![
        label(t.title).font(TRAIL_BOLD).size(16.0).line_height(1.26).color(ink).fill(),
        label(t.by).size(16.0).line_height(1.26).color(quiet(app)).fill()
    ];
    let words = to_stage(rolled(app, words), open.clone());
    let keys = row![
        back_key(app, 21.0, ink, hot),
        play(app, t.icon, if few { 52.0 } else { 62.0 }, toggle_play()),
        sign("next", 21.0, ink, hot, call("next_track")),
    ]
    .spacing(if few { 3 } else { 10 })
    .align_y(Center);
    let more = extras_in(app, w, ink, hot);
    let row_: El = if w >= 1000.0 {
        let left = row![to_stage(pic, open), container(words).width(Fill), clock(app, 16.0)];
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
    let (rail, inks) = low_rail(l, RIDGE, true);
    let song = seek(app, rail, RIDGE, inks);
    let row_ = container(row_).padding(pad(0.0, edge, 6.0, edge)).height(ROW).align_y(Center);
    let snow = container(stack![row_.width(Fill)].push_under(pattern(app, 0.7)));
    let snow = snow.width(Fill).style(bg(l.p.paper_lift));
    rise(column![song, snow], BAR, risen(app)).into()
}

// ---- the front of the mountain ----

fn keys<'a>(app: &'a App, t: &Top, d: f32, room: f32, more: Vec<El<'a>>) -> El<'a> {
    let l = &app.look;
    let main = play(app, t.icon, d, t.play.clone());
    if app.pb.now.is_none() {
        return main;
    }
    let key = |n: &'static str, msg| sign(n, 25.0, l.p.ink, l.accent, msg);
    let r = row![key("previous", call("prev_track")), main, key("next", call("next_track"))];
    let r = r.spacing(if room < 360.0 { 4 } else { 12 }).align_y(Center);
    let clear = 390.0 + 46.0 * more.len() as f32;
    let mut r = r.push(like(app, 23.0, (l.p.ink, l.accent, l.accent)));
    for one in more {
        r = r.push(one);
    }
    if app.pb.duration > 0.0 && room >= clear {
        r = r.push(clock(app, 17.0));
    }
    r.into()
}
/// The song over the mountain: its name and its keys on the left, and its cover before the top.
/// `more`: further keys.
fn before<'a>(app: &'a App, (full, h): (f32, f32), m: Slope, more: Vec<El<'a>>) -> El<'a> {
    let l = &app.look;
    let edge = side(full);
    let t = top_song(app);
    let plays = app.pb.now.is_some();
    let open = match (plays, app.stage) {
        (true, true) => Message::Stage(false),
        (true, false) => Message::Poster,
        _ => t.play.clone(),
    };
    let up = top();
    let own = chosen_in(app, 54.0, (l.p.ink, l.accent)).filter(|_| h >= 640.0);
    let by = |size: f32| label(t.by.clone()).size(size).line_height(1.25).color(l.p.ink).fill();
    if full < 860.0 {
        let w = full - 2.0 * edge;
        let clear = m.high - up - 40.0 * grown(h);
        let (size, lines) = fits(&t.title, (w, if h < 640.0 { 44.0 } else { 92.0 }), 2, 64.0);
        let size = size.max(26.0);
        let d = if h < 640.0 { 66.0 } else { 84.0 };
        let choose = film::switch(app, 240.0).filter(|_| h >= 640.0);
        let rest = lines * size + 30.0 + d + 42.0 + if choose.is_some() { 54.0 } else { 0.0 };
        let words = column![name(&t.title, size, lines, l.p.ink), by(17.5)].spacing(5);
        let words = column![rolled(app, words), keys(app, &t, d, w, more)].push(choose);
        let all = if clear - rest >= 84.0 {
            let (pic, _) = shown(app, spot::FRONT, &t.art, (w, clear - rest));
            column![container(to_stage(pic, open)).center_x(Fill), words.spacing(10)]
        } else {
            column![words.spacing(10)]
        };
        let all = container(all.spacing(26)).padding([0.0, edge]);
        return all.height(m.high - up).align_y(Center).into();
    }
    // Nothing covers the ridge, which goes up to the right.
    let least = |from: f32, to: f32| {
        let at = |i: usize| m.at(full * (from + (to - from) * i as f32 / 24.0), full);
        (0..=24).map(at).fold(f32::MAX, f32::min)
    };
    let right = 0.725;
    let film = app.film.showing();
    let clear = least(0.45, right) - up - 20.0;
    let most = if film { full * 0.38 } else { full * 0.27 };
    let (pic, px) = shown(app, spot::FRONT, &t.art, (most, clear.max(90.0)));
    let left_w = full * right - px - edge - 46.0;
    let room = least(0.0, (edge + left_w) / full) - up - 16.0;
    let d = if room < 330.0 { 72.0 } else { 98.0 };
    let switch = film::switch(app, 260.0).filter(|_| room >= 380.0);
    let spare = room - d - 26.0 - 40.0 - 62.0
        + if switch.is_some() { -58.0 } else { 0.0 }
        + if own.is_some() { -76.0 } else { 0.0 };
    let (size, lines) = fits(&t.title, (left_w, spare), 3, 148.0);
    let size = size.max(28.0);
    let words = column![name(&t.title, size, lines, l.p.ink), by((size * 0.22).clamp(18.0, 27.0))]
        .spacing((size * if deep(&t.title) { 0.32 } else { 0.1 }).max(6.0));
    let hello = label(t.hello).font(TRAIL).size(19.5).color(l.p.ink);
    let hello = (room >= 300.0 && !app.stage).then_some(hello);
    let left = column![].push(hello).push(rolled(app, words));
    let left = left.push(keys(app, &t, d, left_w, more)).push(switch).push(own);
    let left = left.spacing(if room < 380.0 { 15 } else { 24 }).width(left_w);
    let left = container(left).height(room.max(120.0)).align_y(Center);
    let pic = container(to_stage(pic, open)).height(clear.max(90.0)).align_y(Center);
    row![left, pic].spacing(46).padding(pad(0.0, 0.0, 0.0, edge)).into()
}
/// The first view of the home page, and whether the song walks along its ridge.
fn hero(app: &App, full: f32) -> (El<'_>, bool) {
    let h = app.size.height;
    let m = hill(full, h);
    let front = before(app, (full, h), m, vec![]);
    let all = column![nav(app), front];
    let all = container(all).height((m.foot + 0.03 * h).round()).width(Fill).clip(true);
    (all.into(), app.pb.now.is_some() && whole(app))
}
/// The whole window is the mountain.
pub fn player(app: &App) -> El<'_> {
    let l = &app.look;
    let full = super::super::home::full_width(app);
    let h = app.size.height;
    let m = hill(full, h);
    // Somewhat lower than on the home page, where covers stand below it.
    let m = if full < 860.0 { Slope { foot: h * 0.9, ..m } } else { Slope { foot: h * 0.8, ..m } };
    let key = |n: &'static str, msg| sign(n, 22.0, l.p.ink, l.accent, msg);
    let more = vec![key("mic", Message::Stage(true)), key("chevron-down", Message::Stage(false))];
    let front = column![nav(app), before(app, (full, h), m, more)];
    let live = app.hero_live() && !crate::widgets::fade::still();
    stack![container(front).width(Fill).height(Fill)]
        .push_under(way(app, m, h))
        .push_under(air(app, m, live, 0.55))
        .push_under(range(app, m, [0.0, 1.0, 3.0, 0.97]))
        .into()
}

// ---- pages ----

fn words_of<'a>(app: &App, it: &Value, w: f32) -> El<'a> {
    let l = &app.look;
    let person = text(it, "kind") == "artist";
    let by = if person { "Artist" } else { text(it, "subtitle") };
    let name = label(text(it, "title")).font(TRAIL_BOLD).size(16.0).line_height(1.28);
    column![
        name.color(l.p.ink).fill(),
        label(by.to_string()).size(16.0).line_height(1.28).color(quiet(app)).fill()
    ]
    .width(w)
    .into()
}
fn some_of(n: usize) -> usize {
    if n >= 4 {
        n
    } else {
        (n * 2).max(2)
    }
}
/// Covers side by side in the snow.
fn camp<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let gap = 32.0;
    let (n, px) = columns(w, 168.0, gap, 6);
    let cards = all.iter().take(some_of(n)).enumerate().map(|(i, it)| {
        let who = text(it, "kind") == "artist";
        let pic =
            plain_art(app, text(it, "thumbnail"), px, 2.0, if who { "user" } else { "music" });
        let pic = stood(app, pic, (px, px), text(it, "title"), below(86.0));
        let pic = pic.when(0.08 * (i % n) as f32, 0.6);
        tap_still(app, it, column![pic, words_of(app, it, px)].spacing(20).width(px))
    });
    table(cards.collect(), n, px, gap, 34.0)
}
/// Playlists as folded maps.
fn maps<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let gap = 40.0;
    let (n, cell) = columns(w, 180.0, gap, 6);
    let cards = all.iter().take(some_of(n)).enumerate().map(|(i, it)| {
        let e = ((cell / 1.1) * 0.05).clamp(5.0, 13.0).round();
        let px = cell - 2.0 * e;
        let pic = plain_art(app, text(it, "thumbnail"), px, 0.0, "playlist");
        let map = folded(app, pic, px, (px * 0.3).round(), text(it, "title"), below(86.0));
        let map = map.when(0.08 * (i % n) as f32, 0.6);
        tap_still(app, it, column![map, words_of(app, it, cell)].spacing(17).width(cell))
    });
    table(cards.collect(), n, cell, gap, 34.0)
}
fn roped<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let n = columns(w, 142.0, 16.0, 8).0.min(all.len().max(1));
    let pitch = (w / n as f32).min(250.0).floor();
    let px = (pitch * 0.8).min(190.0).round();
    let cards = all.iter().take(n).enumerate().map(|(i, a)| {
        let pic = container(badge(app, a, px, 0.08 * i as f32)).center_x(pitch);
        let name = label(text(a, "title")).font(TRAIL_BOLD).size(16.0).line_height(1.28);
        let name = container(name.color(l.p.ink)).center_x(Fill).padding([0, 8]).clip(true);
        tap_still(app, a, column![pic, name].spacing(18).width(pitch))
    });
    container(row(cards.collect::<Vec<_>>())).center_x(Fill).into()
}

fn song<'a>(app: &App, t: &Track, n: Option<usize>, (w, h): (f32, f32), plays: bool) -> El<'a> {
    let l = &app.look;
    let ink = if plays { l.accent } else { l.p.ink };
    let name = label(t.title()).font(TRAIL_BOLD).size(16.5).line_height(1.24).color(ink).fill();
    let by = label(t.artists()).size(16.5).line_height(1.24).color(quiet(app)).fill();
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
            sounding(app, 22.0, l.accent)
        } else {
            let nr = label((n + 1).to_string()).font(PEAK).size(18.0).line_height(1.0);
            nr.color(quiet(app)).into()
        };
        container(on).center_x(if slim(app) { 28 } else { 40 })
    });
    let pic = artwork(app, &t.thumbnail(), (h - 18.0).min(46.0), 2.0, "music");
    let length = label(t.duration()).size(16.5).color(quiet(app));
    let r = row![].push(nr).push(pic).push(container(words).width(Fill)).push(length);
    container(r.spacing(15).align_y(Center))
        .padding([0, 12])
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
        let mut all = column![].width(cell).spacing(4);
        for i in from..to {
            let it = crate::ids::as_song(&d.songs.1[i]);
            let t = Track(&it);
            let plays = app.pb.now.as_ref().is_some_and(|n| Track(n).id() == t.id());
            let one = wave(song(app, &t, Some(i), (cell, 64.0), plays));
            all = all.push(tap_song(app, &d.songs, i, one));
        }
        all
    };
    row![part(0, half)].push((half < n).then(|| part(half, n))).spacing(gap).into()
}

/// Boards on posts, one below the other, as where ways part.
fn moods<'a>(app: &'a App, d: &Day, w: f32) -> El<'a> {
    let l = &app.look;
    let g = alp(l);
    let gap = 26.0;
    let (n, cell) = columns(w, 196.0, gap, 6);
    let some = (n * 3).min(d.moods.len());
    let (high, room) = (58.0, 13.0);
    let cards = d.moods.iter().take(some).enumerate().map(|(i, m)| {
        let inks = [g.board, alpha(g.dark, 0.34), dark(&g, 0.6, 0.36), g.wood, g.red, g.snow];
        let seed = (number(&m.0) % 97) as f32 / 97.0;
        let (over, under) = (f32::from(i >= n), f32::from(i + n < some));
        // Every post stands where its boards are held best.
        let x = (cell * (0.2 + 0.06 * ((i % n) as f32 * 1.7).sin())).round();
        let paint = move |m: Moment, _: &[Size]| {
            scene(Pic::Post, &[room, m.hot, m.drawn, seed, over, under, x], &inks)
        };
        let late = 0.06 * (i % n) as f32 + 0.1 * (i / n) as f32;
        let pic = drawn(Pic::Post, paint).size(cell, high).room(room).when(late, 0.9);
        let word = para(m.0.clone()).font(TRAIL_BOLD).size(17.0).line_height(1.12);
        let word = container(word.color(g.dark)).height(high).width(cell).align_y(Center);
        let word = word.padding(pad(0.0, 34.0, 0.0, x + 17.0)).clip(true);
        let key = mouse_area(stack![pic, word]).on_press(mood_msg(d, i));
        key.interaction(iced::mouse::Interaction::Pointer).into()
    });
    container(table(cards.collect(), n, cell, gap, 14.0)).padding(pad(8.0, 0.0, 10.0, 0.0)).into()
}
/// The moods in a row, on the page of one of them.
fn mood_words<'a>(app: &'a App, d: &Day) -> El<'a> {
    let l = &app.look;
    let all = d.moods.iter().enumerate().map(|(i, (name, key))| {
        let on = !d.mood.is_empty() && *key == d.mood;
        let (ground, ink) = if on { self::key(l) } else { (alpha(l.p.ink, 0.08), l.p.ink) };
        let word = label(name.clone()).font(TRAIL_BOLD).size(15.5).line_height(1.22);
        let word = link(word, ink, if on { ink } else { l.accent }, mood_msg(d, i));
        let round = iced::Border { radius: 3.0.into(), ..Default::default() };
        container(word)
            .padding([10, 15])
            .style(move |_| iced::widget::container::Style {
                background: Some(ground.into()),
                border: round,
                ..Default::default()
            })
            .into()
    });
    row(all.collect::<Vec<_>>()).spacing(5).wrap().vertical_spacing(10).into()
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let head = |name: &str, about: About, way: &Option<Message>, body: El<'a>| -> El<'a> {
        let all = column![led(app, title(app, name), about, way), body].spacing(28);
        container(all).padding([0.0, edge]).into()
    };
    if !d.mood.is_empty() {
        let more = d.has_more(app).then(|| d.more(app));
        let all = column![mood_words(app, d)].push(more).push(space().height(foot())).spacing(36);
        return column![nav(app), container(all).padding(pad(14.0, edge, 0.0, edge))].into();
    }
    let (front, at) = hero(app, full);
    let mut page = column![front].spacing(58).width(Fill);
    if !d.recent.is_empty() {
        let body = camp(app, &d.recent, w);
        page = page.push(head("Base camp", About::Things, &d.ways.recent, body));
    }
    if !d.mixes.1.is_empty() {
        let own = d.mixes.0 == "Your playlists";
        let name = if own { "Your playlists" } else { "Maps for the way" };
        page = page.push(head(name, About::Lists, &d.ways.mixes, maps(app, &d.mixes.1, w)));
    }
    if !d.artists.is_empty() {
        let body = roped(app, &d.artists, w);
        page = page.push(head("On the rope with you", About::People, &d.ways.artists, body));
    }
    if d.songs.1.len() >= 3 {
        page = page.push(head("High points", About::Things, &d.ways.songs, songs(app, d, w)));
    }
    if !d.moods.is_empty() {
        page = page.push(head("Which way today?", About::Things, &None, moods(app, d, w)));
    }
    if d.fresh.1.len() >= 2 {
        let body = camp(app, &d.fresh.1, w);
        page = page.push(head("First ascents", About::Things, &d.ways.fresh, body));
    }
    if d.has_more(app) {
        page = page.push(container(d.more(app)).padding([0.0, edge]));
    }
    // The bar lies over the end of it.
    let page = page.push(space().height(foot() - 30.0));
    let high = app.size.height;
    let slope = hill(full, high);
    let back = range(app, slope, [0.0, 1.0, 3.0, 0.88]).size(Fill, high);
    let live = app.hero_live() && !crate::widgets::fade::still();
    let mut all = stack![container(page).width(Fill)];
    if at {
        all = all.push_under(container(way(app, slope, high)).height(high));
    }
    all = all.push_under(air(app, slope, live, 0.5).size(Fill, high));
    all.push_under(back).into()
}

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let room = app.size.height - top() - if app.pb.now.is_some() { foot() } else { 0.0 };
    let left_w = (full * 0.26).clamp(236.0, 380.0).round();
    let gap = (full * 0.055).clamp(40.0, 80.0);
    let h = 64.0;
    let alone = full - 2.0 * edge < left_w + gap + 420.0;
    let w = full - 2.0 * edge - left_w - gap;
    let right = list.rows(app, h, |i| {
        let t = list.song(i);
        let plays = list.plays(app, i);
        let heart = row_heart(app, &t, (quiet(app), l.accent));
        let r = row![song(app, &t, Some(i), (w - 36.0, h), plays), heart].align_y(Center);
        list.press(app, i, container(hovered_row(l, r)).height(h))
    });
    if alone {
        let all = beside(app, &list, left_w, gap, 16.0, space().into(), right);
        return container(all).height(Fill).width(Fill).into();
    }
    // The keys below must be there without scrolling.
    let most = left_w.min((room - 292.0) / 1.2);
    let pic = (most >= 90.0).then(|| {
        let e = (most / 1.1 * 0.05).clamp(5.0, 13.0).round();
        let px = (most - 2.0 * e).round();
        let art = plain_art(app, list.art, px, 0.0, "playlist");
        let strip = (px * 0.19).round();
        let book = folded(app, art, px, strip, list.title, Padding::ZERO).when(-1.0, 0.5);
        container(book).padding(pad(6.0, 0.0, 10.0, 0.0))
    });
    let (size, lines) = fits(list.title, (left_w, 104.0), 3, 50.0);
    let words = column![
        name(list.title, size.max(26.0), lines, l.p.ink),
        label(list.meta.clone()).size(17.0).color(quiet(app)).fill()
    ]
    .spacing(7);
    let mix_ = Message::PlayFrom(None, Some(true));
    let keys = row![
        play(app, "play", 66.0, Message::PlayFrom(None, Some(false))),
        sign("shuffle", 23.0, l.p.ink, l.accent, mix_),
        list.more(app),
    ]
    .spacing(12)
    .align_y(Center);
    let filter = super::super::media::filter(app, "Find a song");
    let left = column![space().height(4)].push(pic);
    let left = left.push(words).push(keys).push(filter).spacing(14).width(left_w);
    let all = beside(app, &list, left_w, gap, 14.0, left.into(), right);
    container(all).height(Fill).width(Fill).into()
}

pub fn search(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let size = (w * 0.046).clamp(30.0, 60.0);
    // It stands on a ridge.
    let (line_, snow) = (l.accent, alpha(l.p.ink, 0.07));
    let ridge = drawn(Pic::Crest, move |m: Moment, _: &[Size]| {
        scene(Pic::Crest, &[eased(m.drawn), 0.37, 15.0], &[line_, snow])
    });
    let ridge = ridge.size(Fill, 40.0).when(0.0, 0.9);
    let line = container(ask(app, size, PEAK, "Where to next?")).height(size * 1.4);
    let line = container(line).align_y(Center).padding(pad(0.0, 6.0, 0.0, 2.0));
    let head = container(column![line, ridge]).padding([2.0, edge]);
    let body: El = match found(app) {
        Err(e) => container(e).padding(pad(20.0, edge, 0.0, edge)).height(Fill).into(),
        Ok(f) => {
            let gap = (w * 0.05).clamp(26.0, 72.0);
            let left = (w * 0.26).clamp(220.0, 330.0).round();
            let two = w >= 780.0 && f.top.is_some();
            let mut r = row![].spacing(gap);
            if let Some(t) = f.top.as_ref().filter(|_| two) {
                r = r.push(best(app, t, left));
            }
            let inside = if two { w - left - gap } else { w };
            let mut songs = column![].width(Fill).spacing(2);
            for s in f.songs.iter().take(7) {
                let t = Track(s);
                let plays = app.pb.now.as_ref().is_some_and(|n| Track(n).id() == t.id());
                let heart = row_heart(app, &t, (quiet(app), l.accent));
                let one = song(app, &t, None, (inside - 36.0, 62.0), plays);
                songs = songs.push(song_press(app, s, row![one, heart].align_y(Center)));
            }
            // Its left edge is where the covers begin.
            let more = container(more_songs(app, &f)).padding(pad(0.0, 0.0, 0.0, 9.0));
            r = r.push(songs.push(more));
            let mut all = column![r].spacing(60);
            if !f.artists.is_empty() {
                let way = found_all(&f.artists, "artists");
                let head = led(app, title(app, "Artists"), About::People, &way);
                all = all.push(column![head, roped(app, &f.artists, w)].spacing(26));
            }
            if !f.albums.is_empty() {
                let way = found_all(&f.albums, "albums");
                let head = led(app, title(app, "Albums"), About::Things, &way);
                all = all.push(column![head, camp(app, &f.albums, w)].spacing(28));
            }
            if !f.playlists.is_empty() {
                let way = found_all(&f.playlists, "playlists");
                let head = led(app, title(app, "Playlists"), About::Lists, &way);
                all = all.push(column![head, maps(app, &f.playlists, w)].spacing(28));
            }
            scrolled(app, all.push(space().height(under(app))).padding(pad(26.0, edge, 0.0, edge)))
        }
    };
    column![head, answer(app, (edge, edge), body)].into()
}
fn best<'a>(app: &'a App, t: &Value, w: f32) -> El<'a> {
    let l = &app.look;
    let title = text(t, "title").to_string();
    let (size, lines) = fits(&title, (w, 104.0), 2, 46.0);
    let pic: El = if text(t, "kind") == "artist" {
        container(badge(app, t, (w * 0.84).round(), 0.0)).center_x(w).padding([10, 0]).into()
    } else {
        let art = plain_art(app, text(t, "thumbnail"), w, 2.0, "music");
        stood(app, art, (w, w), &title, below(90.0)).when(0.0, 0.6).into()
    };
    let words = column![
        name(&title, size.max(26.0), lines, l.p.ink),
        label(text(t, "subtitle")).size(17.0).color(quiet(app)).fill()
    ];
    tap_still(app, t, column![pic, words.spacing(6)].spacing(18).width(w))
}

pub fn lyrics(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let h = app.size.height - foot() - top();
    let t = top_song(app);
    let tools = container(lyric_tools(app, l.p.ink, l.accent)).width(Fill).align_x(iced::Right);
    let alone = full < 900.0;
    let low = h < 330.0;
    let choose = film::switch(app, 260.0).filter(|_| !low);
    let space_ = h - 44.0 - 20.0 - if choose.is_some() { 58.0 } else { 0.0 };
    let most = if app.film.showing() { w * 0.42 } else { w * 0.34 };
    let size = (most, space_ - if low { 0.0 } else { 70.0 });
    let (pic, px) = shown(app, spot::FRONT, &t.art, size);
    let body: El = if sings(app) {
        let inside = w - if alone { 0.0 } else { px + 64.0 };
        let size = (inside * 0.09).min(h * 0.13).clamp(30.0, 88.0);
        let less = (size * 0.44).clamp(20.0, 35.0);
        let near = |step: i32, a: f32| {
            let c = mix(l.p.paper, l.p.ink, a);
            sung(app, step, less, PEAK, (c, c)).leading(1.16).within(h * 0.15)
        };
        let wait = mix(l.p.paper, l.p.ink, if l.paper_dark() { 0.34 } else { 0.36 });
        let now = sung(app, 0, size, PEAK, (l.p.ink, wait))
            .leading(1.16)
            .voice(Voice::Dawn(l.accent))
            .within(h * 0.54);
        column![
            space().height(Fill),
            container(near(-1, 0.42)).width(Fill),
            container(now).width(Fill),
            container(near(1, 0.7)).width(Fill),
            container(near(2, 0.48)).width(Fill),
            space().height(Fill)
        ]
        .spacing(size * 0.36)
        .width(Fill)
        .into()
    } else {
        container(verses(app)).height(Fill).into()
    };
    if alone {
        let all = column![tools, container(body).height(Fill).clip(true)];
        return container(all).padding(pad(0.0, edge, 0.0, edge)).height(Fill).into();
    }
    let one = |s: &str, font, c| {
        label(s.to_string()).font(font).size(18.0).line_height(1.26).color(c).fill()
    };
    let named = column![one(&t.title, TRAIL_BOLD, l.p.ink), one(&t.by, TRAIL, quiet(app))];
    // Below the snow at the foot of the cover.
    let named = (!low).then(|| container(named.width(px)).padding(pad(10.0, 0.0, 0.0, 0.0)));
    let choose = choose.map(|c| container(c));
    let pic = column![to_stage(pic, Message::Poster)].push(named).push(choose).spacing(10);
    let words = container(body).width(Fill).height(Fill).clip(true);
    let pic = container(pic).height(Fill).align_y(Center);
    let all = row![words, pic].spacing(64);
    container(column![tools.height(44), all]).padding([0.0, edge]).height(Fill).into()
}

/// The small player: sky and cover above, and the way along the snow with the keys below it.
pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let l = &app.look;
    let t = small(app);
    let low = s.height < 400.0;
    let beside = low && s.width >= 440.0;
    let names = |room: f32, most: f32, middle: bool| {
        let size = fits(&t.title, (room, most), 1, most).0.max(18.0);
        let name = label(t.title.clone()).font(PEAK).size(size).line_height(1.2).color(l.p.ink);
        let by = label(t.by.clone()).size(if low { 15.5 } else { 16.5 }).color(l.p.ink);
        let one = |e: Label| match middle {
            true => container(e).center_x(Fill).clip(true),
            false => container(e.fill()).width(Fill),
        };
        column![one(name), one(by)].spacing(2)
    };
    let keys = |d: f32| {
        row![
            sign("previous", 22.0, l.p.ink, l.accent, call("prev_track")),
            play(app, t.icon, d, toggle_play()),
            sign("next", 22.0, l.p.ink, l.accent, call("next_track"))
        ]
        .spacing(16)
        .align_y(Center)
    };
    let open = container(enlarge(l.p.ink, l.accent)).width(Fill).align_x(iced::Right).padding(6);
    let ridge = if low { 52.0 } else { 66.0 };
    let (rail, inks) = low_rail(l, ridge, true);
    let song = seek(app, rail, ridge, inks);
    let (edge, d) = (20.0, if low { 56.0 } else { 74.0 });
    if beside {
        let px = mini_px(s);
        let (pic, _) = shown(app, spot::MINI, &t.art, (px, px));
        let up = row![pic, names(s.width - px - 90.0, 25.0, false)].spacing(18).align_y(Center);
        let up = container(grip(up)).height(Fill).align_y(Center).padding([0.0, edge]);
        let under = row![keys(d), container(tools).width(Fill)].spacing(10).align_y(Center);
        let under = container(under).padding(pad(0.0, 12.0, 6.0, edge)).width(Fill);
        return stack![column![up, song, under.style(bg(l.p.paper_lift))], open].into();
    }
    let w = s.width - 2.0 * edge;
    let under = d + small::TOOLS + if low { 8.0 } else { 18.0 };
    let there = app.film.there() && s.height - under - ridge >= 330.0;
    let choose = there.then(|| film::switch(app, 170.0)).flatten();
    let rest = 78.0 + if choose.is_some() { 48.0 } else { 0.0 };
    let high = s.height - under - ridge - rest - 6.0;
    let head: El = if high >= 100.0 {
        let (pic, _) = shown(app, spot::MINI, &t.art, (w - 24.0, high));
        let pic = grip(container(pic).center_x(Fill));
        column![pic, grip(names(w, 27.0, true))].spacing(14).into()
    } else {
        // Too low for a large picture, so a small one stands beside the name.
        let pic = shown_small(app, spot::MINI, &t.art, 56.0);
        grip(row![pic, names(w - 56.0 - 50.0, 22.0, false)].spacing(14).align_y(Center))
    };
    let head = column![head].push(choose.map(|f| container(f).center_x(Fill))).spacing(12);
    let head = container(head).padding(pad(14.0, edge, 0.0, edge)).height(Fill).align_y(Center);
    let snow = column![container(keys(d)).center_x(Fill), tools].spacing(if low { 2 } else { 8 });
    let snow = container(snow).padding(pad(0.0, edge, 6.0, edge)).width(Fill);
    stack![column![head, song, snow.style(bg(l.p.paper_lift))], open].into()
}
/// How wide the row of small keys is in a small window.
pub fn mini_tools(s: Size) -> f32 {
    if s.height < 400.0 && s.width >= 440.0 {
        s.width - 240.0
    } else {
        s.width - 20.0
    }
}
fn mini_px(s: Size) -> f32 {
    (s.height - 150.0).clamp(56.0, s.width * 0.4).round()
}

/// The wind takes snow across the window for a new song.
pub fn blows(app: &App, song: &str) -> flourish::Flourish {
    let g = alp(&app.look);
    let snow = if g.night { g.snow } else { Color::WHITE };
    flourish::gusts(song, [alpha(snow, 0.95), alpha(snow, if g.night { 0.3 } else { 0.75 }), g.red])
}
