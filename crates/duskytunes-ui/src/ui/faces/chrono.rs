//! Chrono: a fine watch. Its large hand is the song, the small dials are the volume and the queue.
//! Playlists are watches on their straps, artists are pocket watches, and every song in a list has a
//! little stop watch that says how long it is.

use super::*;
use crate::face::DIAL;
use crate::widgets::watch::{self, Watch};
use crate::widgets::wave::wave;
use iced::widget::column;

fn quiet(app: &App) -> Color {
    app.look.p.ink_dim
}
fn wide(app: &App) -> (f32, f32) {
    let w = super::super::home::full_width(app);
    (w, side(w))
}

/// Polished steel, dark and bright, with a breath of the accent on it.
pub fn steel(l: &Look) -> [Color; 2] {
    ["#6c737b", "#f2f5f8"].map(|c| mix(theme::hex(c), l.accent, 0.09))
}
/// The dial in its shade and in its light, and what is printed on it.
fn dial(l: &Look) -> [Color; 3] {
    let p = &l.p;
    if l.paper_dark() {
        let shade = mix(p.ink, p.paper, 0.17);
        [shade, mix(p.ink, Color::WHITE, 0.45), mix(p.paper, Color::BLACK, 0.25)]
    } else {
        [mix(p.paper_lift, p.ink, 0.12), mix(p.paper_lift, Color::WHITE, 0.7), p.ink]
    }
}
/// The ring around a dial, which is dark in every light.
pub fn enamel(l: &Look) -> Color {
    if l.paper_dark() {
        mix(l.p.paper, Color::BLACK, 0.34)
    } else {
        mix(l.p.ink, Color::BLACK, 0.1)
    }
}
/// White on the ring.
pub fn printed(l: &Look) -> Color {
    if l.paper_dark() {
        l.p.ink
    } else {
        l.p.paper_lift
    }
}
/// The accent on the ring.
fn glow(l: &Look) -> Color {
    if l.paper_dark() {
        l.accent
    } else {
        mix(l.accent, Color::WHITE, 0.52)
    }
}
/// Steel that was heated until it turned blue. It takes the second colour of a cover.
pub fn hand(l: &Look) -> Color {
    let c = if l.paper_dark() { face::chord(&l.t, l.accent)[1] } else { l.accent };
    theme::deep(c, 6.4)
}
/// The hand where the ground is the page.
fn pointer(l: &Look) -> Color {
    if l.paper_dark() {
        l.p.ink
    } else {
        hand(l)
    }
}
/// The timeline of this interface: when it is played, its marks, the hand.
pub fn scale_inks(l: &Look) -> [Color; 3] {
    [l.accent, alpha(l.p.ink, 0.5), pointer(l)]
}
fn scale(app: &App, h: f32) -> El<'_> {
    seek(app, Rail::Scale, h, scale_inks(&app.look))
}
/// Marks along the upper edge of what floats or lies on a page.
pub fn minutes<'a>(l: &Look, h: f32) -> El<'a> {
    let none = Color::TRANSPARENT;
    let marks = scene(
        Pic::Scale,
        &[-1.0, 0.0, 0.0, -1.0, h - 1.0, h * 0.62],
        &[alpha(l.p.ink, 0.44), none, none],
    );
    container(marks.size(Fill, h)).padding([0, 9]).into()
}
/// On pages that all interfaces share.
pub fn line(app: &App, h: f32) -> El<'_> {
    scale(app, h.min(46.0))
}

/// Soft light on the table the watch lies on.
pub fn desk(app: &App, carved: bool) -> El<'_> {
    let l = &app.look;
    let (w, h) = (app.size.width, app.size.height);
    let light = if l.paper_dark() {
        mix(l.p.paper, l.p.ink, 0.115)
    } else {
        mix(l.p.paper, Color::WHITE, 0.6)
    };
    let far = if l.paper_dark() { mix(l.p.paper, Color::BLACK, 0.12) } else { l.p.paper };
    let mid = if app.stage && app.poster { 0.5 } else { 0.7 };
    let p = [w * mid, h * 0.47, if carved { 0.1 } else { 0.0 }, 0.0, w.max(h) * 0.72];
    scene(Pic::Rosette, &p, &[far, light, l.p.ink]).into()
}

/// The cover of the song that plays, or its film, as round as the watch needs it.
fn under_glass<'a>(app: &App, name: &'static str, art: &str, px: f32) -> El<'a> {
    if app.film.showing() && !spot::little(name) {
        return film::cut_screen(app, name, art, (px, px), (px / 2.0).into());
    }
    bare_cover(app, name, art, px, px / 2.0)
}
/// The watch of the song that plays.
pub fn watch<'a>(app: &'a App, name: &'static str, size: f32, live: bool) -> El<'a> {
    let (l, pb) = (&app.look, &app.pb);
    let t = top_song(app);
    let px = watch::seat(size);
    let cover = under_glass(app, name, &t.art, px);
    let plays = pb.now.is_some();
    let msg = match () {
        _ if !plays => t.play.clone(),
        _ if app.stage => Message::Stage(!app.poster),
        _ => Message::Poster,
    };
    let cover = match name {
        _ if app.theatre || app.focus => cover,
        spot::MINI => grip(cover),
        _ => to_stage(cover, msg),
    };
    let [shade, light, print] = dial(l);
    let known = plays && pb.duration > 0.0;
    let n = pb.queue_items.len();
    Watch {
        size,
        cover,
        max: if known { pb.duration } else { 0.0 },
        value: if known { pb.shown_position() } else { 0.0 },
        run: if app.playing() && known { pb.speed() } else { 0.0 },
        volume: pb.volume,
        queue: if n > 1 { (pb.current_index as f32 + 1.0) / n as f32 } else { 0.0 },
        live,
        inks: watch::Inks {
            metal: steel(l),
            dial: [shade, light],
            print,
            ring: enamel(l),
            marks: alpha(printed(l), 0.8),
            lit: glow(l),
            hand: hand(l),
        },
        font: DIAL,
    }
    .into()
}

/// The colour of a small dial. The same name always has the same one.
fn lacquer(l: &Look, n: usize) -> Color {
    let c = face::chord(&l.t, l.accent)[n % 6];
    mix(theme::deep(c, 5.6), enamel(l), 0.36)
}
/// How wide the ring of a small watch is.
fn rim(d: f32) -> f32 {
    (d * 0.115).clamp(6.0, 26.0).round()
}
/// A small watch around a picture. `at`: how much of its ring is lit, below 0 for none.
pub fn little<'a>(l: &Look, pic: El<'a>, d: f32, n: usize, at: f32) -> El<'a> {
    let [dark, bright] = steel(l);
    let marks = alpha(printed(l), 0.86);
    let ring =
        scene(Pic::Bezel, &[rim(d), at, 0.5, 0.0], &[dark, bright, lacquer(l, n), marks, glow(l)]);
    stack![ring, iced::widget::center(pic)].width(d).height(d).into()
}
fn cased<'a>(app: &App, it: &Value, d: f32, n: usize) -> El<'a> {
    let px = d - 2.0 * rim(d);
    little(&app.look, cover(app, it, px, px / 2.0), d, n, -1.0)
}
/// The same under the pointer: all its marks light up.
fn lights<'a>(l: &Look, d: f32) -> Scene {
    let none = Color::TRANSPARENT;
    let c = glow(l);
    scene(Pic::Bezel, &[rim(d), 1.0, 1.0, 0.0], &[none, none, none, c, c]).size(d, d)
}
/// The song that plays, as small as in the bar or on top of the queue.
pub fn going<'a>(app: &App, pic: El<'a>, d: f32) -> El<'a> {
    let pb = &app.pb;
    let at = if pb.duration > 0.0 { pb.shown_position() / pb.duration } else { 0.0 };
    // As many steps as it has marks.
    let n = if d * 0.5 < 40.0 { 36.0 } else { 60.0 };
    little(&app.look, pic, d, 1, (at as f32 * n).floor() / n)
}

/// How long a song is, from "7:48".
fn seconds(s: &str) -> f32 {
    s.split(':').fold(0.0, |n, part| n * 60.0 + part.trim().parse::<f32>().unwrap_or(0.0))
}
/// A stop watch for the length of a song: once around is ten minutes. While the song plays its hand
/// goes with it.
fn stopped<'a>(app: &App, length: &str, plays: bool, h: f32) -> El<'a> {
    let l = &app.look;
    let pb = &app.pb;
    let long = (seconds(length) / 600.0).min(0.97);
    let at =
        if plays && pb.duration > 0.0 { (pb.shown_position() / pb.duration) as f32 } else { -1.0 };
    let field = if plays { Color::TRANSPARENT } else { alpha(l.accent, 0.3) };
    let line = if plays { l.accent } else { alpha(l.p.ink, 0.62) };
    let inks = [line, field, if plays { l.accent } else { l.p.ink }];
    scene(Pic::Lap, &[long, at, (h / 27.0).max(1.0)], &inks).size(h * 0.94, h).into()
}

fn title<'a>(app: &App, s: &str) -> El<'a> {
    label(s.to_string()).size(35.0).line_height(1.15).color(app.look.p.ink).fill().into()
}
/// The largest size at which this fits into `lines` lines.
fn fits(s: &str, w: f32, lines: f32, most: f32) -> f32 {
    let chars = s.chars().count().max(1) as f32;
    let word = s.split_whitespace().map(|w| w.chars().count()).max().unwrap_or(1) as f32;
    let room = if lines > 1.0 { lines * 0.84 } else { 1.0 };
    (w * room / (chars * 0.51)).min(w / (word * 0.55)).min(most)
}

pub fn nav(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let gap = if w < 600.0 { 16.0 } else { (w * 0.027).clamp(22.0, 44.0) };
    let mut r = row![].align_y(Center).spacing(gap);
    if !tight(app) {
        let brand = label("Duskytunes").size(28.0);
        r = r.push(link(brand, l.p.ink, l.accent, go(app, Page::Home)));
        r = r.push(space::horizontal());
    }
    for (name, _, page) in PAGES {
        let on = here(app, page);
        let ink = if on { l.accent } else { quiet(app) };
        let size = if w < 600.0 { 17.0 } else { 20.0 };
        let word = link(label(name).size(size), ink, l.p.ink, go(app, page));
        // An hour mark stands over the page that is open.
        let round = iced::Border { radius: 1.0.into(), ..Default::default() };
        let mark: El = if on {
            container(mark_of("nav", l.accent, round)).width(4).height(13).into()
        } else {
            space().width(4).height(13).into()
        };
        r = r.push(column![mark, word, space().height(13)].spacing(5).align_x(Center));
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
    let words = column![
        label(t.title).size(20.0).color(l.p.ink).fill(),
        label(t.by).size(16.0).color(quiet(app)).fill()
    ]
    .spacing(1);
    let d = 78.0;
    let px = d - 2.0 * rim(d);
    let pic = going(app, bare_cover(app, spot::BAR, &t.art, px, px / 2.0), d);
    let song = row![pic, rolled(app, words)].spacing(16).align_y(Center);
    let open = if app.stage { Message::Stage(false) } else { Message::Poster };
    let mut r = row![
        container(to_stage(song, open)).width(Length::FillPortion(if w < 1500.0 { 3 } else { 4 })),
        back_key(app, 21.0, l.p.ink, l.accent),
        play_key(app, t.icon, 62.0, toggle_play()),
        sign("next", 21.0, l.p.ink, l.accent, call("next_track")),
    ]
    .spacing(12)
    .align_y(Center);
    if w >= 820.0 {
        let clock = |s: f64| label(time(s)).size(17.0).color(quiet(app));
        let part = Length::FillPortion(if w < 1500.0 { 3 } else { 7 });
        r = r
            .push((w >= 1100.0).then(|| clock(app.pb.shown_position())))
            .push(container(scale(app, 46.0)).width(part))
            .push((w >= 1100.0).then(|| clock(app.pb.duration)));
    }
    let r = container(r.push(extras(app, w))).padding([0.0, edge]).height(Fill).align_y(Center);
    let ground = mix(l.p.paper, l.p.paper_lift, 0.7);
    let top = hline(alpha(steel(l)[usize::from(l.paper_dark())], 0.45));
    floor(app, ground, 0.0, column![top, r.width(Fill)].height(foot()))
}

/// Play between the keys to both sides, and how far the song is.
fn keys<'a>(app: &'a App, t: &Top, d: f32, room: f32) -> El<'a> {
    let l = &app.look;
    let play = play_key(app, t.icon, d, t.play.clone());
    if app.pb.now.is_none() {
        return play;
    }
    let key = |n: &'static str, msg| sign(n, 26.0, l.p.ink, l.accent, msg);
    let mut r = row![key("previous", call("prev_track")), play, key("next", call("next_track"))]
        .spacing(if room < 360.0 { 8 } else { 18 })
        .align_y(Center)
        .push(like(app, 24.0, (l.p.ink, l.accent, l.accent)));
    if app.pb.duration > 0.0 && room >= 430.0 {
        let now = format!("{} of {}", time(app.pb.shown_position()), time(app.pb.duration));
        r = r.push(label(now).size(21.0).color(quiet(app)));
    }
    r.into()
}

fn hero<'a>(app: &'a App, d: &Day, full: f32, edge: f32) -> (El<'a>, bool) {
    let l = &app.look;
    let t = top_song(app);
    let w = full - 2.0 * edge;
    let plays = app.pb.now.is_some();
    let room = (app.size.height - top() - if plays { foot() } else { 0.0 }).max(300.0);
    let tall = full < 860.0;
    let own = chosen(app, 64.0);
    let live = app.hero_live() && own.is_none();
    let hello = label(t.hello).size(23.0).color(l.accent);
    let switch = film::switch(app, 260.0);
    if tall {
        let size = fits(&t.title, w, 2.0, (w * 0.13).clamp(34.0, 72.0));
        let lines = if t.title.chars().count() as f32 * 0.51 * size > w { 2.0 } else { 1.0 };
        let extra =
            if switch.is_some() { 46.0 } else { 0.0 } + if own.is_some() { 78.0 } else { 0.0 };
        let left = room - 186.0 - size * 1.05 * lines - extra;
        let watch = watch(app, spot::FRONT, left.max(room * 0.42).min(w).max(200.0).round(), live);
        let by = label(t.by.clone()).size(22.0).color(quiet(app)).fill().center();
        let words = column![
            big_middle(t.title.clone(), size, DIAL, 1.05, l.p.ink, lines),
            by,
            space().height(4),
            keys(app, &t, 76.0, w)
        ]
        .push(switch)
        .push(own)
        .spacing(10)
        .align_x(Center)
        .width(Fill);
        let all = column![watch, rolled(app, words)].spacing(8).align_x(Center).width(Fill);
        return (container(all).padding([0.0, edge]).into(), false);
    }
    let gap = (w * 0.035).clamp(24.0, 70.0);
    let size = (room - 6.0).min(w * 0.53).min(900.0).round();
    let inside = w - size - gap;
    // The songs of before are the small watches below the words.
    let cell = 150.0;
    let fit = (((inside + 24.0) / (cell + 24.0)).floor() as usize).min(d.recent.len()).min(4);
    let low = fit >= 2 && room >= 640.0;
    let most = (inside * 0.215).clamp(42.0, 128.0).min(room * 0.18);
    let title = fits(&t.title, inside, 2.0, most).max(34.0);
    let words = column![
        hello,
        big(t.title.clone(), title, DIAL, 1.02, l.p.ink, 2.0),
        label(t.by.clone()).size(29.0).color(l.p.ink).fill()
    ]
    .spacing(12);
    let mut left = column![space().height(Fill), rolled(app, words), keys(app, &t, 88.0, inside)]
        .push(switch)
        .push(own)
        .push(space().height(Fill))
        .spacing(20)
        .width(Fill);
    if low {
        left = left.push(recent(app, d, inside, fit));
    }
    let left = container(left).width(Fill).height(Fill).padding(pad(0.0, 0.0, 14.0, 0.0));
    let pic = container(watch(app, spot::FRONT, size, live)).height(Fill).align_y(Center);
    let all = row![left, pic].spacing(gap).height(room);
    (container(all).padding([0.0, edge]).into(), low)
}

fn recent<'a>(app: &'a App, d: &Day, w: f32, most: usize) -> El<'a> {
    let l = &app.look;
    let gap = 24.0;
    let (n, cell) = columns(w, 132.0, gap, most.max(1));
    let size = cell.min(142.0);
    let cards = d.recent.iter().take(n).enumerate().map(|(i, it)| {
        let pic = reveal(cased(app, it, size, i + 1), lights(l, size));
        let words = column![
            label(text(it, "title")).size(18.0).color(l.p.ink).fill().center(),
            label(text(it, "subtitle")).size(15.5).color(quiet(app)).fill().center()
        ];
        tap(app, it, column![pic, words.spacing(1)].spacing(12).width(cell).align_x(Center))
    });
    row(cards.collect::<Vec<_>>()).spacing(gap).into()
}

/// A playlist is a watch on its strap.
fn strapped<'a>(app: &App, art: &str, name: &str, w: f32) -> El<'a> {
    let l = &app.look;
    let n = number(name) as usize;
    let [dark, bright] = steel(l);
    let r = w * 0.46;
    let ring = (r * 0.2).round();
    let d = 2.0 * (r - ring).round();
    let c = face::chord(&l.t, l.accent);
    let hide = mix(theme::deep(c[(n / 7) % 6], 6.0), theme::hex("#2a1c14"), 0.38);
    let seam = mix(hide, Color::WHITE, 0.62);
    let p = [ring, 0.4, (n % 53) as f32, 0.0];
    let inks = [dark, bright, lacquer(l, n), alpha(printed(l), 0.88), hide, seam];
    let on = |inks: &[Color], p: &[f32]| scene(Pic::Strap, p, inks).size(w, w * 1.62);
    let pic = artwork(app, art, d, d / 2.0, "playlist");
    let base = stack![on(&inks, &p), iced::widget::center(pic)].width(w).height(w * 1.62);
    let size = 2.0 * r;
    let none = Color::TRANSPARENT;
    let hot = glow(l);
    let lit = scene(Pic::Bezel, &[ring, 1.0, 1.0, 0.0], &[none, none, none, hot, hot]);
    reveal(base, iced::widget::center(lit.size(size, size))).into()
}
fn straps<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let gap = 28.0;
    let (n, cell) = columns(w, 158.0, gap, 7);
    let some = if n >= 4 { n } else { (n * 2).max(2) };
    let cards = all.iter().take(some.min(14)).map(|m| {
        let name = text(m, "title");
        let words = column![
            label(name).size(18.5).color(l.p.ink).fill().center(),
            label(text(m, "subtitle")).size(15.5).color(quiet(app)).fill().center()
        ];
        let pic = strapped(app, text(m, "thumbnail"), name, cell.min(230.0));
        tap(app, m, column![pic, words.spacing(1)].spacing(12).width(cell).align_x(Center))
    });
    table(cards.collect(), n, cell, gap, 30.0)
}

/// Albums are square, and so is their watch.
fn squares<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let gap = 26.0;
    let (n, cell) = columns(w, 172.0, gap, 6);
    let [dark, bright] = steel(l);
    let ring = (cell * 0.1).round();
    let some = if n >= 4 { n } else { (n * 2).max(2) };
    let cards = all.iter().take(some.min(12)).map(|it| {
        let name = text(it, "title");
        let px = cell - 2.0 * ring - (cell * 0.044).round() - 1.0;
        let inks = [dark, bright, lacquer(l, number(name) as usize), alpha(printed(l), 0.88)];
        let case = |k: f32, inks: &[Color]| {
            scene(Pic::Case, &[ring, k], inks).size(cell, (cell * 0.956).round() - 1.0)
        };
        let pic = iced::widget::center(cover(app, it, px, 2.0));
        let base = stack![case(0.4, &inks), pic].width(cell).height((cell * 0.956).round() - 1.0);
        let words = column![
            label(name).size(18.5).color(l.p.ink).fill(),
            label(text(it, "subtitle")).size(15.5).color(quiet(app)).fill()
        ];
        tap(app, it, column![base, words.spacing(1)].spacing(12).width(cell))
    });
    table(cards.collect(), n, cell, gap, 28.0)
}

/// Artists are pocket watches.
fn makers<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let gap = 26.0;
    let (n, cell) = columns(w, 140.0, gap, all.len().clamp(1, 8));
    let d = cell.min(180.0);
    let more = (d * 0.24).round();
    let [dark, bright] = steel(l);
    let cards = all.iter().take(n).enumerate().map(|(i, a)| {
        let px = d - 2.0 * rim(d);
        let gold = [mix(dark, l.accent, 0.5), mix(bright, l.accent, 0.42)];
        let inks = [gold[0], gold[1], lacquer(l, i), alpha(printed(l), 0.86), glow(l)];
        let case = scene(Pic::Bezel, &[rim(d), -1.0, 0.5, 0.0], &inks).size(d, d + more);
        let pic =
            container(cover(app, a, px, px / 2.0)).padding(pad(more + rim(d), 0.0, 0.0, rim(d)));
        let lit = container(lights(l, d)).padding(pad(more, 0.0, 0.0, 0.0));
        let pic = reveal(stack![case, pic].width(d).height(d + more), lit);
        let name = label(text(a, "title")).size(18.5).color(l.p.ink).fill().center();
        tap(app, a, column![pic, name].spacing(12).width(cell).align_x(Center))
    });
    table(cards.collect(), n, cell, gap, 24.0)
}

/// A song as a line of a list of times.
fn timed<'a>(app: &App, it: &Value, w: f32) -> El<'a> {
    let l = &app.look;
    let length = Track(&crate::ids::as_song(it)).duration();
    let name = label(text(it, "title")).size(19.0).color(l.p.ink).fill();
    let by = label(text(it, "subtitle")).size(if w < 620.0 { 15.5 } else { 17.0 });
    let by = by.color(quiet(app)).fill();
    let plays = app.pb.now.as_ref().is_some_and(|n| Track(n).id() == text(it, "id"));
    let words: El = if w < 620.0 {
        column![name, by].spacing(1).width(Fill).into()
    } else {
        row![container(name).width(Fill), container(by).width(Fill)].spacing(24).into()
    };
    let r = row![stopped(app, &length, plays, 34.0), words]
        .push((!length.is_empty()).then(|| label(length).size(17.0).color(quiet(app))))
        .spacing(18)
        .align_y(Center);
    container(r).height(54).align_y(Center).padding([0, 8]).width(Fill).into()
}

fn moods<'a>(app: &'a App, d: &Day) -> El<'a> {
    let l = &app.look;
    let all = d.moods.iter().enumerate().map(|(i, (name, key))| {
        let on = !d.mood.is_empty() && *key == d.mood;
        let ink = if on { l.accent } else { l.p.ink };
        // Between two of them stands a mark of the dial.
        let tick = container(space()).width(2).height(if on { 20 } else { 12 });
        let tick = tick.style(plate_bare(if on { l.accent } else { alpha(l.p.ink, 0.34) }, 0.0));
        let word = link(label(name.clone()).size(24.0), ink, l.accent, mood_msg(d, i));
        let r = row![container(tick).height(24).align_y(iced::Bottom), word].spacing(13);
        container(r.align_y(Center)).padding(pad(6.0, 30.0, 6.0, 0.0)).into()
    });
    row(all.collect::<Vec<_>>()).wrap().into()
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let part = |name: &str, about: About, way: &Option<Message>, body: El<'a>| -> El<'a> {
        let head = led(app, title(app, name), about, way);
        container(column![head, body].spacing(26)).padding([0.0, edge]).into()
    };
    let mut all = column![].spacing(66).width(Fill);
    if !d.mood.is_empty() {
        let all = all.push(container(moods(app, d)).padding([0.0, edge]));
        let more = d.has_more(app).then(|| container(d.more(app)).padding([0.0, edge]));
        return container(all.push(more).spacing(40)).padding(pad(24.0, 0.0, 0.0, 0.0)).into();
    }
    let (hero, shown) = hero(app, d, full, edge);
    if !d.recent.is_empty() && !shown {
        let body = recent(app, d, w, 8);
        all = all.push(part("Recently played", About::Things, &d.ways.recent, body));
    }
    if !d.mixes.1.is_empty() {
        let own = d.mixes.0 == "Your playlists";
        let name = if own { "Your playlists" } else { "The collection" };
        all = all.push(part(name, About::Lists, &d.ways.mixes, straps(app, &d.mixes.1, w)));
    }
    if d.songs.1.len() >= 3 {
        let rows = (0..d.songs.1.len().min(8))
            .map(|i| tap_song(app, &d.songs, i, wave(timed(app, &d.songs.1[i], w))));
        let body = column(rows).into();
        all = all.push(part(&d.songs.0, About::Things, &d.ways.songs, body));
    }
    if !d.artists.is_empty() {
        let body = makers(app, &d.artists, w);
        all = all.push(part("Your artists", About::People, &d.ways.artists, body));
    }
    if d.fresh.1.len() >= 2 {
        let body = squares(app, &d.fresh.1, w);
        all = all.push(part(&d.fresh.0, About::Things, &d.ways.fresh, body));
    }
    if !d.moods.is_empty() {
        let body = column![title(app, "By mood"), moods(app, d)].spacing(18);
        all = all.push(container(body).padding([0.0, edge]));
    }
    if d.has_more(app) {
        all = all.push(container(d.more(app)).padding([0.0, edge]));
    }
    column![hero, space().height(56), all].into()
}

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    let l = &app.look;
    let (full, edge) = wide(app);
    // The keys below must be there without scrolling.
    let room = app.size.height - top() - if app.pb.now.is_some() { foot() } else { 0.0 };
    let left_w = (full * 0.225).clamp(240.0, 350.0).round();
    let d = left_w.min(room - 330.0).max(170.0).round();
    let px = d - 2.0 * rim(d);
    let n = number(list.title) as usize;
    let pic = little(l, artwork(app, list.art, px, px / 2.0, "playlist"), d, n, -1.0);
    let size = fits(list.title, left_w, 2.0, 40.0).max(26.0);
    let words = column![
        big_middle(list.title, size, DIAL, 1.08, l.p.ink, 2.0),
        label(list.meta.clone()).size(17.0).color(quiet(app)).fill().center()
    ]
    .spacing(6);
    let mix = Message::PlayFrom(None, Some(true));
    let keys = row![
        container(sign("shuffle", 21.0, l.p.ink, l.accent, mix)).width(Fill).align_x(iced::Right),
        play_key(app, "play", 74.0, Message::PlayFrom(None, Some(false))),
        container(list.more(app)).width(Fill),
    ]
    .spacing(12)
    .align_y(Center);
    let left = column![pic, words, keys, super::super::media::filter(app, "Find in it")]
        .spacing(18)
        .align_x(Center)
        .width(left_w);
    let gap = (full * 0.045).clamp(30.0, 72.0);
    let w = full - 2.0 * edge - left_w - gap;
    let right = list.rows(app, 56.0, |i| {
        let t = list.song(i);
        let on = list.plays(app, i);
        let (ink, dim) = if on { (l.accent, l.accent) } else { (l.p.ink, quiet(app)) };
        let name = label(t.title()).size(19.0).color(ink).fill();
        let by = label(t.artists()).size(if w < 620.0 { 15.5 } else { 17.0 }).color(dim).fill();
        let words: El = if w < 620.0 {
            column![name, by].spacing(1).width(Fill).into()
        } else {
            row![container(name).width(Fill), container(by).width(Fill)].spacing(24).into()
        };
        let no = label((i + 1).to_string()).size(17.0).color(dim);
        let r = row![container(no).center_x(34), stopped(app, &t.duration(), on, 34.0), words]
            .push(row_heart(app, &t, (l.p.ink, l.accent)))
            .push(label(t.duration()).size(17.0).color(dim).width(52).align_right())
            .spacing(14)
            .align_y(Center);
        list.row(app, i, 56.0, r)
    });
    beside(app, &list, left_w, gap, 22.0, left.into(), right)
}

pub fn search(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let size = (w * 0.05).clamp(32.0, 66.0);
    // The line below is the scale of the watch.
    let marks = [alpha(l.p.ink, 0.42), Color::TRANSPARENT, Color::TRANSPARENT];
    let rule = scene(Pic::Scale, &[-1.0, 0.0, 0.0, -1.0, 15.0, 11.0], &marks).size(Fill, 17.0);
    let head = column![ask(app, size, DIAL, "What would you like to hear?"), rule];
    let head = container(head.spacing(4)).padding(pad(10.0, edge, 0.0, edge));
    let body: El = match found(app) {
        Err(e) => container(e).padding(pad(24.0, edge, 0.0, edge)).height(Fill).into(),
        Ok(f) => {
            let mut r = row![].spacing((w * 0.045).clamp(24.0, 70.0));
            if let Some(t) = f.top.as_ref().filter(|_| w >= 780.0) {
                r = r.push(best(app, t, (w * 0.3).clamp(260.0, 420.0).round()));
            }
            let songs = f.songs.iter().take(8).map(|s| {
                let t = Track(s);
                let words = column![
                    label(t.title()).size(18.5).color(l.p.ink).fill(),
                    label(t.artists()).size(15.5).color(quiet(app)).fill()
                ];
                let plays = app.pb.now.as_ref().is_some_and(|n| Track(n).id() == t.id());
                let r = row![
                    artwork(app, &t.thumbnail(), 46.0, 23.0, "music"),
                    words.spacing(1).width(Fill),
                    row_heart(app, &t, (l.p.ink, l.accent)),
                    stopped(app, &t.duration(), plays, 30.0),
                    label(t.duration()).size(16.0).color(quiet(app)).width(46).align_right()
                ]
                .spacing(14)
                .align_y(Center);
                song_press(app, s, container(r).height(60).align_y(Center).padding([0, 6]))
            });
            r = r.push(container(column(songs).push(more_songs(app, &f))).width(Fill));
            let mut all = column![r].spacing(56);
            if !f.albums.is_empty() {
                let way = found_all(&f.albums, "albums");
                let head = led(app, title(app, "Albums"), About::Things, &way);
                all = all.push(column![head, squares(app, &f.albums, w)].spacing(24));
            }
            if !f.playlists.is_empty() {
                let way = found_all(&f.playlists, "playlists");
                let head = led(app, title(app, "Playlists"), About::Things, &way);
                all = all.push(column![head, straps(app, &f.playlists, w)].spacing(24));
            }
            scrolled(app, all.push(space().height(under(app))).padding(pad(26.0, edge, 0.0, edge)))
        }
    };
    column![head, answer(app, (edge, edge), body)].into()
}
/// The best answer, as large as a watch in its box.
fn best<'a>(app: &'a App, t: &Value, w: f32) -> El<'a> {
    let l = &app.look;
    let name = text(t, "title").to_string();
    let d = (w * 0.86).round();
    let pic = reveal(cased(app, t, d, number(&name) as usize), lights(l, d));
    let size = fits(&name, w, 2.0, 40.0).max(26.0);
    let words = column![
        big_middle(name, size, DIAL, 1.08, l.p.ink, 2.0),
        label(text(t, "subtitle")).size(17.0).color(quiet(app)).fill().center()
    ];
    tap(app, t, column![pic, words.spacing(5)].spacing(18).width(w).align_x(Center))
}

pub fn lyrics(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let h = app.size.height - foot() - top();
    let t = top_song(app);
    let tools = container(lyric_tools(app, l.p.ink, l.accent)).width(Fill).align_x(iced::Right);
    let slim = full < 860.0;
    let gap = (w * 0.05).clamp(26.0, 90.0);
    let left_w = if slim { 0.0 } else { (w * 0.38).min(h - 118.0).clamp(240.0, 620.0).round() };
    let inside = w - left_w - if slim { 0.0 } else { gap };
    let body: El = if sings(app) {
        let size = (inside * 0.072).min(h * 0.1).clamp(27.0, 66.0);
        let less = (size * 0.56).clamp(18.0, 34.0);
        let near = |step: i32, a: f32| {
            let c = alpha(l.p.ink, a);
            sung(app, step, less, DIAL, (c, c)).leading(1.24).within(h * 0.16)
        };
        let now = sung(app, 0, size, DIAL, (l.p.ink, alpha(l.p.ink, 0.36)))
            .leading(1.42)
            .voice(Voice::Time(l.accent, pointer(l)))
            .within(h * 0.44);
        column![
            space().height(Fill),
            container(near(-1, 0.32)).width(Fill),
            container(now).width(Fill),
            container(near(1, 0.5)).width(Fill),
            container(near(2, 0.26)).width(Fill),
            space().height(Fill)
        ]
        .spacing(size * 0.42)
        .width(Fill)
        .into()
    } else {
        container(verses(app)).height(Fill).into()
    };
    let right = column![tools, container(body).height(Fill).clip(true)].width(Fill).height(Fill);
    if slim {
        return container(right).padding(pad(0.0, edge, 0.0, edge)).height(Fill).into();
    }
    let words = column![
        label(t.title.clone()).size(25.0).color(l.p.ink).fill().center(),
        label(t.by.clone()).size(18.0).color(quiet(app)).fill().center()
    ]
    .spacing(2);
    let left = column![watch(app, spot::FRONT, left_w, app.hero_live()), rolled(app, words)]
        .push(film::switch(app, 260.0))
        .spacing(10)
        .align_x(Center)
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
    let live = app.hero_live();
    let more = |d: f32| {
        let key = |n: &'static str, size: f32, msg| sign(n, size, l.p.ink, l.accent, msg);
        row![
            like(app, 23.0, (l.p.ink, l.accent, l.accent)),
            key("previous", 25.0, call("prev_track")),
            play_key(app, t.icon, d, toggle_play()),
            key("next", 25.0, call("next_track")),
            key("mic", 22.0, Message::Stage(true)),
            key("chevron-down", 24.0, Message::Stage(false)),
        ]
        .spacing(if w < 420.0 { 4 } else { 10 })
        .align_y(Center)
    };
    let front: El = if w < 1080.0 {
        let low = h < 520.0;
        let below = if low { 128.0 } else { 236.0 };
        let below = below + if app.film.there() { 44.0 } else { 0.0 };
        let size = fits(&t.title, w, 1.0, 46.0).max(26.0);
        let words = column![
            label(t.title.clone()).size(size).line_height(1.1).color(l.p.ink).fill().center(),
            label(t.by.clone()).size(20.0).color(quiet(app)).fill().center()
        ]
        .spacing(4);
        column![watch(app, spot::FRONT, (h - below).min(w).max(150.0).round(), live)]
            .push((!low).then(|| rolled(app, words)))
            .push(more(if low { 58.0 } else { 76.0 }))
            .push(film::switch(app, 260.0))
            .spacing(if low { 4 } else { 14 })
            .align_x(Center)
            .into()
    } else {
        let size = (h - 30.0).min(w * 0.52).round();
        let gap = (w * 0.02).clamp(16.0, 44.0);
        let beside = (w - size) / 2.0 - gap;
        let title = fits(&t.title, beside, 3.0, (beside * 0.2).clamp(38.0, 92.0)).max(30.0);
        let from = (!t.album.is_empty())
            .then(|| label(format!("from {}", t.album)).size(18.0).color(quiet(app)).fill());
        let words = column![
            label(t.by.clone()).size(26.0).color(l.accent).fill(),
            big(t.title.clone(), title, DIAL, 1.04, l.p.ink, 3.0)
        ]
        .push(from)
        .spacing(12);
        let left = column![rolled(app, words), more(82.0)]
            .push(film::switch(app, 260.0))
            .push(chosen(app, 60.0))
            .spacing(24)
            .width(Fill);
        let next = coming(app, 4);
        let mut right = column![].spacing(6).width(Fill);
        if !next.is_empty() {
            right = right.push(label("Next").size(26.0).color(l.accent));
            right = right.push(space().height(6));
        }
        for (i, song) in next {
            let s = Track(song);
            let px = 62.0 - 2.0 * rim(62.0);
            let pic = little(l, artwork(app, &s.thumbnail(), px, px / 2.0, "music"), 62.0, i, -1.0);
            let words = column![
                label(s.title()).size(18.5).color(l.p.ink).fill(),
                label(s.artists()).size(15.5).color(quiet(app)).fill()
            ];
            let r = row![pic, words.spacing(1).width(Fill)].spacing(14).align_y(Center);
            right = right.push(tap_next(app, i, container(r).height(78).align_y(Center)));
        }
        row![
            container(left).width(beside).height(Fill).align_y(Center),
            container(watch(app, spot::FRONT, size, live)).height(Fill).align_y(Center),
            container(right).width(beside).height(Fill).align_y(Center)
        ]
        .spacing(gap)
        .into()
    };
    let front = container(front).padding([0.0, edge]).center_x(Fill).height(Fill).align_y(Center);
    stack![front].push_under(desk(app, true)).width(Fill).height(Fill).into()
}

pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let l = &app.look;
    let t = small(app);
    let low = s.height < 400.0;
    let film = app.film.there() && !low;
    let below = small::TOOLS + if low { 118.0 } else { 152.0 } + if film { 40.0 } else { 0.0 };
    // In a low and wide window the watch lies beside its keys.
    const KEYS: f32 = 330.0;
    let beside = low && s.width >= KEYS + 156.0;
    let size = if beside {
        (s.height - 20.0).min(s.width - KEYS - 16.0)
    } else {
        (s.height - below).min(s.width - 8.0)
    };
    let size = size.max(120.0).round();
    let across = if beside { KEYS } else { s.width };
    let name = fits(&t.title, across - 40.0, 1.0, if low { 21.0 } else { 27.0 }).max(18.0);
    let words = column![
        label(t.title.clone()).size(name).line_height(1.15).color(l.p.ink).fill().center(),
        label(t.by.clone()).size(if low { 14.5 } else { 16.5 }).color(quiet(app)).fill().center()
    ]
    .spacing(1);
    let keys = row![
        sign("previous", 22.0, l.p.ink, l.accent, call("prev_track")),
        play_key(app, t.icon, if low { 48.0 } else { 62.0 }, toggle_play()),
        sign("next", 22.0, l.p.ink, l.accent, call("next_track"))
    ]
    .spacing(18)
    .align_y(Center);
    let watch = watch(app, spot::MINI, size, app.playing());
    let (above, left) = if beside { (None, Some(watch)) } else { (Some(watch), None) };
    let body = column![
        grip(container(words).padding([0, 20]).height(if low { 44 } else { 58 }).align_y(Center)),
        keys
    ]
    .push(film.then(|| film::switch(app, 170.0)).flatten())
    .push(tools)
    .spacing(match () {
        _ if beside => 10,
        _ if low => 3,
        _ => 6,
    })
    .align_x(Center);
    let body = column![].push(above).push(body).spacing(if low { 3 } else { 6 }).align_x(Center);
    let body: El = match left {
        Some(watch) => {
            row![grip(watch), container(body).center_x(Fill)].padding([0, 8]).align_y(Center).into()
        }
        None => container(body).center_x(Fill).into(),
    };
    let open = container(enlarge(l.p.ink, l.accent)).width(Fill).align_x(iced::Right).padding(4);
    let body = container(body).width(Fill).height(Fill).align_y(Center);
    stack![body, open].into()
}

/// The date changes: the name of the new song rolls into a window in steel.
pub fn dates(app: &App, song: &str) -> flourish::Flourish {
    let l = &app.look;
    let t = small(app);
    let up = if app.stage && app.poster { 0.0 } else { foot() };
    let [_, light, print] = dial(l);
    flourish::dates(song, plain(&t.title), t.by, up, [steel(l)[0], light, print])
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_length_is_read_from_its_words() {
        assert_eq!(super::seconds("7:48"), 468.0);
        assert_eq!(super::seconds("1:02:03"), 3723.0);
        assert_eq!(super::seconds(""), 0.0);
    }
}
