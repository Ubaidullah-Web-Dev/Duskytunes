//! Deco: a theatre of the twenties. The song stands in the light of the stage, playlists are the
//! programmes for tonight.

use super::*;
use crate::face::{steps, DECO_BOLD, MARQUEE};
use crate::widgets::gauge::Gauge;
use crate::widgets::gilt::{gilt as gilded, Gilt};
use crate::widgets::stroke::stroke;
use crate::widgets::wave::wave;
use iced::widget::column;
use std::hash::{Hash, Hasher};

fn quiet(app: &App) -> Color {
    app.look.p.ink_dim
}
fn wide(app: &App) -> (f32, f32) {
    let w = super::super::home::full_width(app);
    (w, side(w))
}
/// Light, plain and dark gold.
fn gold(l: &Look) -> [Color; 3] {
    theme::metal(l.accent)
}
/// The curtain and the walls: deep green at night, pale by day.
pub fn velvet(l: &Look) -> Color {
    mix(l.p.paper, face::chord(&l.t, l.accent)[1], if l.paper_dark() { 0.34 } else { 0.16 })
}
fn key_of(s: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}
fn inks(app: &App) -> [Color; 3] {
    [app.look.accent, alpha(app.look.accent, 0.5), app.look.p.ink]
}
fn track(app: &App, h: f32, ground: Color) -> El<'_> {
    seek(app, Rail::Gems { ground }, h, inks(app))
}
/// The timeline on pages that all interfaces share.
pub fn line(app: &App, h: f32) -> El<'_> {
    track(app, h.min(48.0), app.look.p.paper)
}

pub fn gem<'a>(r: f32, c: Color) -> El<'a> {
    scene(Pic::Gem, &[r, 0.0, 0.2], &[c]).size((r * 1.7).ceil(), r * 2.0 + 2.0).into()
}
/// Rays from `at`, and arches of this radius over it. `fade`: where it begins to go over into the
/// page, as a part of its height.
fn fan(app: &App, at: (f32, f32), far: f32, (fade, arch): (f32, f32), live: bool) -> Scene {
    let l = &app.look;
    let [light, plain, dark] = gold(l);
    let ray = alpha(plain, if l.paper_dark() { 0.44 } else { 0.36 });
    let p = [at.0, at.1, 46.0, far, fade, arch, 1.0, 0.0];
    scene(Pic::Fan, &p, &[ray, light, plain, dark, velvet(l), l.p.paper]).live(live)
}
/// The rays behind a whole page.
pub fn house(app: &App, Size { width: w, height: h }: Size, live: bool) -> Scene {
    fan(app, (w / 2.0, h * 1.02), h * 1.05, (1.0, 0.0), live)
}

/// A frame of gold around what already has its distance from it.
pub fn gilt<'a>(l: &Look, content: impl Into<El<'a>>, size: (f32, f32, f32)) -> Gilt<'a> {
    let [a, b, c] = gold(l);
    gilded(content, size, [a, b, c, l.p.paper])
}
/// How wide the frame of a picture is, and the step in its corners.
fn frame_of(px: f32) -> (f32, f32) {
    ((px * 0.05).round().clamp(5.0, 14.0), (px * 0.065).round().clamp(4.0, 24.0))
}
fn thick(px: f32) -> f32 {
    (px * 0.013).clamp(1.5, 4.5)
}
/// A picture of `px` with its frame, which lies around it.
pub fn framed<'a>(l: &Look, pic: impl Into<El<'a>>, px: f32) -> Gilt<'a> {
    let (pad, cut) = frame_of(px);
    gilt(l, container(pic).padding(pad), (cut, thick(px), pad - 2.0))
}
/// The cover of the song that plays. Light runs over its frame with every new song.
/// The switch to the video stands on the upper edge like a plaque, `LID` pixels of it above.
pub fn framed_now<'a>(app: &'a App, name: &'static str, art: &str, px: f32) -> El<'a> {
    let cut = frame_of(px).1;
    let song = app.pb.now.as_ref().map(|n| Track(n).id()).unwrap_or_default();
    let pic = super::super::kit::bare_cover(app, name, art, px, steps(cut));
    let pic = framed(&app.look, pic, px).key(key_of(&song), 0.5);
    let w = if app.film.showing() { film::size(app, px).0 } else { px };
    match film::switch(app, w).filter(|_| !spot::little(name)) {
        Some(s) => {
            let pic = container(pic).padding(pad(LID, 0.0, 0.0, 0.0));
            stack![pic, container(s).center_x(Fill)].into()
        }
        None => pic.into(),
    }
}
const LID: f32 = 15.0;
/// How large the picture may be so that it fits into this room with its frame.
fn inside(w: f32, h: f32, app: &App) -> f32 {
    let film = if app.film.showing() { film::size(app, 1.0) } else { (1.0, 1.0) };
    ((w / film.0).min(h / film.1) / 1.1).floor().max(60.0)
}
fn art<'a>(app: &App, it: &Value, d: f32) -> El<'a> {
    let px = (d / 1.1).floor();
    let cut = frame_of(px).1;
    framed(&app.look, cover(app, it, px, steps(cut)), px).into()
}

/// Two thin lines, as over the door of the house.
fn double<'a>(c: Color) -> El<'a> {
    column![hline(c), space().height(3), hline(c)].width(Fill).into()
}
/// The key under a row, in the middle like everything on the programme.
fn plaque<'a>(app: &App, about: About, way: &Option<Message>) -> Option<El<'a>> {
    let key = further(&app.look, about, way.clone()?);
    Some(container(key).center_x(Fill).into())
}
fn title<'a>(app: &App, s: &str, w: f32) -> El<'a> {
    let l = &app.look;
    let n = s.chars().count().max(1) as f32;
    let size = (w / (n * 0.6 + 5.0)).clamp(21.0, 43.0);
    let r = size * 0.27;
    let words = label(s).font(MARQUEE).size(size).color(l.accent);
    row![double(l.accent), gem(r, l.accent), words, gem(r, l.accent), double(l.accent)]
        .spacing(size * 0.5)
        .align_y(Center)
        .into()
}
/// A line with three diamonds that is drawn from its middle.
fn flourish_line<'a>(app: &App, w: f32, key: u64) -> El<'a> {
    let s = scene(Pic::Ornament, &[0.0, 1.0], &[app.look.accent]).size(w, 28.0);
    stroke(Pic::Ornament, 0, s).key(key).time(0.05, 0.7).into()
}
fn dots<'a>(app: &App) -> El<'a> {
    let c = alpha(app.look.accent, 0.62);
    scene(Pic::Ornament, &[1.0, 1.0, 1.0], &[c]).size(Fill, 6.0).into()
}

pub fn nav(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let small = w < 940.0;
    let words = if small { 17.0 } else { 20.0 };
    let gap = if w < 600.0 { 14.0 } else { (w * 0.03).clamp(20.0, 50.0) };
    let one = |i: usize| -> El<'_> {
        let (name, _, page) = PAGES[i];
        let on = here(app, page);
        let ink = if on { l.accent } else { l.p.ink };
        let word = link(label(name).size(words), ink, l.accent, go(app, page));
        // The diamond slides to the page that is open.
        let round = iced::Border { radius: (-4.5).into(), ..Default::default() };
        let mark: El = if on {
            container(mark_of("nav", l.accent, round)).width(9).height(9).into()
        } else {
            space().width(9).height(9).into()
        };
        column![space().height(14), word, mark].spacing(5).align_x(Center).into()
    };
    let left = row![one(0), one(1)].spacing(gap).align_y(Center);
    let right = row![one(2), one(3)].spacing(gap).align_y(Center);
    let right = row![right, space::horizontal(), corner(app, l.p.ink, l.accent)].align_y(Center);
    let mut r = row![container(left).width(Fill)].align_y(Center).spacing(gap);
    if !tight(app) {
        let size = if small { 28.0 } else { 38.0 };
        let brand = link(
            label("Duskytunes").font(MARQUEE).size(size),
            l.accent,
            mix(l.accent, l.p.ink, 0.4),
            go(app, Page::Home),
        );
        r = r.push(brand);
    }
    let r = container(r.push(container(right).width(Fill))).padding([0.0, edge]);
    let r = r.height(Fill).align_y(Center).width(Fill);
    container(column![r, double(l.accent)]).height(top()).style(bg(l.p.paper)).into()
}

pub fn bar(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = (app.size.width, side(app.size.width));
    let t = small(app);
    let ground = velvet(l);
    let words = column![
        label(t.title)
            .font(MARQUEE)
            .size(if w < 1500.0 { 20.0 } else { 23.0 })
            .color(l.p.ink)
            .fill(),
        label(t.by).size(18.0).color(mix(l.p.ink, ground, 0.28)).fill()
    ]
    .spacing(3);
    let pic = framed_now(app, spot::BAR, &t.art, 66.0);
    let song = row![pic, rolled(app, words)].spacing(18).align_y(Center);
    let open = if app.stage { Message::Stage(false) } else { Message::Poster };
    let mut r = row![
        container(to_stage(song, open)).width(Length::FillPortion(if w < 1500.0 { 3 } else { 4 })),
        back_key(app, 22.0, l.p.ink, l.accent),
        play_key(app, t.icon, 66.0, toggle_play()),
        sign("next", 22.0, l.p.ink, l.accent, call("next_track")),
    ]
    .spacing(12)
    .align_y(Center);
    // The title comes first when there is little room.
    let line = if w < 1500.0 { 3 } else { 6 };
    if w >= 860.0 {
        let clock = |s: f64| label(time(s)).size(19.0).color(l.p.ink);
        r = r
            .push((w >= 1100.0).then(|| clock(app.pb.shown_position())))
            .push(container(track(app, 40.0, ground)).width(Length::FillPortion(line)))
            .push((w >= 1100.0).then(|| clock(app.pb.duration)));
    }
    let r = container(r.push(extras(app, w))).padding([0.0, edge]).height(Fill).align_y(Center);
    let all = column![double(l.accent), r.width(Fill)].height(foot());
    floor(app, ground, 0.0, all)
}

/// The song before or after this one, at the side of the stage.
fn beside_it<'a>(app: &'a App, name: &'static str, i: Option<usize>, (w, h): (f32, f32)) -> El<'a> {
    let l = &app.look;
    let Some((i, song)) = i.and_then(|i| Some((i, app.pb.queue_items.get(i)?))) else {
        return space().width(w).into();
    };
    let t = Track(song);
    // What is left beside its words.
    let px = (w * 0.56).min((h - 106.0) / 1.1).min(140.0).round();
    if px < 54.0 {
        return space().width(w).into();
    }
    let cut = frame_of(px).1;
    let pic = framed(l, artwork(app, &t.thumbnail(), px, steps(cut), "music"), px);
    let words = column![
        label(plain(&t.title())).font(MARQUEE).size(23.0).color(l.p.ink).fill().center(),
        label(t.artists()).size(18.0).color(mix(l.p.ink, velvet(l), 0.28)).fill().center()
    ];
    let name = label(name).size(19.0).color(l.accent);
    let all = column![name, pic, words.spacing(3)].spacing(14).width(w).align_x(Center);
    let all = mouse_area(reachable(app, song, all))
        .on_press(Message::Call("play_index", json!({ "index": i })))
        .interaction(iced::mouse::Interaction::Pointer);
    let key = t.id();
    arrive(key, (0.0, 18.0), None, reveal(all, space()).lift(4.0)).into()
}
fn around(app: &App) -> (Option<usize>, Option<usize>) {
    if app.pb.now.is_none() {
        return (None, None);
    }
    (app.pb.current_index.checked_sub(1), coming(app, 1).first().map(|c| c.0))
}

/// The stage: arches of light, the cover in its frame, and the title below. `keys` stand under it.
fn stage<'a>(app: &'a App, (full, room): (f32, f32), t: Top, keys: El<'a>, below: f32) -> El<'a> {
    let l = &app.look;
    let edge = side(full);
    let w = full - 2.0 * edge;
    let slim = full < 780.0;
    let up = (room * 0.105).clamp(20.0, 116.0);
    let size = (w * 0.072).min(room * 0.125).clamp(32.0, 106.0);
    // A long title may take a second line. The cover makes room for it.
    let chars = t.title.chars().count() as f32;
    let lines = if chars * size * 0.6 > w && room > 520.0 { 2.0 } else { 1.0 };
    let by = (size * 0.27).clamp(19.0, 27.0);
    let words_h = lines * size * 1.08 + by * 1.3 + 34.0;
    let sides = w >= 900.0 && !app.film.showing();
    let most = if sides { w * 0.42 } else { w * if slim { 0.86 } else { 0.7 } };
    let px = inside(most, (room - up - words_h - below - 18.0).clamp(130.0, 520.0), app);
    let frame = frame_of(px).0;
    let tall = if app.film.showing() { film::size(app, px).1 } else { px } + 2.0 * frame;
    let msg = if app.stage { Message::Stage(true) } else { Message::Poster };
    let pic = to_stage(framed_now(app, spot::FRONT, &t.art, px), msg);
    // The arches stand on the lower edge of the cover, and end below the top bar.
    let from = up + tall - frame;
    let arch = (tall * 1.12).min(full * 0.47).min(from - 34.0);
    let lid = if app.film.there() && px >= 150.0 { LID } else { 0.0 };
    let light =
        fan(app, (full / 2.0, from), full * 0.62, (0.62, arch), app.hero_live()).size(Fill, room);
    let middle = container(pic).height(tall + lid).center_x(Fill);
    let row_: El = if sides {
        let (before, next) = around(app);
        let part = ((w - px * 1.1) / 2.0 - arch + px * 0.55).clamp(150.0, 240.0);
        let one =
            |name, i, right| {
                container(beside_it(app, name, i, (part, tall + lid)))
                    .width(Fill)
                    .align_x(if right { iced::Right } else { iced::Left })
            };
        let pic = container(middle).width(px * 1.1 + 4.0);
        row![one("Before", before, false), pic, one("Next", next, true)]
            .align_y(iced::Bottom)
            .height(tall + lid)
            .into()
    } else {
        middle.into()
    };
    let words = column![
        big_middle(t.title, size, MARQUEE, 1.06, l.p.ink, lines),
        label(t.by).size(by).color(l.p.ink).fill().center(),
    ]
    .spacing(8);
    let all = column![space().height(up - lid), row_, space().height(20), rolled(app, words)]
        .push(space().height(Fill))
        .push(keys)
        .align_x(Center);
    let all = container(all).padding([0.0, edge]).width(Fill).height(room);
    stack![light, all].width(Fill).height(room).into()
}

fn hero(app: &App, full: f32) -> El<'_> {
    let l = &app.look;
    let t = top_song(app);
    let plays = app.pb.now.is_some();
    let room = (app.size.height - top() - if plays { foot() } else { 0.0 }).clamp(420.0, 1100.0);
    let d = (room * 0.11).clamp(66.0, 100.0);
    let ink = (l.p.ink, l.accent, l.accent);
    let mut keys = row![].spacing(if full < 520.0 { 10 } else { 30 }).align_y(Center);
    let play = play_key(app, t.icon, d, t.play.clone());
    if plays {
        let on = if app.pb.shuffle { l.accent } else { l.p.ink };
        keys = keys
            .push(like(app, 26.0, ink))
            .push(sign("previous", 28.0, l.p.ink, l.accent, call("prev_track")))
            .push(play)
            .push(sign("next", 28.0, l.p.ink, l.accent, call("next_track")))
            .push(sign("shuffle", 26.0, on, l.accent, call("toggle_shuffle")));
    } else {
        keys = keys.push(play);
    }
    let own = chosen(app, 70.0);
    let below = d + 34.0 + if own.is_some() { 84.0 } else { 0.0 };
    let keys = column![].push(own).push(keys).push(space().height(20));
    stage(app, (full, room), t, keys.spacing(14).align_x(Center).into(), below)
}

fn recent<'a>(app: &'a App, d: &Day, w: f32) -> El<'a> {
    let (n, cell) = columns(w, 158.0, 26.0, d.recent.len().min(6));
    let ring = cell.min(230.0);
    let cards = d.recent.iter().take(n).map(|it| {
        let l = &app.look;
        let words = column![
            label(text(it, "title")).size(20.0).color(l.p.ink).fill().center(),
            label(text(it, "subtitle")).size(18.0).color(quiet(app)).fill().center()
        ];
        let card = column![art(app, it, ring), words.spacing(4)].spacing(16);
        tap(app, it, card.width(cell).align_x(Center))
    });
    table(cards.collect(), n, cell, 26.0, 30.0)
}

/// The front of a programme. The same name always has the same one.
fn front(app: &App, n: usize, w: f32, h: f32, cut: f32) -> Scene {
    let l = &app.look;
    let c = face::chord(&l.t, l.accent);
    let deep = |c: Color| {
        if l.paper_dark() {
            mix(l.p.paper, c, 0.42)
        } else {
            mix(c, Color::BLACK, 0.22)
        }
    };
    const RAYS: [f32; 6] = [13.0, 24.0, 18.0, 18.0, 30.0, 15.0];
    let line = if l.paper_dark() { l.accent } else { gold(l)[0] };
    let inks = [deep(c[1 + n % 3]), alpha(line, 0.6), line];
    scene(Pic::Door, &[(n % 6) as f32, RAYS[n % 6]], &inks).size(w, h).round(-cut)
}
fn doors<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let gap = 22.0;
    let (n, cell) = columns(w, 172.0, gap, 6);
    let some = if n >= 4 { n } else { (n * 2).max(2) };
    let cards = all.iter().take(some.min(12)).enumerate().map(|(i, m)| {
        let (pad, cut) = (11.0, (cell * 0.065).round());
        let door = front(app, i, cell - 2.0 * pad, (cell * 1.72).round() - 2.0 * pad, cut);
        let door = gilt(l, container(door).padding(pad), (cut, 2.6, pad - 2.0));
        let words = column![
            label(text(m, "title")).font(MARQUEE).size(23.0).color(l.p.ink).fill().center(),
            label(text(m, "subtitle")).size(18.0).color(quiet(app)).fill().center()
        ];
        tap(app, m, column![door, words.spacing(4)].spacing(16).width(cell))
    });
    table(cards.collect(), n, cell, gap, 34.0)
}

/// Pictures with eight sides, like the photographs in the foyer.
fn stars<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let (n, cell) = columns(w, 138.0, 26.0, all.len().min(8));
    let d = cell.min(170.0).round();
    let cards = all.iter().take(n).map(|a| {
        let px = (d * 0.86).round();
        let pic = container(cover(app, a, px, px / 2.0)).center(d);
        let pic = gilt(l, pic, (0.0, 2.6, d * 0.07 - 2.0)).eight();
        let name = label(text(a, "title")).size(20.0).color(l.p.ink).fill().center();
        tap(app, a, column![pic, name].spacing(14).width(cell).align_x(Center))
    });
    table(cards.collect(), n, cell, 26.0, 20.0)
}

/// A line of a programme: the name, dots, and whom it is by.
fn entry<'a>(app: &App, it: &Value, w: f32) -> El<'a> {
    let l = &app.look;
    let half = (w * 0.5).max(120.0);
    let name = container(label(text(it, "title")).size(21.0).color(l.p.ink)).max_width(half);
    let by = label(text(it, "subtitle")).size(19.0).color(quiet(app));
    let by = container(by).max_width(w * 0.36);
    let r = row![name, dots(app), by].spacing(14).align_y(Center);
    container(r).height(52).align_y(Center).into()
}

fn moods<'a>(app: &'a App, d: &Day, w: f32) -> El<'a> {
    let l = &app.look;
    let chosen = d.moods.iter().position(|m| m.1 == d.mood);
    if w < 480.0 {
        let all = (0..d.moods.len()).map(|i| {
            let c = if chosen == Some(i) { l.accent } else { l.p.ink };
            let r = row![gem(6.0, l.accent), label(&d.moods[i].0).size(20.0).color(c)];
            mouse_area(container(r.spacing(8).align_y(Center)).padding([8, 11]))
                .on_press(mood_msg(d, i))
                .interaction(iced::mouse::Interaction::Pointer)
                .into()
        });
        return row(all.collect::<Vec<_>>()).wrap().into();
    }
    let n = d.moods.len().min(13);
    let mut all: Vec<usize> = (0..n).collect();
    if let Some(c) = chosen.filter(|c| *c >= n) {
        all[n - 1] = c;
    }
    let [light, plain, dark] = gold(l);
    let loud = if l.paper_dark() { light } else { plain };
    let gauge = Gauge {
        names: all.iter().map(|i| d.moods[*i].0.clone()).collect(),
        taps: all.iter().map(|i| mood_msg(d, *i)).collect(),
        chosen: chosen.and_then(|c| all.iter().position(|i| *i == c)),
        width: w.min(680.0),
        size: (w / 33.0).clamp(15.5, 19.0),
        font: DECO_BOLD,
        inks: [loud, plain, dark, l.p.ink, l.p.paper],
    };
    container(gauge).center_x(Fill).into()
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let part = |name: &str, about: About, way: &Option<Message>, body: El<'a>| -> El<'a> {
        container(column![title(app, name, w), body].push(plaque(app, about, way)).spacing(36))
            .padding([0.0, edge])
            .into()
    };
    let mut all = column![].spacing(88).width(Fill);
    if !d.mood.is_empty() {
        let all = all.push(container(moods(app, d, w)).padding([0.0, edge]));
        let more = d.has_more(app).then(|| container(d.more(app)).padding([0.0, edge]));
        return container(all.push(more).spacing(44)).padding(pad(34.0, 0.0, 0.0, 0.0)).into();
    }
    if !d.recent.is_empty() {
        all = all.push(part("Recently played", About::Things, &d.ways.recent, recent(app, d, w)));
    }
    if !d.mixes.1.is_empty() {
        let own = d.mixes.0 == "Your playlists";
        let name = if own { "Your playlists" } else { "Programmes for tonight" };
        all = all.push(part(name, About::Lists, &d.ways.mixes, doors(app, &d.mixes.1, w)));
    }
    if !d.artists.is_empty() {
        all = all.push(part("Starring", About::People, &d.ways.artists, stars(app, &d.artists, w)));
    }
    let songs = (d.songs.1.len() >= 3).then(|| {
        let n = d.songs.1.len().min(if w >= 1060.0 { 8 } else { 6 });
        let (cols, cell) = columns(w, 470.0, 70.0, 2);
        let rows = (0..n).map(|i| {
            let row = wave(entry(app, &d.songs.1[i], cell));
            tap_song(app, &d.songs, i, row)
        });
        part(&d.songs.0, About::Things, &d.ways.songs, table(rows.collect(), cols, cell, 70.0, 0.0))
    });
    all = all.push(songs);
    let two = w >= 1060.0 && d.fresh.1.len() >= 2 && !d.moods.is_empty();
    let half = if two { ((w - 80.0) * 0.52).round() } else { w };
    let rest = if two { w - 80.0 - half } else { w };
    let fresh = (d.fresh.1.len() >= 2).then(|| {
        let rows = d.fresh.1.iter().take(6).map(|it| {
            let r = hovered_row(&app.look, wave(entry(app, it, half)));
            mouse_area(r)
                .on_press(Message::OpenCard(it.clone()))
                .on_right_press(Message::OpenMenu(MenuFor::Card(it.clone())))
                .interaction(iced::mouse::Interaction::Pointer)
                .into()
        });
        column![title(app, &d.fresh.0, half), column(rows)]
            .push(plaque(app, About::Things, &d.ways.fresh))
            .spacing(28)
    });
    let dial = (!d.moods.is_empty())
        .then(|| column![title(app, "By mood", rest), moods(app, d, rest)].spacing(28));
    if two {
        let r = row![container(fresh).width(half), container(dial).width(rest)].spacing(80);
        all = all.push(container(r).padding([0.0, edge]));
    } else {
        all = all.push(fresh.map(|f| container(f).padding([0.0, edge])));
        all = all.push(dial.map(|m| container(m).padding([0.0, edge])));
    }
    if d.has_more(app) {
        all = all.push(container(d.more(app)).padding([0.0, edge]));
    }
    column![hero(app, full), space().height(64), all].into()
}

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let left_w = (full * 0.235).clamp(250.0, 380.0).round();
    // The button below must be there without scrolling.
    let room = app.size.height - top() - if app.pb.now.is_some() { foot() } else { 0.0 };
    let h = (left_w * 1.36).min(room - 214.0).max(270.0).round();
    let pad_ = 12.0;
    let (w, inner) = (left_w - 2.0 * pad_, h - 2.0 * pad_);
    let size = (w / (list.title.chars().count() as f32 * 0.62)).clamp(24.0, 46.0);
    let lines = if list.title.chars().count() as f32 * size * 0.6 > w * 0.86 { 2.0 } else { 1.0 };
    let words_h = lines * size * 1.1 + 62.0;
    let px = ((inner - words_h - 56.0) / 1.1).min(w * 0.7).max(80.0).floor();
    let cut = 20.0;
    let light = fan(app, (w / 2.0, 34.0 + px), inner, (1.0, 0.0), app.playing());
    let pic = framed(l, artwork(app, list.art, px, steps(frame_of(px).1), "playlist"), px);
    let words = column![
        big_middle(list.title, size, MARQUEE, 1.08, l.p.ink, lines),
        label(list.meta.clone()).size(19.0).color(l.p.ink).fill().center()
    ]
    .spacing(8);
    let front = column![pic, container(words).center_y(Fill)].spacing(6).align_x(Center);
    let front = container(front).padding(pad(30.0, 16.0, 10.0, 16.0)).width(w).height(inner);
    let card = stack![light.round(-cut).size(w, inner), front];
    let card = gilt(l, container(card).padding(pad_), (cut, 4.0, pad_ - 2.0));
    let mix = Message::PlayFrom(None, Some(true));
    let keys = row![
        container(sign("shuffle", 21.0, l.p.ink, l.accent, mix)).width(Fill).align_x(iced::Right),
        play_key(app, "play", 80.0, Message::PlayFrom(None, Some(false))),
        container(list.more(app)).width(Fill),
    ]
    .spacing(12)
    .align_y(Center);
    let left = column![card, keys, super::super::media::filter(app, "Find in it")]
        .spacing(20)
        .align_x(Center)
        .width(left_w);
    let w = full - 2.0 * edge - left_w - 90.0;
    let right = list.rows(app, 54.0, |i| {
        let t = list.song(i);
        let on = list.plays(app, i);
        let (ink, dim) = if on { (l.accent, l.accent) } else { (l.p.ink, quiet(app)) };
        let lead: El = if on {
            sounding(app, 26.0, l.accent)
        } else {
            label((i + 1).to_string()).size(20.0).color(dim).into()
        };
        let mut name = label(t.title()).size(21.0).color(ink);
        if on {
            name = name.font(DECO_BOLD);
        }
        let name = container(name).max_width(if w >= 560.0 { w * 0.46 } else { w * 0.6 });
        let mut r = row![container(lead).center_x(40), name, dots(app)].spacing(14);
        if w >= 560.0 {
            let by = label(t.artists()).size(20.0).color(dim);
            r = r.push(container(by).max_width(w * 0.26));
        }
        let r = r
            .push(row_heart(app, &t, (l.p.ink, l.accent)))
            .push(label(t.duration()).size(20.0).color(dim).width(56).align_right())
            .align_y(Center);
        list.press(app, i, hovered_row(l, container(r).height(54).align_y(Center)))
    });
    beside(app, &list, left_w, 90.0, 40.0, left.into(), right)
}

pub fn search(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let size = (w * 0.066).clamp(36.0, 88.0);
    let under_it = row![gem(9.0, l.accent), double(l.accent), gem(9.0, l.accent)];
    let head = column![ask(app, size, MARQUEE, "What is on tonight?"), under_it.align_y(Center)];
    let head = container(head.spacing(2)).padding(pad(18.0, edge, 0.0, edge));
    let body: El = match found(app) {
        Err(e) => container(e).padding(pad(24.0, edge, 0.0, edge)).height(Fill).into(),
        Ok(f) => {
            let mut r = row![].spacing(70);
            if let Some(t) = f.top.as_ref().filter(|_| w >= 780.0) {
                r = r.push(best(app, t, (w * 0.24).clamp(210.0, 340.0).round()));
            }
            let songs = f.songs.iter().take(8).map(|s| {
                let t = Track(s);
                let name = container(label(t.title()).size(21.0).color(l.p.ink));
                let mut r = row![
                    artwork(app, &t.thumbnail(), 42.0, 0.0, "music"),
                    name.max_width(w * if w >= 620.0 { 0.32 } else { 0.5 }),
                    dots(app)
                ]
                .spacing(14)
                .align_y(Center);
                if w >= 620.0 {
                    let by = label(t.artists()).size(19.0).color(quiet(app));
                    r = r.push(container(by).max_width(w * 0.18));
                }
                let r = r
                    .push(row_heart(app, &t, (l.p.ink, l.accent)))
                    .push(label(t.duration()).size(19.0).color(quiet(app)).width(52).align_right());
                song_press(app, s, container(r).height(56).align_y(Center))
            });
            r = r.push(container(column(songs).push(more_songs(app, &f))).width(Fill));
            let mut all = column![r].spacing(60);
            for (name, some, key) in
                [("Albums", &f.albums, "albums"), ("Playlists", &f.playlists, "playlists")]
            {
                if !some.is_empty() {
                    let cards = super::super::home::cards(app, some, 180.0, 24.0);
                    all = all.push(
                        column![title(app, name, w), cards]
                            .push(plaque(app, About::Things, &found_all(some, key)))
                            .spacing(30),
                    );
                }
            }
            scrolled(app, all.push(space().height(under(app))).padding(pad(26.0, edge, 0.0, edge)))
        }
    };
    column![head, answer(app, (edge, edge), body)].into()
}

/// The best answer has the lead: its picture on rays of its own.
fn best<'a>(app: &'a App, t: &Value, d: f32) -> El<'a> {
    let l = &app.look;
    let (h, pad_, cut) = ((d * 1.26).round(), 11.0, 18.0);
    let (w, inner) = (d - 2.0 * pad_, h - 2.0 * pad_);
    let px = (d * 0.56).round();
    let pic: El = if text(t, "kind") == "artist" {
        let ring = px * 1.14;
        let pic = container(cover(app, t, px, px / 2.0)).center(ring);
        gilt(l, pic, (0.0, 2.6, ring * 0.05)).eight().into()
    } else {
        art(app, t, px * 1.12)
    };
    let words = column![
        label(text(t, "title")).font(MARQUEE).size(28.0).color(l.p.ink).fill().center(),
        label(text(t, "subtitle")).size(18.0).color(l.p.ink).fill().center()
    ];
    let light = fan(app, (w / 2.0, 26.0 + px), inner, (1.0, 0.0), false);
    let front = column![pic, container(words.spacing(5)).center_y(Fill)].align_x(Center);
    let front = container(front).padding(pad(26.0, 14.0, 8.0, 14.0)).width(w).height(inner);
    let card = stack![light.round(-cut).size(w, inner), front];
    tap(app, t, gilt(l, container(card).padding(pad_), (cut, 3.4, pad_ - 2.0)))
}

pub fn lyrics(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let area = app.size.height - foot() - top();
    // The rays stand lower here, so the words have a calm ground.
    let light = fan(app, (w / 2.0, area), area * 0.92, (1.0, 0.0), app.hero_live());
    let shade = container(space()).width(Fill).height(Fill).style({
        let paper = l.p.paper;
        move |_| {
            let g = iced::gradient::Linear::new(iced::Radians(std::f32::consts::PI))
                .add_stop(0.0, alpha(paper, 0.9))
                .add_stop(0.6, alpha(paper, 0.5))
                .add_stop(1.0, alpha(paper, 0.16));
            fill_style(g, iced::Border::default())
        }
    });
    if !sings(app) {
        let words = container(verses(app)).padding([0.0, edge]).height(Fill);
        return stack![light, shade, words].into();
    }
    let across = w - 2.0 * edge;
    let size = (across * 0.07).min(area * 0.14).clamp(30.0, 100.0);
    let less = (size * 0.34).clamp(19.0, 34.0);
    let near = |step: i32| {
        let a = match step {
            -2 => 0.42,
            -1 => 0.62,
            1 => 0.86,
            _ => 0.62,
        };
        let c = alpha(l.p.ink, a);
        sung(app, step, less, theme::ui(), (c, c)).leading(1.24).within(less * 2.6).centred()
    };
    let [light_gold, plain, _] = gold(l);
    let gleam = if l.paper_dark() { mix(light_gold, Color::WHITE, 0.5) } else { l.p.ink };
    let now = sung(app, 0, size, MARQUEE, (plain, mix(l.p.ink_dim, l.p.paper, 0.32)))
        .leading(1.12)
        .voice(Voice::Gild(gleam))
        .within(area * 0.38)
        .centred();
    let short = area < 520.0;
    let gap = less * 0.6;
    let before = column![].push((!short).then(|| near(-2))).push(near(-1)).spacing(gap);
    let after = column![near(1)].push((!short).then(|| near(2))).spacing(gap);
    let line = app.lyrics.song.singing(app.lyric_pos_ms()).unwrap_or(0) as u64;
    let long = across.min(900.0);
    let all =
        column![before, flourish_line(app, long, line), now, flourish_line(app, long, line), after];
    let all = all.spacing(size * 0.27).align_x(Center);
    let all = container(all).padding([0.0, edge]).center(Fill).clip(true);
    let tools = container(lyric_tools(app, l.p.ink, l.accent))
        .width(Fill)
        .height(Fill)
        .align_x(iced::Right)
        .align_y(iced::Bottom);
    stack![light, shade, all, tools.padding(pad(0.0, edge, 14.0, 0.0))].into()
}

pub fn player(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let room = app.size.height - top();
    let t = top_song(app);
    let slim = w < 760.0;
    let d = if room < 560.0 { 66.0 } else { 92.0 };
    let sign_ = |n, size: f32, msg| sign(n, size, l.p.ink, l.accent, msg);
    let play = play_key(app, t.icon, d, toggle_play());
    let clock = |s: f64| label(time(s)).size(21.0).color(l.p.ink);
    let track =
        row![clock(app.pb.shown_position()), track(app, 48.0, l.p.paper), clock(app.pb.duration)];
    let track = track.spacing(16).align_y(Center);
    let more = [
        like(app, 25.0, (l.p.ink, l.accent, l.accent)),
        sign_("mic", 23.0, Message::Stage(true)),
        sign_("chevron-down", 25.0, Message::Stage(false)),
    ];
    let main = row![
        sign_("previous", 27.0, call("prev_track")),
        play,
        sign_("next", 27.0, call("next_track"))
    ]
    .spacing(if slim { 8 } else { 18 })
    .align_y(Center);
    let more = more.into_iter().fold(row![], |r, x| r.push(x)).align_y(Center).spacing(4);
    let (keys, below): (El, f32) = if slim {
        let r = row![main, space().width(10), more].align_y(Center);
        (column![track, r, space().height(16)].spacing(6).align_x(Center).into(), d + 78.0)
    } else {
        let r = row![main, track, more].spacing(28).align_y(Center);
        (column![r, space().height((room * 0.04).min(38.0))].into(), d + 44.0)
    };
    stage(app, (full, room), t, keys, below)
}

pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let l = &app.look;
    let t = small(app);
    // Everything gets a little smaller when it is low.
    let low = s.height < 350.0;
    let less = if low { 48.0 } else { 0.0 };
    let px = inside(s.width - 56.0, (s.height - 268.0 - LID + less).max(80.0), app).min(330.0);
    let pic = grip(framed_now(app, spot::MINI, &t.art, px));
    let words = column![
        label(t.title)
            .font(MARQUEE)
            .size(if low { 23.0 } else { 29.0 })
            .color(l.p.ink)
            .fill()
            .center(),
        label(t.by).size(if low { 17.0 } else { 19.0 }).color(l.p.ink).fill().center()
    ]
    .spacing(if low { 1 } else { 4 });
    let keys = row![
        sign("previous", 23.0, l.p.ink, l.accent, call("prev_track")),
        play_key(app, t.icon, if low { 50.0 } else { 66.0 }, toggle_play()),
        sign("next", 23.0, l.p.ink, l.accent, call("next_track"))
    ]
    .spacing(18)
    .align_y(Center);
    let body = column![
        pic,
        grip(container(words).padding([0, 20])),
        container(track(app, if low { 22.0 } else { 30.0 }, velvet(l))).padding([0, 22]),
        keys,
        tools
    ]
    .spacing(if low { 4 } else { 8 })
    .align_x(Center);
    let open = container(enlarge(l.p.ink, l.accent)).width(Fill).align_x(iced::Right).padding(4);
    stack![container(body).center(Fill), open].into()
}
