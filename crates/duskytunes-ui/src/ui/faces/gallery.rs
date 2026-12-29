//! Gallery: a room in a museum. Covers hang in frames under lamps, and somebody walks along the wall
//! for as long as the song lasts.

use super::*;
use crate::face::{Hall, LABEL, LABEL_BOLD, WALL};
use crate::widgets::drawn::{drawn, Moment};
use crate::widgets::scene::{scene, Kind as Pic};
use iced::widget::column;
use iced::{Padding, Point, Size};

pub fn hall(l: &Look) -> Hall {
    face::hall(l.p.paper, l.p.ink, l.accent)
}
fn quiet(app: &App) -> Color {
    app.look.p.ink_dim
}
fn wide(app: &App) -> (f32, f32) {
    let w = super::super::home::full_width(app);
    (w, side(w))
}
fn title<'a>(app: &App, s: &str) -> El<'a> {
    let size = if slim(app) { 28.0 } else { 38.0 };
    label(s).font(WALL).size(size).line_height(1.1).color(app.look.p.ink).fill().into()
}
/// The largest size at which this fits, and in how many lines.
fn fits(s: &str, (w, h): (f32, f32), lines: usize, most: f32) -> (f32, f32) {
    let chars = s.chars().count().max(1) as f32;
    let word = s.split_whitespace().map(|w| w.chars().count()).max().unwrap_or(1) as f32;
    (1..=lines.max(1))
        .map(|n| {
            let n = n as f32;
            let room = if n > 1.0 { n * 0.8 } else { 1.0 };
            let size = (w * room / (chars * 0.48)).min(w / (word * 0.52));
            (size.min(h / n).min(most), n)
        })
        .fold((0.0, 1.0), |best, one| if one.0 > best.0 + 1.0 { one } else { best })
}
fn name<'a>(app: &App, s: &str, size: f32, lines: f32) -> El<'a> {
    let words = big(s.to_string(), size, WALL, 0.98, app.look.p.ink, lines);
    container(words).padding(pad(0.0, 0.0, 0.0, -size * 0.035)).into()
}

// ---- the room ----

/// How bright the light of a lamp is on the wall.
fn bright(l: &Look, day: f32, night: f32) -> Color {
    alpha(hall(l).light, if l.paper_dark() { night } else { day })
}
/// A wall `high` with lamps over these places. Below it there is a board and the floor, or, if `board`
/// is 0, the wall goes on as plain paper.
fn room(l: &Look, high: f32, lamps: [f32; 3], board: f32) -> Scene {
    let g = hall(l);
    let (rest, strong) = if l.paper_dark() { (0.94, 0.2) } else { (0.92, 0.19) };
    let [a, b, c] = lamps;
    let loose = f32::from(board <= 0.0);
    let p = [high, a, b, c, rest, strong, board, loose];
    scene(Pic::Room, &p, &[l.p.paper, g.floor, g.board, g.light])
}
/// Behind the pages that all interfaces share.
pub fn wall(app: &App) -> El<'_> {
    let (w, h) = (app.size.width, app.size.height);
    room(&app.look, h, [w * 0.18, w * 0.54, w * 0.9], 0.0).into()
}

/// How thick the frame of a picture is, and how wide the paper in it.
fn mount(px: f32) -> (f32, f32) {
    ((px * 0.026).clamp(3.0, 13.0).round(), (px * 0.085).clamp(5.0, 60.0).round())
}
/// A picture in a frame. Its lamp goes on under the pointer. `least`: how much it is on anyway.
fn hung<'a>(l: &Look, (px, high): (f32, f32), near: Padding, least: f32, late: f32) -> Hung<'a> {
    let g = hall(l);
    let (thick, mat) = mount(px.min(high));
    let room = (px * 0.11).clamp(12.0, 46.0).round();
    let inks = [g.frame, g.mat, g.shade, g.brass[1], bright(l, 0.75, 0.34)];
    let paint = move |m: Moment, _: &[Size]| {
        let on = (least + (1.0 - least) * m.hot) * face::flicker(m.drawn * 1.4 - 0.4);
        scene(Pic::Hung, &[room, thick, mat, on, m.drawn], &inks)
    };
    let frame = drawn(Pic::Hung, paint).size(px, high).near(near).room(room).turns(false);
    Hung { frame: frame.when(late, 1.0), off: thick + mat }
}
struct Hung<'a> {
    frame: crate::widgets::drawn::Drawn<'a>,
    off: f32,
}
impl<'a> Hung<'a> {
    fn with(self, pic: impl Into<El<'a>>) -> El<'a> {
        self.frame.holds(pic, Point::new(self.off, self.off)).into()
    }
}
/// A cover for a frame, without one of its own.
fn own<'a>(app: &App, it: &Value, px: f32) -> El<'a> {
    plain_art(app, text(it, "thumbnail"), px, 0.0, "music")
}
fn inside(px: f32) -> f32 {
    let (thick, mat) = mount(px);
    px - 2.0 * (thick + mat)
}
/// A small cover in a frame, for rows.
pub fn framed<'a>(app: &App, url: &str, px: f32, kind: &'static str) -> El<'a> {
    let (thick, mat) = small_mount(px);
    let pic = artwork(app, url, px - 2.0 * (thick + mat), 0.0, kind);
    in_frame(app, pic, (thick, mat))
}
/// The same for the song that plays, or its video.
pub fn framed_now<'a>(app: &App, name: &'static str, url: &str, px: f32) -> El<'a> {
    let (thick, mat) = small_mount(px);
    let pic = playing_cover(app, name, url, px - 2.0 * (thick + mat), 0.0);
    in_frame(app, pic, (thick, mat))
}
/// A large cover on the pages that all interfaces share.
pub fn print<'a>(app: &App, url: &str, px: f32, kind: &str) -> El<'a> {
    let (thick, mat) = ((px * 0.024).clamp(3.0, 6.0).round(), (px * 0.065).round());
    let g = hall(&app.look);
    let shadow =
        iced::Shadow { color: g.shade, offset: iced::Vector::new(0.0, 3.0), blur_radius: 9.0 };
    let pic = in_frame(app, plain_art(app, url, px - 2.0 * (thick + mat), 0.0, kind), (thick, mat));
    container(pic).style(move |_| container::Style { shadow, ..Default::default() }).into()
}
fn small_mount(px: f32) -> (f32, f32) {
    ((px * 0.045).clamp(2.0, 3.0), (px * 0.08).clamp(3.0, 6.0))
}
fn in_frame<'a>(app: &App, pic: El<'a>, (thick, mat): (f32, f32)) -> El<'a> {
    let g = hall(&app.look);
    let paper = container(pic).padding(mat).style(plate_bare(g.mat, 0.0));
    container(paper).padding(thick).style(plate_bare(g.frame, 0.0)).into()
}
/// The cover of the song, or its video, as the picture everybody came for.
pub fn shown<'a>(app: &App, place: &'static str, url: &str, (w, h): (f32, f32)) -> (El<'a>, f32) {
    let l = &app.look;
    let least = if app.playing() { 0.8 } else { 0.35 };
    let (pic, px): (El, f32) = if app.film.showing() {
        let long = w.min((h - 20.0) * 16.0 / 9.0 + 20.0).max(60.0).round();
        let (thick, mat) = mount(long * 0.5);
        let e = thick + mat;
        let size = (long - 2.0 * e, ((long - 2.0 * e) * 9.0 / 16.0).round());
        let film = film::cut_screen(app, place, url, size, 0.0.into());
        let g = hall(l);
        let (room, inks) = (30.0, [g.frame, g.mat, g.shade, g.brass[1], bright(l, 0.75, 0.34)]);
        let paint = move |m: Moment, _: &[Size]| {
            scene(Pic::Hung, &[room, thick, mat, least * face::flicker(m.drawn), m.drawn], &inks)
        };
        let frame = drawn(Pic::Hung, paint).size(long, size.1 + 2.0 * e).room(room).turns(false);
        (frame.when(0.0, 1.0).holds(film, Point::new(e, e)).into(), long)
    } else {
        let px = w.min(h).max(40.0).round();
        let pic = bare_cover(app, place, url, inside(px), 0.0);
        (hung(l, (px, px), Padding::ZERO, least, 0.0).with(pic), px)
    };
    (container(pic).into(), px)
}
/// The little card beside a picture.
fn card<'a>(l: &Look, words: impl Into<El<'a>>, w: f32) -> El<'a> {
    let dark = l.paper_dark();
    let ground = face::label_card(l.p.paper, l.p.ink, l.accent);
    let shade = Color { a: if dark { 0.5 } else { 0.22 }, ..Color::BLACK };
    let style = move |_: &iced::Theme| iced::widget::container::Style {
        background: Some(ground.into()),
        border: iced::Border { radius: 1.0.into(), ..Default::default() },
        shadow: iced::Shadow {
            color: shade,
            offset: iced::Vector::new(0.0, 1.5),
            blur_radius: 5.0,
        },
        ..Default::default()
    };
    container(words).padding([9, 13]).width(w).clip(true).style(style).into()
}
fn on_card<'a>(app: &App, lines: [&str; 3], size: f32) -> El<'a> {
    let l = &app.look;
    let [a, b, c] = lines;
    let more = |s: &str, ink| {
        (!s.is_empty()).then(|| label(s.to_string()).size(size).line_height(1.28).color(ink).fill())
    };
    let first = label(a.to_string()).font(LABEL_BOLD).size(size).line_height(1.28);
    column![first.color(l.p.ink).fill()].push(more(b, l.p.ink)).push(more(c, quiet(app))).into()
}

// ---- the song ----

pub fn rail(l: &Look, hangs: bool) -> (Rail, [Color; 3]) {
    let g = hall(l);
    let dark = l.paper_dark();
    // At night they stand in the light of the lamps.
    let coat = if dark { mix(l.p.paper, l.p.ink, 0.66) } else { mix(l.p.ink, Color::BLACK, 0.1) };
    let shade = alpha(Color::BLACK, if dark { 0.5 } else { 0.26 });
    let rest = alpha(l.p.ink, if dark { 0.36 } else { 0.3 });
    (Rail::Visit { coat, mat: g.mat, shade, hangs }, [l.accent, rest, l.accent])
}
fn walk(app: &App, h: f32, hangs: bool) -> El<'_> {
    let (rail, inks) = rail(&app.look, hangs);
    seek(app, rail, h, inks)
}
/// On pages that all interfaces share.
pub fn line(app: &App, h: f32) -> El<'_> {
    walk(app, h.min(52.0), false)
}
fn clock<'a>(app: &App, size: f32, ink: Color) -> El<'a> {
    let one = |s: f64, c| label(time(s)).font(LABEL).size(size).color(c);
    row![one(app.pb.shown_position(), ink), one(app.pb.duration, alpha(ink, 0.74))]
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
        r = r.push(clock(app, 17.0, l.p.ink));
    }
    r.into()
}

// ---- pages ----

pub fn nav(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let small = w < 600.0;
    let mut r = row![].align_y(Center).spacing(match w {
        w if w < 600.0 => 16.0,
        w if w < 900.0 => 24.0,
        _ => 42.0,
    });
    if !tight(app) {
        let brand = label("Duskytunes").font(WALL).size(31.0).line_height(1.0);
        r = r.push(link(brand, l.p.ink, l.accent, go(app, Page::Home)));
        r = r.push(space::horizontal());
    }
    for (name, _, page) in PAGES {
        let on = here(app, page);
        let c = if on { l.p.ink } else { quiet(app) };
        let word = label(name).font(LABEL).size(if small { 16.0 } else { 18.0 });
        let word = link(word, c, l.p.ink, go(app, page));
        // The dot that says it is taken.
        let dot: El = if on { spot_of(l, 6.0) } else { space().height(6).into() };
        r = r.push(column![space().height(12), word, dot].spacing(4).align_x(Center));
    }
    if tight(app) {
        r = r.push(space::horizontal());
    }
    let r = r.push(corner(app, l.p.ink, l.accent));
    container(r).padding([0.0, edge]).height(top()).width(Fill).align_y(Center).into()
}
/// The red dot of something that is taken.
fn spot_of<'a>(l: &Look, d: f32) -> El<'a> {
    container(space()).width(d).height(d).style(plate_bare(l.accent, d / 2.0)).into()
}

/// The foot of the wall: somebody walks past small pictures, and everything to press lies on the floor.
pub fn bar(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = (app.size.width, side(app.size.width));
    let t = small(app);
    let (ink, hot) = (l.p.ink, l.accent);
    let open = if app.stage { Message::Stage(false) } else { Message::Poster };
    let few = w < 740.0;
    let px = if few { 50.0 } else { 60.0 };
    let (thick, mat) = (2.5, 5.0);
    let g = hall(l);
    let art = bare_cover(app, spot::BAR, &t.art, px - 2.0 * (thick + mat), 0.0);
    let pic = container(art).padding(mat).style(plate_bare(g.mat, 0.0));
    let pic = container(pic).padding(thick).style(plate_bare(g.frame, 0.0));
    let words = column![
        label(t.title).font(LABEL_BOLD).size(17.0).line_height(1.25).color(ink).fill(),
        label(t.by).size(15.5).color(alpha(ink, 0.82)).fill()
    ];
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
        let left = row![to_stage(pic, open), container(words).width(Fill), clock(app, 15.5, ink)];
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
    let (high, board, tall) = (BAR_WALL, 10.0, 48.0);
    let song = container(walk(app, tall, true)).padding([0.0, edge - tall * 0.26]);
    let low = container(low).padding([0.0, edge]).height(Fill).align_y(Center);
    let front = column![song, low, space().height(4)].height(foot()).width(Fill);
    let floor = mix(g.floor, l.p.paper, 0.3);
    let under = room(l, high, [-9000.0; 3], board).ink(1, floor).with(4, 1.0);
    // A rail along the wall, where the page ends.
    let rail = container(space()).width(Fill).height(2);
    let rail = rail.style(plate_bare(mix(l.p.paper, l.p.ink, 0.2), 0.0));
    stack![front, rail].push_under(pattern(app, 0.9)).push_under(under).into()
}
const BAR_WALL: f32 = 30.0;

/// What comes next, as the next picture on the wall.
fn next_one<'a>(app: &'a App, px: f32) -> Option<El<'a>> {
    let (i, it) = coming(app, 1).into_iter().next()?;
    let l = &app.look;
    let t = Track(it);
    let pic = plain_art(app, &t.thumbnail(), inside(px), 0.0, "music");
    let pic = hung(l, (px, px), pad(0.0, 0.0, 90.0, 0.0), 0.3, 0.35).with(pic);
    let words = on_card(app, [&t.title(), &t.artists(), "Next on the wall"], 14.5);
    let card = card(l, words, (px * 0.86).min(200.0));
    // Its lamp says that it is pointed at.
    let all = reachable(app, it, column![pic, card].spacing(24));
    let next = mouse_area(all).on_press(Message::Call("play_index", json!({ "index": i })));
    Some(next.interaction(iced::mouse::Interaction::Pointer).into())
}

fn hero<'a>(app: &'a App, full: f32, edge: f32) -> El<'a> {
    let l = &app.look;
    let t = top_song(app);
    let w = full - 2.0 * edge;
    let plays = app.pb.now.is_some();
    let space_ = (app.size.height - if plays { foot() } else { 0.0 }).max(320.0);
    let own = chosen(app, 56.0);
    let open = if plays { Message::Poster } else { t.play.clone() };
    let by = |size: f32| label(t.by.clone()).font(LABEL).size(size).color(l.p.ink).fill();
    if full < 860.0 {
        let (size, lines) = fits(&t.title, (w, 150.0), 2, 76.0);
        let size = size.max(30.0);
        let choose = film::switch(app, 260.0);
        let rest = lines * size + 30.0 + 80.0 + 3.0 * 18.0 + 40.0;
        let rest = rest + if choose.is_some() { 50.0 } else { 0.0 };
        let high = (space_ - rest - top()).clamp(150.0, w * 0.94);
        let (pic, _) = shown(app, spot::FRONT, &t.art, (w, high));
        let words = column![name(app, &t.title, size, lines), by(18.0)].spacing(6);
        let words =
            column![rolled(app, words), keys(app, &t, 70.0, w)].push(choose).push(own).spacing(18);
        let pic = container(to_stage(pic, open)).center_x(Fill);
        let all = column![pic, words].spacing(30).padding([0.0, edge]);
        let back = room(l, top() + high + 220.0, [full * 0.08, full * 0.5, full * 0.95], 0.0);
        return stack![column![nav(app), all]].push_under(back).into();
    }
    // The next row should be seen below it.
    let high = if space_ >= 640.0 { (space_ - 74.0).min(900.0) } else { space_ };
    let there = high - top();
    let film = app.film.showing();
    let gap = 30.0;
    let most = if film { w * 0.5 } else { w * 0.36 };
    let (pic, px) = shown(app, spot::FRONT, &t.art, (most, there - 56.0));
    let tall = if film { px * 0.6 } else { px };
    let card_w = 168.0;
    let next_px = (px * 0.56).min(280.0);
    let next = (w >= 1180.0 && !film && there >= 420.0).then(|| next_one(app, next_px)).flatten();
    let beside = w >= 1000.0 && plays;
    let mut right = row![to_stage(pic, open)].spacing(gap).align_y(Center);
    let mut taken = px;
    if beside {
        let album = app.pb.now.as_ref().map(|n| text(n, "album").to_string()).unwrap_or_default();
        let state = if app.playing() { "Now on view" } else { "Closed for a moment" };
        let words = card(l, on_card(app, [&t.by, &album, state], 14.5), card_w);
        right = right.push(container(words).height(tall).align_y(iced::Bottom));
        taken += gap + card_w;
    }
    let mut far = edge + w + 400.0;
    if let Some(next) = next {
        right = right.push(next);
        taken += gap + next_px;
        far = edge + w - next_px / 2.0;
    }
    let left_w = w - taken - 48.0;
    let switch = film::switch(app, 260.0).filter(|_| high >= 420.0);
    let d = if high < 400.0 { 62.0 } else { 78.0 };
    let spare = there - d - 28.0 - 34.0 - 78.0
        + if switch.is_some() { -54.0 } else { 0.0 }
        + if own.is_some() { -78.0 } else { 0.0 };
    let (size, lines) = fits(&t.title, (left_w, spare), 3, 150.0);
    let size = size.max(34.0);
    let words = column![name(app, &t.title, size, lines), by((size * 0.2).clamp(19.0, 27.0))]
        .spacing((size * 0.14).max(8.0));
    let hello = label(t.hello).font(LABEL).size(20.0).color(quiet(app));
    let left = column![hello, rolled(app, words), keys(app, &t, d, left_w)]
        .push(switch)
        .push(own)
        .spacing(if high < 460.0 { 10 } else { 22 })
        .width(left_w);
    let lamps = [edge + left_w * 0.3, edge + w - taken + px / 2.0, far];
    let all = row![left, space::horizontal(), right].align_y(Center).height(Fill);
    let all = container(all).padding(pad(0.0, edge, 24.0, edge));
    let back = room(l, high, lamps, 0.0);
    stack![column![nav(app), all]].push_under(back).height(high).into()
}

fn below(h: f32) -> Padding {
    pad(0.0, 0.0, h, 0.0)
}
/// A picture in its frame, with a card below it.
fn piece<'a>(app: &'a App, it: &Value, px: f32, late: f32) -> El<'a> {
    let l = &app.look;
    let person = text(it, "kind") == "artist";
    let pic = hung(l, (px, px), below(76.0), 0.0, late).with(own(app, it, inside(px)));
    let by = if person { "Artist" } else { text(it, "subtitle") };
    let words = card(l, on_card(app, [text(it, "title"), by, ""], 15.0), (px * 0.9).min(250.0));
    tap_still(app, it, column![pic, words].spacing(18).width(px))
}
fn pieces<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let gap = 34.0;
    let (n, cell) = columns(w, 168.0, gap, 6);
    let some = if n >= 4 { n } else { (n * 2).max(2) };
    let cards = all.iter().take(some).enumerate();
    let cards = cards.map(|(i, it)| piece(app, it, cell, 0.06 * (i % n) as f32));
    table(cards.collect(), n, cell, gap, 34.0)
}
/// Pictures of all sizes, close together as they hung in old salons. The large one is in the middle.
fn salon<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let (gap, low, words) = (34.0, 30.0, 18.0 + 58.0);
    // Two on top of each other: their sizes add up to the height of the large one.
    const SMALL: f32 = 0.42;
    let sides = match w {
        w if w >= 1500.0 => 4,
        w if w >= 1080.0 => 3,
        w if w >= 760.0 => 2,
        _ => 0,
    };
    let sides = sides.min(all.len().saturating_sub(1) / 2);
    if sides < 2 {
        return pieces(app, all, w);
    }
    let k = sides as f32;
    let less = words + low;
    let part = 1.0 - SMALL;
    let large = ((w - k * gap + k * part * less) / (1.0 + k * part)).min(640.0).floor();
    let (big_, little) = (((large - less) * part).floor(), ((large - less) * SMALL).floor());
    let mut cols: Vec<El> = Vec::new();
    let mut rest = all[1..].iter();
    for i in 0..sides {
        if i == sides / 2 {
            cols.push(piece(app, &all[0], large, 0.0));
        }
        let up = i % 2 == 0;
        let (a, b) = if up { (little, big_) } else { (big_, little) };
        let (Some(first), Some(then)) = (rest.next(), rest.next()) else { break };
        // The smaller one stands on the side of the large picture.
        let side = if i < sides / 2 { iced::Right } else { iced::Left };
        let one = |it: &Value, px: f32, late| {
            container(piece(app, it, px, late)).width(big_).align_x(side)
        };
        let late = 0.08 * (i + 1) as f32;
        cols.push(column![one(first, a, late), one(then, b, late + 0.1)].spacing(low).into());
    }
    container(row(cols).spacing(gap)).center_x(Fill).into()
}
/// Portraits that hang from one rail.
fn portraits<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let g = hall(l);
    let n = columns(w, 142.0, 14.0, 8).0.min(all.len().max(1));
    let pitch = (w / n as f32).min(260.0).floor();
    let px = (pitch * 0.66).min(168.0).round();
    let thick = (px * 0.085).round();
    let long = 54.0;
    let high = px + 2.0 * thick + thick * 1.6 + long;
    let light = bright(l, 0.75, 0.34);
    let inks = [g.brass[0], g.brass[1], g.shade, light, alpha(l.p.ink, 0.6)];
    let cards = all.iter().take(n).enumerate().map(|(i, a)| {
        let (first, last) = (f32::from(i == 0), f32::from(i + 1 == n));
        let paint = move |m: Moment, _: &[Size]| {
            scene(Pic::Medal, &[px / 2.0, thick, m.hot, m.drawn, first, last], &inks)
        };
        let at = Point::new((pitch - px) / 2.0, high - px - thick * 2.6);
        let pic = drawn(Pic::Medal, paint)
            .holds(cover(app, a, px, px / 2.0), at)
            .size(pitch, high)
            .near(below(34.0))
            .turns(false)
            .when(0.08 * i as f32, 0.9);
        let name = label(text(a, "title")).font(LABEL_BOLD).size(16.0).line_height(1.25);
        let name = container(name.color(l.p.ink)).center_x(Fill).padding([0, 8]).clip(true);
        tap_still(app, a, column![pic, name].spacing(6).width(pitch))
    });
    container(row(cards.collect::<Vec<_>>())).center_x(Fill).into()
}

/// One line of the catalogue: its number, a small picture, the name, who made it, and how long it is.
fn song<'a>(app: &App, t: &Track, n: Option<usize>, w: f32, plays: bool, h: f32) -> El<'a> {
    let l = &app.look;
    let ink = if plays { l.accent } else { l.p.ink };
    let name = label(t.title()).font(LABEL_BOLD).size(16.5).line_height(1.25).color(ink).fill();
    let by = label(t.artists()).size(15.5).color(quiet(app)).fill();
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
            label((n + 1).to_string())
                .font(WALL)
                .size(23.0)
                .line_height(1.0)
                .color(quiet(app))
                .into()
        };
        container(on).center_x(if slim(app) { 28 } else { 40 })
    });
    let pic = framed(app, &t.thumbnail(), (h - 14.0).min(50.0), "music");
    let length = label(t.duration()).size(15.0).color(quiet(app));
    let r = row![].push(nr).push(pic).push(container(words).width(Fill)).push(length);
    container(r.spacing(15).align_y(Center))
        .padding([0, 14])
        .height(h)
        .width(Fill)
        .clip(true)
        .into()
}
fn songs<'a>(app: &'a App, d: &Day, w: f32) -> El<'a> {
    let l = &app.look;
    let gap = 52.0;
    let two = w >= 900.0;
    let cell = if two { ((w - gap) / 2.0).floor() } else { w };
    let n = d.songs.1.len().min(if two { 10 } else { 6 });
    let half = if two { n.div_ceil(2) } else { n };
    let rule =
        || container(space()).width(Fill).height(1).style(plate_bare(alpha(l.p.ink, 0.2), 0.0));
    let part = |from: usize, to: usize| {
        let mut all = column![rule()].width(cell);
        for i in from..to {
            let it = crate::ids::as_song(&d.songs.1[i]);
            let t = Track(&it);
            let plays = app.pb.now.as_ref().is_some_and(|n| Track(n).id() == t.id());
            let one = wave(song(app, &t, Some(i), cell, plays, 66.0));
            all = all.push(tap_song(app, &d.songs, i, one)).push(rule());
        }
        all
    };
    row![part(0, half)].push((half < n).then(|| part(half, n))).spacing(gap).into()
}

const WORKS: usize = 8;
/// Every mood is another sculpture, and it turns while it is looked at.
fn moods<'a>(app: &'a App, d: &Day, w: f32) -> El<'a> {
    let l = &app.look;
    let g = hall(l);
    let gap = 16.0;
    let (n, cell) = columns(w, 136.0, gap, 8);
    let some = if n >= 6 { n } else { n * 2 };
    let all: Vec<_> = d.moods.iter().take(some).collect();
    let which = apart(all.iter().map(|m| number(&m.0) as usize % WORKS), WORKS);
    let chord = face::chord(&l.t, l.accent);
    let stone = if l.paper_dark() { mix(l.p.ink, l.p.paper, 0.2) } else { g.mat };
    let cards = all.into_iter().zip(which).enumerate().map(|(i, (m, which))| {
        let paint_ = mix(chord[which % 6], Color::WHITE, 0.1);
        let foot = mix(g.board, l.p.paper, 0.2);
        let inks = [stone, paint_, foot, g.shade, bright(l, 0.6, 0.26), l.p.paper];
        let paint = move |m: Moment, _: &[Size]| {
            scene(Pic::Work, &[which as f32, m.turned, m.hot, m.drawn], &inks)
        };
        let high = (cell * 1.32).min(236.0).round();
        let pic = drawn(Pic::Work, paint)
            .size(cell, high)
            .near(below(34.0))
            .turns(false)
            .when(0.07 * i as f32, 0.9);
        let word = label(m.0.clone()).font(LABEL_BOLD).size(16.5).line_height(1.25);
        let word = container(word.color(l.p.ink)).center_x(Fill).clip(true);
        let r = mouse_area(column![pic, word].spacing(6).width(cell)).on_press(mood_msg(d, i));
        wave(r.interaction(iced::mouse::Interaction::Pointer)).into()
    });
    table(cards.collect(), n, cell, gap, 26.0)
}
/// The moods as words, on the page of one of them.
fn mood_words<'a>(app: &'a App, d: &Day) -> El<'a> {
    let l = &app.look;
    let all = d.moods.iter().enumerate().map(|(i, (name, key))| {
        let on = !d.mood.is_empty() && *key == d.mood;
        let (ground, ink) = if on { (l.p.ink, l.p.paper) } else { (l.p.paper_lift, l.p.ink) };
        let word = label(name.clone()).font(LABEL_BOLD).size(16.0).line_height(1.25);
        let word = link(word, ink, if on { ink } else { l.accent }, mood_msg(d, i));
        container(word).padding([9, 15]).style(plate_bare(ground, 1.0)).into()
    });
    row(all.collect::<Vec<_>>()).spacing(12).wrap().vertical_spacing(12).into()
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let head = |name: &str, about: About, way: &Option<Message>, body: El<'a>| -> El<'a> {
        let all = column![led(app, title(app, name), about, way), body].spacing(28);
        container(all).padding([0.0, edge]).into()
    };
    let mut all = column![].spacing(76).width(Fill);
    if !d.mood.is_empty() {
        let all = column![mood_words(app, d)].push(d.has_more(app).then(|| d.more(app)));
        let all = container(all.spacing(40)).padding(pad(22.0, edge, 0.0, edge));
        return column![nav(app), all].into();
    }
    if !d.recent.is_empty() {
        let body = pieces(app, &d.recent, w);
        all = all.push(head("Seen lately", About::Things, &d.ways.recent, body));
    }
    if !d.mixes.1.is_empty() {
        let own = d.mixes.0 == "Your playlists";
        let name = if own { "Your collection" } else { "Hung for you" };
        all = all.push(head(name, About::Lists, &d.ways.mixes, salon(app, &d.mixes.1, w)));
    }
    if !d.artists.is_empty() {
        let body = portraits(app, &d.artists, w);
        all = all.push(head("Portraits", About::People, &d.ways.artists, body));
    }
    if d.songs.1.len() >= 3 {
        all = all.push(head("The catalogue", About::Things, &d.ways.songs, songs(app, d, w)));
    }
    if !d.moods.is_empty() {
        all = all.push(head("The sculpture hall", About::Things, &None, moods(app, d, w)));
    }
    if d.fresh.1.len() >= 2 {
        let body = pieces(app, &d.fresh.1, w);
        all = all.push(head("New in the museum", About::Things, &d.ways.fresh, body));
    }
    if d.has_more(app) {
        all = all.push(container(d.more(app)).padding([0.0, edge]));
    }
    column![hero(app, full, edge), space().height(20), all].into()
}

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let room_ = app.size.height - top() - if app.pb.now.is_some() { foot() } else { 0.0 };
    let left_w = (full * 0.27).clamp(240.0, 400.0).round();
    // The keys below must be there without scrolling.
    let px = left_w.min(room_ - 260.0).round();
    let pic = (px >= 90.0).then(|| {
        let art = plain_art(app, list.art, inside(px), 0.0, "playlist");
        hung(l, (px, px), Padding::ZERO, 0.7, 0.0).with(art)
    });
    let (size, lines) = fits(list.title, (left_w, 104.0), 3, 54.0);
    let words = column![
        name(app, list.title, size.max(27.0), lines),
        label(list.meta.clone()).size(16.0).color(quiet(app)).fill()
    ]
    .spacing(8);
    let mix_ = Message::PlayFrom(None, Some(true));
    let keys = row![
        play_key(app, "play", 68.0, Message::PlayFrom(None, Some(false))),
        sign("shuffle", 23.0, l.p.ink, l.accent, mix_),
        list.more(app),
    ]
    .spacing(12)
    .align_y(Center);
    let filter = super::super::media::filter(app, "Find a song");
    let left = column![space().height(16)].push(pic).push(space().height(8));
    let left = left.push(words).push(keys).push(filter).spacing(14).width(left_w);
    let gap = (full * 0.045).clamp(26.0, 72.0);
    let w = full - 2.0 * edge - left_w - gap;
    let h = 66.0;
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
    let size = (w * 0.05).clamp(30.0, 66.0);
    let long = w.min(1600.0);
    // Somebody walks along with what is typed.
    let typed = app.search.query.chars().count() as f32;
    let hint = "What would you like to see?";
    let chars = if typed > 0.0 { typed } else { hint.chars().count() as f32 };
    let tall = size * 0.94;
    let far = (chars * size * 0.47 + tall * 0.7).min(long - tall * 0.3);
    let (rail, inks) = rail(l, false);
    let Rail::Visit { coat, mat, shade, .. } = rail else { return space().into() };
    let paint = move |m: Moment, _: &[Size]| {
        let p = [tall * 0.26 + (far - tall * 0.26) * m.drawn, 0.0, -1.0, tall, 1.0, 0.0, 1.0, 0.0];
        scene(Pic::Visit, &p, &[inks[0], inks[1], coat, inks[2], shade, mat])
    };
    let walker = drawn(Pic::Visit, paint).size(long, tall * 1.12).when(0.0, 0.7);
    let line = container(ask(app, size, WALL, hint)).height(size * 1.36);
    let head = stack![
        column![line, space().height(12)],
        container(walker).height(Fill).align_y(iced::Bottom)
    ];
    let head = container(head).padding(pad(8.0, edge, 0.0, edge));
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
            let mut songs = column![].width(Fill).spacing(2);
            for s in f.songs.iter().take(7) {
                let t = Track(s);
                let on = app.pb.now.as_ref().is_some_and(|n| Track(n).id() == t.id());
                let heart = row_heart(app, &t, (quiet(app), l.accent));
                let one = song(app, &t, None, inside - 36.0, on, 62.0);
                songs = songs.push(song_press(app, s, row![one, heart].align_y(Center)));
            }
            r = r.push(songs.push(more_songs(app, &f)));
            let mut all = column![r].spacing(60);
            if !f.artists.is_empty() {
                let way = found_all(&f.artists, "artists");
                let head = led(app, title(app, "Artists"), About::People, &way);
                all = all.push(column![head, portraits(app, &f.artists, w)].spacing(24));
            }
            if !f.albums.is_empty() {
                let way = found_all(&f.albums, "albums");
                let head = led(app, title(app, "Albums"), About::Things, &way);
                all = all.push(column![head, pieces(app, &f.albums, w)].spacing(26));
            }
            if !f.playlists.is_empty() {
                let way = found_all(&f.playlists, "playlists");
                let head = led(app, title(app, "Playlists"), About::Lists, &way);
                all = all.push(column![head, pieces(app, &f.playlists, w)].spacing(26));
            }
            scrolled(app, all.push(space().height(under(app))).padding(pad(30.0, edge, 0.0, edge)))
        }
    };
    column![head, answer(app, (edge, edge), body)].into()
}
fn best<'a>(app: &'a App, t: &Value, w: f32) -> El<'a> {
    let l = &app.look;
    let title = text(t, "title").to_string();
    let (size, lines) = fits(&title, (w, 104.0), 2, 48.0);
    let pic = hung(l, (w, w), below(100.0), 0.7, 0.0).with(own(app, t, inside(w)));
    let words = column![
        name(app, &title, size.max(26.0), lines),
        label(text(t, "subtitle")).size(16.0).color(quiet(app)).fill()
    ];
    tap_still(app, t, column![pic, words.spacing(6)].spacing(26).width(w))
}

pub fn lyrics(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let h = app.size.height - foot() - top();
    let t = top_song(app);
    let tools = container(lyric_tools(app, l.p.ink, l.accent)).width(Fill).align_x(iced::Right);
    let alone = full < 900.0;
    // In a low window the picture hangs alone, or it would be tiny.
    let low = h < 330.0;
    let choose = film::switch(app, 260.0).filter(|_| !low);
    let space_ = h - 44.0 - if choose.is_some() { 60.0 } else { 0.0 };
    let most = if app.film.showing() { w * 0.42 } else { w * 0.34 };
    let (pic, px) = shown(app, spot::FRONT, &t.art, (most, space_ - if low { 14.0 } else { 90.0 }));
    let inside = w - if alone { 0.0 } else { px + 60.0 };
    let body: El = if sings(app) {
        let size = (inside * 0.092).min(h * 0.135).clamp(30.0, 92.0);
        let less = (size * 0.44).clamp(20.0, 36.0);
        let near = |step: i32, a: f32| {
            let c = alpha(l.p.ink, a);
            sung(app, step, less, WALL, (c, c)).leading(1.15).within(h * 0.15)
        };
        let light = bright(l, 0.8, 0.26);
        let now = sung(app, 0, size, WALL, (l.p.ink, alpha(l.p.ink, 0.28)))
            .leading(1.04)
            .voice(Voice::Lit(light))
            .within(h * 0.52);
        column![
            space().height(Fill),
            container(near(-1, 0.42)).width(Fill),
            container(now).width(Fill),
            container(near(1, 0.78)).width(Fill),
            container(near(2, 0.55)).width(Fill),
            space().height(Fill)
        ]
        .spacing(size * 0.4)
        .width(Fill)
        .into()
    } else {
        container(verses(app)).height(Fill).into()
    };
    let lamps = [edge + inside * 0.3, edge + w - px / 2.0, -9000.0];
    let back = room(l, app.size.height - foot(), lamps, 0.0);
    if alone {
        let all = column![tools, container(body).height(Fill).clip(true)];
        let all = container(all).padding(pad(0.0, edge, 0.0, edge)).height(Fill);
        return stack![column![nav(app), all]].push_under(back).into();
    }
    let words = on_card(app, [&t.title, &t.by, ""], 15.0);
    let words = (!low).then(|| card(l, words, px.min(230.0)));
    let pic = column![to_stage(pic, Message::Poster)].push(words).push(choose).spacing(22);
    let words = container(body).width(Fill).height(Fill).clip(true);
    let all = row![words, container(pic).height(Fill).align_y(Center)].spacing(60);
    let all = container(column![tools.height(44), all]).padding([0.0, edge]).height(Fill);
    stack![column![nav(app), all]].push_under(back).into()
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
    // The wall ends here, and everybody stands a little further down on the floor.
    let deep = (h * 0.2).clamp(92.0, 230.0).round();
    let board = (h * 0.021).clamp(9.0, 24.0).round();
    let high = h - deep;
    let tall = (h * 0.185).clamp(56.0, 210.0).round();
    let feet = high + board + (deep - board) * 0.24;
    let song =
        container(walk(app, tall, false)).padding([0.0, edge - (tall * 0.26).clamp(8.0, 44.0)]);
    let song = column![space().height(feet - tall), song];
    let ink = l.p.ink;
    let times = row![
        label(time(app.pb.shown_position())).font(LABEL).size(18.0).color(ink),
        space::horizontal(),
        label(time(app.pb.duration)).font(LABEL).size(18.0).color(ink)
    ];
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
    // What hangs on the wall ends above the head of whoever walks past.
    let clear = feet - tall - top();
    if w < if low { 600.0 } else { 860.0 } {
        let d = if low { 54.0 } else { 74.0 };
        let (size, lines) = fits(&t.title, (w, 96.0), if low { 1 } else { 2 }, 58.0);
        let size = size.max(26.0);
        let words = column![
            name(app, &t.title, size, lines),
            label(t.by.clone()).size(17.0).color(quiet(app)).fill()
        ]
        .spacing(4);
        let gaps = if low { 8.0 } else { 18.0 };
        let below = d + size * lines + 30.0 + 3.0 * gaps + 8.0;
        let below = below + if choose.is_some() { 46.0 } else { 0.0 };
        let (pic, px) = shown(app, spot::FRONT, &t.art, (w, (clear - below).max(70.0)));
        let keys = if w < 420.0 {
            row![main(d).spacing(4), space::horizontal(), rest()]
        } else {
            row![main(d).spacing(14), space::horizontal(), rest().spacing(8)]
        };
        let pic = container(to_stage(pic, open)).center_x(Fill);
        let all = column![pic, rolled(app, words), keys.align_y(Center)]
            .push(choose)
            .spacing(gaps)
            .padding([0.0, edge]);
        let all = column![nav(app), container(all).height(clear).align_y(Center)];
        let low = column![space().height(Fill), times].padding(pad(0.0, edge, 14.0, edge));
        let lamps = [full * 0.5 - px, full * 0.5, full * 0.5 + px];
        let all = stack![all.height(Fill), song, low].height(Fill);
        return all.push_under(room(l, high, lamps, board)).into();
    }
    let film = app.film.showing();
    let most = if film { w * 0.5 } else { w * 0.38 };
    let (pic, px) = shown(app, spot::FRONT, &t.art, (most, clear - 20.0));
    let gap = 34.0;
    let next_px = (px * 0.6).min(330.0);
    let next = (w >= 1180.0 && !film && clear >= 400.0).then(|| next_one(app, next_px)).flatten();
    let mut taken = px;
    let mut right = row![to_stage(pic, open)].spacing(gap).align_y(Center);
    if w >= 1000.0 {
        let album = app.pb.now.as_ref().map(|n| text(n, "album").to_string()).unwrap_or_default();
        let state = if app.playing() { "Now on view" } else { "Closed for a moment" };
        let words = card(l, on_card(app, [&t.by, &album, state], 15.0), 176.0);
        let tall = if film { px * 0.6 } else { px };
        right = right.push(container(words).height(tall).align_y(iced::Bottom));
        taken += gap + 176.0;
    }
    let mut far = -9000.0;
    if let Some(next) = next {
        right = right.push(next);
        taken += gap + next_px;
        far = edge + w - next_px / 2.0;
    }
    let left_w = w - taken - 50.0;
    let d = if low { 58.0 } else { 80.0 };
    let more = if choose.is_some() { 60.0 } else { 0.0 };
    let two = left_w < 430.0;
    let spare = clear - d - 100.0 - more - if two { 50.0 } else { 0.0 };
    let (size, lines) = fits(&t.title, (left_w, spare), if low { 2 } else { 3 }, 170.0);
    let size = size.max(28.0);
    let words = column![
        name(app, &t.title, size, lines),
        label(t.by.clone()).font(LABEL).size((size * 0.2).clamp(18.0, 28.0)).color(l.p.ink).fill()
    ]
    .spacing((size * 0.12).max(6.0));
    let keys: El = if two {
        column![main(d).spacing(16), rest().spacing(14)].spacing(8).into()
    } else {
        row![main(d).spacing(18), rest().spacing(12)].spacing(26).align_y(Center).into()
    };
    let left = column![rolled(app, words), keys].push(choose);
    let left = left.spacing(if low { 12 } else { 26 }).width(left_w);
    let all = row![left, space::horizontal(), right].align_y(Center).height(clear);
    let all = column![nav(app), container(all).padding([0.0, edge])];
    let own = chosen(app, 56.0).filter(|_| !low);
    let floor = row![times.width(Fill)];
    let floor = column![space().height(Fill)]
        .push(own.map(|c| container(container(c).width(w * 0.3)).center_x(Fill)))
        .push(floor)
        .padding(pad(0.0, edge, 24.0, edge));
    let lamps = [edge + left_w * 0.3, edge + w - taken + px / 2.0, far];
    let all = stack![all.height(Fill), song, floor].height(Fill);
    all.push_under(room(l, high, lamps, board)).into()
}

pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let l = &app.look;
    let t = small(app);
    let low = s.height < 400.0;
    let beside = low && s.width >= 440.0;
    let names = |room: f32, most: f32, middle: bool| {
        let size = fits(&t.title, (room, most), 1, most).0.max(20.0);
        let name = label(t.title.clone()).font(WALL).size(size).line_height(1.1).color(l.p.ink);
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
        let (pic, _) = shown(app, spot::MINI, &t.art, (px, s.height - 44.0));
        let right = column![
            grip(names(s.width - px - 90.0, 32.0, false)),
            walk(app, 40.0, false),
            container(keys(52.0)).center_x(Fill),
            tools
        ]
        .spacing(6)
        .padding(pad(0.0, 16.0, 0.0, 0.0));
        let all = row![grip(container(pic).center_x(px)), right].spacing(18).align_y(Center);
        let all = container(all).height(Fill).align_y(Center).padding(pad(0.0, 0.0, 0.0, 20.0));
        let back = room(l, s.height, [20.0 + px / 2.0, s.width * 0.8, -9000.0], 0.0);
        return stack![all, open].push_under(back).into();
    }
    let edge = 20.0;
    let w = s.width - 2.0 * edge;
    let there = app.film.there() && !low;
    let (d, tall) = if low { (50.0, 36.0) } else { (62.0, 50.0) };
    // From below: the small keys, the large ones, and the edge of the wall.
    let under = 6.0 + small::TOOLS + 8.0 + d + if low { 6.0 } else { 12.0 };
    let (board, stand) = (8.0, 6.0);
    let wall = s.height - under - stand - board;
    let choose = there.then(|| film::switch(app, 170.0)).flatten();
    let rest = 52.0 + tall - stand - board + 26.0 + if choose.is_some() { 48.0 } else { 0.0 };
    let high = wall - rest - 16.0;
    let gap = if low { 8.0 } else { 14.0 };
    let head: El = if high >= 110.0 {
        let (pic, _) = shown(app, spot::MINI, &t.art, (w, high));
        let pic = grip(container(pic).center_x(Fill));
        column![pic, grip(names(w, 34.0, true))].spacing(gap).into()
    } else {
        // Too low for a large picture, so a small one hangs beside the name.
        let pic = framed(app, &t.art, 58.0, "music");
        grip(row![pic, names(w - 58.0 - 50.0, 26.0, false)].spacing(14).align_y(Center))
    };
    let head = column![head].push(choose.map(|f| container(f).center_x(Fill))).spacing(gap);
    let all = column![
        container(head).height(Fill).align_y(Center),
        walk(app, tall, false),
        space().height(if low { 6 } else { 12 }),
        container(keys(d)).center_x(Fill),
        space().height(8),
        tools
    ];
    let all = container(all).padding(pad(14.0, edge, 6.0, edge)).height(Fill).width(Fill);
    let lamps = [s.width * 0.5, -9000.0, -9000.0];
    let floor = mix(hall(l).floor, l.p.paper, 0.2);
    let back = room(l, wall, [-9000.0, lamps[0], -9000.0], board).ink(1, floor);
    stack![all, open].push_under(back).into()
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
    (s.height - 44.0).min(s.width - 270.0).max(100.0).round()
}

/// The lamps go out between two songs.
pub fn lamps(app: &App, song: &str) -> flourish::Flourish {
    let l = &app.look;
    let dark = alpha(Color::BLACK, if l.paper_dark() { 0.5 } else { 0.4 });
    flourish::lamps(song, [dark, bright(l, 0.3, 0.12)])
}
