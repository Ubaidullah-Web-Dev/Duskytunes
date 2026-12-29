//! Pool: a swimming pool seen from above. Covers float on the water or lie as towels beside it, and
//! somebody swims along a lane for as long as the song lasts.

use super::*;
use crate::face::{Basin, LANE, LANE_BOLD, SWIM};
use crate::theme::hex;
use crate::widgets::drawn::{drawn, Drawn, Moment};
use crate::widgets::scene::{flood, scene, Kind as Pic};
use iced::widget::column;
use iced::{Padding, Point, Size};

/// How wide the white stones along the water are.
const EDGE: f32 = 14.0;
/// Far enough outside to be out of sight.
const OUT: f32 = -80.0;

pub fn basin(l: &Look) -> Basin {
    face::basin(l.p.paper, l.p.ink, l.accent)
}
/// The colours for everything that is on the water.
pub fn afloat(l: &Look) -> Look {
    let g = basin(l);
    let mut w = l.clone();
    w.t.p.paper = g.water;
    w.t.p.paper_lift = g.deep;
    w.t.p.ink = g.white;
    w.t.p.ink_dim = pale(&g);
    w.t.p.sun = g.sun;
    w.accent = g.sun;
    w
}
fn pale(g: &Basin) -> Color {
    alpha(g.white, 0.88)
}
/// The board that plays, and the sign on it.
pub fn board(l: &Look) -> (Color, Color) {
    let g = basin(l);
    (g.white, Color { a: 1.0, ..if g.night { g.deep } else { g.line } })
}
fn board_key<'a>(app: &App, name: &'static str, d: f32, msg: Message) -> El<'a> {
    sealed(&app.look, name, d, Some(board(&app.look)), msg)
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
    label(s).font(SWIM).size(size).line_height(1.1).color(ink).fill().into()
}
/// The largest size at which this fits, and in how many lines.
fn fits(s: &str, (w, h): (f32, f32), lines: usize, most: f32) -> (f32, f32) {
    let chars = s.chars().count().max(1) as f32;
    let word = s.split_whitespace().map(|w| w.chars().count()).max().unwrap_or(1) as f32;
    (1..=lines.max(1))
        .map(|n| {
            let n = n as f32;
            let room = if n > 1.0 { n * 0.8 } else { 1.0 };
            let size = (w * room / (chars * 0.5)).min(w / (word * 0.55));
            (size.min(h / n).min(most), n)
        })
        .fold((0.0, 1.0), |best, one| if one.0 > best.0 + 1.0 { one } else { best })
}
fn name<'a>(s: &str, size: f32, lines: f32, ink: Color) -> El<'a> {
    let words = big(s.to_string(), size, SWIM, 1.0, ink, lines);
    container(words).padding(pad(0.0, 0.0, 0.0, -size * 0.03)).into()
}

// ---- water and stone ----

/// `calm`: how far to the right and down there are words, where the light is faint. `up`: how deep the
/// shadow of the edge above it is.
pub fn sea(app: &App, (right, down): (f32, f32), up: f32) -> Scene {
    let g = basin(&app.look);
    flood(app.playing() && !crate::widgets::fade::still());
    let k = if g.night { 0.5 } else { 0.62 };
    let p = [56.0, right, down, k, 0.0, 0.0, f32::from(g.night), up];
    scene(Pic::Water, &p, &[g.water, g.deep, g.line, g.light]).live(app.playing())
}
/// Stone that keeps this far from the left, upper, right and lower edge.
fn stone(l: &Look, at: [f32; 4], round: f32, wet: f32) -> Scene {
    let g = basin(l);
    let [a, b, c, d] = at;
    let joint = alpha(g.joint, if g.night { 0.7 } else { 0.62 });
    scene(Pic::Deck, &[a, b, c, d, round, EDGE, 148.0, wet], &[l.p.paper, joint, g.edge, g.shade])
}
/// Behind the pages that all interfaces share.
pub fn beside_it(app: &App) -> El<'_> {
    stone(&app.look, [OUT; 4], 0.0, 0.0).into()
}
/// The whole window is water.
pub fn ground(app: &App) -> El<'_> {
    sea(app, (app.size.width, app.size.height), 0.0).into()
}
/// Something that stands on the stone, with an edge where there is water above or below it.
fn ashore<'a>(app: &App, all: impl Into<El<'a>>, up: bool, down: bool) -> El<'a> {
    let edge = |on: bool| if on { 0.0 } else { OUT };
    let under = stone(&app.look, [OUT, edge(up), OUT, edge(down)], 0.0, 1.0);
    stack![all.into()].push_under(under).into()
}
/// A strip of water with an edge of white stones below it.
fn strip<'a>(app: &App, high: f32, all: impl Into<El<'a>>) -> El<'a> {
    let edge = stone(&app.look, [OUT, high - EDGE, OUT, OUT], 0.0, 0.0);
    let water = sea(app, (app.size.width, high), 0.0);
    stack![all.into()].push_under(edge).push_under(water).height(high).into()
}

/// A picture on an air bed.
struct Raft<'a> {
    bed: Drawn<'a>,
    off: f32,
}
fn rim(px: f32) -> f32 {
    (px * 0.045).clamp(4.0, 20.0).round()
}
fn bed(g: &Basin) -> [Color; 4] {
    let air = if g.night { mix(g.white, g.deep, 0.1) } else { hex("#fdfbf6") };
    [air, alpha(g.red, 0.9), g.shade, g.light]
}
/// `angle`: how far it is turned. `sways`: it does so all the time, as long as the song plays.
fn raft<'a>(
    l: &Look,
    (w, h): (f32, f32),
    (angle, sways): (f32, Option<bool>),
    near: Padding,
    late: f32,
) -> Raft<'a> {
    let thick = rim(w.min(h));
    // Names stand close below the small ones.
    let k = if w < 300.0 { 0.12 } else { 0.17 };
    let room = (w.min(h) * k).clamp(16.0, 72.0).round();
    let inks = bed(&basin(l));
    let turned = move |m: Moment| {
        let t = m.turned;
        angle + if angle == 0.0 { 0.0 } else { 0.014 * (t * 0.8).sin() + 0.008 * (t * 1.9).sin() }
    };
    let paint = move |m: Moment, _: &[Size]| {
        scene(Pic::Raft, &[turned(m), room, thick, m.hot, w, h, m.loud, m.drawn], &inks)
    };
    let bed = drawn(Pic::Raft, paint).size(w, h).near(near).room(room).tilts(turned);
    let bed = match sways {
        Some(on) => bed.flows(on),
        None => bed.turns(false),
    };
    Raft { bed: bed.when(late, 0.8), off: thick }
}
impl<'a> Raft<'a> {
    fn with(self, pic: impl Into<El<'a>>) -> El<'a> {
        self.bed.holds(pic, Point::new(self.off, self.off)).into()
    }
}
/// A turn that always is the same for the same name.
fn askew(name: &str, most: f32) -> f32 {
    let k = (number(name) % 1000) as f32 / 999.0 * 2.0 - 1.0;
    // Never quite straight, or it would look like a mistake.
    (k.signum() * (0.45 + 0.55 * k.abs()) * most).to_radians()
}
/// The cover of the song, or its video.
pub fn shown<'a>(
    app: &App,
    place: &'static str,
    url: &str,
    (w, h): (f32, f32),
    angle: f32,
) -> (El<'a>, f32) {
    let l = &app.look;
    let sways = Some(app.playing());
    if app.film.showing() {
        let long = w.min((h - 16.0) * 16.0 / 9.0 + 16.0).max(60.0).round();
        let high = (long * 9.0 / 16.0).round();
        let e = rim(high);
        let size = (long - 2.0 * e, high - 2.0 * e);
        let film = film::cut_screen(app, place, url, size, 3.0.into());
        return (raft(l, (long, high), (0.0, sways), Padding::ZERO, 0.0).with(film), long);
    }
    // Turned, it needs a little more room.
    let px = (w.min(h) / (1.0 + angle.to_radians().sin().abs())).max(40.0).round();
    let pic = bare_cover(app, place, url, px - 2.0 * rim(px), 3.0);
    (raft(l, (px, px), (angle.to_radians(), sways), Padding::ZERO, 0.0).with(pic), px)
}
/// The song that plays on a small raft, for rows.
pub fn shown_small<'a>(app: &App, name: &'static str, url: &str, px: f32) -> El<'a> {
    let e = (px * 0.055).clamp(2.5, 7.0);
    let [air, ..] = bed(&basin(&app.look));
    let shadow = iced::Shadow {
        color: Color { a: 0.3, ..Color::BLACK },
        offset: iced::Vector::new(px * 0.03, px * 0.07),
        blur_radius: px * 0.12,
    };
    let border = iced::Border { radius: (e * 1.7).into(), ..Default::default() };
    let style = move |_: &iced::Theme| iced::widget::container::Style {
        background: Some(air.into()),
        border,
        shadow,
        ..Default::default()
    };
    container(playing_cover(app, name, url, px - 2.0 * e, e * 0.8)).padding(e).style(style).into()
}
/// A cover that is printed on a towel. With its fringes it is `px` high.
fn towel<'a>(app: &App, pic: El<'a>, px: f32, name: &str, near: Padding) -> Drawn<'a> {
    let l = &app.look;
    let g = basin(l);
    let fringe = (px * 0.05).clamp(5.0, 11.0).round();
    let (w, h) = (px, px - 2.0 * fringe);
    let angle = askew(name, 1.5);
    let seed = (number(name) % 61) as f32;
    let room = 24.0 + fringe;
    let cloth = if g.night { mix(l.p.ink, l.p.paper, 0.16) } else { hex("#fffaf0") };
    let back = mix(face::chord(&l.t, l.accent)[number(name) as usize % 6], Color::WHITE, 0.42);
    let shade = Color { a: if g.night { 0.5 } else { 0.26 }, ..Color::BLACK };
    let inks = [cloth, shade, l.p.paper, back];
    let paint = move |m: Moment, _: &[Size]| {
        scene(Pic::Towel, &[angle, room, m.hot, m.turned, w, h, fringe, seed], &inks)
    };
    let pic = container(pic).width(w).height(h).align_y(Center).clip(true);
    drawn(Pic::Towel, paint)
        .size(w, h)
        .holds(pic, Point::ORIGIN)
        .near(near)
        .room(room)
        .tilts(move |_| angle)
        .turns(false)
}
/// A large cover on the pages that all interfaces share.
pub fn print<'a>(app: &App, url: &str, px: f32, kind: &str) -> El<'a> {
    let pic = plain_art(app, url, px, 0.0, kind);
    let fringe = (px * 0.05).clamp(5.0, 11.0).round();
    let cloth = towel(app, pic, px, url, Padding::ZERO).when(-1.0, 0.5);
    container(cloth).width(px).height(px).padding(pad(fringe, 0.0, fringe, 0.0)).into()
}
/// A ball of the lane rope.
pub fn ball<'a>(l: &Look, d: f32) -> El<'a> {
    let g = basin(l);
    let inner = d * 0.42;
    let white = container(space()).width(inner).height(inner).style(plate_bare(g.white, inner));
    container(white).center(d).style(plate_bare(g.red, d / 2.0)).into()
}

// ---- the song ----

/// `over`: how far the rope runs on over both ends. `strip`: with water of its own.
pub fn rail(l: &Look, over: f32, swims: bool, strip: bool) -> (Rail, [Color; 3]) {
    let pool = basin(l);
    (Rail::Lane { pool, over, swims, strip }, [pool.red, pool.white, pool.line])
}
fn swim(app: &App, h: f32, over: f32) -> El<'_> {
    let (rail, inks) = rail(&app.look, over, true, false);
    seek(app, rail, h, inks)
}
/// On pages that all interfaces share.
pub fn line(app: &App, h: f32) -> El<'_> {
    let wet = app.stage || app.theatre || app.focus || app.mini.is_some();
    let (rail, inks) = rail(&app.look, 0.0, h >= 26.0, !wet);
    seek(app, rail, h.min(72.0), inks)
}
fn clock<'a>(app: &App, size: f32) -> El<'a> {
    let g = basin(&app.look);
    let one = |s: f64, c| label(time(s)).font(LANE_BOLD).size(size).color(c);
    row![one(app.pb.shown_position(), g.white), one(app.pb.duration, pale(&g))]
        .spacing(size * 0.6)
        .align_y(Center)
        .into()
}
fn keys<'a>(app: &'a App, t: &Top, d: f32, room: f32) -> El<'a> {
    let g = basin(&app.look);
    let play = board_key(app, t.icon, d, t.play.clone());
    if app.pb.now.is_none() {
        return play;
    }
    let key = |n: &'static str, msg| sign(n, 25.0, g.white, g.sun, msg);
    let mut r = row![key("previous", call("prev_track")), play, key("next", call("next_track"))]
        .spacing(if room < 360.0 { 8 } else { 18 })
        .align_y(Center)
        .push(like(app, 23.0, (g.white, g.sun, g.sun)));
    if app.pb.duration > 0.0 && room >= 420.0 {
        r = r.push(clock(app, 17.0));
    }
    r.into()
}

// ---- pages ----

/// The strip of water above the pages that all interfaces share.
pub fn nav(app: &App) -> El<'_> {
    let row = container(ways(app)).padding(pad(0.0, 0.0, EDGE, 0.0));
    strip(app, top(), row)
}
fn ways(app: &App) -> El<'_> {
    let g = basin(&app.look);
    let (w, edge) = wide(app);
    let small = w < 600.0;
    let mut r = row![].align_y(Center).spacing(match w {
        w if w < 600.0 => 16.0,
        w if w < 900.0 => 24.0,
        _ => 42.0,
    });
    if !tight(app) {
        let brand = label("Duskytunes").font(SWIM).size(29.0).line_height(1.0);
        r = r.push(link(brand, g.white, g.sun, go(app, Page::Home)));
        r = r.push(space::horizontal());
    }
    for (name, _, page) in PAGES {
        let on = here(app, page);
        let font = if on { LANE_BOLD } else { LANE };
        let word = label(name).font(font).size(if small { 16.0 } else { 18.0 });
        let word = link(word, if on { g.white } else { pale(&g) }, g.sun, go(app, page));
        // A piece of the rope below the one that is taken.
        let dot = |c: Color| container(space()).width(7).height(6).style(plate_bare(c, 3.0));
        let mark: El = if on {
            row![dot(g.red), dot(g.white), dot(g.red)].spacing(1).into()
        } else {
            space().height(6).into()
        };
        r = r.push(column![space().height(10), word, mark].spacing(4).align_x(Center));
    }
    if tight(app) {
        r = r.push(space::horizontal());
    }
    let r = r.push(corner(app, g.white, g.sun));
    container(r).padding([0.0, edge]).height(Fill).width(Fill).align_y(Center).into()
}
/// The same on a page that is in the water itself.
fn ways_on(app: &App) -> El<'_> {
    container(ways(app)).height(top()).into()
}

/// A lane along the lower edge of the window.
pub fn bar(app: &App) -> El<'_> {
    let l = &app.look;
    let g = basin(l);
    let (w, edge) = (app.size.width, side(app.size.width));
    let t = small(app);
    let (ink, hot) = (g.white, g.sun);
    let open = if app.stage { Message::Stage(false) } else { Message::Poster };
    let few = w < 740.0;
    let px = if few { 48.0 } else { 54.0 };
    let e = 3.0;
    let art = bare_cover(app, spot::BAR, &t.art, px - 2.0 * e, 3.0);
    let pic = container(art).padding(e).style(plate_bare(bed(&g)[0], 6.0));
    let words = column![
        label(t.title).font(LANE_BOLD).size(17.0).line_height(1.25).color(ink).fill(),
        label(t.by).size(15.5).line_height(1.25).color(pale(&g)).fill()
    ];
    let words = to_stage(rolled(app, words), open.clone());
    let keys = row![
        back_key(app, 21.0, ink, hot),
        board_key(app, t.icon, if few { 46.0 } else { 52.0 }, toggle_play()),
        sign("next", 21.0, ink, hot, call("next_track")),
    ]
    .spacing(if few { 3 } else { 12 })
    .align_y(Center);
    let more = extras_in(app, w, ink, hot);
    let low: El = if w >= 1000.0 {
        let left = row![to_stage(pic, open), container(words).width(Fill), clock(app, 15.5)];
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
    let song = container(swim(app, 60.0, edge)).padding([0.0, edge]);
    let low = container(low).padding([0.0, edge]).height(Fill).align_y(Center);
    let front = column![space().height(EDGE), song, low, space().height(2)];
    let front = front.height(foot()).width(Fill);
    let above = stone(l, [OUT, OUT, OUT, foot() - EDGE], 0.0, 0.0);
    stack![front]
        .push_under(above)
        .push_under(pattern(app, 0.8))
        .push_under(sea(app, (w, foot()), EDGE))
        .into()
}

/// What comes next waits on a smaller raft.
fn next_one<'a>(app: &'a App, px: f32) -> Option<El<'a>> {
    let (i, it) = coming(app, 1).into_iter().next()?;
    let l = &app.look;
    let g = basin(l);
    let t = Track(it);
    let pic = plain_art(app, &t.thumbnail(), px - 2.0 * rim(px), 3.0, "music");
    let turn = (askew(&t.title(), 5.0), Some(app.playing()));
    let pic = raft(l, (px, px), turn, pad(0.0, 0.0, 80.0, 0.0), 0.3).with(pic);
    let one = |s: String, font, c| label(s).font(font).size(15.0).line_height(1.3).color(c).fill();
    let words = column![
        one("Next in the lane".into(), LANE, pale(&g)),
        one(t.title(), LANE_BOLD, g.white),
        one(t.artists(), LANE, pale(&g))
    ];
    let all = reachable(app, it, column![pic, words.width(px)].spacing(28));
    let next = mouse_area(all).on_press(Message::Call("play_index", json!({ "index": i })));
    Some(next.interaction(iced::mouse::Interaction::Pointer).into())
}

fn hero<'a>(app: &'a App, full: f32, edge: f32) -> El<'a> {
    let g = basin(&app.look);
    let t = top_song(app);
    let w = full - 2.0 * edge;
    let plays = app.pb.now.is_some();
    let space_ = (app.size.height - if plays { foot() } else { 0.0 }).max(320.0);
    let own = chosen_in(app, 56.0, (g.white, g.sun));
    let open = if plays { Message::Poster } else { t.play.clone() };
    let by = |size: f32| label(t.by.clone()).font(LANE).size(size).color(g.white).fill();
    if full < 860.0 {
        let (size, lines) = fits(&t.title, (w, 150.0), 2, 76.0);
        let size = size.max(30.0);
        let choose = film::switch(app, 260.0);
        let rest = lines * size + 30.0 + 80.0 + 3.0 * 18.0 + 56.0;
        let rest = rest + if choose.is_some() { 50.0 } else { 0.0 };
        let high = (space_ - rest - top()).clamp(150.0, w * 0.94);
        let (pic, _) = shown(app, spot::FRONT, &t.art, (w * 0.92, high), 4.0);
        let words = column![name(&t.title, size, lines, g.white), by(18.0)].spacing(6);
        let words =
            column![rolled(app, words), keys(app, &t, 70.0, w)].push(choose).push(own).spacing(18);
        let pic = container(to_stage(pic, open)).center_x(Fill);
        let all = column![pic, words].spacing(30).padding(pad(6.0, edge, 34.0, edge));
        let back = sea(app, (0.0, 0.0), 0.0).with(4, top() + 8.0);
        return stack![column![ways_on(app), all]].push_under(back).into();
    }
    // The stone should be seen below it.
    let high = if space_ >= 640.0 { (space_ - 104.0).min(900.0) } else { space_ };
    let film = app.film.showing();
    let there = high - top() - 30.0;
    let gap = 44.0;
    let most = if film { w * 0.5 } else { w * 0.4 };
    let (pic, px) = shown(app, spot::FRONT, &t.art, (most, there - 34.0), 5.0);
    let next_px = (px * 0.46).min(230.0).round();
    let next = (w >= 1180.0 && !film && there >= 420.0).then(|| next_one(app, next_px)).flatten();
    let mut taken = px;
    let mut right = row![].spacing(gap).align_y(iced::Bottom);
    if let Some(next) = next {
        right = right.push(container(next).padding(pad(0.0, 0.0, 6.0, 0.0)));
        taken += gap + next_px;
    }
    let right = right.push(to_stage(pic, open)).push(space().width(px * 0.03));
    let left_w = w - taken - 56.0 - px * 0.03;
    let switch = film::switch(app, 260.0).filter(|_| high >= 420.0);
    let d = if high < 400.0 { 62.0 } else { 78.0 };
    let spare = there - d - 28.0 - 34.0 - 86.0
        + if switch.is_some() { -54.0 } else { 0.0 }
        + if own.is_some() { -78.0 } else { 0.0 };
    let (size, lines) = fits(&t.title, (left_w, spare), 3, 160.0);
    let size = size.max(34.0);
    let words = column![name(&t.title, size, lines, g.white), by((size * 0.2).clamp(19.0, 27.0))]
        .spacing((size * 0.12).max(8.0));
    let hello = label(t.hello).font(LANE).size(20.0).color(pale(&g));
    let left = column![hello, rolled(app, words), keys(app, &t, d, left_w)]
        .push(switch)
        .push(own)
        .spacing(if high < 460.0 { 10 } else { 20 })
        .width(left_w);
    let all = row![left, space::horizontal(), right].align_y(Center).height(there);
    let all = container(all).padding([0.0, edge]);
    let back = sea(app, (edge + left_w, high), 0.0).with(4, top() + 6.0).with(5, high - 26.0);
    stack![column![ways_on(app), all]].push_under(back).height(high).into()
}

fn below(h: f32) -> Padding {
    pad(0.0, 0.0, h, 0.0)
}
fn words_of<'a>(it: &Value, ink: Color, dim: Color, w: f32) -> El<'a> {
    let person = text(it, "kind") == "artist";
    let by = if person { "Artist" } else { text(it, "subtitle") };
    let name = label(text(it, "title")).font(LANE_BOLD).size(16.5).line_height(1.28);
    column![
        name.color(ink).fill(),
        label(by.to_string()).size(15.0).line_height(1.28).color(dim).fill()
    ]
    .width(w)
    .into()
}
fn grid<'a>(all: &[Value], w: f32, one: impl Fn(&Value, f32, f32) -> El<'a>) -> El<'a> {
    let gap = 34.0;
    let (n, cell) = columns(w, 168.0, gap, 6);
    let some = if n >= 4 { n } else { (n * 2).max(2) };
    let cards = all.iter().take(some).enumerate();
    let cards = cards.map(|(i, it)| one(it, cell, 0.09 * (i % n) as f32));
    table(cards.collect(), n, cell, gap, 34.0)
}
/// Towels on the stone.
fn towels<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    grid(all, w, |it, px, late| {
        let pic = if text(it, "kind") == "artist" {
            container(buoy(app, it, px * 0.76, late)).center(px).into()
        } else {
            let pic = plain_art(app, text(it, "thumbnail"), px, 0.0, "music");
            let name = text(it, "title");
            let back = mix(
                face::chord(&l.t, l.accent)[number(name) as usize % 6],
                Color::WHITE,
                if l.paper_dark() { 0.1 } else { 0.42 },
            );
            let cloth = towel(app, pic, px, name, below(70.0)).unrolls(back).when(late, 0.75);
            let fringe = (px * 0.05).clamp(5.0, 11.0).round();
            El::from(container(cloth).padding(pad(fringe, 0.0, fringe, 0.0)))
        };
        let words = words_of(it, l.p.ink, quiet(app), px);
        tap_still(app, it, column![pic, words].spacing(12).width(px))
    })
}
/// Rafts on the water.
fn rafts<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let g = basin(l);
    grid(all, w, |it, px, late| {
        let pic = plain_art(app, text(it, "thumbnail"), px - 2.0 * rim(px), 3.0, "playlist");
        let turn = (askew(text(it, "title"), 2.6), None);
        let pic = raft(l, (px, px), turn, below(80.0), late).with(pic);
        let words = words_of(it, g.white, pale(&g), px);
        tap_still(app, it, column![pic, words].spacing(26).width(px))
    })
}
/// A round portrait in a swim ring.
fn buoy<'a>(app: &App, it: &Value, px: f32, late: f32) -> El<'a> {
    let g = basin(&app.look);
    let thick = (px * 0.115).round();
    let r = px / 2.0 - thick;
    let seed = (number(text(it, "title")) % 100) as f32 * 0.063;
    let shade = Color { a: if g.night { 0.5 } else { 0.28 }, ..Color::BLACK };
    let rope = mix(g.white, app.look.p.ink, if g.night { 0.0 } else { 0.3 });
    let inks = [g.white, g.red, rope, shade];
    let paint = move |m: Moment, _: &[Size]| {
        let turn = seed + m.turned * 0.5 + 1.6 * (1.0 - m.drawn).powi(2);
        scene(Pic::Lifebuoy, &[r, thick, m.hot, m.drawn, turn, 0.0], &inks)
    };
    drawn(Pic::Lifebuoy, paint)
        .size(px, px)
        .holds(cover(app, it, 2.0 * r, r), Point::new(thick, thick))
        .near(below(34.0))
        .room(thick * 0.6 + 16.0)
        .turns(false)
        .when(late, 0.9)
        .into()
}
fn team<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let n = columns(w, 142.0, 14.0, 8).0.min(all.len().max(1));
    let pitch = (w / n as f32).min(260.0).floor();
    let px = (pitch * 0.8).min(204.0).round();
    let cards = all.iter().take(n).enumerate().map(|(i, a)| {
        let pic = container(buoy(app, a, px, 0.08 * i as f32)).center_x(pitch);
        let name = label(text(a, "title")).font(LANE_BOLD).size(16.5).line_height(1.28);
        let name = container(name.color(l.p.ink)).center_x(Fill).padding([0, 8]).clip(true);
        tap_still(app, a, column![pic, name].spacing(20).width(pitch))
    });
    let cards = container(row(cards.collect::<Vec<_>>())).center_x(Fill);
    cards.padding(pad(12.0, 0.0, 0.0, 0.0)).into()
}

/// One line of the list: its number, a small picture, the name, who made it, and how long it is.
fn song<'a>(app: &App, t: &Track, n: Option<usize>, w: f32, plays: bool, h: f32) -> El<'a> {
    let l = &app.look;
    let ink = if plays { l.accent } else { l.p.ink };
    let name = label(t.title()).font(LANE_BOLD).size(16.5).line_height(1.28).color(ink).fill();
    let by = label(t.artists()).size(15.5).line_height(1.28).color(quiet(app)).fill();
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
            let nr = label((n + 1).to_string()).font(LANE_BOLD).size(17.0).line_height(1.0);
            nr.color(quiet(app)).into()
        };
        container(on).center_x(if slim(app) { 28 } else { 40 })
    });
    let pic = artwork(app, &t.thumbnail(), (h - 16.0).min(48.0), 7.0, "music");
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
    let gap = 40.0;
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
            let one = wave(song(app, &t, Some(i), cell, plays, 64.0));
            all = all.push(tap_song(app, &d.songs, i, one));
        }
        all
    };
    row![part(0, half)].push((half < n).then(|| part(half, n))).spacing(gap).into()
}

const POOLS: usize = 8;
/// Every mood is a pool of another shape, and it is filled when it comes into view.
fn moods<'a>(app: &'a App, d: &Day, w: f32) -> El<'a> {
    let l = &app.look;
    let g = basin(l);
    let gap = 22.0;
    let (n, cell) = columns(w, 178.0, gap, 6);
    let some = if n >= 5 { n } else { n * 2 };
    let all: Vec<_> = d.moods.iter().take(some).collect();
    let which = apart(all.iter().map(|m| number(&m.0) as usize % POOLS), POOLS);
    let cards = all.into_iter().zip(which).enumerate().map(|(i, (m, which))| {
        let shade = Color { a: if g.night { 0.5 } else { 0.3 }, ..Color::BLACK };
        let inks = [g.water, g.deep, g.edge, shade, g.light, g.red, l.p.paper];
        let paint = move |m: Moment, _: &[Size]| {
            scene(Pic::Basin, &[which as f32, m.turned, m.hot, m.drawn], &inks)
        };
        let pic = drawn(Pic::Basin, paint)
            .size(cell, (cell * 0.77).round())
            .near(below(34.0))
            .turns(false)
            .when(0.09 * i as f32, 1.3);
        let word = label(m.0.clone()).font(LANE_BOLD).size(17.0).line_height(1.28);
        let word = container(word.color(l.p.ink)).center_x(Fill).clip(true);
        let r = mouse_area(column![pic, word].spacing(8).width(cell)).on_press(mood_msg(d, i));
        wave(r.interaction(iced::mouse::Interaction::Pointer)).into()
    });
    table(cards.collect(), n, cell, gap, 28.0)
}
/// The moods as words on the water, on the page of one of them.
fn mood_words<'a>(app: &'a App, d: &Day) -> El<'a> {
    let g = basin(&app.look);
    let (white, sign) = board(&app.look);
    let all = d.moods.iter().enumerate().map(|(i, (name, key))| {
        let on = !d.mood.is_empty() && *key == d.mood;
        let (ground, ink) = if on { (white, sign) } else { (alpha(g.deep, 0.62), g.white) };
        let word = label(name.clone()).font(LANE_BOLD).size(16.0).line_height(1.25);
        let word = link(word, ink, if on { ink } else { g.sun }, mood_msg(d, i));
        container(word).padding([9, 16]).style(plate_bare(ground, 12.0)).into()
    });
    row(all.collect::<Vec<_>>()).spacing(10).wrap().vertical_spacing(10).into()
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let l = &app.look;
    let g = basin(l);
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let head = |name: &str, about: About, way: &Option<Message>, body: El<'a>| -> El<'a> {
        let all = column![led(app, title(app, name, l.p.ink), about, way), body].spacing(28);
        container(all).padding([0.0, edge]).into()
    };
    if !d.mood.is_empty() {
        let words = container(mood_words(app, d)).padding(pad(8.0, edge, 30.0, edge));
        let up = stack![column![ways_on(app), words]].push_under(sea(app, (full, 900.0), 0.0));
        let more = d.has_more(app).then(|| d.more(app));
        let low = column![].push(more).push(space().height(app.size.height * 0.4)).width(Fill);
        let low = container(low).padding(pad(EDGE + 34.0, edge, 0.0, edge));
        return column![up, ashore(app, low, true, false)].into();
    }
    let part = || column![].spacing(68).width(Fill);
    let laid = |all: iced::widget::Column<'a, Message>, up: bool, down: bool| -> El<'a> {
        let foot = if down { EDGE + 44.0 } else { 30.0 };
        ashore(app, all.padding(pad(EDGE + 36.0, 0.0, foot, 0.0)), up, down)
    };
    let mut page = column![hero(app, full, edge)];
    let mut low = part();
    if !d.recent.is_empty() {
        let body = towels(app, &d.recent, w);
        let all = head("Played lately", About::Things, &d.ways.recent, body);
        // The next pool begins below them.
        if d.mixes.1.is_empty() {
            low = low.push(all);
        } else {
            page = page.push(laid(part().push(all), true, true));
        }
    }
    if !d.mixes.1.is_empty() {
        let own = d.mixes.0 == "Your playlists";
        let name = if own { "Your playlists" } else { "Out on the water" };
        let head = led(app, title(app, name, g.white), About::Lists, &d.ways.mixes);
        let all = column![head, rafts(app, &d.mixes.1, w)].spacing(32);
        let all = container(all).padding(pad(46.0, edge, 50.0, edge));
        page = page.push(stack![all].push_under(sea(app, (w * 0.4, 70.0), 12.0)));
    }
    if !d.artists.is_empty() {
        let body = team(app, &d.artists, w);
        low = low.push(head("The swim team", About::People, &d.ways.artists, body));
    }
    if d.songs.1.len() >= 3 {
        low = low.push(head("A few laps", About::Things, &d.ways.songs, songs(app, d, w)));
    }
    if !d.moods.is_empty() {
        low = low.push(head("Pick a pool", About::Things, &None, moods(app, d, w)));
    }
    if d.fresh.1.len() >= 2 {
        let body = towels(app, &d.fresh.1, w);
        low = low.push(head("New by the pool", About::Things, &d.ways.fresh, body));
    }
    if d.has_more(app) {
        low = low.push(container(d.more(app)).padding([0.0, edge]));
    }
    page.push(laid(low, true, false)).into()
}

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    let l = &app.look;
    let g = basin(l);
    let (full, edge) = wide(app);
    let room = app.size.height - top() - if app.pb.now.is_some() { foot() } else { 0.0 };
    let left_w = (full * 0.27).clamp(240.0, 400.0).round();
    let gap = (full * 0.06).clamp(40.0, 88.0);
    let h = 64.0;
    let alone = full - 2.0 * edge < left_w + gap + 420.0;
    let w = full - 2.0 * edge - left_w - gap;
    let right = list.rows(app, h, |i| {
        let t = list.song(i);
        let on = list.plays(app, i);
        let heart = row_heart(app, &t, (quiet(app), l.accent));
        let r = row![song(app, &t, Some(i), w - 36.0, on, h), heart].align_y(Center);
        list.press(app, i, container(hovered_row(l, r)).height(h))
    });
    if alone {
        let all = beside(app, &list, left_w, gap, 20.0, space().into(), right);
        let all = container(all).height(Fill).width(Fill);
        let all = column![nav(app), all];
        return stack![all].push_under(stone(l, [OUT; 4], 0.0, 0.0)).into();
    }
    // The keys below must be there without scrolling.
    let px = ((left_w - 36.0).min(room - 290.0) / 1.04).round();
    let pic = (px >= 90.0).then(|| {
        let art = plain_art(app, list.art, px - 2.0 * rim(px), 3.0, "playlist");
        let turn = ((-3.0f32).to_radians(), Some(app.playing()));
        let pic = raft(l, (px, px), turn, Padding::ZERO, 0.0).with(art);
        container(pic).padding(pad(14.0, 0.0, 22.0, 16.0))
    });
    let (size, lines) = fits(list.title, (left_w, 104.0), 3, 54.0);
    let words = column![
        name(list.title, size.max(27.0), lines, g.white),
        label(list.meta.clone()).size(16.0).color(pale(&g)).fill()
    ]
    .spacing(8);
    let mix_ = Message::PlayFrom(None, Some(true));
    let keys = row![
        board_key(app, "play", 66.0, Message::PlayFrom(None, Some(false))),
        sign("shuffle", 23.0, g.white, g.sun, mix_),
        list.more_on(app, &afloat(l)),
    ]
    .spacing(12)
    .align_y(Center);
    let filter = super::super::media::filter(app, "Find a song");
    let left = column![space().height(10)].push(pic);
    let left = left.push(words).push(keys).push(filter).spacing(14).width(left_w);
    let all = beside(app, &list, left_w, gap, 26.0, left.into(), right);
    let all = column![ways_on(app), container(all).height(Fill).width(Fill)];
    let from = edge + left_w + gap * 0.42;
    let deck = stone(l, [from, top(), OUT, OUT], 34.0, 1.0);
    let water = sea(app, (from, app.size.height), 0.0);
    stack![all].push_under(deck).push_under(water).into()
}

pub fn search(app: &App) -> El<'_> {
    let l = &app.look;
    let g = basin(l);
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let size = (w * 0.05).clamp(30.0, 66.0);
    // Somebody swims along with what is typed.
    let typed = app.search.query.chars().count() as f32;
    let hint = "What are you looking for?";
    let chars = if typed > 0.0 { typed } else { hint.chars().count() as f32 };
    let tall = (size * 1.15).max(48.0);
    let long = tall * 1.5;
    let far = edge + (chars * size * 0.47 + long * 0.8).min(w - long * 0.2);
    let one = (tall * 0.17).clamp(8.0, 15.0);
    let paint = move |m: Moment, _: &[Size]| {
        let x = edge + (far - edge) * m.drawn;
        let rope = tall - one * 2.0;
        let p = [x, 0.0, -1.0, 1.0, 0.0, rope, rope * 0.46, long];
        let rest = alpha(g.white, 0.8);
        scene(Pic::Lane, &p, &[g.red, g.white, g.line, rest, g.skin, g.suit, g.white, g.shade])
    };
    let lane = drawn(Pic::Lane, paint).size(Fill, tall).when(0.0, 0.8);
    let line = container(ask(app, size, SWIM, hint)).height(size * 1.36).padding([0.0, edge]);
    let head = column![ways_on(app), space().height(6), line, lane, space().height(12)];
    let head = stack![head].push_under(sea(app, (full, 900.0), 0.0));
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
            let name = |s: &str| title(app, s, l.p.ink);
            if !f.artists.is_empty() {
                let way = found_all(&f.artists, "artists");
                let head = led(app, name("Artists"), About::People, &way);
                all = all.push(column![head, team(app, &f.artists, w)].spacing(24));
            }
            if !f.albums.is_empty() {
                let way = found_all(&f.albums, "albums");
                let head = led(app, name("Albums"), About::Things, &way);
                all = all.push(column![head, towels(app, &f.albums, w)].spacing(26));
            }
            if !f.playlists.is_empty() {
                let way = found_all(&f.playlists, "playlists");
                let head = led(app, name("Playlists"), About::Lists, &way);
                all = all.push(column![head, towels(app, &f.playlists, w)].spacing(26));
            }
            scrolled(app, all.push(space().height(under(app))).padding(pad(34.0, edge, 0.0, edge)))
        }
    };
    let low = answer(app, (edge, edge), body);
    let low = container(low).padding(pad(EDGE, 0.0, 0.0, 0.0)).height(Fill).width(Fill);
    column![head, ashore(app, low, true, false)].into()
}
fn best<'a>(app: &'a App, t: &Value, w: f32) -> El<'a> {
    let l = &app.look;
    let title = text(t, "title").to_string();
    let (size, lines) = fits(&title, (w, 104.0), 2, 48.0);
    let pic: El = if text(t, "kind") == "artist" {
        container(buoy(app, t, w * 0.86, 0.0)).center_x(w).padding([14, 0]).into()
    } else {
        let pic = plain_art(app, text(t, "thumbnail"), w, 0.0, "music");
        let cloth = towel(app, pic, w, &title, below(90.0));
        container(cloth.when(0.0, 0.6)).padding(pad(11.0, 0.0, 11.0, 0.0)).into()
    };
    let words = column![
        name(&title, size.max(26.0), lines, l.p.ink),
        label(text(t, "subtitle")).size(16.0).color(quiet(app)).fill()
    ];
    tap_still(app, t, column![pic, words.spacing(6)].spacing(16).width(w))
}

pub fn lyrics(app: &App) -> El<'_> {
    let l = &app.look;
    let g = basin(l);
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let h = app.size.height - foot() - top();
    let t = top_song(app);
    let tools = container(lyric_tools(app, g.white, g.sun)).width(Fill).align_x(iced::Right);
    let alone = full < 900.0;
    // In a low window the picture floats alone, or it would be tiny.
    let low = h < 330.0;
    let choose = film::switch(app, 260.0).filter(|_| !low);
    let space_ = h - 44.0 - if choose.is_some() { 60.0 } else { 0.0 };
    let most = if app.film.showing() { w * 0.42 } else { w * 0.34 };
    let size = (most, space_ - if low { 14.0 } else { 96.0 });
    let (pic, px) = shown(app, spot::FRONT, &t.art, size, 4.0);
    let inside = w - if alone { 0.0 } else { px + 76.0 };
    let body: El = if sings(app) {
        let size = (inside * 0.092).min(h * 0.135).clamp(30.0, 92.0);
        let less = (size * 0.44).clamp(20.0, 36.0);
        let near = |step: i32, a: f32| {
            let c = alpha(g.white, a);
            sung(app, step, less, SWIM, (c, c)).leading(1.15).within(h * 0.15)
        };
        let deep = mix(g.water, g.white, 0.42);
        let now = sung(app, 0, size, SWIM, (g.white, deep))
            .leading(1.06)
            .voice(Voice::Surfaces(g.shade))
            .within(h * 0.52);
        column![
            space().height(Fill),
            container(near(-1, 0.6)).width(Fill),
            container(now).width(Fill),
            container(near(1, 0.86)).width(Fill),
            container(near(2, 0.66)).width(Fill),
            space().height(Fill)
        ]
        .spacing(size * 0.4)
        .width(Fill)
        .into()
    } else {
        container(verses(app)).height(Fill).into()
    };
    let back = sea(app, (edge + inside, app.size.height), 0.0);
    if alone {
        let all = column![tools, container(body).height(Fill).clip(true)];
        let all = container(all).padding(pad(0.0, edge, 0.0, edge)).height(Fill);
        return stack![column![ways_on(app), all]].push_under(back).into();
    }
    let one = |s: &str, font, c| {
        label(s.to_string()).font(font).size(17.0).line_height(1.3).color(c).fill()
    };
    let words = column![one(&t.title, LANE_BOLD, g.white), one(&t.by, LANE, pale(&g))];
    let words = (!low).then(|| words.width(px));
    let pic = column![to_stage(pic, Message::Poster)].push(words).push(choose).spacing(28);
    let words = container(body).width(Fill).height(Fill).clip(true);
    let pic = container(pic).height(Fill).align_y(Center).padding(pad(0.0, px * 0.03, 0.0, 0.0));
    let all = row![words, pic].spacing(66);
    let all = container(column![tools.height(44), all]).padding([0.0, edge]).height(Fill);
    stack![column![ways_on(app), all]].push_under(back.with(4, top() + 6.0)).into()
}

pub fn player(app: &App) -> El<'_> {
    let g = basin(&app.look);
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let h = app.size.height;
    let t = top_song(app);
    let open = Message::Stage(false);
    let key = |n: &'static str, size: f32, msg| sign(n, size, g.white, g.sun, msg);
    let low = h < 600.0;
    let choose = film::switch(app, 260.0);
    let lane = (h * 0.19).clamp(58.0, 190.0).round();
    let foot = 46.0;
    let clear = h - top() - lane - foot;
    let time_ = |s: f64| label(time(s)).font(LANE_BOLD).size(18.0).color(g.white);
    let times = row![time_(app.pb.shown_position()), space::horizontal(), time_(app.pb.duration)];
    let low_part = column![
        container(swim(app, lane, edge)).padding([0.0, edge]),
        container(times).padding([0.0, edge]).height(foot).align_y(Center)
    ];
    let main = |d: f32| {
        row![
            key("previous", 26.0, call("prev_track")),
            board_key(app, t.icon, d, toggle_play()),
            key("next", 26.0, call("next_track")),
        ]
        .align_y(Center)
    };
    let rest = || {
        row![
            like(app, 23.0, (g.white, g.sun, g.sun)),
            key("mic", 22.0, Message::Stage(true)),
            key("chevron-down", 24.0, Message::Stage(false)),
        ]
        .align_y(Center)
    };
    let lines_ = |right: f32| {
        sea(app, (right, h - foot - lane), 0.0).with(4, top() + 6.0).with(5, top() + clear + 2.0)
    };
    if w < if low { 600.0 } else { 860.0 } {
        let d = if low { 54.0 } else { 74.0 };
        let (size, lines) = fits(&t.title, (w, 96.0), if low { 1 } else { 2 }, 58.0);
        let size = size.max(26.0);
        let words = column![
            name(&t.title, size, lines, g.white),
            label(t.by.clone()).size(17.0).color(pale(&g)).fill()
        ]
        .spacing(4);
        let gaps = if low { 8.0 } else { 18.0 };
        let below = d + size * lines + 36.0 + 3.0 * gaps + 16.0;
        let below = below + if choose.is_some() { 46.0 } else { 0.0 };
        let most = (w * 0.92, (clear - below).max(70.0));
        let (pic, _) = shown(app, spot::FRONT, &t.art, most, 4.0);
        let keys = if w < 420.0 {
            row![main(d).spacing(4), space::horizontal(), rest()]
        } else {
            row![main(d).spacing(14), space::horizontal(), rest().spacing(8)]
        };
        let pic = container(to_stage(pic, open)).center_x(Fill);
        let all =
            column![pic, space().height(gaps * 0.4), rolled(app, words), keys.align_y(Center)]
                .push(choose)
                .spacing(gaps)
                .padding([0.0, edge]);
        let all = container(all).height(clear).align_y(Center);
        return stack![column![ways_on(app), all, low_part]].push_under(lines_(0.0)).into();
    }
    let film = app.film.showing();
    let most = if film { w * 0.52 } else { w * 0.42 };
    let (pic, px) = shown(app, spot::FRONT, &t.art, (most, clear - 34.0), 5.0);
    let gap = 48.0;
    let next_px = (px * 0.46).min(280.0).round();
    let next = (w >= 1180.0 && !film && clear >= 400.0).then(|| next_one(app, next_px)).flatten();
    let mut taken = px * 1.03;
    let mut right = row![].spacing(gap).align_y(iced::Bottom);
    if let Some(next) = next {
        right = right.push(container(next).padding(pad(0.0, 0.0, 6.0, 0.0)));
        taken += gap + next_px;
    }
    let right = right.push(to_stage(pic, open));
    let left_w = w - taken - 56.0;
    let d = if low { 58.0 } else { 80.0 };
    let more = if choose.is_some() { 60.0 } else { 0.0 };
    let two = left_w < 430.0;
    let own = chosen_in(app, 56.0, (g.white, g.sun)).filter(|_| !low);
    let more = more + if own.is_some() { 78.0 } else { 0.0 };
    let spare = clear - d - 124.0 - more - if two { 50.0 } else { 0.0 };
    let (size, lines) = fits(&t.title, (left_w, spare), if low { 2 } else { 3 }, 180.0);
    let size = size.max(28.0);
    let by = label(t.by.clone()).font(LANE).size((size * 0.2).clamp(18.0, 28.0));
    let words = column![name(&t.title, size, lines, g.white), by.color(g.white).fill()]
        .spacing((size * 0.1).max(6.0));
    let keys: El = if two {
        column![main(d).spacing(16), rest().spacing(14)].spacing(8).into()
    } else {
        row![main(d).spacing(18), rest().spacing(12)].spacing(26).align_y(Center).into()
    };
    let left = column![rolled(app, words), keys].push(choose).push(own);
    let left = left.spacing(if low { 12 } else { 26 }).width(left_w);
    let all = row![left, space::horizontal(), right, space().width(px * 0.03)];
    let all = container(all.align_y(Center).height(clear)).padding([0.0, edge]);
    let all = column![ways_on(app), all, low_part];
    stack![all].push_under(lines_(edge + left_w)).into()
}

pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let g = basin(&app.look);
    let t = small(app);
    let low = s.height < 400.0;
    let beside = low && s.width >= 440.0;
    let names = |room: f32, most: f32, middle: bool| {
        let size = fits(&t.title, (room, most), 1, most).0.max(20.0);
        let name = label(t.title.clone()).font(SWIM).size(size).line_height(1.16).color(g.white);
        let by = label(t.by.clone()).size(if low { 14.5 } else { 15.5 }).color(pale(&g));
        let one = |e: Label| match middle {
            true => container(e).center_x(Fill).clip(true),
            false => container(e.fill()).width(Fill),
        };
        column![one(name), one(by)].spacing(2)
    };
    let keys = |d: f32| {
        row![
            sign("previous", 22.0, g.white, g.sun, call("prev_track")),
            board_key(app, t.icon, d, toggle_play()),
            sign("next", 22.0, g.white, g.sun, call("next_track"))
        ]
        .spacing(18)
        .align_y(Center)
    };
    let open = container(enlarge(g.white, g.sun)).width(Fill).align_x(iced::Right).padding(6);
    if beside {
        let px = mini_px(s);
        let (pic, _) = shown(app, spot::MINI, &t.art, (px, s.height - 40.0), 3.0);
        let right = column![
            grip(names(s.width - px - 90.0, 30.0, false)),
            swim(app, 44.0, 0.0),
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
    let (d, tall) = if low { (48.0, 42.0) } else { (60.0, 62.0) };
    // From below: the small keys, the large ones, and the lane.
    let under = 6.0 + small::TOOLS + 6.0 + d + if low { 4.0 } else { 12.0 };
    let choose = there.then(|| film::switch(app, 170.0)).flatten();
    let rest = 52.0 + tall + 30.0 + if choose.is_some() { 48.0 } else { 0.0 };
    let high = s.height - under - rest - 18.0;
    let gap = if low { 8.0 } else { 16.0 };
    let head: El = if high >= 110.0 {
        let (pic, _) = shown(app, spot::MINI, &t.art, (w * 0.94, high), 4.0);
        let pic = grip(container(pic).center_x(Fill));
        column![pic, grip(names(w, 32.0, true))].spacing(gap).into()
    } else {
        // Too low for a large picture, so a small one floats beside the name.
        let pic = shown_small(app, spot::MINI, &t.art, 58.0);
        grip(row![pic, names(w - 58.0 - 50.0, 26.0, false)].spacing(14).align_y(Center))
    };
    let head = column![head].push(choose.map(|f| container(f).center_x(Fill))).spacing(gap);
    let all = column![
        container(head).height(Fill).align_y(Center),
        swim(app, tall, edge),
        space().height(if low { 4 } else { 12 }),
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

/// Somebody jumps in for a new song.
pub fn dives(app: &App, song: &str) -> flourish::Flourish {
    let g = basin(&app.look);
    let wet = app.stage || app.theatre || app.page() == Page::Home;
    let at = if wet { (0.7, 0.44) } else { (0.5, 1.0 - foot() * 0.5 / app.size.height.max(1.0)) };
    flourish::dives(song, at, [alpha(g.white, 0.95), g.shade])
}
