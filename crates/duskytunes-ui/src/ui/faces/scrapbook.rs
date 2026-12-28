//! Scrapbook: squared paper with polaroids, tape, cassettes and torn notes on it. Titles and lyrics
//! are written by hand, everything else by typewriter.

use super::*;
use crate::face::PEN;
use crate::ui::home::full_width;
use crate::widgets::lean::{lean, Lean, Sheet};
use crate::widgets::stroke::{stroke, Stroke};
use iced::widget::{column, pin};

fn quiet(app: &App) -> Color {
    app.look.p.ink_dim
}
fn wide(app: &App) -> (f32, f32) {
    let w = full_width(app);
    (w, side(w))
}
fn pens(l: &Look) -> [Color; 6] {
    face::chord(&l.t, l.accent)
}
fn tape(l: &Look, i: usize) -> Color {
    alpha(pens(l)[[4, 3, 2, 5][i % 4]], 0.86)
}
/// The colour of a text marker, only as strong as the words on it can bear.
pub fn marker(l: &Look) -> Color {
    marker_in(l, pens(l)[2])
}
fn marker_in(l: &Look, c: Color) -> Color {
    let dark = l.paper_dark();
    let steps = if dark { [0.42, 0.34, 0.26, 0.2, 0.14] } else { [0.92, 0.75, 0.58, 0.42, 0.28] };
    let clear = |a: &f32| theme::contrast(l.p.ink, mix(l.p.paper, c, *a)) >= 6.0;
    alpha(c, steps.into_iter().find(clear).unwrap_or(steps[4]))
}
/// Photo paper stays white at night.
fn white(l: &Look) -> Color {
    if l.paper_dark() {
        mix(l.p.ink, l.p.paper, 0.07)
    } else {
        mix(l.p.paper_lift, Color::WHITE, 0.4)
    }
}
/// What is written on it.
fn on_white(l: &Look) -> Color {
    if l.paper_dark() {
        l.p.paper
    } else {
        l.p.ink
    }
}
fn film(l: &Look) -> Color {
    let (dark, light) = if l.paper_dark() { (l.p.paper, l.p.ink) } else { (l.p.ink, l.p.paper) };
    mix(dark, light, 0.3)
}
fn yellow_note(l: &Look) -> Color {
    mix(l.p.paper_lift, pens(l)[2], if l.paper_dark() { 0.14 } else { 0.34 })
}
fn rule(l: &Look) -> Color {
    alpha(mix(pens(l)[1], l.p.ink, 0.35), if l.paper_dark() { 0.26 } else { 0.24 })
}
fn number_of(s: &str) -> u32 {
    let n = s.bytes().fold(7u32, |n, b| n.wrapping_mul(131).wrapping_add(b as u32));
    n ^ (n >> 11)
}
fn song_key(app: &App) -> u64 {
    app.pb.now.as_ref().map_or(0, |n| number_of(&Track(n).id()) as u64 + 1)
}

/// The page. `scrolled`: how far what lies on it has moved.
fn paper(l: &Look, scrolled: f32) -> El<'static> {
    let dark = l.paper_dark();
    let line = alpha(mix(l.p.ink, pens(l)[1], 0.6), if dark { 0.13 } else { 0.17 });
    let inks = [line, alpha(l.p.ink, if dark { 0.08 } else { 0.17 })];
    scene(Pic::Grid, &[0.0, scrolled, 1.0, 0.0], &inks).into()
}
pub fn page(app: &App) -> El<'_> {
    let still = app.stage || app.theatre || app.focus;
    let by = if still { 0.0 } else { app.route().media.scroll };
    let ground = container(space()).width(Fill).height(Fill).style(bg(app.look.p.paper));
    stack![ground, paper(&app.look, by)].into()
}

// ---- by pen ----

#[derive(Clone, Copy)]
enum Shape {
    Circle = 0,
    Under = 1,
    Star = 2,
    Heart = 3,
    Arrow = 4,
    Tick = 5,
    Square = 6,
    Loops = 9,
}
/// `size`, how thick the pen is, its colour, and a number that makes it differ from others.
fn pen(what: Shape, (w, h): (f32, f32), thick: f32, c: Color, seed: f32) -> Stroke {
    let twice = matches!(what, Shape::Circle | Shape::Heart);
    let shake = (w.min(h) * 0.02).clamp(0.5, 2.2);
    let strokes = if twice { 2.0 } else { 1.0 };
    let p = [what as u8 as f32, 1.0, thick, seed, strokes, 7.0, shake, 0.0];
    stroke(Pic::Pen, 1, scene(Pic::Pen, &p, &[c]).size(w, h))
}
fn swipe(c: Color, seed: f32) -> Stroke {
    let s = scene(Pic::Marker, &[1.0, seed, 2.5], &[c]).size(Fill, Fill);
    stroke(Pic::Marker, 0, s).time(0.05, 0.4)
}
/// Words with a text marker over them.
fn marked_words<'a>(words: Label, c: Color, seed: f32, out: f32) -> El<'a> {
    let words = container(words).padding([0.0, out]);
    stack![words].push_under(swipe(c, seed)).into()
}
fn title<'a>(app: &App, s: &str) -> El<'a> {
    label(s).font(PEN).size(80.0).line_height(0.95).color(app.look.p.ink).fill().into()
}

// ---- what lies on the page ----

/// Turned to one side or the other, always the same for the same place.
fn turn(i: usize) -> f32 {
    [-3.0, 2.0, -1.4, 3.0, -2.4, 1.6][i % 6]
}
fn rim_of(w: f32) -> f32 {
    (w * 0.052).clamp(3.0, 23.0)
}
/// How large a name is written, so that it has room in one line. Only very long ones are cut off.
fn fitted(name: &str, room: f32, most: f32, least: f32) -> f32 {
    (room / (name.chars().count().max(1) as f32 * 0.375)).clamp(least, most).round()
}
/// A polaroid with something in it. `i`: which place it has among others.
fn snap<'a>(
    l: &Look,
    pic: impl Into<El<'a>>,
    (w, h): (f32, f32),
    caption: Option<(String, f32)>,
    angle: f32,
    tape: Option<Color>,
) -> Lean<'a> {
    let rim = rim_of(w);
    let foot: El = match caption {
        Some((words, size)) => {
            let least = (size * 0.62).max(22.0).min(size);
            let set = fitted(&words, w * 0.98, size, least);
            let words = label(words).font(PEN).size(set).line_height(0.9).color(on_white(l));
            let words = container(words.fill().center()).padding([0.0, rim * 0.3]);
            words.center_y(size * 1.36).into()
        }
        None => space().height(rim * 2.7).into(),
    };
    let all = column![container(pic).padding(pad(rim, rim, 0.0, rim)), foot];
    let size = Size::new(w, h);
    let sheet = Sheet::Snap { pic: size, rim, tape, film: film(l) };
    lean(angle, white(l), sheet, all.width(w + 2.0 * rim))
}
/// The cover of the song that plays, as a polaroid. It lies straight while it shows the video.
pub fn snap_now<'a>(
    app: &'a App,
    name: &'static str,
    art: &str,
    px: f32,
    caption: Option<(String, f32)>,
    angle: f32,
    tape: Option<Color>,
) -> El<'a> {
    let films = app.film.showing() && !spot::little(name);
    let size = if films { film::size(app, px) } else { (px, px) };
    let angle = if films { 0.0 } else { angle };
    let pic = bare_cover(app, name, art, px, 0.0);
    let all = snap(&app.look, pic, size, caption, angle, tape).key(song_key(app));
    let all: El = if films { all.firm().into() } else { all.into() };
    if spot::little(name) {
        return all;
    }
    // The switch to the video is not turned with the picture.
    film::switched_below(app, all, size.0, rim_of(size.0) + 14.0)
}
/// The large photo of the view over the whole screen.
pub fn large<'a>(app: &'a App, art: &str, px: f32) -> El<'a> {
    let t = small(app);
    let words = if t.album.is_empty() { t.hello.to_string() } else { plain(&t.album) };
    let caption = Some((words, (px * 0.09).clamp(28.0, 54.0)));
    snap_now(app, spot::FRONT, art, px, caption, 3.2, Some(tape(&app.look, 1)))
}
/// A cover on pages that all interfaces share: a small print, or a round one with a line around.
pub fn print<'a>(app: &App, url: &str, px: f32, round: bool, glyph: &str) -> El<'a> {
    let l = &app.look;
    let n = number_of(url);
    if round {
        let c = pens(l)[[0, 1, 3, 5][n as usize % 4]];
        return ringed(plain_art(app, url, (px * 0.89).round(), 999.0, glyph), px, c, n);
    }
    let rim = (px * 0.05).clamp(2.0, 11.0).round();
    let inner = px - 2.0 * rim;
    let pic = container(plain_art(app, url, inner, 0.0, glyph)).padding(rim);
    let size = Size::new(inner, inner);
    let strip = (px >= 110.0).then(|| tape(l, n as usize));
    let angle = ((n % 9) as f32 - 4.0) * 0.55;
    lean(angle, white(l), Sheet::Snap { pic: size, rim, tape: strip, film: film(l) }, pic).into()
}
/// A round picture with a line drawn around it.
fn ringed<'a>(pic: impl Into<El<'a>>, d: f32, c: Color, n: u32) -> El<'a> {
    let thick = (d * 0.022).clamp(1.3, 3.6);
    let ring = pen(Shape::Circle, (d, d), thick, c, (n % 41) as f32).time(0.1, 0.7);
    stack![iced::widget::center(pic).width(d).height(d), ring].width(d).height(d).into()
}

/// A cassette, `w` wide. Its reels turn while `turns`.
fn tape_of<'a>(app: &App, name: &str, w: f32, i: usize, angle: f32, turns: bool) -> El<'a> {
    let l = &app.look;
    let c = pens(l);
    let dark = if l.paper_dark() { l.p.paper } else { l.p.ink };
    let shell = match i % 6 {
        0 => c[0],
        1 => c[1],
        2 => c[3],
        3 => c[5],
        4 => mix(c[2], c[0], 0.3),
        _ => mix(dark, white(l), 0.18),
    };
    let shell = mix(shell, white(l), 0.12);
    let paper = mix(white(l), c[2], 0.05);
    let wound = 0.12 + 0.06 * (number_of(name) % 12) as f32;
    let size = fitted(name, w * 0.79, w * 0.135, w * 0.082);
    let name = label(name).font(PEN).size(size).line_height(1.0).color(dark).fill();
    let h = (w * 0.63).round();
    let all = container(name).width(w).height(h).padding(pad(h * 0.105, w * 0.1, 0.0, w * 0.105));
    let sheet = Sheet::Cassette { wound, turns, label: paper, window: dark };
    lean(angle, shell, sheet, all).into()
}
/// A torn sheet of paper. `rows`: how high its rows are and where the first one begins.
fn sheet<'a>(
    l: &Look,
    tapes: u8,
    rows: Option<(f32, f32)>,
    margin: f32,
    content: impl Into<El<'a>>,
) -> Lean<'a> {
    let lines = rows.map(|(far, from)| (far, from, rule(l)));
    let tape = [tape(l, 2), tape(l, 0)];
    lean(0.0, l.p.paper_lift, Sheet::Note { torn: 2, tapes, tape, lines, margin }, content).firm()
}
/// A page out of a spiral pad, for the panel at the side.
pub fn pad_page<'a>(l: &Look, content: impl Into<El<'a>>) -> El<'a> {
    let tape = [tape(l, 2), tape(l, 0)];
    let sheet = Sheet::Note { torn: 3, tapes: 0, tape, lines: None, margin: 0.0 };
    lean(0.0, l.p.paper_lift, sheet, content).firm().into()
}
/// Something that floats is held by a strip of tape.
pub fn taped<'a>(l: &Look, content: impl Into<El<'a>>) -> El<'a> {
    lean(0.0, l.p.paper_lift, Sheet::Taped(tape(l, 0)), content).firm().into()
}
/// A card with settings on it.
pub fn card<'a>(l: &Look, n: usize, content: impl Into<El<'a>>) -> El<'a> {
    let sheet = Sheet::Note {
        torn: 1,
        tapes: 1,
        tape: [tape(l, n), tape(l, n + 1)],
        lines: None,
        margin: 0.0,
    };
    lean(0.0, l.p.paper_lift, sheet, content).seed(n as f32 * 3.0 + 1.0).firm().into()
}
/// The sign beside what is chosen.
pub fn tick<'a>(d: f32, c: Color) -> El<'a> {
    pen(Shape::Tick, (d, d), (d * 0.13).max(1.8), c, 2.0).time(0.0, 0.3).into()
}

fn inks(app: &App) -> [Color; 3] {
    let c = pens(&app.look);
    [c[1], app.look.p.ink, c[2]]
}
pub fn line(app: &App, h: f32) -> El<'_> {
    seek(app, Rail::Squiggle, h.min(48.0), inks(app))
}
fn clocks(app: &App, size: f32) -> El<'_> {
    let c = |s: f64| label(time(s)).size(size).color(quiet(app));
    row![c(app.pb.shown_position()), space::horizontal(), c(app.pb.duration)].into()
}

pub fn nav(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let small = w < 860.0;
    let size = if small { 42.0 } else { 55.0 };
    let name = if tight(app) { "D" } else { "Duskytunes" };
    let brand = label(name).font(PEN).size(size).line_height(1.0).color(l.p.ink);
    let brand = mouse_area(brand)
        .on_press(go(app, Page::Home))
        .interaction(iced::mouse::Interaction::Pointer);
    let mut r = row![brand, space::horizontal()].spacing(if small { 6 } else { 26 });
    let size = if slim(app) {
        15.0
    } else if small {
        17.0
    } else {
        20.0
    };
    for (i, (name, _, page)) in PAGES.into_iter().enumerate() {
        let on = here(app, page);
        let ink = if on { l.p.ink } else { quiet(app) };
        let word = link(label(name).size(size), ink, l.p.ink, { go(app, page) });
        let word = container(word).padding([7, if slim(app) { 6 } else { 12 }]);
        let word: El = if on {
            stack![word].push_under(swipe(marker(l), i as f32 * 5.0)).into()
        } else {
            stack![word].push_under(space()).into()
        };
        r = r.push(word);
    }
    let r = r.push(corner(app, l.p.ink, l.accent)).align_y(Center);
    container(r).padding([0.0, edge]).height(top()).align_y(Center).into()
}

pub fn bar(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = (app.size.width, side(app.size.width));
    let t = small(app);
    // Between the narrow and the wide bar there is little room for the title.
    let mid = w < 1100.0;
    let size = fitted(&t.title, if mid { 128.0 } else { 280.0 }, 39.0, 23.0);
    let words = column![
        label(t.title.clone()).font(PEN).size(size).line_height(0.9).color(l.p.ink).fill(),
        label(t.by).size(16.0).line_height(1.1).color(quiet(app)).fill()
    ];
    let pic = snap_now(app, spot::BAR, &t.art, 58.0, None, -3.4, None);
    let song = row![pic, rolled(app, words)].spacing(20).align_y(Center);
    let open = if app.stage { Message::Stage(false) } else { Message::Poster };
    let mut r = row![
        container(to_stage(song, open)).width(Length::FillPortion(if mid { 5 } else { 3 })),
        back_key(app, 24.0, l.p.ink, l.accent),
        play_key(app, t.icon, 58.0, toggle_play()),
        sign("next", 24.0, l.p.ink, l.accent, call("next_track")),
    ]
    .spacing(12)
    .align_y(Center);
    if w >= 820.0 {
        let clock = |s: f64| label(time(s)).size(16.0).color(quiet(app));
        let track = container(line(app, 40.0)).width(Length::FillPortion(6));
        r = if mid {
            r.push(track)
        } else {
            r.push(clock(app.pb.shown_position())).push(track).push(clock(app.pb.duration))
        };
    }
    let r = container(r.push(extras(app, w))).padding([0.0, edge]).height(foot());
    floor(app, l.p.paper_lift, 0.0, r.width(Fill).align_y(Center))
}

/// Stars and hearts, as one draws them while a song plays.
fn doodles<'a>(app: &App, k: f32) -> El<'a> {
    let c = pens(&app.look);
    let key = song_key(app);
    let one = |what, d: f32, c, n: f32, at: (f32, f32)| -> El<'a> {
        let s = pen(what, (d * k, d * k), 2.6 * k.max(0.7), c, n).key(key).time(0.5 + n * 0.1, 0.7);
        pin(s).x(at.0 * k).y(at.1 * k).into()
    };
    stack![
        one(Shape::Star, 64.0, c[0], 1.0, (0.0, 30.0)),
        one(Shape::Star, 34.0, c[1], 3.0, (76.0, 0.0)),
        one(Shape::Heart, 52.0, c[0], 5.0, (166.0, 28.0)),
        one(Shape::Heart, 28.0, c[0], 7.0, (228.0, 74.0)),
    ]
    .width(260.0 * k)
    .height(106.0 * k)
    .into()
}

/// What comes next, on a yellow note.
fn note(app: &App) -> Option<El<'_>> {
    let l = &app.look;
    let next = coming(app, 4);
    if next.is_empty() || app.pb.now.is_none() {
        return None;
    }
    let songs = next.into_iter().map(|(i, s)| {
        let name = label(plain(&Track(s).title())).size(17.5).color(l.p.ink).fill();
        mouse_area(container(name).padding([6, 0]))
            .on_press(Message::Call("play_index", json!({ "index": i })))
            .interaction(iced::mouse::Interaction::Pointer)
            .into()
    });
    let head = label("Up next").font(PEN).size(46.0).line_height(1.0).color(l.p.ink);
    let all = column![head, space().height(4)].extend(songs).width(250);
    let all = container(all).padding(pad(34.0, 22.0, 34.0, 28.0));
    let sheet =
        Sheet::Note { torn: 1, tapes: 1, tape: [tape(l, 3), tape(l, 1)], lines: None, margin: 0.0 };
    Some(lean(2.6, yellow_note(l), sheet, all).seed(8.0).into())
}

fn hero(app: &App, full: f32, edge: f32) -> El<'_> {
    let l = &app.look;
    let t = top_song(app);
    let w = full - 2.0 * edge;
    let (plays, films) = (app.pb.now.is_some(), app.film.showing());
    let tall = w < 700.0;
    let px = if tall {
        (w * 0.7).min(app.size.height * 0.42).clamp(150.0, 380.0)
    } else {
        (w * 0.31).min(app.size.height * 0.52).clamp(200.0, 452.0)
    };
    let px = px.round();
    let pic_w = if films { film::size(app, px).0 } else { px } + 2.0 * rim_of(px);
    let beside = (w >= 1160.0 && !films).then(|| note(app)).flatten();
    let gap = (w * 0.05).clamp(26.0, 74.0);
    let inside = if tall { w } else { w - pic_w - gap - beside.as_ref().map_or(0.0, |_| 330.0) };
    let size = if tall { w * 0.24 } else { inside * 0.33 }.clamp(66.0, 176.0);
    let caption = match () {
        _ if plays && !t.album.is_empty() && plain(&t.album) != t.title => plain(&t.album),
        _ if plays => "on repeat".to_string(),
        _ => "the last one".to_string(),
    };
    let caption = (!t.art.is_empty()).then_some((caption, (px * 0.094).max(26.0)));
    let art = snap_now(app, spot::FRONT, &t.art, px, caption, -4.0, Some(tape(l, 0)));
    let art = container(to_stage(art, Message::Poster)).padding(pad(12.0, 0.0, 14.0, 0.0));

    let hello = label(t.hello).size(22.0).color(l.p.ink);
    let mut head = row![container(hello).padding(pad(0.0, 0.0, 10.0, 0.0))].align_y(iced::Bottom);
    if inside >= 520.0 {
        head = head.push(space::horizontal()).push(doodles(app, (inside / 700.0).min(1.0)));
    }
    let under = (size * 3.1).min(inside * 0.94);
    let name = big(t.title, size, PEN, 0.78, l.p.ink, 3.0);
    let blue = pens(l)[1];
    let under = pen(Shape::Under, (under, size * 0.2), (size * 0.03).max(2.6), blue, 4.0)
        .key(song_key(app))
        .time(0.25, 0.8);
    let by = if plays { format!("by {}", t.by) } else { t.by };
    let mut keys = row![play_key(app, t.icon, 84.0, t.play)].spacing(18).align_y(Center);
    if plays {
        keys = keys.push(sign("next", 30.0, l.p.ink, l.accent, call("next_track"))).push(like(
            app,
            29.0,
            (l.p.ink, l.accent, l.accent),
        ));
        if app.pb.duration > 0.0 && inside >= 400.0 {
            let clock = format!("{} of {}", time(app.pb.shown_position()), time(app.pb.duration));
            keys = keys.push(label(clock).size(20.0).color(quiet(app)));
        }
    }
    let mut words = column![
        head.width(Fill),
        space().height(size * 0.06),
        name,
        under,
        space().height(size * 0.13),
        label(by).size(27.0).color(l.p.ink).fill(),
        space().height(24),
        keys
    ]
    .width(Fill);
    if let Some(p) = chosen(app, 84.0) {
        words = words.push(space().height(18)).push(p);
    }
    let all: El = if tall {
        column![container(art).center_x(Fill), words].spacing(20).into()
    } else {
        let mut r = row![art, words].spacing(gap).align_y(Center);
        if let Some(n) = beside {
            r = r.push(container(n).padding(pad(90.0, 0.0, 0.0, 0.0)));
        }
        r.into()
    };
    container(all).padding(pad(14.0, edge, 0.0, edge)).width(Fill).into()
}

fn recent<'a>(app: &'a App, d: &Day, w: f32) -> El<'a> {
    let l = &app.look;
    let gap = 24.0;
    let (n, cell) = columns(w, 170.0, gap, d.recent.len().min(8));
    let rim = rim_of(cell * 0.9);
    let px = (cell - 2.0 * rim).min(260.0).round();
    let cards = d.recent.iter().take(n).enumerate().map(|(i, it)| {
        let glyph = if text(it, "kind") == "artist" { "user" } else { "music" };
        let pic = plain_art(app, text(it, "thumbnail"), px, 0.0, glyph);
        let caption = Some((plain(text(it, "title")), (px * 0.215).clamp(30.0, 44.0)));
        let one = snap(l, pic, (px, px), caption, turn(i), Some(tape(l, i)));
        tap(app, it, one)
    });
    let cards = table(cards.collect(), n, cell, gap, 0.0);
    container(cards).padding(pad(10.0, 0.0, 14.0, 0.0)).into()
}

fn mixes<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let gap = (w * 0.05).clamp(22.0, 70.0);
    let (n, cell) = columns(w, 270.0, gap, 3);
    let some = if n == 1 { 4 } else { n * 2 };
    let cards = all.iter().take(some).enumerate().map(|(i, m)| {
        let one = tape_of(app, text(m, "title"), cell, i, turn(i) * 0.66, false);
        let about = label(text(m, "subtitle")).size(17.0).color(quiet(app)).fill().center();
        tap(app, m, column![one, container(about).padding([0, 20])].spacing(17).width(cell))
    });
    let cards = table(cards.collect(), n, cell, gap, 40.0);
    container(cards).padding(pad(6.0, 0.0, 0.0, 0.0)).into()
}

fn people<'a>(app: &'a App, all: &[Value], w: f32, rows: usize) -> El<'a> {
    let l = &app.look;
    // Two rows only when both are full.
    let (n, cell) = match columns(w, 148.0, 30.0, 4) {
        (n, cell) if rows > 1 && all.len() >= 2 * n => (n, cell),
        _ => columns(w, 128.0, 26.0, all.len().clamp(4, 8)),
    };
    let rows = if all.len() >= rows * n { rows } else { 1 };
    let d = (cell - 8.0).min(178.0).round();
    let c = pens(l);
    let cards = all.iter().take(n * rows).enumerate().map(|(i, a)| {
        let pic = plain_art(app, text(a, "thumbnail"), (d * 0.86).round(), 999.0, "user");
        let c = [c[0], c[1], c[3], l.p.ink][i % 4];
        let pic = ringed(pic, d, c, i as u32 * 7 + 3);
        let name = label(text(a, "title")).size(17.0).color(l.p.ink).fill().center();
        tap(app, a, column![pic, name].spacing(14).width(cell).align_x(Center))
    });
    table(cards.collect(), n, cell, 30.0, 30.0)
}

/// New music as a list to tick off. What was played lately is ticked.
fn fresh<'a>(app: &'a App, d: &Day, w: f32) -> El<'a> {
    const H: f32 = 50.0;
    let l = &app.look;
    let known = |it: &Value| {
        let name = text(it, "title");
        d.recent.iter().any(|r| text(r, "title") == name)
    };
    let rows = d.fresh.1.iter().take(7).enumerate().map(|(i, it)| {
        let seed = i as f32 * 3.0;
        let mut square = stack![pen(Shape::Square, (22.0, 22.0), 2.0, l.p.ink, seed)];
        if known(it) {
            let tick = pen(Shape::Tick, (30.0, 28.0), 3.0, l.accent, seed).time(0.5, 0.35);
            square = square.push(tick);
        }
        let mut r = row![
            container(square).width(32).height(28),
            label(text(it, "title")).size(18.5).color(l.p.ink).fill()
        ]
        .spacing(10)
        .align_y(Center);
        if w >= 430.0 {
            let by = label(text(it, "subtitle")).size(17.0).color(quiet(app));
            r = r.push(container(by.fill().align_right()).width(w * 0.36));
        }
        let r = container(r).height(H).align_y(Center).padding([0, 6]);
        mouse_area(hovered_row(l, r))
            .on_press(Message::OpenCard(it.clone()))
            .on_right_press(Message::OpenMenu(MenuFor::Card(it.clone())))
            .interaction(iced::mouse::Interaction::Pointer)
            .into()
    });
    let head = label(&d.fresh.0).font(PEN).size(66.0).line_height(1.0).color(l.p.ink).fill();
    let head = led(app, head, About::Things, &d.ways.fresh);
    let head = container(head).height(94).padding([0, 6]).align_y(Center);
    let all = column![head].extend(rows);
    let all = container(all).padding(pad(26.0, 30.0, 34.0, 30.0)).width(w);
    sheet(l, 1, Some((H, 26.0 + 94.0 + H)), 0.0, all).seed(21.0).into()
}

fn moods<'a>(app: &'a App, d: &Day) -> El<'a> {
    let l = &app.look;
    let c = pens(l);
    let small = wide(app).0 < 760.0;
    let size = if small { 44.0 } else { 64.0 };
    let all = d.moods.iter().enumerate().map(|(i, m)| {
        let on = m.1 == d.mood;
        let words = label(&m.0).font(PEN).size(size).line_height(1.0).color(l.p.ink);
        let words = container(words).padding([4.0, size * 0.22]);
        let band = match i % 7 {
            1 => Some(c[4]),
            4 => Some(c[3]),
            6 => Some(c[5]),
            _ => None,
        };
        let mut one = stack![words];
        one = match band.filter(|_| !on) {
            Some(c) => {
                let c = marker_in(l, c);
                let band = swipe(c, i as f32).time(0.1 + 0.05 * i as f32, 0.4);
                one.push_under(container(band).padding([size * 0.1, 0.0]))
            }
            None => one.push_under(space()),
        };
        if on {
            let p = [0.0, 1.0, 3.4, i as f32, 2.0, 0.0, 2.0, 0.0];
            let ring = scene(Pic::Pen, &p, &[l.accent]).size(Fill, Fill);
            one = one.push(stroke(Pic::Pen, 1, ring).time(0.0, 0.6));
        }
        let one =
            mouse_area(one).on_press(mood_msg(d, i)).interaction(iced::mouse::Interaction::Pointer);
        El::from(reveal(one, space()).lift(4.0))
    });
    let gap = size * 0.16;
    row(all.collect::<Vec<_>>()).spacing(gap).wrap().vertical_spacing(gap * 1.6).into()
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let inside = |x: El<'a>| -> El<'a> { container(x).padding([0.0, edge]).width(Fill).into() };
    let part = |name: &str, about: About, way: &Option<Message>, body: El<'a>| {
        inside(column![led(app, title(app, name), about, way), body].spacing(20).into())
    };
    let mut all = column![].spacing(74).width(Fill);
    if !d.mood.is_empty() {
        let all = all.push(part("What mood is it?", About::Things, &None, moods(app, d)));
        let more = d.has_more(app).then(|| inside(d.more(app)));
        return container(all.push(more).spacing(46)).padding(pad(20.0, 0.0, 0.0, 0.0)).into();
    }
    if !d.recent.is_empty() {
        all = all.push(part("Recently played", About::Things, &d.ways.recent, recent(app, d, w)));
    }
    if !d.mixes.1.is_empty() {
        let name = if d.mixes.0 == "Your playlists" { "Your mixtapes" } else { "Mixtapes for you" };
        all = all.push(part(name, About::Lists, &d.ways.mixes, mixes(app, &d.mixes.1, w)));
    }
    let has_new = d.fresh.1.len() >= 2;
    if w >= 1080.0 && has_new && !d.artists.is_empty() {
        let right = (w * 0.4).clamp(430.0, 640.0);
        let left = w - right - 76.0;
        let left = column![
            led(app, title(app, "Favourite people"), About::People, &d.ways.artists),
            people(app, &d.artists, left, 2)
        ];
        let left = container(left.spacing(26)).width(Fill);
        all = all.push(inside(row![left, fresh(app, d, right)].spacing(76).into()));
    } else {
        if !d.artists.is_empty() {
            all = all.push(part(
                "Favourite people",
                About::People,
                &d.ways.artists,
                people(app, &d.artists, w, 1),
            ));
        }
        if has_new {
            all = all.push(inside(fresh(app, d, w.min(720.0))));
        }
    }
    if d.songs.1.len() >= 3 {
        let n = d.songs.1.len().min(if w >= 1060.0 { 8 } else { 6 });
        let (cols, cell) = columns(w - 60.0, 420.0, 50.0, 2);
        let rows = (0..n).map(|i| {
            let it = &d.songs.1[i];
            let names = column![
                label(text(it, "title")).size(18.0).color(app.look.p.ink).fill(),
                label(text(it, "subtitle")).size(15.5).color(quiet(app)).fill()
            ];
            let r = row![cover(app, it, 46.0, 0.0), names.width(Fill)].spacing(18);
            let r = container(r.align_y(Center)).height(66).align_y(Center).padding([0, 8]);
            tap_song(app, &d.songs, i, r)
        });
        let rows = table(rows.collect(), cols, cell, 50.0, 0.0);
        let rows = container(rows).padding(pad(30.0, 30.0, 36.0, 30.0)).width(Fill);
        let rows = sheet(&app.look, 2, Some((66.0, 96.0)), 0.0, rows).seed(33.0);
        all = all.push(part(&d.songs.0, About::Things, &d.ways.songs, rows.into()));
    }
    if !d.moods.is_empty() {
        all = all.push(part("What mood is it?", About::Things, &None, moods(app, d)));
    }
    if d.has_more(app) {
        all = all.push(inside(d.more(app)));
    }
    column![hero(app, full, edge), space().height(66), all].into()
}

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    const H: f32 = 56.0;
    let l = &app.look;
    let (full, edge) = wide(app);
    let left_w = (full * 0.27).clamp(250.0, 430.0).round();
    let size = (left_w * 0.27).clamp(64.0, 112.0);
    let most = (app.size.height - 470.0 - size * 1.4).max(150.0);
    let angle = turn(number_of(list.title) as usize);
    let pic: El = if list.album {
        let px = (left_w - 60.0).min(most).round();
        let art = plain_art(app, list.art, px, 0.0, "music");
        snap(l, art, (px, px), None, angle, Some(tape(l, 1))).into()
    } else {
        let w = (left_w - 24.0).min(most / 0.63).round();
        let i = number_of(list.title) as usize;
        tape_of(app, list.title, w, i, angle * 0.66, app.playing())
    };
    let left = column![
        container(pic).padding(pad(18.0, 0.0, 12.0, 12.0)),
        big(list.title, size, PEN, 0.8, l.p.ink, 3.0),
        label(list.meta.clone()).size(18.0).color(quiet(app)).fill(),
        row![play_key(app, "play", 70.0, Message::PlayFrom(None, Some(false))), list.tools(app)]
            .spacing(14)
            .align_y(Center),
        super::super::media::filter(app, "Find in it")
    ]
    .spacing(18);
    let w = full - 2.0 * edge - left_w - 70.0;
    let blue = pens(l)[1];
    let right = list.rows(app, H, |i| {
        let t = list.song(i);
        let on = list.plays(app, i);
        let lead: El = if on {
            sounding(app, 24.0, l.accent)
        } else {
            label((i + 1).to_string()).font(PEN).size(34.0).line_height(1.0).color(blue).into()
        };
        let name = label(t.title()).size(18.5).color(l.p.ink);
        let name: El = if on {
            // Only as long as the name.
            let name = marked_words(name, marker(l), 3.0, 7.0);
            container(name).width(Fill).padding(pad(0.0, 0.0, 0.0, 0.0)).into()
        } else {
            container(name.fill()).padding([0, 7]).width(Fill).into()
        };
        let mut r =
            row![container(lead).center_x(50), space().width(4), name].spacing(8).align_y(Center);
        if w >= 560.0 {
            r = r.push(label(t.artists()).size(17.0).color(quiet(app)).fill());
        }
        let r = r
            .push(row_heart(app, &t, (l.p.ink, l.accent)))
            .push(label(t.duration()).size(17.0).color(quiet(app)).width(58).align_right());
        let r = container(r).height(H).align_y(Center).padding(pad(0.0, 14.0, 0.0, 0.0));
        list.press(app, i, hovered_row(l, r))
    });
    let right = container(right).padding(pad(36.0, 14.0, 20.0, 14.0));
    let right = sheet(l, 2, Some((H, 36.0 + H)), 74.0, right).seed(12.0);
    // Room for the tape at its corner.
    let right = container(right).padding(pad(6.0, 14.0, 0.0, 30.0));
    beside(app, &list, left_w, 40.0, 16.0, left.into(), right.into())
}

pub fn search(app: &App) -> El<'_> {
    const H: f32 = 58.0;
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let size = (w * 0.1).clamp(58.0, 128.0);
    let line = pen(Shape::Under, (w.min(1000.0), 20.0), 3.6, pens(l)[1], 9.0).time(0.1, 0.8);
    let head = column![ask(app, size, PEN, "What are we looking for?"), line].spacing(2);
    let head = container(head).padding(pad(4.0, edge, 0.0, edge));
    let body: El = match found(app) {
        Err(e) => container(e).padding(pad(24.0, edge, 0.0, edge)).height(Fill).into(),
        Ok(f) => {
            let mut r = row![].spacing(64);
            if let Some(t) = f.top.as_ref().filter(|_| w >= 780.0) {
                let px = (w * 0.24).clamp(200.0, 340.0).round();
                let glyph = if text(t, "kind") == "artist" { "user" } else { "music" };
                let pic = plain_art(app, text(t, "thumbnail"), px, 0.0, glyph);
                let name = Some((plain(text(t, "title")), (px * 0.15).max(34.0)));
                let one = snap(l, pic, (px, px), name, -2.6, Some(tape(l, 0)));
                let by = label(text(t, "subtitle")).size(17.0).color(quiet(app)).fill().center();
                let one = column![one, by].spacing(20).width(px + 2.0 * rim_of(px));
                r = r.push(container(tap(app, t, one)).padding(pad(14.0, 0.0, 0.0, 8.0)));
            }
            let songs = f.songs.iter().take(8).map(|s| {
                let t = Track(s);
                let mut r = row![
                    artwork(app, &t.thumbnail(), 42.0, 0.0, "music"),
                    label(t.title()).size(18.0).color(l.p.ink).fill()
                ]
                .spacing(18)
                .align_y(Center);
                if w >= 620.0 {
                    r = r.push(label(t.artists()).size(17.0).color(quiet(app)).fill());
                }
                let r = r
                    .push(row_heart(app, &t, (l.p.ink, l.accent)))
                    .push(label(t.duration()).size(17.0).color(quiet(app)));
                song_press(app, s, container(r).height(H).align_y(Center).padding([0, 8]))
            });
            if !f.songs.is_empty() {
                let songs = container(column(songs).push(more_songs(app, &f)))
                    .padding(pad(24.0, 22.0, 30.0, 22.0));
                r = r.push(sheet(l, 2, Some((H, 24.0 + H)), 0.0, songs.width(Fill)).seed(17.0));
            }
            let mut all = column![r].spacing(52);
            for (name, some, key) in
                [("Albums", &f.albums, "albums"), ("Playlists", &f.playlists, "playlists")]
            {
                if !some.is_empty() {
                    let cards = super::super::home::cards(app, some, 180.0, 30.0);
                    all = all.push(
                        column![
                            led(app, title(app, name), About::Things, &found_all(some, key)),
                            cards
                        ]
                        .spacing(22),
                    );
                }
            }
            scrolled(app, all.push(space().height(under(app))).padding(pad(24.0, edge, 0.0, edge)))
        }
    };
    column![head, answer(app, (edge, edge), body)].into()
}

pub fn lyrics(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    if !sings(app) {
        return container(verses(app)).padding([0.0, edge]).height(Fill).into();
    }
    let area = app.size.height - foot() - top();
    let inside = w - 2.0 * edge;
    let t = top_song(app);
    let film = app.film.showing();
    let photo = inside >= 900.0 && area >= 380.0;
    let px = (inside * if film { 0.26 } else { 0.17 }).min(area * 0.42).clamp(140.0, 300.0).round();
    let photo_w = if film { film::size(app, px).0 } else { px } + 2.0 * rim_of(px);
    let room = if photo { inside - photo_w - 78.0 } else { inside };
    let size = (room * 0.15).min(area * 0.21).clamp(52.0, 168.0);
    let less = (size * 0.38).clamp(32.0, 62.0);
    let near = |step: i32| {
        let a = match step {
            -2 => 0.42,
            -1 => 0.55,
            1 => 0.82,
            _ => 0.62,
        };
        let c = alpha(l.p.ink, a);
        sung(app, step, less, PEN, (c, c)).leading(1.0).within(less * 2.1)
    };
    let now = sung(app, 0, size, PEN, (l.p.ink, alpha(l.p.ink, 0.36)))
        .leading(0.98)
        .voice(Voice::Write(marker(l), l.accent))
        .within(area * 0.46);
    let short = area < 480.0;
    let before = column![].push((!short).then(|| near(-2))).push(near(-1)).spacing(less * 0.12);
    let after = column![near(1)].push((!short).then(|| near(2))).spacing(less * 0.12);
    let words = column![before, now, after].spacing(size * 0.2).width(room);
    let words = container(words).center_y(Fill).clip(true);
    let mut all = row![words].spacing(70).align_y(Center).height(Fill);
    if photo {
        let caption = Some((t.title, (px * 0.15).max(28.0)));
        let pic = snap_now(app, spot::FRONT, &t.art, px, caption, 4.6, Some(tape(l, 1)));
        // With every line something else is drawn below the picture.
        let i = app.lyrics.song.singing(app.lyric_pos_ms()).unwrap_or(0);
        let c = pens(l);
        let (what, size) = [
            (Shape::Star, (84.0, 84.0)),
            (Shape::Loops, (150.0, 46.0)),
            (Shape::Heart, (80.0, 74.0)),
            (Shape::Arrow, (120.0, 60.0)),
        ][i / 2 % 4];
        let doodle = pen(what, size, 3.4, [c[1], c[0], c[3]][i / 2 % 3], i as f32);
        let doodle = doodle.key(i as u64 / 2 + 1).time(0.2, 1.1);
        let doodle = container(doodle).center_x(photo_w).center_y(100);
        let side = column![to_stage(pic, Message::Poster), doodle].spacing(46);
        all = all.push(container(side).padding(pad(0.0, 8.0, 0.0, 0.0)));
    }
    let all = container(all).padding([0.0, edge]).width(Fill).height(Fill);
    let tools = container(lyric_tools(app, quiet(app), l.accent))
        .width(Fill)
        .height(Fill)
        .align_x(iced::Right)
        .align_y(iced::Bottom);
    stack![all, tools.padding(pad(0.0, edge, 12.0, 0.0))].into()
}

pub fn player(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let t = top_song(app);
    let room = app.size.height - top();
    let films = app.film.showing();
    let tall = w < 720.0;
    let tall_title = (w * 0.22).min(room * 0.15).max(52.0);
    let px = match (films, tall) {
        (true, true) => ((w - 40.0) * 9.0 / 16.0).min(room * 0.4),
        (true, false) => (w * 0.5 * 9.0 / 16.0).min(room * 0.6),
        (_, true) => (w * 0.76).min((room - 250.0 - tall_title * 1.7) / 1.26),
        _ => (w * 0.39).min(room - 190.0),
    };
    let px = px.clamp(130.0, 620.0).round();
    let pic_w = if films { film::size(app, px).0 } else { px } + 2.0 * rim_of(px);
    let gap = (w * 0.08).clamp(28.0, 120.0);
    let inside = if tall { w } else { w - pic_w - gap };
    let size = if tall { tall_title } else { (inside * 0.34).min(room * 0.27) }.clamp(52.0, 216.0);
    let caption = if t.album.is_empty() { t.hello.to_string() } else { plain(&t.album) };
    let caption = Some((caption, (px * 0.09).clamp(28.0, 54.0)));
    let pic = snap_now(app, spot::FRONT, &t.art, px, caption, -3.4, Some(tape(l, 0)));
    let pic = to_stage(pic, Message::Stage(true));
    let keys = row![
        sign("previous", 34.0, l.p.ink, l.accent, call("prev_track")),
        play_key(app, t.icon, if tall { 80.0 } else { 104.0 }, toggle_play()),
        sign("next", 34.0, l.p.ink, l.accent, call("next_track")),
        like(app, 30.0, (l.p.ink, l.accent, l.accent)),
        sign("mic", 24.0, l.p.ink, l.accent, Message::Stage(true)),
        sign("chevron-down", 26.0, l.p.ink, l.accent, Message::Stage(false))
    ]
    .spacing(if inside < 420.0 { 3 } else { 13 })
    .align_y(Center);
    let track = column![line(app, 44.0), clocks(app, 18.0)].spacing(2);
    let name = if tall {
        big_middle(t.title, size, PEN, 0.8, l.p.ink, 2.0)
    } else {
        big(t.title, size, PEN, 0.78, l.p.ink, 3.0)
    };
    let by =
        label(format!("by {}", t.by)).size(if tall { 21.0 } else { 30.0 }).color(l.p.ink).fill();
    let mut words = column![].width(Fill);
    if !tall && inside >= 460.0 && room >= 620.0 {
        words = words.push(container(doodles(app, 0.94)).align_x(iced::Right).width(Fill));
    }
    let words = words
        .push(name)
        .push(space().height(size * 0.16))
        .push(if tall { by.center() } else { by })
        .push(space().height(if tall { 12 } else { 28 }))
        .push(if tall { container(keys).center_x(Fill) } else { container(keys) })
        .push(space().height(if tall { 8 } else { 22 }))
        .push(track);
    let all: El = if tall {
        column![pic, words].spacing(24).align_x(Center).into()
    } else {
        row![pic, words].spacing(gap).align_y(Center).into()
    };
    let up = if tall { 6.0 } else { 34.0 };
    container(all).padding(pad(0.0, edge, up, edge)).center(Fill).into()
}

pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let l = &app.look;
    let t = small(app);
    let films = app.film.showing();
    let room = (s.height - 262.0).max(60.0);
    let px =
        if films { ((s.width - 56.0) * 9.0 / 16.0).min(room) } else { room.min(s.width - 124.0) };
    if s.width > s.height * 1.35 {
        return mini_wide(app, s, tools);
    }
    // On a very small photo there is no room for the title.
    let bare = px < 120.0;
    let px = if bare { px - 14.0 } else { px }.clamp(46.0, 430.0).round();
    let title = bare.then(|| {
        let name = label(t.title.clone()).font(PEN).size(34.0).line_height(0.9).color(l.p.ink);
        grip(container(name.fill().center()).padding([0, 40]))
    });
    let caption = (!bare).then(|| (t.title, (px * 0.155).clamp(28.0, 48.0)));
    let pic = grip(snap_now(app, spot::MINI, &t.art, px, caption, -2.6, Some(tape(l, 0))));
    let by = label(t.by).size(17.0).color(quiet(app)).fill().center();
    let keys = row![
        sign("previous", 25.0, l.p.ink, l.accent, call("prev_track")),
        play_key(app, t.icon, 56.0, toggle_play()),
        sign("next", 25.0, l.p.ink, l.accent, call("next_track"))
    ]
    .spacing(18)
    .align_y(Center);
    let body = column![pic, space().height(2)]
        .push(title)
        .push(grip(container(by).padding([0, 24])))
        .push(container(line(app, 30.0)).padding([0, 26]))
        .push(keys)
        .push(tools);
    let body = body.spacing(6).align_x(Center);
    let open = container(enlarge(l.p.ink, l.accent)).width(Fill).align_x(iced::Right).padding(4);
    stack![container(body).center(Fill), open].into()
}

/// Low and wide: the picture beside everything else.
fn mini_wide<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let l = &app.look;
    let t = small(app);
    let films = app.film.showing();
    let px = if films { s.width * 0.4 * 9.0 / 16.0 } else { (s.height - 118.0).min(s.width * 0.4) };
    let px = px.max(60.0).round();
    let caption = if t.album.is_empty() { t.hello.to_string() } else { plain(&t.album) };
    let caption = Some((caption, (px * 0.13).clamp(24.0, 40.0)));
    let pic = grip(snap_now(app, spot::MINI, &t.art, px, caption, -2.6, Some(tape(l, 0))));
    let size = (s.height * 0.17).clamp(38.0, 64.0);
    let names = column![
        big(t.title, size, PEN, 0.82, l.p.ink, 2.0),
        label(t.by).size(17.0).color(quiet(app)).fill()
    ];
    let keys = row![
        sign("previous", 25.0, l.p.ink, l.accent, call("prev_track")),
        play_key(app, t.icon, 54.0, toggle_play()),
        sign("next", 25.0, l.p.ink, l.accent, call("next_track"))
    ]
    .spacing(14)
    .align_y(Center);
    let names = container(grip(names.spacing(6))).padding(pad(0.0, 34.0, 0.0, 0.0));
    let right = column![names, line(app, 28.0), keys].spacing(9).align_x(Center).width(Fill);
    let all = row![pic, right].spacing(28).align_y(Center).height(Fill);
    let all = column![container(all).padding(pad(10.0, 24.0, 0.0, 24.0)), tools].height(Fill);
    let open = container(enlarge(l.p.ink, l.accent)).width(Fill).align_x(iced::Right).padding(4);
    stack![all, open].into()
}
