//! Metro: a subway map. The song is a train on its line, the next songs are the next stations.

use super::*;
use crate::face::{on, SIGNS, SIGNS_BOLD};
use iced::widget::{column, pin};

const TALL: f32 = 78.0;
const RED: f32 = 7.0;
const MAPPED: f32 = 1000.0;
/// Room for the names below the line of the train.
const NAMES: f32 = 66.0;

fn quiet(app: &App) -> Color {
    app.look.p.ink_dim
}
fn wide(app: &App) -> (f32, f32) {
    let w = super::super::home::full_width(app);
    (w, side(w))
}
/// The colours of the six lines.
fn lines(app: &App) -> [Color; 6] {
    face::chord(&app.look.t, app.look.accent)
}
/// The part of a line that still lies ahead.
fn ahead(app: &App) -> Color {
    mix(app.look.accent, app.look.p.paper, 0.56)
}
/// Enamel signs and departure boards: the ground and what is written on it.
fn board(app: &App) -> (Color, Color) {
    let p = &app.look.p;
    if app.look.paper_dark() {
        (p.paper_lift, p.ink)
    } else {
        (p.ink, p.paper)
    }
}
/// The round sign with the letter of a line.
pub fn badge<'a>(t: &str, c: Color, d: f32) -> El<'a> {
    let t = label(t).font(SIGNS_BOLD).size(d * 0.55).line_height(1.0).color(on(c));
    container(container(t).padding(pad(d * 0.05, 0.0, 0.0, 0.0)))
        .center(d)
        .style(plate_bare(c, d / 2.0))
        .into()
}
fn letter(i: usize) -> String {
    char::from(b'A' + (i % 26) as u8).to_string()
}
fn station<'a>(app: &App, d: f32, edge: f32, line: Color) -> El<'a> {
    let back = app.look.p.paper;
    let b = iced::Border { color: line, width: edge, radius: (d / 2.0).into() };
    container(space()).width(d).height(d).style(move |_| fill_style(back, b)).into()
}
fn block<'a>(w: impl Into<Length>, h: impl Into<Length>, c: Color) -> El<'a> {
    container(space()).width(w).height(h).style(bg(c)).into()
}
/// A line across the page, with trains on it while music plays.
fn run<'a>(app: &App, thick: f32, c: Color, seed: f32) -> El<'a> {
    let light = app.look.p.paper;
    let r = scene(Pic::Run, &[thick, 0.0, 1.0, seed], &[c, c, light]).live(app.hero_live());
    r.size(Fill, thick + 2.0).into()
}
fn title<'a>(app: &App, s: &str) -> El<'a> {
    label(s).font(SIGNS_BOLD).size(36.0).color(app.look.p.ink).fill().into()
}
/// Where the map begins. In a narrow window there is none.
fn clear(full: f32) -> f32 {
    if full >= MAPPED {
        full * 0.72
    } else {
        full
    }
}
/// It reaches from the top down to the middle of the train's line, `up` above the lower edge.
fn map(app: &App, full: f32, up: f32, thick: f32) -> El<'_> {
    if full < MAPPED {
        return space().into();
    }
    let (l, c) = (&app.look, lines(app));
    let k = (full / 1600.0).clamp(0.5, 1.5);
    let inks = [c[1], c[3], c[2], l.p.ink, l.p.paper];
    // It keeps to the right edge: the drawing is 1600 wide.
    let net = scene(Pic::Net, &[0.0, k, thick * k.min(1.0)], &inks).live(app.hero_live());
    container(net).height(Fill).clip(true).padding(pad(0.0, 0.0, up, 0.0)).into()
}
fn train(app: &App, thick: f32, first: f32, last: f32, runs: bool) -> Rail {
    Rail::Train { thick, first, last, on: runs, single: false, ground: app.look.p.paper }
}
fn high(thick: f32, tall: f32) -> f32 {
    (tall * 1.12 + thick * 1.65).ceil()
}
/// From the lower edge of the timeline up to the middle of its line.
fn rise(thick: f32) -> f32 {
    NAMES + thick * 1.15
}
fn inks(app: &App) -> [Color; 3] {
    [app.look.accent, ahead(app), app.look.p.ink]
}

pub fn nav(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let (ground, ink) = board(app);
    let c = lines(app);
    let words = w >= 960.0;
    let mut links = row![].spacing(if words { 32 } else { 14 }).height(Fill);
    for (i, (name, _, page)) in PAGES.into_iter().enumerate() {
        let on = here(app, page);
        let faint = alpha(ink, if on { 1.0 } else { 0.7 });
        let mut r = row![badge(&name[..1], c[i], 32.0)].spacing(11).align_y(Center);
        if words {
            r = r.push(label(name).size(19.0));
        }
        let b =
            button(r).padding([0, 4]).on_press(go(app, page)).style(move |_, st| looks::Style {
                text_color: if st == looks::Status::Active { faint } else { ink },
                ..looks::Style::default()
            });
        // The station on the red line below the page that is open.
        let stop: El = if on {
            let line = iced::Border { color: ink, width: 4.5, radius: 10.0.into() };
            container(mark_of("nav", l.accent, line)).width(20).height(20).into()
        } else {
            space().width(20).height(20).into()
        };
        let stop = container(stop).center_x(Length::Shrink).height(Fill).align_y(iced::Bottom);
        let cell = stack![
            container(b).height(TALL).align_y(Center),
            container(stop).width(Fill).height(Fill).align_x(Center)
        ]
        .height(Fill);
        links = links.push(cell);
    }
    let mut brand = row![];
    if !tight(app) {
        let name = label("Duskytunes").font(SIGNS_BOLD).size(26.0).color(ink);
        let name = mouse_area(name)
            .on_press(go(app, Page::Home))
            .interaction(iced::mouse::Interaction::Pointer);
        brand = brand.push(container(name).height(TALL).align_y(Center));
    }
    let tools = container(corner(app, ink, c[2])).height(TALL).align_y(Center);
    let front = row![brand, space::horizontal(), links, tools]
        .spacing(if words { 34 } else { 16 })
        .padding([0.0, edge]);
    let back = column![block(Fill, TALL, ground), block(Fill, RED, l.accent)];
    stack![back, front.height(Fill)].width(Fill).height(top()).into()
}

pub fn bar(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = (app.size.width, side(app.size.width));
    let (ground, ink) = board(app);
    let faint = alpha(ink, 0.66);
    let t = small(app);
    let words = column![
        label(t.title).font(SIGNS_BOLD).size(19.0).color(ink).fill(),
        label(t.by).size(17.0).color(faint).fill()
    ]
    .spacing(3);
    let song = row![playing_cover(app, spot::BAR, &t.art, 68.0, 0.0), rolled(app, words)]
        .spacing(20)
        .align_y(Center);
    let open = if app.stage { Message::Stage(false) } else { Message::Poster };
    let hot = lines(app)[2];
    let mut r = row![
        container(to_stage(song, open)).width(Length::FillPortion(if w < 1100.0 { 5 } else { 3 })),
        back_key(app, 23.0, ink, hot),
        play_key(app, t.icon, 52.0, toggle_play()),
        sign("next", 23.0, ink, hot, call("next_track")),
    ]
    .spacing(12)
    .align_y(Center);
    if w >= 820.0 {
        let clock = |s: f64| label(time(s)).size(17.0).color(faint);
        let rail =
            Rail::Train { thick: 9.0, first: 74.0, last: 13.0, on: false, single: true, ground };
        let line = seek(app, rail, high(9.0, 28.0), [l.accent, mix(ground, ink, 0.34), ink]);
        // The line lies low in its place, the train stands on it.
        let line = container(line).padding(pad(0.0, 0.0, 14.0, 0.0));
        r = r
            .push((w >= 1100.0).then(|| clock(app.pb.shown_position())))
            .push(line.width(Length::FillPortion(5)))
            .push((w >= 1100.0).then(|| clock(app.pb.duration)));
    }
    let r = container(r.push(extras_in(app, w, ink, hot)));
    let r = r.padding([0.0, edge]).height(Fill).align_y(Center);
    floor(app, ground, 0.0, container(r).height(foot()))
}

/// The line from edge to edge: the song runs to the first big station, the next songs have the ones
/// behind it.
fn timeline(app: &App, full: f32, edge: f32, thick: f32, tall: f32) -> El<'_> {
    let l = &app.look;
    let h = high(thick, tall);
    let d = (thick * 2.1).round();
    let y = h - thick * 1.15;
    let at: &[f32] = match full {
        w if w >= 1180.0 => &[0.6125, 0.7875, 0.96875],
        // Where the lines of the map come down.
        w if w >= MAPPED => &[0.7875, 0.96875],
        w if w >= 720.0 => &[0.62, 0.9],
        _ => &[0.92],
    };
    let first = edge + d / 2.0;
    let end = full * at[0];
    let line = seek(app, train(app, thick, first, full - end, true), h, inks(app));
    let size = if thick > 20.0 { 21.0 } else { 18.0 };
    let clock = column![
        label(time(app.pb.shown_position())).font(SIGNS_BOLD).size(size).color(l.p.ink),
        label(format!("of {}", time(app.pb.duration))).size(size - 1.0).color(quiet(app))
    ];
    let below = h + 8.0;
    let line = container(line).height(h);
    let mut all = stack![line];
    if app.pb.duration > 0.0 {
        all = all.push(pin(clock).x(edge).y(below));
    }
    let next = coming(app, at.len());
    for (n, x) in at.iter().enumerate() {
        let x = full * x;
        if n > 0 {
            all = all.push(pin(station(app, d, d * 0.17, l.p.ink)).x(x - d / 2.0).y(y - d / 2.0));
        }
        let Some((i, song)) = next.get(n) else { continue };
        let t = Track(song);
        // Where there is no room to the right, the words go to the left.
        let right = n + 1 == at.len() || at[0] > 0.7;
        let last = if at[0] > 0.7 { full * 0.16 } else { (full * 0.09).max(130.0) };
        let w = match at.get(n + 1) {
            _ if right && n == 0 => full * 0.55,
            _ if right => last,
            Some(to) if n + 2 == at.len() => full * to - x - last,
            Some(to) => full * to - x - 20.0,
            None => last,
        };
        let w = w.min(290.0);
        let (mut a, mut b) = (
            label(t.title()).font(SIGNS_BOLD).size(size).color(l.p.ink).fill(),
            label(t.artists()).size(size - 1.0).color(quiet(app)).fill(),
        );
        if right {
            (a, b) = (a.align_right(), b.align_right());
        }
        let words = tap_next(app, *i, container(column![a, b].spacing(1)).padding([4, 8]).width(w));
        let from =
            if right { (x + d / 2.0 - w + 8.0).min(full - w - 8.0) } else { x - d / 2.0 - 8.0 };
        all = all.push(pin(words).x(from).y(below - 4.0));
    }
    all.width(Fill).height(h + NAMES).into()
}

/// The line on its own, `h` high.
pub fn plain_line(app: &App, h: f32) -> El<'_> {
    let thick = (h * 0.2).min(12.0);
    let tall = (h - thick * 1.65) / 1.12;
    seek(app, train(app, thick, tall * 2.8, thick * 1.4, true), h, inks(app))
}

/// The names in a subtitle like "Adele, Sia and more", to write them on stations.
fn stops(sub: &str) -> Vec<String> {
    let all = sub.replace(" and more", "").replace(" & ", ", ").replace(" and ", ", ");
    let all: Vec<String> =
        all.split(", ").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    if all.len() >= 2 {
        all
    } else {
        Vec::new()
    }
}

/// One of the lines "made for you": its letter, its name, and the stations it calls at.
fn service<'a>(app: &App, i: usize, m: &Value, w: f32) -> El<'a> {
    let l = &app.look;
    let c = lines(app)[i % 6];
    let sub = text(m, "subtitle");
    let names = stops(sub);
    let long = w >= 860.0;
    let mut words =
        column![label(text(m, "title")).font(SIGNS_BOLD).size(25.0).color(l.p.ink).fill()];
    if !long || names.is_empty() {
        words = words.push(label(sub.to_string()).size(17.0).color(quiet(app)).fill());
    }
    let words = container(words.spacing(3)).width(if long { Length::Fixed(280.0) } else { Fill });
    let pic = container(cover(app, m, 72.0, 0.0)).padding(4).style(bg(l.p.ink));
    let mut r = row![badge(&letter(i), c, 54.0), words].spacing(20).align_y(Center);
    if long {
        let n = if w >= 1240.0 { 4 } else { 3 };
        let cells = (0..n).map(|k| {
            let last = k + 1 == n;
            let d = if last { 32.0 } else { 24.0 };
            let name = names.get(k).cloned().unwrap_or_default();
            let name = label(name).size(16.0).color(quiet(app)).fill().center();
            let cell = column![
                space().height(32),
                container(station(app, d, d * 0.18, l.p.ink)).center_y(32),
                name
            ];
            container(cell.spacing(6).align_x(Center)).width(Fill).height(Fill).into()
        });
        let line = column![space().height(48), run(app, 12.0, c, i as f32 + 1.0)];
        // It ends at its last station, in the middle of the last cell.
        let part = (n * 2 - 1) as u16;
        let line = row![container(line).width(Length::FillPortion(part)), space().width(Fill)];
        let stations = stack![line, row(cells)].width(Fill).height(Fill);
        let line = column![space().height(48), run(app, 12.0, c, 0.0)];
        let pic = stack![container(pic).height(Fill).align_y(Center)].push_under(line);
        r = row![r.push(pic.width(120).height(Fill)), stations];
    } else {
        r = r.push(pic);
    }
    let r = container(r.align_y(Center)).height(108).align_y(Center);
    tap(app, m, column![hline(alpha(l.p.ink, 0.14)), r])
}

/// A departure board.
fn departures<'a>(app: &'a App, name: &str, all: &[Value], way: &Option<Message>) -> El<'a> {
    let c = lines(app);
    let (ground, ink) = board(app);
    let name = label(name).font(SIGNS_BOLD).size(34.0).color(ink).fill();
    // On the board the sign is lit.
    let inks = crate::widgets::slider::Inks { ink, paper: ground, ..slider_inks(&app.look) };
    let key = way.clone().map(|m| further_in(About::Things, inks, m));
    let mut col = column![row![name].push(key).spacing(20).align_y(Center)];
    col = col.push(space().height(14));
    for (i, it) in all.iter().enumerate() {
        let r = row![
            badge(&letter(i), c[i % 6], 32.0),
            label(text(it, "title")).size(20.0).color(c[2]).fill(),
            label(text(it, "subtitle")).size(18.0).color(alpha(ink, 0.8)).fill()
        ]
        .spacing(20)
        .align_y(Center);
        let r = container(r).height(56).align_y(Center);
        col = col.push(tap(app, it, column![hline(alpha(ink, 0.18)), r]));
    }
    container(col).padding([30, 36]).width(Fill).style(plate_bare(ground, 6.0)).into()
}

fn hero(app: &App, full: f32, edge: f32) -> El<'_> {
    let l = &app.look;
    let t = top_song(app);
    let w = full - 2.0 * edge;
    let px = (w * 0.27).clamp(170.0, 390.0).round();
    let size = (w * 0.084).clamp(42.0, 122.0);
    let plays = app.pb.now.is_some();
    let gap = (w * 0.04).clamp(22.0, 60.0);
    let mut words = column![
        row![badge("1", l.accent, 38.0), label(t.hello).size(21.0).color(l.p.ink).fill()]
            .spacing(14)
            .align_y(Center),
        big(t.title, size, SIGNS_BOLD, 0.98, l.p.ink, 2.0),
        label(t.by).size(27.0).color(l.p.ink).fill(),
        row![play_key(app, t.icon, 76.0, t.play)]
            .push(plays.then(|| sign("next", 29.0, l.p.ink, l.accent, call("next_track"))))
            .push(plays.then(|| like(app, 28.0, (l.p.ink, l.accent, l.accent))))
            .spacing(16)
            .align_y(Center)
    ]
    .spacing(16)
    .max_width(clear(full) - edge - px - gap);
    if let Some(p) = chosen(app, 90.0) {
        words = words.push(p);
    }
    let pic = to_stage(playing_cover(app, spot::FRONT, &t.art, px, 0.0), Message::Poster);
    // Straight in the row the limit would not count.
    let r = row![pic, container(words).width(Fill)].spacing(gap);
    let top = container(r).padding(pad(48.0, edge, 0.0, edge));
    let thick = if full < 900.0 { 14.0 } else { 18.0 };
    let all = column![top, space().height(28), timeline(app, full, edge, thick, thick * 2.7)];
    // The lines come down from the top and end at the train's.
    stack![all].push_under(map(app, full, rise(thick), 16.0)).into()
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let l = &app.look;
    let c = lines(app);
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let inside = |x: El<'a>| -> El<'a> { container(x).padding([0.0, edge]).width(Fill).into() };
    let part = |name: &str, way: &Option<Message>, body: El<'a>| {
        inside(column![led(app, title(app, name), About::Things, way), body].spacing(26).into())
    };
    let mut all = column![].spacing(78).width(Fill);
    if d.mood.is_empty() {
        if !d.recent.is_empty() {
            let (n, cell) = columns(w, 160.0, 26.0, 7);
            let cards = d.recent.iter().take(n).map(|it| {
                let stop = container(station(app, 32.0, 5.5, l.p.ink)).padding([0, 6]);
                let words = column![
                    label(text(it, "title")).font(SIGNS_BOLD).size(18.0).color(l.p.ink).fill(),
                    label(text(it, "subtitle")).size(17.0).color(quiet(app)).fill()
                ];
                let all = column![cover(app, it, cell, 0.0), stop, words.spacing(1)];
                tap(app, it, all.spacing(20).width(cell))
            });
            let line = column![space().height(cell + 20.0 + 8.0), run(app, 14.0, c[1], 7.0)];
            let cards = inside(table(cards.collect(), n, cell, 26.0, 0.0));
            let name =
                inside(led(app, title(app, "Recently played"), About::Things, &d.ways.recent));
            let body = column![name, stack![cards].push_under(line)];
            all = all.push(body.spacing(26));
        }
        if !d.mixes.1.is_empty() {
            let rows = d.mixes.1.iter().take(6).enumerate().map(|(i, m)| service(app, i, m, w));
            all = all.push(part(&d.mixes.0, &d.ways.mixes, column(rows).into()));
        }
        let two = w >= 1080.0;
        let mut halves: Vec<El> = Vec::new();
        if d.fresh.1.len() >= 2 {
            let some = &d.fresh.1[..d.fresh.1.len().min(7)];
            halves.push(departures(app, &d.fresh.0, some, &d.ways.fresh));
        }
        if !d.artists.is_empty() {
            let both = two && !halves.is_empty();
            let half = if both { w * 0.46 - 60.0 } else { w };
            let (n, cell) = columns(half, 140.0, 12.0, if both { 4 } else { 8 });
            let some = d.artists.iter().take(if both { n * 2 } else { n }).enumerate();
            let cards = some.map(|(i, a)| {
                let pic = container(cover(app, a, 112.0, 56.0)).padding(8);
                let pic = pic.style(plate_bare(c[i % 6], 64.0));
                let name = label(text(a, "title")).font(SIGNS_BOLD).size(16.0).color(l.p.ink);
                let card = column![pic, name.fill().center()].spacing(10).width(cell);
                tap(app, a, card.align_x(Center))
            });
            let cards = table(cards.collect(), n, cell, 12.0, 26.0);
            halves.push(
                column![led(app, title(app, "Artists"), About::People, &d.ways.artists), cards]
                    .spacing(26)
                    .into(),
            );
        }
        if two && halves.len() == 2 {
            let artists = halves.pop();
            let r = row(halves.pop().map(|b| container(b).width(w * 0.54).into()))
                .push(artists)
                .spacing(60);
            all = all.push(inside(r.into()));
        } else {
            all = halves.into_iter().fold(all, |all, h| all.push(inside(h)));
        }
        if d.songs.1.len() >= 3 {
            let n = d.songs.1.len().min(6);
            let rows = (0..n).map(|i| {
                let it = &d.songs.1[i];
                let r = row![
                    cover(app, it, 44.0, 0.0),
                    label(text(it, "title")).font(SIGNS_BOLD).size(20.0).color(l.p.ink).fill(),
                    label(text(it, "subtitle")).size(18.0).color(quiet(app)).fill()
                ];
                let r = container(r.spacing(18).align_y(Center)).height(62).align_y(Center);
                tap_song(app, &d.songs, i, stop_row(app, (i, n), false, c[3], r.into()))
            });
            all = all.push(part(&d.songs.0, &d.ways.songs, column(rows).into()));
        }
    }
    if !d.moods.is_empty() {
        let (n, cell) = columns(w, 220.0, 18.0, 5);
        let cards = (0..d.moods.len()).map(|i| {
            let on_it = d.moods[i].1 == d.mood;
            let ground = if on_it { l.p.ink } else { c[(i + 1) % 6] };
            let words = label(&d.moods[i].0).font(SIGNS_BOLD).size(25.0).color(on(ground)).fill();
            let words = container(words).padding([0, 32]).height(92).align_y(Center);
            let card = stack![words].push_under(scene(Pic::Ticket, &[12.0], &[ground]));
            let card = mouse_area(card.width(cell))
                .on_press(mood_msg(d, i))
                .interaction(iced::mouse::Interaction::Pointer);
            wave(reveal(card, space()).lift(5.0)).into()
        });
        let cards = table(cards.collect(), n, cell, 18.0, 18.0);
        all = all.push(part("Tickets for a mood", &None, cards));
    }
    if d.has_more(app) {
        all = all.push(inside(d.more(app)));
    }
    if !d.mood.is_empty() {
        return container(all).padding(pad(40.0, 0.0, 0.0, 0.0)).into();
    }
    column![hero(app, full, edge), space().height(64), all].into()
}

/// A row that is a station on a line going down. `(i, n)`: which of how many.
fn stop_row<'a>(
    app: &App,
    (i, n): (usize, usize),
    plays: bool,
    line: Color,
    content: El<'a>,
) -> El<'a> {
    let l = &app.look;
    let (d, edge) = if plays { (38.0, 7.0) } else { (26.0, 5.0) };
    let half = |there: bool| block(14, Fill, if there { line } else { Color::TRANSPARENT });
    let rail = column![half(i > 0), half(i + 1 < n)].width(14).height(Fill);
    let stop = station(app, d, edge, if plays { l.accent } else { l.p.ink });
    let stop = stack![iced::widget::center(rail), iced::widget::center(stop)];
    let content = column![content, hline(alpha(l.p.ink, 0.11))];
    row![stop.width(44).height(Fill), container(content).width(Fill)]
        .spacing(20)
        .height(Length::Shrink)
        .into()
}

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let left_w = (full * 0.25).clamp(240.0, 400.0).round();
    let c = l.accent;
    let first: String = list.title.chars().find(|c| c.is_alphabetic()).into_iter().collect();
    let first = if first.is_empty() { "A".to_string() } else { first.to_uppercase() };
    let name = big(list.title, (left_w * 0.15).clamp(34.0, 58.0), SIGNS_BOLD, 1.0, l.p.ink, 3.0);
    let left = column![
        artwork(app, list.art, left_w, 0.0, "playlist"),
        row![badge(&first, c, 58.0), name].spacing(16).align_y(Center),
        label(list.meta.clone()).size(19.0).color(quiet(app)).fill(),
        row![play_key(app, "play", 70.0, Message::PlayFrom(None, Some(false))), list.tools(app)]
            .spacing(14)
            .align_y(Center),
        super::super::media::filter(app, "Find in it")
    ]
    .spacing(20);
    let w = full - 2.0 * edge - left_w - 70.0;
    let n = list.len();
    let right = list.rows(app, 57.0, |i| {
        let t = list.song(i);
        let on = list.plays(app, i);
        let (ink, dim) = if on { (c, c) } else { (l.p.ink, quiet(app)) };
        let mut r = row![label(t.title()).font(SIGNS_BOLD).size(20.0).color(ink).fill()]
            .spacing(14)
            .align_y(Center);
        if w >= 560.0 {
            r = r.push(label(t.artists()).size(19.0).color(dim).fill());
        }
        if on {
            r = r.push(sounding(app, 24.0, c));
        }
        let r = r
            .push(row_heart(app, &t, (l.p.ink, l.accent)))
            .push(label(t.duration()).size(19.0).color(dim).width(58).align_right());
        let r = container(r).height(56).align_y(Center).into();
        list.press(app, i, hovered_row(l, stop_row(app, (i, n), on, c, r)))
    });
    beside(app, &list, left_w, 70.0, 40.0, left.into(), right)
}

pub fn search(app: &App) -> El<'_> {
    let l = &app.look;
    let c = lines(app);
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let size = (w * 0.09).clamp(44.0, 122.0);
    let line = column![space().height(9), run(app, 14.0, c[1], 2.0)];
    let line = stack![line, pin(station(app, 32.0, 5.5, l.p.ink)).x(edge)].height(34);
    let head = column![
        container(ask(app, size, SIGNS_BOLD, "Where to?")).padding(pad(18.0, edge, 0.0, edge)),
        line
    ];
    let body: El = match found(app) {
        Err(e) => container(e).padding(pad(24.0, edge, 0.0, edge)).height(Fill).into(),
        Ok(f) => {
            let n = f.songs.len().min(8);
            let songs = f.songs.iter().take(n).enumerate().map(|(i, s)| {
                let t = Track(s);
                let mut r =
                    row![label(t.title()).font(SIGNS_BOLD).size(20.0).color(l.p.ink).fill()];
                if w >= 620.0 {
                    r = r.push(label(t.artists()).size(18.0).color(quiet(app)).fill());
                }
                let r = r
                    .push(row_heart(app, &t, (l.p.ink, l.accent)))
                    .push(label(t.duration()).size(18.0).color(quiet(app)));
                let r = container(r.spacing(14).align_y(Center)).height(57).align_y(Center).into();
                song_press(app, s, stop_row(app, (i, n), false, l.accent, r))
            });
            let mut r = row![].spacing(56);
            if let Some(t) = f.top.as_ref().filter(|_| w >= 800.0) {
                let d = (w * 0.22).clamp(190.0, 320.0).round();
                let artist = text(t, "kind") == "artist";
                let round = if artist { d / 2.0 } else { 0.0 };
                let edge = if artist { 12.0 } else { 0.0 };
                let pic = container(cover(app, t, d - 2.0 * edge, (round - edge).max(0.0)))
                    .padding(edge)
                    .style(plate_bare(c[2], round));
                let name = label(text(t, "title")).font(SIGNS_BOLD).size(28.0).color(l.p.ink);
                let sub = label(text(t, "subtitle")).size(18.0).color(quiet(app)).fill();
                let words = column![name.fill(), sub].spacing(2);
                r = r.push(tap(app, t, column![pic, words].spacing(16).width(d)));
            }
            r = r.push(container(column(songs).push(more_songs(app, &f))).width(Fill));
            let beside = w >= 1240.0 && !f.albums.is_empty();
            if beside {
                let some = &f.albums[..f.albums.len().min(6)];
                r = r.push(
                    container(departures(app, "Albums", some, &found_all(&f.albums, "albums")))
                        .width(w * 0.34),
                );
            }
            let mut all = column![r].spacing(60);
            for (name, some, key) in
                [("Albums", &f.albums, "albums"), ("Playlists", &f.playlists, "playlists")]
            {
                if !some.is_empty() && !(beside && name == "Albums") {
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

pub fn lyrics(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let area = app.size.height - foot() - top();
    if !sings(app) {
        return container(verses(app)).padding([0.0, edge]).height(Fill).into();
    }
    let size = (w * 0.062).clamp(34.0, 100.0);
    let thick = 18.0;
    let rail = |c: Color| block(thick, Fill, c);
    // Behind the train the line is bright, ahead of it pale.
    let halves = |a: Color, b: Color| {
        iced::widget::center(column![rail(a), rail(b)].width(thick)).height(Fill)
    };
    let (red, pale) = (l.accent, ahead(app));
    let near = |step: i32| -> El<'_> {
        let gone = step < 0;
        let c = if gone { red } else { pale };
        let ink = if gone { l.p.ink } else { mix(l.p.ink, pale, 0.4) };
        let words = alpha(l.p.ink, if gone { 0.4 } else { 0.72 });
        let size = (size * 0.38).max(19.0);
        let words = sung(app, step, size, SIGNS, (words, words)).leading(1.25).within(size * 2.6);
        let stop = stack![halves(c, c), iced::widget::center(station(app, 30.0, 5.5, ink))];
        let words = container(words).padding([size * 0.42, 0.0]).align_y(Center);
        row![stop.width(56).height(Fill), words.width(Fill)]
            .spacing(34)
            .align_y(Center)
            .height(Length::Shrink)
            .into()
    };
    let now = sung(app, 0, size, SIGNS_BOLD, (l.p.ink, alpha(l.p.ink, 0.28)))
        .leading(1.2)
        .voice(Voice::Line(red))
        .within(area * 0.4);
    let stop = stack![halves(red, pale), iced::widget::center(station(app, 56.0, 10.0, l.p.ink))];
    let now = row![
        stop.width(56).height(Fill),
        container(now).padding(pad(size * 0.2, 0.0, size * 0.34, 0.0)).width(Fill)
    ]
    .spacing(34)
    .height(Length::Shrink);
    let short = area < 480.0;
    let mut all = column![container(halves(red, red)).width(56).height(area * 0.05)];
    if !short {
        all = all.push(near(-2));
    }
    all = all.push(near(-1)).push(now).push(near(1));
    if !short {
        all = all.push(near(2)).push(near(3));
    }
    let all = all.push(container(halves(pale, pale)).width(56).height(Fill));
    let all = container(all).padding([0.0, edge]).width(Fill).height(Fill).clip(true);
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
    let thick = if full < 900.0 { 16.0 } else { 22.0 };
    let line = timeline(app, full, edge, thick, thick * 2.6);
    let line_h = high(thick, thick * 2.6) + NAMES;
    // A window that is higher than wide has the cover above the words.
    let tall = full < 760.0 && room > full * 1.1;
    let px =
        if tall { w.min(room - line_h - 330.0) } else { (w * 0.34).min(room - line_h - 130.0) };
    let px = px.clamp(150.0, 560.0).round();
    let gap = (w * 0.045).clamp(22.0, 80.0);
    let title = (w * 0.1).min(px * 0.34).clamp(40.0, 144.0);
    let by = label(t.by).size((title * 0.26).max(20.0)).color(l.p.ink).fill();
    let head = if tall { big_middle } else { big };
    let words = column![
        head(t.title, title, SIGNS_BOLD, 0.98, l.p.ink, 2.0),
        if tall { by.center() } else { by },
        row![
            sign("previous", 33.0, l.p.ink, l.accent, call("prev_track")),
            play_key(app, t.icon, 96.0, toggle_play()),
            sign("next", 33.0, l.p.ink, l.accent, call("next_track")),
            like(app, 30.0, (l.p.ink, l.accent, l.accent)),
            sign("mic", 24.0, l.p.ink, l.accent, Message::Stage(true)),
            sign("chevron-down", 26.0, l.p.ink, l.accent, Message::Stage(false))
        ]
        .spacing(14)
        .align_y(Center)
    ]
    .spacing(20);
    let pic = playing_cover(app, spot::FRONT, &t.art, px, 0.0);
    let pic = to_stage(pic, Message::Stage(true));
    let r: El = if tall {
        column![pic, words.align_x(Center)].spacing(28).align_x(Center).width(Fill).into()
    } else {
        let words = words.max_width(clear(full) - edge - px - gap);
        row![pic, container(words).width(Fill)].spacing(gap).align_y(Center).into()
    };
    let r = container(r).padding([0.0, edge]).height(Fill).align_y(Center);
    let back = map(app, full, rise(thick) + 24.0, 16.0);
    let front = column![r, line, space().height(24)].height(Fill);
    stack![back, front].width(Fill).height(Fill).into()
}

pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let l = &app.look;
    let t = small(app);
    let (ground, ink) = board(app);
    let next = coming(app, 1).first().map(|(_, n)| format!("Next, {}", Track(n).title()));
    let next = next.unwrap_or_else(|| "Duskytunes".into());
    let head =
        row![badge("1", l.accent, 28.0), label(next).font(SIGNS_BOLD).size(16.0).color(ink).fill()]
            .spacing(12)
            .align_y(Center);
    let head = row![grip(container(head).width(Fill)), enlarge(ink, lines(app)[2])];
    let head = container(head.spacing(6).align_y(Center)).padding(pad(0.0, 8.0, 0.0, 18.0));
    let head = container(head).height(48).align_y(Center).style(bg(ground));
    let px = (s.height - 326.0).min(s.width - 64.0).max(70.0).round();
    let pic = playing_cover(app, spot::MINI, &t.art, px, 0.0);
    let words = column![
        label(t.title).font(SIGNS_BOLD).size(29.0).color(l.p.ink).fill().center(),
        label(t.by).size(17.0).color(quiet(app)).fill().center()
    ]
    .spacing(2);
    let line = seek(app, train(app, 11.0, 34.0, 34.0, true), high(11.0, 28.0), inks(app));
    let keys = row![
        sign("previous", 25.0, l.p.ink, l.accent, call("prev_track")),
        play_key(app, t.icon, 56.0, toggle_play()),
        sign("next", 25.0, l.p.ink, l.accent, call("next_track"))
    ]
    .spacing(18)
    .align_y(Center);
    let body = column![grip(pic), grip(container(words).padding([0, 20])), line, keys, tools]
        .spacing(9)
        .align_x(Center);
    column![head, block(Fill, 5, l.accent), container(body).center(Fill)].into()
}

#[cfg(test)]
mod tests {
    use super::stops;

    #[test]
    fn the_names_of_a_mix_become_stations() {
        assert_eq!(stops("Adele, Sia & Dido and more"), ["Adele", "Sia", "Dido"]);
        assert!(stops("Made for you").is_empty());
    }
}
