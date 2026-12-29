//! Piano: a grand piano. The song is a line of brass above its keys, covers stand on the music stand
//! and are mirrored in the lacquer, and playlists are booklets of notes.

use super::*;
use crate::face::{Grand, GRAND, SCORE, SCORE_BOLD};
use crate::widgets::bed::bed;
use crate::widgets::drawn::{drawn, Drawn, Moment};
use crate::widgets::mirror::mirror;
use crate::widgets::scene::{scene, Kind as Pic};
use iced::widget::column;
use iced::{Padding, Point, Size};

/// How far the picture of the music stand reaches over its edges.
const ROOM: f32 = 18.0;
/// How far the ledge reaches out beside what stands on it.
const OUT: f32 = 20.0;

pub fn grand(l: &Look) -> Grand {
    face::grand(l.p.paper, l.p.ink, l.accent)
}
/// The key that plays, and the sign on it.
pub fn key(l: &Look) -> (Color, Color) {
    let g = grand(l);
    (g.brass, g.on_brass)
}
/// A key of the keyboard, for what is chosen: ivory in the evening, ebony by day.
pub fn plate(l: &Look) -> (Color, Color) {
    let g = grand(l);
    if g.night {
        (g.ivory, g.ebony)
    } else {
        (g.ebony, g.ivory)
    }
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
    let size = if slim(app) { 28.0 } else { 37.0 };
    label(s).font(GRAND).size(size).line_height(1.16).color(app.look.p.ink).fill().into()
}
/// The largest size at which this fits, and in how many lines.
fn fits(s: &str, (w, h): (f32, f32), lines: usize, most: f32) -> (f32, f32) {
    let chars = s.chars().count().max(1) as f32;
    let word = s.split_whitespace().map(|w| w.chars().count()).max().unwrap_or(1) as f32;
    (1..=lines.max(1))
        .map(|n| {
            let n = n as f32;
            let room = if n > 1.0 { n * 0.8 } else { 1.0 };
            let size = (w * room / (chars * 0.53)).min(w / (word * 0.58));
            (size.min(h / (n * 1.06)).min(most), n)
        })
        .fold((0.0, 1.0), |best, one| if one.0 > best.0 + 1.0 { one } else { best })
}
fn name<'a>(s: &str, size: f32, lines: f32, ink: Color) -> El<'a> {
    let words = big(s.to_string(), size, GRAND, 1.06, ink, lines);
    container(words).padding(pad(0.0, 0.0, 0.0, -size * 0.025)).into()
}
fn below(h: f32) -> Padding {
    pad(0.0, 0.0, h, 0.0)
}
fn dark(g: &Grand, night: f32, day: f32) -> Color {
    Color { a: if g.night { night } else { day }, ..Color::BLACK }
}

// ---- lacquer ----

/// The lid of the piano, with one soft band of light in it that moves slowly.
fn lacquer(app: &App, much: f32, up: f32) -> Scene {
    let g = grand(&app.look);
    let far = (app.pb.shown_position() * 0.02) as f32;
    let tint = Color { a: 0.5, ..g.brass };
    scene(Pic::Lacquer, &[much, far, f32::from(g.night), up], &[g.lacquer, g.gloss, tint])
}
/// Behind every page.
pub fn ground(app: &App) -> El<'_> {
    lacquer(app, 0.62, 0.0).into()
}
/// Behind the views of the music.
pub fn stage(app: &App) -> El<'_> {
    lacquer(app, 1.0, -0.04).into()
}
/// A round head of brass.
pub fn pin<'a>(l: &Look, d: f32) -> El<'a> {
    let g = grand(l);
    let inner = d * 0.34;
    let hole = container(space()).width(inner).height(inner).style(plate_bare(g.ebony, inner));
    container(hole).center(d).style(plate_bare(g.brass, d / 2.0)).into()
}

// ---- the music stand ----

/// How thick the ledge is below a picture this high.
fn ledge(px: f32) -> f32 {
    (px * 0.032).clamp(6.0, 13.0).round()
}
/// What stands on the ledge. `w` and `h` are its size, `under` is what is seen below the ledge.
fn standing<'a>(l: &Look, all: El<'a>, (w, h): (f32, f32), thick: f32, under: El<'a>) -> El<'a> {
    let g = grand(l);
    let inks = [g.wood, Color { a: 0.55, ..Color::WHITE }, dark(&g, 0.66, 0.3), g.brass];
    let paint = move |m: Moment, _: &[Size]| scene(Pic::Stand, &[ROOM, thick, m.hot], &inks);
    let wood = drawn(Pic::Stand, paint)
        .size(w + 2.0 * OUT, thick)
        .room(ROOM)
        .near(pad(h, 0.0, 0.0, 0.0))
        .when(-1.0, 0.4);
    let up = column![container(all).padding([0.0, OUT]), space().height(thick)];
    let up = up.push(container(under).padding([0.0, OUT]));
    stack![up, container(wood).padding(pad(h, 0.0, 0.0, 0.0))].into()
}
/// The cover on the music stand with its mirror image below, or the video. Gives how wide it is.
fn shown<'a>(
    app: &App,
    place: &'static str,
    url: &str,
    (w, h): (f32, f32),
    mirrored: bool,
) -> (El<'a>, f32) {
    let l = &app.look;
    let g = grand(l);
    let w = w - 2.0 * OUT;
    if app.film.showing() {
        let thick = ledge(h);
        let long = w.min((h - thick - 10.0) * 16.0 / 9.0).max(60.0).round();
        let high = (long * 9.0 / 16.0).round();
        let film = film::cut_screen(app, place, url, (long, high), 2.0.into());
        let all = standing(l, film, (long, high), thick, space().height(10).into());
        return (all, long + 2.0 * OUT);
    }
    let part = if mirrored { 0.24 } else { 0.0 };
    let px = w.min((h - 10.0) / (1.03 + part)).max(40.0).round();
    let thick = ledge(px);
    let low: El = if mirrored {
        let (pic, _, _) = super::super::kit::cover_now(app, place, url, px);
        let see = if g.night { 0.36 } else { 0.3 };
        mirror(pic, px, (px * part).round(), g.lacquer, see).into()
    } else {
        space().height(6).into()
    };
    let pic = bare_cover(app, place, url, px, 2.0);
    (standing(l, pic, (px, px), thick, low), px + 2.0 * OUT)
}
/// The same for rows and other small places.
pub fn shown_small<'a>(app: &App, place: &'static str, url: &str, px: f32) -> El<'a> {
    playing_cover(app, place, url, px, 2.0)
}

/// Booklets of notes. `notes`: how high the strip with the staves below the cover is.
fn booklet<'a>(
    app: &App,
    pic: El<'a>,
    px: f32,
    notes: f32,
    name: &str,
    near: Padding,
) -> Drawn<'a> {
    let l = &app.look;
    let g = grand(l);
    let e = if notes > 0.0 { (px * 0.05).clamp(5.0, 13.0).round() } else { 0.0 };
    let room = 26.0;
    let ribbon = if notes > 0.0 { g.felt } else { Color::TRANSPARENT };
    let seed = Color { r: (number(name) % 97) as f32 / 97.0, ..Color::BLACK };
    let inks = [g.paper, g.print, dark(&g, 0.6, 0.27), ribbon, seed];
    let paint = move |m: Moment, _: &[Size]| {
        scene(Pic::Score, &[room, e, m.hot, m.drawn, px, px, m.turned, notes], &inks)
    };
    drawn(Pic::Score, paint)
        .size(px + 2.0 * e, px + notes + 2.0 * e)
        .holds(pic, Point::new(e, e))
        .near(near)
        .room(room)
        .turns(false)
}
/// A large cover on the pages that all interfaces share.
pub fn print<'a>(app: &App, url: &str, px: f32, kind: &str) -> El<'a> {
    let e = (px * 0.05).clamp(5.0, 13.0).round();
    let inner = px - 2.0 * e;
    let pic = plain_art(app, url, inner, 0.0, kind);
    booklet(app, pic, inner, 0.01, url, Padding::ZERO).when(-1.0, 0.5).into()
}

// ---- the song ----

/// `over`: how far the keys run on over both ends of the line. `keyed`: with keys below it.
pub fn rail(l: &Look, over: f32, keyed: bool) -> (Rail, [Color; 3]) {
    let g = grand(l);
    (Rail::Keys { grand: g, over, keyed }, [g.brass, g.track, g.felt])
}
fn keyboard(app: &App, h: f32, over: f32) -> El<'_> {
    let (rail, inks) = rail(&app.look, over, true);
    seek(app, rail, h, inks)
}
/// On pages that all interfaces share.
pub fn line(app: &App, h: f32) -> El<'_> {
    let (rail, inks) = rail(&app.look, 0.0, h >= 34.0);
    seek(app, rail, h.min(84.0), inks)
}
fn clock<'a>(app: &App, size: f32) -> El<'a> {
    let l = &app.look;
    let one = |s: f64, c| label(time(s)).font(SCORE_BOLD).size(size).color(c);
    row![one(app.pb.shown_position(), l.accent), one(app.pb.duration, l.p.ink_dim)]
        .spacing(size * 0.6)
        .align_y(Center)
        .into()
}
fn keys<'a>(app: &'a App, t: &Top, d: f32, room: f32) -> El<'a> {
    let l = &app.look;
    let main = play(app, t.icon, d, t.play.clone());
    if app.pb.now.is_none() {
        return main;
    }
    let key = |n: &'static str, msg| sign(n, 25.0, l.p.ink, l.accent, msg);
    let mut r = row![key("previous", call("prev_track")), main, key("next", call("next_track"))]
        .spacing(if room < 360.0 { 8 } else { 18 })
        .align_y(Center)
        .push(like(app, 23.0, (l.p.ink, l.accent, l.accent)));
    // Otherwise the times stand over the keys.
    if app.pb.duration > 0.0 && room >= 420.0 && large_keys(app).is_none() {
        r = r.push(clock(app, 18.0));
    }
    r.into()
}

// ---- pages ----

/// The black key over a word, and its light side: ivory by night.
fn sharp(l: &Look) -> [Color; 2] {
    let (c, night) = (plate(l).0, grand(l).night);
    match night {
        true => [mix(c, Color::BLACK, 0.2), mix(c, Color::WHITE, 0.4)],
        false => [c, mix(c, Color::WHITE, 0.2)],
    }
}
/// How much lower than the middle of the row the words are.
const UP: f32 = 36.0;
pub fn nav(app: &App) -> El<'_> {
    let l = &app.look;
    let g = grand(l);
    let (w, edge) = wide(app);
    let small = w < 600.0;
    let mut r = row![].align_y(Center).spacing(match w {
        w if w < 600.0 => 16.0,
        w if w < 900.0 => 26.0,
        _ => 44.0,
    });
    if !tight(app) {
        let brand = label("Duskytunes").font(GRAND).size(30.0).line_height(1.0);
        // Everything stands on the line of the words below the key.
        let brand = link(brand, l.p.ink, l.accent, go(app, Page::Home));
        r = r.push(container(brand).padding(pad(UP, 0.0, 0.0, 0.0)));
        r = r.push(space::horizontal());
    }
    for (name, _, page) in PAGES {
        let on = here(app, page);
        let font = if on { SCORE_BOLD } else { SCORE };
        let word = label(name).font(font).size(if small { 17.0 } else { 19.5 }).line_height(1.1);
        let word = link(word, if on { l.accent } else { l.p.ink }, l.accent, go(app, page));
        // A black key hangs in from above over the page that is open, and looks in over a word that is
        // touched.
        let (kw, kh, room) = (15.0, 26.0, 6.0);
        let inks = sharp(l);
        let paint = move |m: Moment, _: &[Size]| {
            let k = 1.0 - (1.0 - m.drawn).powi(3);
            // It goes a little too far first.
            let far = 1.0 + 0.16 * (m.drawn * std::f32::consts::PI).sin();
            let out = if on { k * far } else { (1.0 - k).max(m.hot * 0.46) };
            scene(Pic::Sharp, &[room, out], &inks)
        };
        let wide = name.len() as f32 * 4.0;
        let mark = drawn(Pic::Sharp, paint)
            .size(kw, kh)
            .key(if on { 1 } else { 2 })
            .when(0.0, 0.34)
            .near(Padding { top: UP, right: wide, bottom: 34.0, left: wide })
            .room(room);
        r = r.push(column![mark, word].spacing(9).align_x(Center));
    }
    if tight(app) {
        r = r.push(space::horizontal());
    }
    let icons = container(corner(app, l.p.ink, g.bright)).padding(pad(UP, 0.0, 0.0, 0.0));
    let r = r.push(icons);
    container(r).padding([0.0, edge]).height(top()).width(Fill).align_y(iced::Top).into()
}

/// The row with the buttons, and the keys below it.
const ROW: f32 = 80.0;
const KEYS: f32 = 76.0;
/// How high the keys are at the upper end of the home page.
fn large_keys(app: &App) -> Option<f32> {
    let h = app.size.height;
    let part = if slim(app) { 0.22 } else { 0.28 };
    (h >= 560.0).then(|| (h * part).clamp(140.0, 300.0).round())
}
/// How far they have become the bar that is below every page: it follows the page.
fn small_yet(app: &App) -> f32 {
    let home =
        app.page() == Page::Home && app.home.selected.is_empty() && !app.stage && !app.theatre;
    if !home || large_keys(app).is_none() {
        return 1.0;
    }
    let k = (app.route().media.scroll / 220.0).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// How high the row with the buttons is right now, and the keys.
fn heights(app: &App) -> (f32, f32) {
    let k = small_yet(app);
    let large = large_keys(app).unwrap_or(KEYS);
    ((ROW * k).round(), (large + (KEYS - large) * k).round())
}
pub fn bar_height(app: &App) -> f32 {
    let (up, keys) = heights(app);
    up + keys
}

/// The fallboard along the lower edge of the window, and the keys below it.
pub fn bar(app: &App) -> El<'_> {
    let l = &app.look;
    let g = grand(l);
    let (w, edge) = (app.size.width, side(app.size.width));
    let t = small(app);
    let (ink, hot) = (l.p.ink, l.accent);
    let open = if app.stage { Message::Stage(false) } else { Message::Poster };
    let few = w < 740.0;
    let px = if few { 46.0 } else { 52.0 };
    let pic = bare_cover(app, spot::BAR, &t.art, px, 2.0);
    let words = column![
        label(t.title).font(SCORE_BOLD).size(16.5).line_height(1.22).color(ink).fill(),
        label(t.by).size(16.5).line_height(1.22).color(quiet(app)).fill()
    ];
    let words = to_stage(rolled(app, words), open.clone());
    let keys = row![
        back_key(app, 21.0, ink, hot),
        play(app, t.icon, if few { 48.0 } else { 56.0 }, toggle_play()),
        sign("next", 21.0, ink, hot, call("next_track")),
    ]
    .spacing(if few { 3 } else { 12 })
    .align_y(Center);
    let more = extras_in(app, w, ink, hot);
    let row_: El = if w >= 1000.0 {
        let left = row![to_stage(pic, open), container(words).width(Fill), clock(app, 17.0)];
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
    let large = large_keys(app).unwrap_or(KEYS);
    let song = container(keyboard(app, large.max(KEYS), edge)).padding([0.0, edge]);
    let row_ = container(row_).padding([0.0, edge]).height(ROW).align_y(Center);
    let line = Color { a: if g.night { 0.13 } else { 0.7 }, ..Color::WHITE };
    let shade = iced::Shadow {
        color: dark(&g, 0.5, 0.16),
        offset: iced::Vector::new(0.0, -3.0),
        blur_radius: 18.0,
    };
    let wood =
        container(column![container(space()).width(Fill).height(1).style(plate_bare(line, 0.0))])
            .width(Fill)
            .height(Fill)
            .style(move |_| iced::widget::container::Style {
                background: Some(g.wood.into()),
                shadow: shade,
                ..Default::default()
            });
    // The buttons come up from behind the keys.
    let parts: [El; 4] = [wood.into(), pattern(app, 0.8).into(), row_.into(), song.into()];
    bed(parts, ROW, (large, KEYS), small_yet(app)).into()
}

/// What is played next stands on the ledge as well.
fn next_one<'a>(app: &'a App, px: f32) -> Option<El<'a>> {
    let (i, it) = coming(app, 1).into_iter().next()?;
    let t = Track(it);
    let pic = plain_art(app, &t.thumbnail(), px, 2.0, "music");
    let pic = booklet(app, pic, px, 0.0, &t.title(), Padding::ZERO).when(0.2, 0.6);
    let next = mouse_area(reachable(app, it, pic));
    let next = next.on_press(Message::Call("play_index", json!({ "index": i })));
    Some(next.interaction(iced::mouse::Interaction::Pointer).into())
}
/// The song and the next one side by side on one ledge.
fn pair<'a>(app: &'a App, t: &Top, (w, h): (f32, f32), open: Message) -> (El<'a>, f32) {
    let l = &app.look;
    let g = grand(l);
    if app.film.showing() || w < 520.0 || h < 380.0 || coming(app, 1).is_empty() {
        let (pic, px) = shown(app, spot::FRONT, &t.art, (w, h), h >= 260.0);
        return (to_stage(pic, open), px);
    }
    let (gap, less) = (26.0, 0.5);
    let part = 0.24;
    let px = ((w - 2.0 * OUT - gap) / (1.0 + less)).min((h - 10.0) / (1.03 + part)).round();
    let small = (px * less).round();
    let thick = ledge(px);
    let see = if g.night { 0.36 } else { 0.3 };
    let low = |name: &'static str, url: &str, px: f32| {
        let (pic, _, _) = super::super::kit::cover_now(app, name, url, px);
        mirror(pic, px, (px * part).round(), g.lacquer, see)
    };
    let next_art = coming(app, 1).first().map(|(_, it)| Track(it).thumbnail()).unwrap_or_default();
    let under = row![low(spot::FRONT, &t.art, px), low("next on the stand", &next_art, small)];
    let pic = to_stage(bare_cover(app, spot::FRONT, &t.art, px, 2.0), open);
    let all = row![pic].push(next_one(app, small)).spacing(gap).align_y(iced::Bottom);
    let long = px + gap + small;
    let all = container(all).width(long).height(px);
    (standing(l, all.into(), (long, px), thick, under.spacing(gap).into()), long + 2.0 * OUT)
}

fn hero<'a>(app: &'a App, full: f32, edge: f32) -> El<'a> {
    let l = &app.look;
    let t = top_song(app);
    let w = full - 2.0 * edge;
    let plays = app.pb.now.is_some();
    let there =
        app.size.height - top() - large_keys(app).unwrap_or(if plays { foot() } else { 0.0 });
    let open = if plays { Message::Poster } else { t.play.clone() };
    let by = |size: f32| label(t.by.clone()).size(size).line_height(1.25).color(l.p.ink).fill();
    let hello = |size: f32| label(t.hello.clone()).font(SCORE).size(size).color(l.accent);
    let own = chosen_in(app, 54.0, (l.p.ink, l.accent));
    if full < 860.0 {
        let (size, lines) = fits(&t.title, (w, if slim(app) { 96.0 } else { 130.0 }), 2, 72.0);
        let size = size.max(29.0);
        let choose = film::switch(app, 260.0);
        let rest = lines * size * 1.06 + 196.0 + if choose.is_some() { 58.0 } else { 0.0 };
        let high = (there - rest).clamp(130.0, w * 1.2);
        let (pic, _) = shown(app, spot::FRONT, &t.art, (w, high), true);
        let words = column![name(&t.title, size, lines, l.p.ink), by(18.0)].spacing(5);
        let words =
            column![rolled(app, words), keys(app, &t, 70.0, w)].push(choose).push(own).spacing(18);
        let pic = container(to_stage(pic, open)).center_x(Fill);
        let times = large_keys(app).filter(|_| plays && app.pb.duration > 0.0).map(|_| times(app));
        let all = column![pic, words].spacing(14);
        // They stand right over the ends of the line.
        let all = container(all).height(iced::Shrink);
        let all = column![all].push(times).spacing(16).padding(pad(4.0, edge, 0.0, edge));
        return column![all].push(silent(app, edge)).spacing(34).into();
    }
    let times = large_keys(app).filter(|_| plays && app.pb.duration > 0.0).map(|_| times(app));
    let low = if times.is_some() { 40.0 } else { 0.0 };
    let high = (there - low).clamp(210.0, 900.0);
    // In a low window the bar has the buttons already.
    let keyed = high >= 290.0 || !plays;
    let most = if app.film.showing() { w * 0.54 } else { w * 0.52 };
    let (right, taken) = pair(app, &t, (most, high - 12.0), open);
    let left_w = w - taken - 40.0;
    let switch = film::switch(app, 260.0).filter(|_| high >= 400.0);
    let d = if high < 400.0 { 62.0 } else { 78.0 };
    let spare = high - if keyed { d } else { 0.0 } - 26.0 - 40.0 - 70.0
        + if switch.is_some() { -58.0 } else { 0.0 }
        + if own.is_some() { -76.0 } else { 0.0 };
    let (size, lines) = fits(&t.title, (left_w, spare), 3, 150.0);
    let size = size.max(34.0);
    let words = column![name(&t.title, size, lines, l.p.ink), by((size * 0.2).clamp(20.0, 27.0))]
        .spacing((size * 0.1).max(7.0));
    let left = column![hello(21.0), rolled(app, words)]
        .push(keyed.then(|| keys(app, &t, d, left_w)))
        .push(switch)
        .push(own)
        .spacing(if high < 460.0 { 12 } else { 22 })
        .width(left_w);
    let all = row![left, space::horizontal(), right].align_y(Center).height(high);
    let all = column![all].push(times.map(|t| container(t).height(low).align_y(Center)));
    column![container(all).padding([0.0, edge])].push(silent(app, edge)).into()
}
/// The keys stand on the page while there is no song, and so no bar with them.
fn silent(app: &App, edge: f32) -> Option<El<'_>> {
    let tall = large_keys(app).filter(|_| app.pb.now.is_none())?;
    Some(container(keyboard(app, tall, edge)).padding([0.0, edge]).into())
}
/// Where the song is, and how long it is, over both ends of its line.
fn times(app: &App) -> El<'_> {
    let l = &app.look;
    let one = |s: f64, c| label(time(s)).font(SCORE_BOLD).size(17.5).color(c);
    let (at, all) = (app.pb.shown_position(), app.pb.duration);
    row![one(at, l.accent), space::horizontal(), one(all, l.p.ink)].into()
}

fn words_of<'a>(app: &App, it: &Value, w: f32) -> El<'a> {
    let l = &app.look;
    let person = text(it, "kind") == "artist";
    let by = if person { "Artist" } else { text(it, "subtitle") };
    let name = label(text(it, "title")).font(SCORE_BOLD).size(16.5).line_height(1.24);
    column![
        name.color(l.p.ink).fill(),
        label(by.to_string()).size(16.5).line_height(1.24).color(quiet(app)).fill()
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
/// Covers side by side on one long ledge, with their names below it.
fn desk<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let gap = 30.0;
    // The ledge reaches out to the sides as far as the headings are.
    let inner = w - 2.0 * OUT;
    let (n, px) = columns(inner, 166.0, gap, 6);
    let rows = all[..all.len().min(some_of(n))].chunks(n).enumerate().map(|(i, part)| {
        let thick = 11.0;
        let g = grand(l);
        let inks =
            [g.wood, Color { a: 0.55, ..Color::WHITE }, dark(&g, 0.66, 0.3), Color::TRANSPARENT];
        let wood = scene(Pic::Stand, &[ROOM, thick, 0.0], &inks);
        let wood = container(wood).width(w + 2.0 * ROOM).height(thick + 2.0 * ROOM);
        let wood = container(wood).padding(pad(px - ROOM, -ROOM, 0.0, -ROOM));
        let cards = part.iter().enumerate().map(|(j, it)| {
            let who = text(it, "kind") == "artist";
            let kind = if who { "user" } else { "music" };
            let pic = plain_art(app, text(it, "thumbnail"), px, 1.0, kind);
            let late = 0.08 * (i + j) as f32;
            let book = booklet(app, pic, px, 0.0, text(it, "title"), below(90.0)).when(late, 0.5);
            tap_still(app, it, column![book, words_of(app, it, px)].spacing(thick + 17.0).width(px))
        });
        let cards = container(row(cards.collect::<Vec<_>>()).spacing(gap)).padding([0.0, OUT]);
        stack![cards.width(Fill)].push_under(wood).into()
    });
    column(rows.collect::<Vec<El>>()).spacing(34).into()
}
/// Playlists as booklets with staves on their covers.
fn scores<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let gap = 34.0;
    let (n, cell) = columns(w, 178.0, gap, 6);
    let cards = all.iter().take(some_of(n)).enumerate().map(|(i, it)| {
        let e = ((cell / 1.1) * 0.05).clamp(5.0, 13.0).round();
        let px = cell - 2.0 * e;
        let pic = plain_art(app, text(it, "thumbnail"), px, 0.0, "playlist");
        let notes = (px * 0.2).round();
        let book = booklet(app, pic, px, notes, text(it, "title"), below(86.0));
        let book = book.when(0.08 * (i % n) as f32, 0.6);
        tap_still(app, it, column![book, words_of(app, it, cell)].spacing(17).width(cell))
    });
    table(cards.collect(), n, cell, gap, 34.0)
}
/// Somebody on a medallion of brass.
fn medal<'a>(app: &App, it: &Value, px: f32, late: f32) -> El<'a> {
    let g = grand(&app.look);
    let thick = (px * 0.055).clamp(5.0, 11.0).round();
    let r = px / 2.0;
    let inks = [g.brass, dark(&g, 0.6, 0.3), g.felt];
    let paint = move |m: Moment, _: &[Size]| scene(Pic::Medallion, &[r, thick, m.hot], &inks);
    let inner = px - 2.0 * thick;
    drawn(Pic::Medallion, paint)
        .size(px, px)
        .holds(cover(app, it, inner, inner / 2.0), Point::new(thick, thick))
        .near(below(36.0))
        .room(24.0)
        .when(late, 0.8)
        .into()
}
fn players<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let n = columns(w, 142.0, 16.0, 8).0.min(all.len().max(1));
    let pitch = (w / n as f32).min(250.0).floor();
    let px = (pitch * 0.8).min(190.0).round();
    let cards = all.iter().take(n).enumerate().map(|(i, a)| {
        let pic = container(medal(app, a, px, 0.08 * i as f32)).center_x(pitch);
        let name = label(text(a, "title")).font(SCORE_BOLD).size(16.5).line_height(1.24);
        let name = container(name.color(l.p.ink)).center_x(Fill).padding([0, 8]).clip(true);
        tap_still(app, a, column![pic, name].spacing(18).width(pitch))
    });
    container(row(cards.collect::<Vec<_>>())).center_x(Fill).into()
}

fn song<'a>(app: &App, t: &Track, n: Option<usize>, (w, h): (f32, f32), plays: bool) -> El<'a> {
    let l = &app.look;
    let ink = if plays { l.accent } else { l.p.ink };
    let name = label(t.title()).font(SCORE_BOLD).size(16.5).line_height(1.24).color(ink).fill();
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
            let nr = label((n + 1).to_string()).font(GRAND).size(21.0).line_height(1.0);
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

/// A keyboard on which every white key is a mood.
fn moods<'a>(app: &'a App, d: &Day, w: f32) -> El<'a> {
    let l = &app.look;
    let g = grand(l);
    let gap = 3.0;
    let n = ((w / 132.0) as usize).clamp(2, 10);
    let some = if n >= 6 { n } else { n * 2 };
    let some = some.min(d.moods.len());
    let cell = ((w - gap * (n as f32 - 1.0)) / n as f32).floor();
    let high = (cell * 1.35).clamp(150.0, 214.0).round();
    let cards = d.moods.iter().take(some).enumerate().map(|(i, m)| {
        // As on every keyboard: C D E, F G A B.
        let sharp = |i: usize| !matches!(i % 7, 2 | 6);
        let left = i % n > 0 && sharp(i - 1);
        let right = i % n + 1 < n && i + 1 < some && sharp(i);
        let inks = [g.ivory, g.ebony, dark(&g, 0.7, 0.34), Color { a: 0.62, ..g.brass }];
        let edges = [f32::from(left), f32::from(right), gap / 2.0];
        let paint = move |m: Moment, _: &[Size]| {
            let p = [m.hot, 0.0, m.drawn, 12.0, edges[0], edges[1], edges[2]];
            scene(Pic::Ivory, &p, &inks)
        };
        let pic = drawn(Pic::Ivory, paint).size(cell, high).room(12.0).when(0.07 * i as f32, 0.5);
        let size = if cell < 120.0 { 16.0 } else { 18.0 };
        let word = para(m.0.clone()).font(SCORE_BOLD).size(size).line_height(1.16);
        let word = word.color(g.print).align_x(Center);
        let word = container(word).center_x(cell).padding(pad(high * 0.66, 9.0, 0.0, 9.0));
        let word = word.height(high - 14.0).clip(true);
        let key = mouse_area(stack![pic, word]).on_press(mood_msg(d, i));
        key.interaction(iced::mouse::Interaction::Pointer).into()
    });
    table(cards.collect(), n, cell, gap, 26.0)
}
/// The moods in a row, on the page of one of them.
fn mood_words<'a>(app: &'a App, d: &Day) -> El<'a> {
    let l = &app.look;
    let all = d.moods.iter().enumerate().map(|(i, (name, key))| {
        let on = !d.mood.is_empty() && *key == d.mood;
        let (ground, ink) = if on { plate(l) } else { (alpha(l.p.ink, 0.08), l.p.ink) };
        let word = label(name.clone()).font(SCORE_BOLD).size(15.5).line_height(1.22);
        let word = link(word, ink, if on { ink } else { l.accent }, mood_msg(d, i));
        // Keys are only round at their lower end.
        let round = iced::Border { radius: iced::border::bottom(6.0), ..Default::default() };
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
        let all = column![mood_words(app, d)].push(more).push(space().height(60)).spacing(36);
        return container(all).padding(pad(14.0, edge, 0.0, edge)).into();
    }
    let mut page = column![hero(app, full, edge)].spacing(66).width(Fill);
    if !d.recent.is_empty() {
        let body = desk(app, &d.recent, w);
        page = page.push(head("On the music stand", About::Things, &d.ways.recent, body));
    }
    if !d.mixes.1.is_empty() {
        let own = d.mixes.0 == "Your playlists";
        let name = if own { "Your playlists" } else { "Sheet music" };
        page = page.push(head(name, About::Lists, &d.ways.mixes, scores(app, &d.mixes.1, w)));
    }
    if !d.artists.is_empty() {
        let body = players(app, &d.artists, w);
        page = page.push(head("At the piano", About::People, &d.ways.artists, body));
    }
    if d.songs.1.len() >= 3 {
        page = page.push(head("Encore", About::Things, &d.ways.songs, songs(app, d, w)));
    }
    if !d.moods.is_empty() {
        page = page.push(head("Strike a key", About::Things, &None, moods(app, d, w)));
    }
    if d.fresh.1.len() >= 2 {
        let body = desk(app, &d.fresh.1, w);
        page = page.push(head("New on the stand", About::Things, &d.ways.fresh, body));
    }
    if d.has_more(app) {
        page = page.push(container(d.more(app)).padding([0.0, edge]));
    }
    page.push(space().height(20)).into()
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
        let notes = (px * 0.19).round();
        let book = booklet(app, art, px, notes, list.title, Padding::ZERO).when(-1.0, 0.5);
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
    // Written on a stave.
    let gap = (size * 0.4).round();
    let ink = alpha(l.p.ink, 0.17);
    let lines =
        drawn(Pic::Stave, move |m: Moment, _: &[Size]| scene(Pic::Stave, &[gap, m.drawn], &[ink]));
    let lines = lines.size(Fill, gap * 4.0 + 8.0).when(0.0, 0.9);
    let line = container(ask(app, size, GRAND, "What shall we play?")).height(gap * 4.0 + 8.0);
    let line = container(line).align_y(Center).padding(pad(0.0, 6.0, 0.0, 10.0));
    let head = container(stack![line].push_under(lines)).padding([6.0, edge]);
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
                all = all.push(column![head, players(app, &f.artists, w)].spacing(26));
            }
            if !f.albums.is_empty() {
                let way = found_all(&f.albums, "albums");
                let head = led(app, title(app, "Albums"), About::Things, &way);
                all = all.push(column![head, desk(app, &f.albums, w)].spacing(28));
            }
            if !f.playlists.is_empty() {
                let way = found_all(&f.playlists, "playlists");
                let head = led(app, title(app, "Playlists"), About::Lists, &way);
                all = all.push(column![head, scores(app, &f.playlists, w)].spacing(28));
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
        container(medal(app, t, (w * 0.84).round(), 0.0)).center_x(w).padding([10, 0]).into()
    } else {
        let e = (w / 1.1 * 0.05).clamp(5.0, 13.0).round();
        let px = w - 2.0 * e;
        let art = plain_art(app, text(t, "thumbnail"), px, 0.0, "music");
        booklet(app, art, px, (px * 0.19).round(), &title, below(90.0)).when(0.0, 0.6).into()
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
    let (pic, px) = shown(app, spot::FRONT, &t.art, size, !low);
    let body: El = if sings(app) {
        let inside = w - if alone { 0.0 } else { px + 64.0 };
        let size = (inside * 0.09).min(h * 0.13).clamp(30.0, 88.0);
        let less = (size * 0.44).clamp(20.0, 35.0);
        let near = |step: i32, a: f32| {
            let c = mix(l.p.paper, l.p.ink, a);
            sung(app, step, less, GRAND, (c, c)).leading(1.2).within(h * 0.15)
        };
        let wait = mix(l.p.paper, l.p.ink, if l.paper_dark() { 0.34 } else { 0.36 });
        let now = sung(app, 0, size, GRAND, (l.p.ink, wait))
            .leading(1.24)
            .voice(Voice::Struck(l.accent))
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
    let named = column![one(&t.title, SCORE_BOLD, l.p.ink), one(&t.by, SCORE, quiet(app))];
    let named = (!low).then(|| container(named.width(px - 2.0 * OUT)).padding([0.0, OUT]));
    let choose = choose.map(|c| container(c).padding([0.0, OUT]));
    let pic = column![to_stage(pic, Message::Poster)].push(named).push(choose).spacing(10);
    let words = container(body).width(Fill).height(Fill).clip(true);
    let pic = container(pic).height(Fill).align_y(Center);
    let all = row![words, pic].spacing(64);
    container(column![tools.height(44), all]).padding([0.0, edge]).height(Fill).into()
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
    let tall = (h * 0.25).clamp(84.0, 250.0).round();
    let times_h = 34.0;
    let clear = h - top() - tall - times_h;
    let low_part = column![
        container(times(app)).padding([0.0, edge]).height(times_h).align_y(Center),
        container(keyboard(app, tall, edge)).padding([0.0, edge])
    ];
    let main = |d: f32| {
        row![
            key("previous", 26.0, call("prev_track")),
            play(app, t.icon, d, toggle_play()),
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
    if w < if low { 600.0 } else { 860.0 } {
        let d = if low { 54.0 } else { 74.0 };
        let (size, lines) = fits(&t.title, (w, 92.0), if low { 1 } else { 2 }, 54.0);
        let size = size.max(26.0);
        let words = column![
            name(&t.title, size, lines, l.p.ink),
            label(t.by.clone()).size(18.0).color(quiet(app)).fill()
        ]
        .spacing(4);
        let gaps = if low { 6.0 } else { 14.0 };
        let below = d + size * 1.06 * lines + 28.0 + 3.0 * gaps + 8.0;
        let below = below + if choose.is_some() { 46.0 } else { 0.0 };
        let (pic, _) = shown(app, spot::FRONT, &t.art, (w, (clear - below).max(76.0)), !low);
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
        let all = container(all).height(clear).align_y(Center);
        return column![all, low_part].into();
    }
    let most = if app.film.showing() { w * 0.54 } else { w * 0.5 };
    let (right, taken) = pair(app, &t, (most, clear - 8.0), open);
    let left_w = w - taken - 48.0;
    let d = if low { 60.0 } else { 80.0 };
    let two = left_w < 430.0;
    let own = chosen_in(app, 54.0, (l.p.ink, l.accent)).filter(|_| !low);
    let more = if choose.is_some() { 60.0 } else { 0.0 } + if own.is_some() { 76.0 } else { 0.0 };
    let spare = clear - d - 100.0 - more - if two { 50.0 } else { 0.0 };
    let (size, lines) = fits(&t.title, (left_w, spare), if low { 2 } else { 3 }, 170.0);
    let size = size.max(28.0);
    let by = label(t.by.clone()).size((size * 0.2).clamp(18.0, 28.0)).color(l.p.ink).fill();
    let words = column![name(&t.title, size, lines, l.p.ink), by].spacing((size * 0.1).max(6.0));
    let keys: El = if two {
        column![main(d).spacing(16), rest().spacing(14)].spacing(8).into()
    } else {
        row![main(d).spacing(18), rest().spacing(12)].spacing(26).align_y(Center).into()
    };
    let left = column![rolled(app, words), keys].push(choose).push(own);
    let left = left.spacing(if low { 12 } else { 24 }).width(left_w);
    let all = row![left, space::horizontal(), right];
    let all = container(all.align_y(Center).height(clear)).padding([0.0, edge]);
    column![all, low_part].into()
}

pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    front(app, s, tools, true)
}
/// With words beside it, the keys lie below both.
pub fn mini_wide<'a>(app: &'a App, s: Size, left: f32, tools: El<'a>, page: El<'a>) -> El<'a> {
    let tall = if s.height < 400.0 { 58.0 } else { 88.0 };
    let song = Size::new(left, s.height - tall);
    let song = container(front(app, song, tools, false)).width(left).height(Fill);
    let keys = container(keyboard(app, tall, 20.0)).padding([0.0, 20.0]);
    column![row![song, page].height(Fill), keys].into()
}
fn front<'a>(app: &'a App, s: Size, tools: El<'a>, keyed: bool) -> El<'a> {
    let l = &app.look;
    let t = small(app);
    let low = s.height < 400.0;
    let beside = low && s.width >= 440.0;
    let names = |room: f32, most: f32, middle: bool| {
        let size = fits(&t.title, (room, most), 1, most).0.max(20.0);
        let name = label(t.title.clone()).font(GRAND).size(size).line_height(1.18).color(l.p.ink);
        let by = label(t.by.clone()).size(if low { 16.0 } else { 17.0 }).color(quiet(app));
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
        .spacing(18)
        .align_y(Center)
    };
    let open = container(enlarge(l.p.ink, l.accent)).width(Fill).align_x(iced::Right).padding(6);
    if beside {
        let px = mini_px(s);
        let (pic, _) = shown(app, spot::MINI, &t.art, (px, s.height - 26.0), true);
        let right = column![
            grip(names(s.width - px - 90.0, 29.0, false)),
            keyboard(app, 58.0, 0.0),
            container(keys(50.0)).center_x(Fill),
            tools
        ]
        .spacing(5)
        .padding(pad(0.0, 16.0, 0.0, 0.0));
        let all = row![grip(container(pic).center_x(px)), right].spacing(14).align_y(Center);
        let all = container(all).height(Fill).align_y(Center).padding(pad(0.0, 0.0, 0.0, 14.0));
        return stack![all, open].into();
    }
    // The keys lie along the lower edge, as in the large window.
    let edge = 20.0;
    let w = s.width - 2.0 * edge;
    let (d, tall) = match (low, s.height < 520.0) {
        (true, _) => (48.0, 58.0),
        (_, true) => (58.0, 72.0),
        _ => (62.0, 88.0),
    };
    let tall = if keyed { tall } else { 0.0 };
    // The picture is worth more than the switch, which stands among the small buttons of the page too.
    let there = app.film.there() && s.height - tall >= 430.0;
    let choose = there.then(|| film::switch(app, 170.0)).flatten();
    let under = tall + 6.0 + small::TOOLS + 6.0 + d + if low { 4.0 } else { 10.0 };
    let rest = 54.0 + 26.0 + if choose.is_some() { 48.0 } else { 0.0 };
    let high = s.height - under - rest - 12.0;
    let gap = if low { 6.0 } else { 12.0 };
    let head: El = if high >= 110.0 {
        let (pic, _) = shown(app, spot::MINI, &t.art, (w + 2.0 * OUT - 24.0, high), true);
        let pic = grip(container(pic).center_x(Fill));
        column![pic, grip(names(w, 31.0, true))].spacing(gap).into()
    } else {
        // Too low for a large picture, so a small one stands beside the name.
        let pic = shown_small(app, spot::MINI, &t.art, 56.0);
        grip(row![pic, names(w - 56.0 - 50.0, 25.0, false)].spacing(14).align_y(Center))
    };
    let head = column![head].push(choose.map(|f| container(f).center_x(Fill))).spacing(gap);
    let all = column![
        container(head).height(Fill).align_y(Center),
        container(keys(d)).center_x(Fill),
        space().height(6),
        tools,
        space().height(if low { 2 } else { 6 }),
    ];
    let all = container(all).padding(pad(12.0, edge, 0.0, edge)).height(Fill).width(Fill);
    let song = keyed.then(|| container(keyboard(app, tall, edge)).padding([0.0, edge]));
    stack![column![all].push(song), open].into()
}
/// How wide the row of small keys is in a small window.
pub fn mini_tools(s: Size) -> f32 {
    if s.height < 400.0 && s.width >= 440.0 {
        s.width - mini_px(s) - 44.0
    } else {
        s.width - 20.0
    }
}
fn mini_px(s: Size) -> f32 {
    (s.height * 0.86).min(s.width - 260.0).max(110.0).round()
}

/// Light runs over the lacquer for a new song.
pub fn gleams(app: &App, song: &str) -> flourish::Flourish {
    let g = grand(&app.look);
    let much = if g.night { 0.2 } else { 0.75 };
    flourish::gleams(song, [alpha(Color::WHITE, much), alpha(g.brass, 0.6), g.brass])
}
