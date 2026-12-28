//! Grand Prix: a race, and the song is one lap of it. Every song has a circuit of its own, which is
//! also its timeline. The queue is the grid, playlists are pit boards, artists are the drivers, and
//! new albums come on fresh tyres.

use super::*;
use crate::face::{RACE_BOLD, RACE_LOUD};
use crate::widgets::circuit::{self, Circuit, Track as Lap};
use crate::widgets::tyre::Rolled;
use crate::widgets::wave::wave;
use iced::widget::column;

fn quiet(app: &App) -> Color {
    app.look.p.ink_dim
}
fn wide(app: &App) -> (f32, f32) {
    let w = super::super::home::full_width(app);
    (w, side(w))
}

/// The dark of the road, for bars, boards and tables. It is dark in every light.
pub fn tar(l: &Look) -> Color {
    if l.paper_dark() {
        mix(l.p.paper_lift, l.p.ink, 0.03)
    } else {
        mix(l.p.ink, Color::BLACK, 0.12)
    }
}
/// Letters and lines on it, then quieter ones.
pub fn chalk(l: &Look) -> Color {
    if l.paper_dark() {
        l.p.ink
    } else {
        mix(l.p.paper, Color::WHITE, 0.3)
    }
}
pub fn faint(l: &Look) -> Color {
    mix(chalk(l), tar(l), 0.36)
}
/// The accent on the dark, light enough to be read there.
pub fn flare(l: &Look) -> Color {
    readable(l.accent, tar(l))
}
fn readable(c: Color, on: Color) -> Color {
    let steps = (0..=10).map(|i| mix(c, Color::WHITE, i as f32 * 0.08));
    let mut steps = steps.skip_while(|c| theme::contrast(*c, on) < 4.2);
    steps.next().unwrap_or(Color::WHITE)
}
/// The colour of a team. The same name always has the same one.
pub fn team(l: &Look, n: usize) -> Color {
    face::chord(&l.t, l.accent)[n % 6]
}
/// The road itself, a little lighter than the bars so that its shadow shows.
fn asphalt(l: &Look) -> Color {
    if l.paper_dark() {
        mix(l.p.paper_lift, l.p.ink, 0.16)
    } else {
        mix(l.p.ink, l.p.paper, 0.1)
    }
}
fn white(l: &Look) -> Color {
    if l.paper_dark() {
        mix(l.p.ink, Color::WHITE, 0.4)
    } else {
        Color::WHITE
    }
}
fn kerb(l: &Look) -> Color {
    let red = theme::hex("#d6202f");
    mix(red, l.accent, if app_coloured(l) { 0.6 } else { 0.0 })
}
/// Whether a skin or a cover decides the colours.
fn app_coloured(l: &Look) -> bool {
    face::chord(&l.t, l.accent)[0] != l.accent
}
fn helmet(l: &Look) -> Color {
    mix(theme::hex("#ffd23f"), l.accent, if app_coloured(l) { 0.3 } else { 0.0 })
}
fn dark(l: &Look) -> Color {
    mix(tar(l), Color::BLACK, 0.45)
}

pub fn lap_inks(l: &Look) -> circuit::Inks {
    circuit::Inks {
        road: asphalt(l),
        driven: l.accent,
        line: white(l),
        kerb: kerb(l),
        sector: helmet(l),
        car: white(l),
        trim: mix(l.accent, Color::BLACK, 0.12),
        dark: dark(l),
        helmet: helmet(l),
        plate: [tar(l), chalk(l)],
    }
}
/// A straight with the car on it.
pub fn rail(l: &Look) -> (Rail, [Color; 3]) {
    let rail =
        Rail::Straight { road: asphalt(l), line: white(l), kerb: kerb(l), helmet: helmet(l) };
    (rail, [l.accent, white(l), dark(l)])
}
fn straight(app: &App, h: f32) -> El<'_> {
    let (rail, inks) = rail(&app.look);
    seek(app, rail, h, inks)
}
/// On pages that all interfaces share.
pub fn line(app: &App, h: f32) -> El<'_> {
    straight(app, h.min(44.0))
}

/// What the circuit of the song that plays is made from.
fn name_now(app: &App) -> String {
    match &app.pb.now {
        Some(n) => Track(n).id(),
        None => top_song(app).title,
    }
}
fn lap(app: &App, live: bool) -> Circuit {
    let pb = &app.pb;
    let known = pb.now.is_some() && pb.duration > 0.0;
    Circuit {
        track: Lap::of(&name_now(app)),
        width: Fill,
        height: Fill,
        max: if known { pb.duration } else { 0.0 },
        value: if known { pb.shown_position() } else { 0.0 },
        run: if app.playing() && known { pb.speed() } else { 0.0 },
        live,
        inks: lap_inks(&app.look),
        font: RACE_LOUD,
    }
}
/// The outline of a song's circuit, as small as a word.
fn little<'a>(song: &str, (w, h): (f32, f32), at: f32, inks: [Color; 2]) -> El<'a> {
    circuit::outline(&Lap::of(song), Size::new(w, h), 2.0, at, inks).into()
}

/// A plate that leans the way the race goes.
pub fn plate_of(lean: f32, c: Color) -> Scene {
    scene(Pic::Slant, &[lean], &[c])
}
/// Black and white squares in two rows, the line where every lap ends.
pub fn finish<'a>(l: &Look, h: f32) -> El<'a> {
    let inks = [Color::TRANSPARENT, Color::TRANSPARENT, l.p.ink, alpha(l.p.ink, 0.0)];
    let p = [0.0, 99999.0, 0.0, 0.0, h / 2.0];
    scene(Pic::Slant, &p, &inks).size(Fill, h).into()
}

/// The dark squares of the flag. They are the same in every light.
const SOOT: Color = Color::from_rgb8(18, 18, 20);

/// The colour of the team along an edge, with a piece of the flag at its end.
pub fn band<'a>(l: &Look, h: f32) -> El<'a> {
    let inks = [l.accent, l.accent, SOOT, Color::WHITE];
    let p = [0.0, h * 6.0, 0.0, 0.0, h / 2.0, 1.0];
    scene(Pic::Slant, &p, &inks).size(Fill, h).into()
}
/// A place on the grid, for the queue beside a page.
pub fn place<'a>(l: &Look, pic: El<'a>, n: usize) -> El<'a> {
    let no = label(n.to_string()).font(RACE_LOUD).size(24.0).color(l.p.ink);
    let stripe = container(space()).width(5).height(42).style(bg(team(l, n - 1)));
    row![container(no).center_x(34), row![stripe, pic]].spacing(4).align_y(Center).into()
}

fn loud<'a>(s: impl Into<String>, size: f32, c: Color) -> El<'a> {
    label(s.into()).font(RACE_LOUD).size(size).line_height(1.05).color(c).fill().into()
}
fn title<'a>(app: &App, s: &str) -> El<'a> {
    loud(s, 44.0, app.look.p.ink)
}
/// The largest size at which this fits into `lines` lines.
fn fits(s: &str, w: f32, lines: f32, most: f32) -> f32 {
    let chars = s.chars().count().max(1) as f32;
    let word = s.split_whitespace().map(|w| w.chars().count()).max().unwrap_or(1) as f32;
    let room = if lines > 1.0 { lines * 0.82 } else { 1.0 };
    (w * room / (chars * 0.41)).min(w / (word * 0.45)).min(most)
}

pub fn nav(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let (ink, hot) = (chalk(l), flare(l));
    let gap = if w < 600.0 { 4.0 } else { 12.0 };
    let mut r = row![].align_y(Center).spacing(gap);
    if !tight(app) {
        let brand = label("Duskytunes").font(RACE_LOUD).size(34.0);
        r = r.push(link(brand, ink, hot, go(app, Page::Home)));
        r = r.push(space::horizontal());
    }
    for (name, _, page) in PAGES {
        let on = here(app, page);
        let size = if w < 600.0 { 18.0 } else { 22.0 };
        let c = if on { l.on_accent(l.accent) } else { faint(l) };
        let word = link(label(name).font(RACE_BOLD).size(size), c, ink, go(app, page));
        let word = container(word).padding([5.0, if w < 600.0 { 9.0 } else { 17.0 }]);
        // The page that is open stands on a plate in the colour of the team.
        let word: El =
            if on { stack![word].push_under(plate_of(9.0, l.accent)).into() } else { word.into() };
        r = r.push(word);
    }
    if tight(app) {
        r = r.push(space::horizontal());
    }
    let r = r.push(corner(app, ink, hot));
    let bar = container(r).padding([0.0, edge]).height(top() - 6.0).width(Fill).align_y(Center);
    let pb = &app.pb;
    let part = if pb.duration > 0.0 { pb.shown_position() / pb.duration } else { 0.0 };
    let done = (part.clamp(0.0, 1.0) * 1000.0) as u16;
    let mut lead = row![].height(6).width(Fill);
    if done > 0 {
        let red = container(space()).width(Length::FillPortion(done)).height(6);
        lead = lead.push(red.style(bg(l.accent)));
    }
    lead = lead.push(space().width(Length::FillPortion((1000 - done).max(1))));
    column![bar.style(bg(tar(l))), lead].into()
}

pub fn bar(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = (app.size.width, side(app.size.width));
    let t = small(app);
    let (ink, hot) = (chalk(l), flare(l));
    let words = column![
        label(t.title).font(RACE_BOLD).size(22.0).line_height(1.1).color(ink).fill(),
        label(t.by).size(17.0).color(faint(l)).fill()
    ]
    .spacing(1);
    let pic = row![
        container(space()).width(6).height(68).style(bg(l.accent)),
        bare_cover(app, spot::BAR, &t.art, 68.0, 0.0)
    ];
    let song = row![pic, rolled(app, words)].spacing(16).align_y(Center);
    let open = if app.stage { Message::Stage(false) } else { Message::Poster };
    let mut r = row![
        container(to_stage(song, open)).width(Length::FillPortion(if w < 1500.0 { 3 } else { 4 })),
        back_key(app, 21.0, ink, hot),
        play_key(app, t.icon, 68.0, toggle_play()),
        sign("next", 21.0, ink, hot, call("next_track")),
    ]
    .spacing(12)
    .align_y(Center);
    if w >= 820.0 {
        let clock = |s: f64, c: Color| label(time(s)).font(RACE_LOUD).size(21.0).color(c);
        let part = Length::FillPortion(if w < 1500.0 { 3 } else { 7 });
        r = r
            .push((w >= 1100.0).then(|| clock(app.pb.shown_position(), ink)))
            .push(container(straight(app, 44.0)).width(part))
            .push((w >= 1100.0).then(|| clock(app.pb.duration, faint(l))));
    }
    let r = r.push(extras_in(app, w, ink, hot));
    let r = container(r).padding([0.0, edge]).height(foot()).width(Fill).align_y(Center);
    floor(app, tar(l), 0.0, r)
}

/// The start, stop and time of the song.
fn keys<'a>(app: &'a App, t: &Top, d: f32, room: f32) -> El<'a> {
    let l = &app.look;
    let play = play_key(app, t.icon, d, t.play.clone());
    if app.pb.now.is_none() {
        return play;
    }
    let key = |n: &'static str, msg| sign(n, 28.0, l.p.ink, l.accent, msg);
    let mut r = row![play, key("previous", call("prev_track")), key("next", call("next_track"))]
        .spacing(if room < 360.0 { 6 } else { 14 })
        .align_y(Center)
        .push(like(app, 26.0, (l.p.ink, l.accent, l.accent)));
    if app.pb.duration > 0.0 && room >= 390.0 {
        r = r.push(clock(app, 44.0));
    }
    r.into()
}
/// The time as it stands on the screens beside the track.
fn clock<'a>(app: &App, size: f32) -> El<'a> {
    let l = &app.look;
    let now = label(time(app.pb.shown_position())).font(RACE_LOUD).size(size).color(l.p.ink);
    let all = format!("/ {}", time(app.pb.duration));
    let all = label(all).font(RACE_LOUD).size(size * 0.6).color(quiet(app));
    let all = container(all).padding(pad(0.0, 0.0, size * 0.09, 0.0));
    row![now, all].spacing(size * 0.16).align_y(iced::Bottom).into()
}

/// The place of the song in the queue, as large as on the side of a car.
fn number_plate<'a>(app: &App, size: f32) -> El<'a> {
    let n = if app.pb.now.is_some() { app.pb.current_index + 1 } else { 1 };
    let c = alpha(app.look.p.ink, if app.look.paper_dark() { 0.045 } else { 0.05 });
    let s = if n < 100 { format!("{n:02}") } else { n.to_string() };
    label(s).font(RACE_LOUD).size(size).line_height(0.86).color(c).into()
}
fn track<'a>(app: &'a App, live: bool, h: f32) -> El<'a> {
    let size = (h * 1.04).min(620.0);
    let back = container(number_plate(app, size)).width(Fill).height(Fill);
    let back = back.align_x(iced::Right).align_y(Center).clip(true);
    let both = stack![back, Element::from(lap(app, live))].width(Fill).height(Fill);
    // In a flat place the number would be far away from the road.
    container(container(both).max_width(h * 2.1)).center_x(Fill).height(Fill).into()
}
type Element<'a> = iced::Element<'a, Message>;

fn cover_now<'a>(app: &App, name: &'static str, art: &str, px: f32) -> El<'a> {
    let l = &app.look;
    let stripe = |w: f32| container(space()).width(w).height(7).style(bg(l.accent));
    if app.film.showing() && !spot::little(name) {
        let (w, _) = film::size(app, px);
        return column![playing_cover(app, name, art, px, 0.0), stripe(w)].into();
    }
    column![playing_cover(app, name, art, px, 0.0), stripe(px)].into()
}

/// The choice between cover and video, unless the picture is large enough to have it on itself.
fn choice<'a>(app: &App, px: f32) -> Option<El<'a>> {
    let w = if app.film.showing() { film::size(app, px).0 } else { px };
    film::switch(app, w).is_none().then(|| film::switch(app, 260.0)).flatten()
}

fn hero<'a>(app: &'a App, d: &Day, full: f32, edge: f32) -> El<'a> {
    let l = &app.look;
    let t = top_song(app);
    let w = full - 2.0 * edge;
    let plays = app.pb.now.is_some();
    let room = (app.size.height - top() - if plays { foot() } else { 0.0 }).max(300.0);
    let own = chosen(app, 64.0);
    let live = app.hero_live() && own.is_none();
    let open = if plays { Message::Poster } else { t.play.clone() };
    if full < 860.0 {
        let px = (w * 0.26).clamp(84.0, 150.0).round();
        let size = fits(&t.title, w, 2.0, (w * 0.17).clamp(44.0, 96.0));
        let by = column![
            label(t.hello).font(RACE_BOLD).size(19.0).color(quiet(app)),
            label(t.by.clone()).font(RACE_BOLD).size(27.0).color(l.p.ink).fill()
        ];
        let head = row![to_stage(cover_now(app, spot::FRONT, &t.art, px), open), by]
            .spacing(16)
            .align_y(Center);
        let name = big(t.title.clone(), size, RACE_LOUD, 0.9, l.p.ink, 2.0);
        // The keys should still be seen above the bar.
        let left = room - px - size * 1.9 - 76.0 - 90.0;
        let high = (w * 0.62).min(left.max(room * 0.42)).max(150.0);
        let all = column![head, rolled(app, name), container(track(app, live, high)).height(high)]
            .push(keys(app, &t, 76.0, w))
            .push(choice(app, px))
            .push(own)
            .spacing(16);
        return container(all).padding(pad(18.0, edge, 0.0, edge)).into();
    }
    // What is next stands below, if there is room for it.
    let low = room >= 720.0 && w >= 900.0;
    let high = if low { room - LOW } else { room };
    let left_w = (w * 0.37).clamp(330.0, 660.0).round();
    let px = (high * 0.25).clamp(76.0, 190.0).round();
    // A film is flat, so it may be larger.
    let film = app.film.showing();
    let px = if film { (px * 1.5).min(left_w * 0.42).round() } else { px };
    // In a low window the key in the bar has to do.
    let switch = choice(app, px).filter(|_| high >= 320.0);
    let tall = if film { film::size(app, px).1 } else { px };
    let spare = high - tall - 88.0 - 96.0
        + if switch.is_some() { -44.0 } else { 0.0 }
        + if own.is_some() { -80.0 } else { 0.0 };
    let most = (spare / 1.8).clamp(44.0, 176.0);
    let size = fits(&t.title, left_w, 2.0, most).max(38.0);
    let album = (!t.album.is_empty()).then(|| label(t.album.clone()).size(23.0).color(quiet(app)));
    let by = column![
        label(t.hello).font(RACE_BOLD).size(23.0).color(quiet(app)),
        label(t.by.clone()).font(RACE_BOLD).size(33.0).line_height(1.1).color(l.p.ink).fill()
    ]
    .push(album.map(|a| a.fill()));
    let head = row![to_stage(cover_now(app, spot::FRONT, &t.art, px), open), by]
        .spacing(22)
        .align_y(Center);
    let name = big(t.title.clone(), size, RACE_LOUD, 0.9, l.p.ink, 2.0);
    let left = column![
        head,
        rolled(app, name),
        keys(app, &t, if high < 320.0 { 72.0 } else { 92.0 }, left_w)
    ]
    .push(switch)
    .push(own)
    .spacing(20)
    .width(left_w);
    let left = container(left).height(Fill).align_y(Center);
    let all = row![left, track(app, live, high)].spacing((w * 0.02).clamp(16.0, 40.0));
    let front = container(all.height(high)).padding([0.0, edge]);
    if !low {
        return front.into();
    }
    column![front, container(start(app, d, w)).padding([0.0, edge]).height(LOW)].into()
}
/// How high the grid below the circuit is.
const LOW: f32 = 316.0;

/// What comes next, and what was heard last.
fn start<'a>(app: &'a App, d: &Day, w: f32) -> El<'a> {
    let next = coming(app, 5);
    let gap = (w * 0.04).clamp(28.0, 70.0);
    let left_w = if next.is_empty() { 0.0 } else { (w * 0.32).clamp(320.0, 520.0).round() };
    let mut all = row![].spacing(gap);
    if !next.is_empty() {
        let rows = next.into_iter().enumerate().map(|(n, (i, s))| {
            let t = Track(s);
            tap_next(app, i, line_up(app, &t, n + 1, left_w, false, 42.0))
        });
        let body = tower(app, rows.collect());
        let head = loud("On the grid", 34.0, app.look.p.ink);
        all = all.push(column![head, body].spacing(12).width(left_w));
    }
    let inside = w - left_w - if left_w > 0.0 { gap } else { 0.0 };
    let head = loud("Last races", 34.0, app.look.p.ink);
    let head = led(app, head, About::Things, &d.ways.recent);
    // The words below the covers need their room.
    let most = LOW - 12.0 - 42.0 - 62.0 - 22.0;
    all.push(column![head, recent(app, d, inside, 8, most)].spacing(12).width(inside)).into()
}
/// A dark board with a row for every car, and thin lines between them.
fn tower<'a>(app: &App, rows: Vec<El<'a>>) -> El<'a> {
    let l = &app.look;
    let mut all = column![].width(Fill);
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 {
            all = all.push(hline(alpha(chalk(l), 0.13)));
        }
        all = all.push(r);
    }
    container(all).style(bg(tar(l))).into()
}
/// One car on the board: its place, the colour of its team, song and time.
fn line_up<'a>(app: &App, t: &Track, n: usize, w: f32, plays: bool, h: f32) -> El<'a> {
    let l = &app.look;
    let ink = if plays { flare(l) } else { chalk(l) };
    let dim = if plays { flare(l) } else { faint(l) };
    let place = label(n.to_string()).font(RACE_LOUD).size(h * 0.54).color(ink);
    let stripe = container(space()).width(6).height(h * 0.6);
    let stripe = stripe.style(bg(readable(team(l, n - 1), tar(l))));
    let name = label(t.title()).font(RACE_BOLD).size(20.0).color(ink).fill();
    let by = label(t.artists()).size(17.0).color(dim).fill();
    let words: El = if w < 620.0 {
        name.into()
    } else {
        row![container(name).width(Fill), container(by).width(Fill)].spacing(24).into()
    };
    let at = match app.pb.duration > 0.0 && plays {
        true => (app.pb.shown_position() / app.pb.duration) as f32,
        false => -1.0,
    };
    let own = [alpha(chalk(l), 0.42), flare(l)];
    let r = row![container(place).center_x(48), stripe, words]
        .push((w >= 440.0).then(|| little(&t.id(), (50.0, h * 0.68), at, own)))
        .push(label(t.duration()).size(18.0).color(dim).width(48).align_right())
        .spacing(14)
        .align_y(Center);
    container(r)
        .height(h)
        .align_y(Center)
        .padding(pad(0.0, if w < 440.0 { 18.0 } else { 28.0 }, 0.0, 0.0))
        .width(Fill)
        .into()
}

fn recent<'a>(app: &'a App, d: &Day, w: f32, most: usize, tall: f32) -> El<'a> {
    let l = &app.look;
    let gap = 22.0;
    let (n, cell) = columns(w, 142.0f32.min(tall), gap, most.max(1));
    let cell = cell.min(tall).round();
    let cards = d.recent.iter().take(n).enumerate().map(|(i, it)| {
        let c = team(l, i);
        // The stripe grows into a flag under the pointer.
        let stripe = container(space()).width(cell).height(7).style(bg(c));
        let flag = [Color::TRANSPARENT, Color::TRANSPARENT, SOOT, Color::WHITE];
        let flag = scene(Pic::Slant, &[0.0, 9999.0, 0.0, 0.0, 3.5], &flag).size(cell, 7.0);
        let words = column![
            label(text(it, "title")).font(RACE_BOLD).size(20.0).color(l.p.ink).fill(),
            label(text(it, "subtitle")).size(17.0).color(quiet(app)).fill()
        ];
        let flag = column![space().height(cell), flag];
        let pic = reveal(column![cover(app, it, cell, 0.0), stripe], flag);
        tap(app, it, column![pic, words].spacing(9).width(cell))
    });
    row(cards.collect::<Vec<_>>()).spacing(gap).into()
}

/// A playlist is a board that is held out to the driver.
fn boards<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let gap = 26.0;
    let (n, cell) = columns(w, 178.0, gap, 7);
    let some = if n >= 4 { n } else { (n * 2).max(2) };
    let cards = all.iter().take(some.min(14)).map(|m| {
        let name = text(m, "title");
        let words = column![
            label(name).font(RACE_LOUD).size(23.0).color(flare(l)).fill(),
            hline(alpha(chalk(l), 0.2)),
            label(text(m, "subtitle")).size(17.0).color(chalk(l)).fill()
        ]
        .spacing(5);
        let px = cell - 12.0;
        let pic = artwork(app, text(m, "thumbnail"), px, 0.0, "playlist");
        let board = container(column![pic, container(words).padding([0, 6])].spacing(9))
            .padding(pad(6.0, 6.0, 10.0, 6.0))
            .style(bg(tar(l)));
        let stick = container(space()).width(12).height(20).style(bg(mix(tar(l), l.p.paper, 0.2)));
        tap(app, m, column![board, stick].width(cell).align_x(Center))
    });
    table(cards.collect(), n, cell, gap, 26.0)
}

/// New albums come with new tyres.
fn tyres<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let gap = 30.0;
    let (n, cell) = columns(w, 196.0, gap, 6);
    let some = if n >= 4 { n } else { (n * 2).max(2) };
    let cards = all.iter().take(some.min(12)).enumerate().map(|(i, it)| {
        let px = (cell / Rolled::<Message>::WIDE).round();
        let rubber = theme::hex("#17181b");
        let rubber = if l.paper_dark() { mix(rubber, l.p.ink, 0.1) } else { rubber };
        let band = readable(team(l, i), rubber);
        let inks = [rubber, band, theme::hex("#767b84"), theme::hex("#eceef1")];
        let pic = Rolled { cover: cover(app, it, px, 0.0), px, inks };
        let words = column![
            label(text(it, "title")).font(RACE_BOLD).size(20.0).color(l.p.ink).fill(),
            label(text(it, "subtitle")).size(17.0).color(quiet(app)).fill()
        ];
        tap(app, it, column![Element::from(pic), words].spacing(11).width(cell))
    });
    table(cards.collect(), n, cell, gap, 28.0)
}

/// The drivers, each with a number and the colour of the team.
fn drivers<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let gap = 20.0;
    let (n, cell) = columns(w, 150.0, gap, all.len().clamp(1, 8));
    let cell = cell.min(230.0).round();
    let cards = all.iter().take(n).enumerate().map(|(i, a)| {
        let name = text(a, "title");
        let c = team(l, i);
        let lean = cell * 0.17;
        // The picture is cut slanting, and the colour of the team runs along its side.
        let around = scene(Pic::Slant, &[lean, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0], &[l.p.paper]);
        let stripe = scene(Pic::Slant, &[lean], &[c]).size(lean + 8.0, cell);
        let no = 1 + number(name) % 98;
        let no = label(no.to_string()).font(RACE_LOUD).size(cell * 0.27).color(Color::WHITE);
        let no = container(no).padding(pad(0.0, 0.0, 4.0, 14.0)).height(Fill).width(Fill);
        // Or white numbers get lost on a bright picture.
        let shade = iced::gradient::Linear::new(iced::Radians(0.0))
            .add_stop(0.0, alpha(Color::BLACK, 0.62))
            .add_stop(0.46, alpha(Color::BLACK, 0.0));
        let no = no.style(move |_| fill_style(shade, iced::Border::default()));
        let pic = stack![cover(app, a, cell, 0.0), no.align_y(iced::Bottom)]
            .push(around.size(cell, cell))
            .push(stripe)
            .width(cell)
            .height(cell);
        let name = label(name).font(RACE_LOUD).size(24.0).color(l.p.ink).fill();
        tap(app, a, column![pic, name].spacing(9).width(cell))
    });
    table(cards.collect(), n, cell, gap, 24.0)
}

fn moods<'a>(app: &'a App, d: &Day) -> El<'a> {
    let l = &app.look;
    let all = d.moods.iter().enumerate().map(|(i, (name, key))| {
        let on = !d.mood.is_empty() && *key == d.mood;
        let c = team(l, i);
        let (ground, ink) = if on { (c, face::on(c)) } else { (tar(l), chalk(l)) };
        let word = label(name.clone()).font(RACE_BOLD).size(21.0);
        let word = link(word, ink, if on { ink } else { flare(l) }, mood_msg(d, i));
        let stripe = plate_of(8.0, c).size(14, 40);
        let r = row![stripe, container(word).padding(pad(0.0, 20.0, 0.0, 6.0))].align_y(Center);
        let r = container(r).height(40);
        stack![r].push_under(plate_of(8.0, ground)).into()
    });
    row(all.collect::<Vec<_>>()).spacing(10).wrap().vertical_spacing(10).into()
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let part = |name: &str, about: About, way: &Option<Message>, body: El<'a>| -> El<'a> {
        let head = led(app, title(app, name), about, way);
        container(column![head, body].spacing(20)).padding([0.0, edge]).into()
    };
    let mut all = column![].spacing(58).width(Fill);
    if !d.mood.is_empty() {
        let all = all.push(container(moods(app, d)).padding([0.0, edge]));
        let more = d.has_more(app).then(|| container(d.more(app)).padding([0.0, edge]));
        return container(all.push(more).spacing(40)).padding(pad(26.0, 0.0, 0.0, 0.0)).into();
    }
    let room = app.size.height - top() - if app.pb.now.is_some() { foot() } else { 0.0 };
    let shown = full >= 860.0 && w >= 900.0 && room >= 720.0;
    if !d.recent.is_empty() && !shown {
        let body = recent(app, d, w, 8, 220.0);
        all = all.push(part("Last races", About::Things, &d.ways.recent, body));
    }
    if !d.mixes.1.is_empty() {
        let own = d.mixes.0 == "Your playlists";
        let name = if own { "Your playlists" } else { "Out on the pit wall" };
        all = all.push(part(name, About::Lists, &d.ways.mixes, boards(app, &d.mixes.1, w)));
    }
    if d.songs.1.len() >= 3 {
        let rows = (0..d.songs.1.len().min(8)).map(|i| {
            let it = crate::ids::as_song(&d.songs.1[i]);
            let t = Track(&it);
            let plays = app.pb.now.as_ref().is_some_and(|n| Track(n).id() == t.id());
            tap_song(app, &d.songs, i, wave(line_up(app, &t, i + 1, w, plays, 50.0)))
        });
        let body = tower(app, rows.collect());
        all = all.push(part(&d.songs.0, About::Things, &d.ways.songs, body));
    }
    if !d.artists.is_empty() {
        let body = drivers(app, &d.artists, w);
        all = all.push(part("The drivers", About::People, &d.ways.artists, body));
    }
    if d.fresh.1.len() >= 2 {
        let body = tyres(app, &d.fresh.1, w);
        all = all.push(part("On fresh tyres", About::Things, &d.ways.fresh, body));
    }
    if !d.moods.is_empty() {
        let body = column![title(app, "Track conditions"), moods(app, d)].spacing(20);
        all = all.push(container(body).padding([0.0, edge]));
    }
    if d.has_more(app) {
        all = all.push(container(d.more(app)).padding([0.0, edge]));
    }
    column![hero(app, d, full, edge), space().height(54), all].into()
}

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    let l = &app.look;
    let (full, edge) = wide(app);
    // The keys below must be there without scrolling.
    let room = app.size.height - top() - if app.pb.now.is_some() { foot() } else { 0.0 };
    let left_w = (full * 0.225).clamp(240.0, 350.0).round();
    let px = (left_w - 16.0).min(room - 340.0).max(150.0).round();
    let size = fits(list.title, left_w - 36.0, 2.0, 46.0).max(27.0);
    let words = column![
        big(list.title.to_string(), size, RACE_LOUD, 0.98, flare(l), 2.0),
        hline(alpha(chalk(l), 0.2)),
        label(list.meta.clone()).size(18.0).color(chalk(l)).fill()
    ]
    .spacing(8);
    let board = column![
        container(artwork(app, list.art, px, 0.0, "playlist")).center_x(Fill),
        container(words).padding([0, 10])
    ]
    .spacing(12);
    let board = container(board).padding(pad(8.0, 8.0, 14.0, 8.0)).width(left_w).style(bg(tar(l)));
    let mix = Message::PlayFrom(None, Some(true));
    let keys = row![
        play_key(app, "play", 84.0, Message::PlayFrom(None, Some(false))),
        sign("shuffle", 23.0, l.p.ink, l.accent, mix),
        list.more(app),
    ]
    .spacing(8)
    .align_y(Center);
    let left = column![board, keys, super::super::media::filter(app, "Find in it")]
        .spacing(16)
        .width(left_w);
    let gap = (full * 0.04).clamp(26.0, 64.0);
    let w = full - 2.0 * edge - left_w - gap;
    let h = 52.0;
    let right = list.rows(app, h, |i| {
        let t = list.song(i);
        let on = list.plays(app, i);
        let r = row![
            line_up(app, &t, i + 1, w, on, h - 2.0),
            row_heart(app, &t, (chalk(l), flare(l))),
            space().width(8)
        ];
        // The gap between two rows belongs to the row, so that the table has no holes.
        let r = container(r.align_y(Center)).height(h - 2.0).style(bg(tar(l)));
        container(list.press(app, i, hovered_row(l, r))).height(h).into()
    });
    beside(app, &list, left_w, gap, 26.0, left.into(), right)
}

pub fn search(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let size = (w * 0.058).clamp(36.0, 82.0);
    let head = column![ask(app, size, RACE_LOUD, "What is on the grid?"), finish(l, 12.0)];
    let head = container(head.spacing(6)).padding(pad(12.0, edge, 0.0, edge));
    let body: El = match found(app) {
        Err(e) => container(e).padding(pad(24.0, edge, 0.0, edge)).height(Fill).into(),
        Ok(f) => {
            let mut r = row![].spacing((w * 0.04).clamp(24.0, 60.0));
            let left = (w * 0.28).clamp(250.0, 400.0).round();
            let two = w >= 780.0 && f.top.is_some();
            if let Some(t) = f.top.as_ref().filter(|_| two) {
                r = r.push(best(app, t, left));
            }
            let inside = if two { w - left - 60.0 } else { w };
            let songs = f.songs.iter().take(8).enumerate().map(|(i, s)| {
                let t = Track(s);
                let plays = app.pb.now.as_ref().is_some_and(|n| Track(n).id() == t.id());
                let line = row![
                    line_up(app, &t, i + 1, inside, plays, 50.0),
                    row_heart(app, &t, (chalk(l), flare(l))),
                    space().width(8)
                ];
                song_press(app, s, line.align_y(Center))
            });
            let songs = tower(app, songs.collect());
            r = r.push(container(column![songs].push(more_songs(app, &f)).spacing(12)).width(Fill));
            let mut all = column![r].spacing(52);
            if !f.albums.is_empty() {
                let way = found_all(&f.albums, "albums");
                let head = led(app, title(app, "Albums"), About::Things, &way);
                all = all.push(column![head, tyres(app, &f.albums, w)].spacing(20));
            }
            if !f.playlists.is_empty() {
                let way = found_all(&f.playlists, "playlists");
                let head = led(app, title(app, "Playlists"), About::Lists, &way);
                all = all.push(column![head, boards(app, &f.playlists, w)].spacing(20));
            }
            scrolled(app, all.push(space().height(under(app))).padding(pad(26.0, edge, 0.0, edge)))
        }
    };
    column![head, answer(app, (edge, edge), body)].into()
}
/// The best answer stands on pole position.
fn best<'a>(app: &'a App, t: &Value, w: f32) -> El<'a> {
    let l = &app.look;
    let name = text(t, "title").to_string();
    let size = fits(&name, w, 2.0, 50.0).max(29.0);
    let px = (w * 0.8).round();
    let one = label("1").font(RACE_LOUD).size(px * 0.42).line_height(1.0).color(l.accent);
    let pic = row![cover(app, t, px, 0.0), one].spacing(12).align_y(iced::Bottom);
    let stripe = container(space()).width(px).height(8).style(bg(l.accent));
    let words = column![
        big(name, size, RACE_LOUD, 0.96, l.p.ink, 2.0),
        label(text(t, "subtitle")).size(20.0).color(quiet(app)).fill()
    ];
    tap(app, t, column![column![pic, stripe], words.spacing(4)].spacing(14).width(w))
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
    let left_w = if slim { 0.0 } else { (w * 0.36).clamp(260.0, 640.0).round() };
    let inside = w - left_w - if slim { 0.0 } else { gap };
    let body: El = if sings(app) {
        let size = (inside * 0.092).min(h * 0.125).clamp(32.0, 88.0);
        let less = (size * 0.5).clamp(20.0, 38.0);
        let near = |step: i32, a: f32| {
            let c = alpha(l.p.ink, a);
            sung(app, step, less, RACE_BOLD, (c, c)).leading(1.16).within(h * 0.16)
        };
        let now = sung(app, 0, size, RACE_LOUD, (l.p.ink, alpha(l.p.ink, 0.3)))
            .leading(1.06)
            .voice(Voice::Speed(l.accent))
            .within(h * 0.46);
        column![
            space().height(Fill),
            container(near(-1, 0.32)).width(Fill),
            container(now).width(Fill),
            container(near(1, 0.52)).width(Fill),
            container(near(2, 0.28)).width(Fill),
            space().height(Fill)
        ]
        .spacing(size * 0.34)
        .width(Fill)
        .into()
    } else {
        container(verses(app)).height(Fill).into()
    };
    let right = column![tools, container(body).height(Fill).clip(true)].width(Fill).height(Fill);
    if slim {
        return container(right).padding(pad(0.0, edge, 0.0, edge)).height(Fill).into();
    }
    // The circuit lies below the cover.
    let px = (left_w * 0.72).min(h * 0.42).max(130.0).round();
    let high = (left_w * 0.62).min(h - px - 180.0).max(90.0);
    let size = fits(&t.title, left_w, 1.0, 46.0).max(26.0);
    let words = column![
        label(t.title.clone()).font(RACE_LOUD).size(size).line_height(1.05).color(l.p.ink).fill(),
        label(t.by.clone()).size(21.0).color(quiet(app)).fill()
    ];
    let left = column![cover_now(app, spot::FRONT, &t.art, px), rolled(app, words)]
        .push(choice(app, px))
        .push(container(Element::from(lap(app, app.hero_live()))).height(high).width(Fill))
        .spacing(14)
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
    let more = |d: f32, room: f32| {
        let key = |n: &'static str, size: f32, msg| sign(n, size, l.p.ink, l.accent, msg);
        let r = row![
            play_key(app, t.icon, d, toggle_play()),
            key("previous", 26.0, call("prev_track")),
            key("next", 26.0, call("next_track")),
            like(app, 24.0, (l.p.ink, l.accent, l.accent)),
            key("mic", 23.0, Message::Stage(true)),
            key("chevron-down", 25.0, Message::Stage(false)),
        ]
        .spacing(if room < 420.0 { 2 } else { 10 })
        .align_y(Center);
        r.push((room >= 520.0 && app.pb.duration > 0.0).then(|| clock(app, 44.0)))
    };
    let front: El = if w < 1000.0 {
        let low = h < 520.0;
        let px = (h * 0.24).min(w * 0.36).max(84.0).round();
        let size = fits(&t.title, w - px - 20.0, 2.0, 62.0).max(26.0);
        let words = column![
            big(t.title.clone(), size, RACE_LOUD, 0.94, l.p.ink, 2.0),
            label(t.by.clone()).size(22.0).color(quiet(app)).fill()
        ]
        .spacing(4);
        let head = row![cover_now(app, spot::FRONT, &t.art, px), rolled(app, words)]
            .spacing(20)
            .align_y(Center);
        let (d, choose) = (if low { 60.0 } else { 80.0 }, choice(app, px));
        let below = d + if choose.is_some() { 52.0 } else { 0.0 } + 32.0;
        let high = (h - px - below - 44.0).min(w * 0.75).max(80.0);
        column![head, container(track(app, live, high)).height(high), more(d, w)]
            .push(choose)
            .spacing(if low { 6 } else { 16 })
            .into()
    } else {
        let px = (h * 0.42).min(w * 0.27).round();
        let left_w = (w * 0.34).round();
        let title = fits(&t.title, left_w, 2.0, (h * 0.15).clamp(48.0, 132.0)).max(36.0);
        let words = column![
            big(t.title.clone(), title, RACE_LOUD, 0.9, l.p.ink, 2.0),
            label(t.by.clone()).font(RACE_BOLD).size(29.0).color(l.accent).fill()
        ]
        .spacing(8);
        let left = column![cover_now(app, spot::FRONT, &t.art, px), rolled(app, words)]
            .push(more(88.0, left_w))
            .push(choice(app, px))
            .push(chosen(app, 60.0))
            .spacing(20)
            .width(left_w);
        let next = coming(app, 3);
        let right_w = w - left_w - 50.0;
        let mut right = column![track(app, live, h * 0.6)].spacing(14).width(Fill);
        if !next.is_empty() && h >= 600.0 {
            let rows = next.into_iter().enumerate().map(|(n, (i, s))| {
                tap_next(app, i, line_up(app, &Track(s), n + 1, right_w, false, 46.0))
            });
            right = right.push(tower(app, rows.collect()));
        }
        let right = right.padding(pad(16.0, 0.0, 34.0, 0.0));
        row![container(left).height(Fill).align_y(Center), right].spacing(50).into()
    };
    let front = container(front).padding(pad(0.0, edge, 0.0, edge));
    front.width(Fill).height(Fill).align_y(Center).into()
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
    (s.height - 32.0).min(s.width - 300.0).max(100.0).round()
}

pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let l = &app.look;
    let t = small(app);
    let low = s.height < 400.0;
    let beside = low && s.width >= 440.0;
    let film = app.film.there() && !low;
    let names = |room: f32, most: f32| {
        let size = fits(&t.title, room, 1.0, most).max(20.0);
        column![
            label(t.title.clone())
                .font(RACE_LOUD)
                .size(size)
                .line_height(1.1)
                .color(l.p.ink)
                .fill(),
            label(t.by.clone()).size(if low { 16.0 } else { 18.5 }).color(quiet(app)).fill()
        ]
    };
    let keys = |d: f32| {
        row![
            sign("previous", 23.0, l.p.ink, l.accent, call("prev_track")),
            play_key(app, t.icon, d, toggle_play()),
            sign("next", 23.0, l.p.ink, l.accent, call("next_track"))
        ]
        .spacing(16)
        .align_y(Center)
    };
    let open = container(enlarge(l.p.ink, l.accent)).width(Fill).align_x(iced::Right).padding(4);
    if beside {
        let px = mini_px(s);
        let room = s.width - px - 56.0;
        let right = column![
            grip(names(room - 30.0, 34.0)),
            straight(app, 38.0),
            container(keys(56.0)).center_x(Fill),
            tools
        ]
        .spacing(6);
        let all = row![grip(cover_now(app, spot::MINI, &t.art, px)), right]
            .spacing(20)
            .padding([0, 16])
            .align_y(Center);
        return stack![container(all).height(Fill).align_y(Center), open].into();
    }
    let edge = 16.0;
    let w = s.width - 2.0 * edge;
    let filmed = app.film.showing();
    let mut all = column![].spacing(if low { 6 } else { 10 });
    // A film needs the room, then the lap is only a straight.
    if filmed && !low {
        let px = (s.height - 300.0).min(w).max(120.0);
        let pic = cover_now(app, spot::MINI, &t.art, px.round());
        all = all.push(container(grip(pic)).center_x(Fill));
        all = all.push(grip(names(w, 32.0))).push(straight(app, 40.0));
    } else {
        let px = (s.height * 0.23).min(w * 0.36).clamp(58.0, 150.0).round();
        let pic = cover_now(app, spot::MINI, &t.art, px);
        let head = row![pic, names(w - px - 46.0, 40.0)].spacing(16).align_y(Center);
        all = all.push(grip(head));
        let left = s.height - px - small::TOOLS - if low { 100.0 } else { 150.0 };
        all = if left >= 90.0 {
            all.push(container(track(app, app.playing(), left)).height(Fill))
        } else {
            all.push(straight(app, 38.0))
        };
    }
    let all = all
        .push(container(keys(if low { 52.0 } else { 70.0 })).center_x(Fill))
        .push(film.then(|| film::switch(app, 170.0)).flatten().map(|f| container(f).center_x(Fill)))
        .push(tools);
    let all = container(all).padding(pad(edge, edge, 6.0, edge)).width(Fill).height(Fill);
    stack![all.align_y(Center), open].into()
}

/// The next car is called out, with its place on the grid.
pub fn leads(app: &App, song: &str) -> flourish::Flourish {
    let l = &app.look;
    let t = small(app);
    let up = if app.stage && app.poster { 34.0 } else { foot() + 26.0 };
    let n = app.pb.current_index + 1;
    flourish::leads(song, n, plain(&t.title), t.by, up, [l.accent, tar(l), chalk(l)])
}
