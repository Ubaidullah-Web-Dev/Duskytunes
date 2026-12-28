//! Arcade: looks like an old cartridge game. Playlists are maps and the hills move with the music.

use super::*;
use crate::face::{PIXEL, PRESS};
use crate::theme::hex;
use iced::widget::column;

const LINE: f32 = 4.0;

fn caps(s: &str) -> String {
    s.to_uppercase()
}
fn press<'a>(s: impl Into<String>, size: f32, c: Color) -> crate::widgets::shout::Shout {
    // A black shadow under dark letters only blurs them.
    let under =
        if crate::theme::luma(c) < 0.25 { mix(c, Color::WHITE, 0.62) } else { Color::BLACK };
    shout(s, size, c, under).thick(0.0).shadow((size / 7.0).clamp(2.0, 5.0)).font(PRESS, 1.25)
}
fn gold(app: &App) -> Color {
    app.look.accent
}
fn night(app: &App) -> Color {
    let p = &app.look.p;
    if app.look.paper_dark() {
        mix(p.paper, Color::BLACK, 0.4)
    } else {
        mix(p.paper, p.ink, 0.1)
    }
}
fn wide(app: &App) -> (f32, f32) {
    let w = super::super::home::full_width(app);
    (w, side(w))
}

/// Whether it uses its own colours instead of a skin's.
fn own(app: &App) -> bool {
    app.look.t.skin_id.starts_with("own:")
}

fn world(app: &App, i: usize) -> usize {
    match i % 6 {
        i @ (0 | 1) if !app.look.paper_dark() => 1 - i,
        i => i,
    }
}
/// Sky colours from top to bottom, taken from the skin if one is used.
pub fn sky(app: &App, i: usize) -> [Color; 8] {
    const PAL: [[&str; 8]; 6] = [
        ["#120b3a", "#23135c", "#43207c", "#7c2c8c", "#cf4a86", "#ff8a6b", "#4a2a86", "#2b1a5e"],
        ["#5bb8f0", "#7fcbf4", "#a4dcf6", "#c9ebf5", "#fbe9c0", "#ffd79a", "#6fae7a", "#3f8a5e"],
        ["#04121f", "#08233a", "#0d3854", "#14526e", "#1d7086", "#2f94a0", "#123c52", "#0a2536"],
        ["#2a3346", "#36425a", "#45536d", "#566782", "#6d7f99", "#8b9cb2", "#3b4860", "#28324a"],
        ["#5a1238", "#8c1d45", "#c22f4c", "#ec5648", "#ff8a4a", "#ffc05c", "#8a2a5a", "#561a40"],
        ["#3a2414", "#5c3a1e", "#855629", "#b07838", "#d49c50", "#efc27c", "#7a4c26", "#4c2e18"],
    ];
    let l = &app.look;
    let c = face::chord(&l.t, l.accent);
    let (from, to) = (l.p.paper, c[i % 6]);
    let at = |k: f32| mix(from, to, k);
    let made = [at(0.0), at(0.14), at(0.3), at(0.48), at(0.68), at(0.9), at(0.36), at(0.18)];
    if !own(app) {
        return made;
    }
    // A cover colours the sky without taking the place it shows away.
    let k = l.t.tones.map_or(0.0, |(_, k)| k * 0.72);
    let usual = PAL[world(app, i)].map(hex);
    std::array::from_fn(|n| mix(usual[n], made[n], k))
}
pub fn wood(app: &App) -> (Color, Color) {
    let l = &app.look;
    if l.t.skin_id.starts_with("own:") {
        return (hex("#a56b42"), hex("#5c3622"));
    }
    (mix(l.accent, l.p.paper, 0.35), mix(l.accent, Color::BLACK, 0.5))
}
pub(super) fn land<'a>(
    app: &App,
    i: usize,
    px: f32,
    (ground, sun, sun_x, run): (f32, f32, f32, f32),
) -> Scene {
    let night = if world(app, i) == 1 { 0.0 } else { 1.0 };
    let rain = match (i % 6 == 3, own(app)) {
        (true, true) => 1.0,
        (false, true) => 0.0,
        (true, false) => 2.0,
        (false, false) => -1.0,
    };
    scene(Pic::Land, &[ground, sun, sun_x, run, px, night, rain, i as f32], &sky(app, i))
}

fn frame<'a>(app: &App, content: impl Into<El<'a>>) -> El<'a> {
    let (ink, back) = (app.look.p.ink, app.look.p.paper_lift);
    let shade = iced::Shadow {
        color: Color { a: 0.5, ..Color::BLACK },
        offset: iced::Vector::new(0.0, 8.0),
        blur_radius: 0.0,
    };
    let inner = container(content).padding(LINE).width(Fill).style(move |_| container::Style {
        shadow: shade,
        ..fill_style(back, border(ink, LINE, 0.0))
    });
    inner.into()
}
const RED: &str = "#ff3b5c";

fn framed<'a>(app: &App, url: &str, px: f32, line: f32, c: Color) -> El<'a> {
    container(artwork(app, url, px, 0.0, "music")).padding(line).style(plate_bare(c, 0.0)).into()
}
fn choice<'a>(app: &App, name: &str, on: bool, msg: Message) -> El<'a> {
    let (ink, hot) = (app.look.p.ink, gold(app));
    let words = |s: String, c: Color| container(press(s, 18.0, c)).padding([6, 0]);
    let base =
        words(format!("{}{}", if on { ">" } else { " " }, caps(name)), if on { hot } else { ink });
    let over = words(format!(">{}", caps(name)), hot).style(bg(app.look.p.paper_lift));
    mouse_area(reveal(base, over).from(0.0, 0.0))
        .on_press(msg)
        .interaction(iced::mouse::Interaction::Pointer)
        .into()
}
fn title<'a>(app: &App, s: &str) -> El<'a> {
    container(press(caps(s), 28.0, gold(app)).within(1.0)).padding(pad(34.0, 0.0, 6.0, 0.0)).into()
}

pub fn nav(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let ink = if nav_on_page(app) { Color::WHITE } else { l.p.ink };
    let small = w < 860.0;
    let size = if w >= 1100.0 {
        20.0
    } else if small {
        12.0
    } else {
        14.0
    };
    let name = press("DUSKYTUNES", size * 1.2, gold(app));
    let name = mouse_area(name)
        .on_press(go(app, Page::Home))
        .interaction(iced::mouse::Interaction::Pointer);
    let mut r = row![].spacing(size * if small { 0.95 } else { 1.7 }).align_y(Center);
    if !slim(app) {
        r = r.push(name).push(space::horizontal());
    }
    for (name, _, page) in PAGES {
        let on = here(app, page);
        let words = |c| {
            press(format!("{}{}", if on && !slim(app) { ">" } else { "" }, caps(name)), size, c)
        };
        let c = if on { gold(app) } else { ink };
        let b = reveal(words(c), words(gold(app))).from(0.0, 0.0);
        let b =
            mouse_area(b).on_press(go(app, page)).interaction(iced::mouse::Interaction::Pointer);
        r = r.push(b);
    }
    if slim(app) {
        r = r.push(space::horizontal());
    }
    let r = r.push(corner(app, ink, gold(app)));
    container(r).padding([0.0, edge]).height(top()).align_y(Center).into()
}

pub fn bar(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = (app.size.width, side(app.size.width));
    let t = small(app);
    let words = column![
        label(caps(&t.title)).font(PRESS).size(16.0).color(l.p.ink).fill(),
        label(t.by).font(PIXEL).size(24.0).color(l.p.ink).fill()
    ]
    .spacing(6);
    let song = row![playing_cover(app, spot::BAR, &t.art, 72.0, 0.0), rolled(app, words)]
        .spacing(26)
        .align_y(Center);
    let c = l.p.ink;
    let mut r = row![
        container(to_stage(song, Message::Stage(!app.stage)))
            .width(Length::FillPortion(if w < 1100.0 { 4 } else { 3 })),
        back_key(app, 28.0, c, gold(app)),
        play_key(app, t.icon, 52.0, toggle_play()),
        sign("next", 28.0, c, gold(app), call("next_track")),
    ]
    .spacing(14)
    .align_y(Center);
    if w >= 860.0 {
        let green = face::chord(&l.t, l.accent)[1];
        let line = seek(app, Rail::Pixels, 30.0, [green, night(app), c]);
        let clock = |s: f64| label(time(s)).font(PRESS).size(16.0).color(c);
        r = r
            .push((w >= 1100.0).then(|| clock(app.pb.shown_position())))
            .push(container(line).width(Length::FillPortion(4)))
            .push((w >= 1100.0).then(|| clock(app.pb.duration)));
    }
    if (1200.0..1380.0).contains(&w) || w >= 1500.0 {
        let full = (app.pb.volume / 20.0).round() as usize;
        let hearts = (0..5).map(|i| {
            let red = if i < full { hex(RED) } else { mix(night(app), c, 0.28) };
            sign("heart-filled", 26.0, red, hex("#ff7a90"), Message::Hearts((i + 1) as f64 * 20.0))
        });
        r = r.push(row(hearts).spacing(-14.0));
    }
    let r = r.push(extras(app, w.min(1379.0)));
    let r = container(r).padding([0.0, edge]).height(Fill).align_y(Center);
    let line = container(space()).width(Fill).height(LINE).style(bg(c));
    floor(app, night(app), 0.0, container(column![line, r]).height(foot()))
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let mut all = column![].spacing(18).width(Fill);
    if d.mood.is_empty() && !d.recent.is_empty() {
        let (n, cell) = columns(w, 150.0, 16.0, 8);
        let cards =
            d.recent.iter().take(n).enumerate().map(|(i, it)| cartridge(app, it, cell, i == 0));
        all = all
            .push(led(app, title(app, "Pick a cartridge"), About::Things, &d.ways.recent))
            .push(table(cards.collect(), n, cell, 16.0, 20.0));
    }
    if !d.mixes.1.is_empty() {
        let (n, cell) = columns(w, 330.0, 28.0, 3);
        let cards = d.mixes.1.iter().take(n * 2).enumerate().map(|(i, m)| {
            let pic = land(app, i, 4.0, (10.0, 11.0, 0.68, -1.0)).size(Fill, 200.0);
            let words = column![
                label(format!("WORLD {}", i + 1)).font(PRESS).size(14.0).color(gold(app)),
                label(caps(text(m, "title"))).font(PRESS).size(17.0).color(l.p.ink).fill()
            ]
            .spacing(9);
            let low = row![
                words,
                label(text(m, "subtitle"))
                    .font(PIXEL)
                    .size(21.0)
                    .color(l.p.ink)
                    .width(150)
                    .align_right()
            ];
            let c =
                column![pic, container(low.spacing(12).align_y(iced::Bottom)).padding([14, 16])];
            container(tap(app, m, frame(app, c))).width(cell).into()
        });
        all = all.push(led(app, title(app, "Worlds"), About::Lists, &d.ways.mixes)).push(table(
            cards.collect(),
            n,
            cell,
            28.0,
            32.0,
        ));
    }
    let mut halves: Vec<El> = Vec::new();
    let two = w >= 1050.0;
    if !d.artists.is_empty() {
        let half = if two { w * 0.51 } else { w };
        let (n, cell) = columns(half, 130.0, 20.0, if two { 4 } else { 8 });
        let px = (cell - 12.0).min(152.0);
        let cards = d.artists.iter().take(if two { n * 2 } else { n }).map(|a| {
            let quiet = mix(l.p.paper, l.p.ink_dim, 0.45);
            let c = column![
                framed(app, text(a, "thumbnail"), px, 6.0, quiet),
                label(text(a, "title")).font(PIXEL).size(21.0).color(l.p.ink).fill().center()
            ];
            container(tap(app, a, c.spacing(8).width(px + 12.0))).center_x(cell).into()
        });
        let c = column![
            led(app, title(app, "Choose your artist"), About::People, &d.ways.artists),
            table(cards.collect(), n, cell, 20.0, 22.0)
        ];
        halves.push(c.spacing(18).width(half).into());
    }
    if d.songs.1.len() >= 3 {
        let rows = (0..d.songs.1.len().min(8)).map(|i| {
            let it = &d.songs.1[i];
            let c = if i == 0 { gold(app) } else { l.p.ink };
            let r = row![
                label((i + 1).to_string()).font(PRESS).size(17.0).color(c).width(36),
                label(text(it, "title")).font(PIXEL).size(26.0).color(c).fill(),
                label(text(it, "duration")).font(PRESS).size(15.0).color(c)
            ];
            let r =
                container(r.spacing(14).align_y(Center)).height(48).padding([0, 8]).align_y(Center);
            tap_song(app, &d.songs, i, r)
        });
        let c = frame(app, container(column(rows)).padding([14, 18]));
        halves.push(
            column![led(app, title(app, "High scores"), About::Things, &d.ways.songs), c]
                .spacing(18)
                .width(Fill)
                .into(),
        );
    }
    if !halves.is_empty() {
        let both: El =
            if two { row(halves).spacing(56).into() } else { column(halves).spacing(18).into() };
        all = all.push(both);
    }
    if d.fresh.1.len() >= 2 {
        let (n, cell) = columns(w, 150.0, 16.0, 8);
        let cards = d.fresh.1.iter().take(n).map(|it| cartridge(app, it, cell, false));
        all = all
            .push(led(app, title(app, "New games"), About::Things, &d.ways.fresh))
            .push(table(cards.collect(), n, cell, 16.0, 20.0));
    }
    if !d.moods.is_empty() {
        let c = face::chord(&l.t, l.accent);
        let chips = (0..d.moods.len()).map(|i| {
            let on = d.moods[i].1 == d.mood;
            block(
                &caps(&d.moods[i].0),
                if on { Color::WHITE } else { c[(i + 3) % 6] },
                mood_msg(d, i),
            )
        });
        let chips = row(chips).spacing(18).wrap().vertical_spacing(18.0);
        all = all.push(title(app, "Power ups")).push(chips);
    }
    if d.has_more(app) {
        all = all.push(container(d.more(app)).padding(pad(30.0, 0.0, 0.0, 0.0)));
    }
    let all = container(all).padding(pad(8.0, edge, 0.0, edge));
    if d.mood.is_empty() {
        column![hero(app, full, edge), all].into()
    } else {
        column![nav(app), all].into()
    }
}

fn block<'a>(s: &str, c: Color, msg: Message) -> El<'a> {
    let on = face::on(c);
    let (light, dark) = (mix(c, Color::WHITE, 0.4), mix(c, Color::BLACK, 0.28));
    let words = label(s).font(PRESS).size(15.0).color(on);
    let edge = move |c: Color| {
        move |_: &iced::Theme| container::Style { background: Some(c.into()), ..Default::default() }
    };
    let b = container(
        container(container(words).padding([12, 16]).style(edge(c)))
            .padding(pad(0.0, 4.0, 4.0, 0.0))
            .style(edge(dark)),
    )
    .padding(pad(4.0, 0.0, 0.0, 4.0))
    .style(edge(light));
    let b = mouse_area(b).on_press(msg).interaction(iced::mouse::Interaction::Pointer);
    reveal(b, space()).lift(4.0).into()
}

fn cartridge<'a>(app: &App, it: &Value, w: f32, on: bool) -> El<'a> {
    let (shell, inner, low) = if on {
        (gold(app), mix(gold(app), Color::BLACK, 0.38), mix(gold(app), Color::BLACK, 0.7))
    } else if own(app) {
        (hex("#8d8da6"), hex("#5f5f7a"), hex("#3a3a50"))
    } else {
        // Dark enough that the white name stays readable.
        let p = &app.look.p;
        let at = |dark: f32, light: f32| {
            let grey = mix(p.paper, p.ink, if app.look.paper_dark() { dark } else { light });
            mix(grey, app.look.accent, 0.12)
        };
        (at(0.42, 0.5), at(0.24, 0.66), at(0.12, 0.84))
    };
    let name = big(text(it, "title"), 20.0, PIXEL, 1.15, Color::WHITE, 2.0);
    let c = column![cover(app, it, w - 40.0, 0.0), container(name).height(48)].spacing(10);
    let c = container(c).padding(12).width(w - 16.0).style(plate_bare(inner, 0.0));
    let c = container(c).padding(8).width(w).style(plate_bare(shell, 0.0));
    tap(app, it, column![c, container(space()).width(w).height(10).style(plate_bare(low, 0.0))])
}

fn hero(app: &App, w: f32, edge: f32) -> El<'_> {
    let t = top_song(app);
    let h = 560.0;
    let back: El = land(app, 0, 4.0, (18.0, 26.0, 0.675, (w / 4.0 * 0.375).floor()))
        .size(Fill, h)
        .live(app.hero_live())
        .into();
    let menu = column![
        choice(app, if app.playing() { "Pause" } else { "Continue" }, true, t.play),
        choice(app, "Next song", false, call("next_track")),
        choice(app, "Shuffle", app.pb.shuffle && app.pb.now.is_some(), call("toggle_shuffle")),
        choice(app, "Lyrics", false, Message::Stage(true)),
    ]
    .spacing(8);
    let art = if w >= 1100.0 { 250.0 } else { 180.0 };
    let (light, dark) = wood(app);
    let wood = plate(light, dark, 0.0);
    let pic = container(playing_cover(app, spot::FRONT, &t.art, art, 0.0)).padding(16).style(wood);
    let pic = to_stage(pic, Message::Stage(true));
    let words = column![
        press(format!("{}, PLAYER 1", caps(t.hello)), 17.0, gold(app)).within(2.0),
        press(caps(&t.title), (w * 0.04).clamp(30.0, 64.0), Color::WHITE).within(3.0),
        shout(t.by, 38.0, Color::WHITE, Color::BLACK)
            .thick(0.0)
            .shadow(4.0)
            .font(PIXEL, 1.1)
            .within(1.0)
    ]
    .spacing(16)
    .width(Fill);
    let mut r = row![words].spacing(40);
    if w >= 760.0 {
        r = r.push(pic);
    }
    if w >= 980.0 {
        r = r.push(container(frame(app, container(menu).padding([14, 22]))).width(270));
    }
    let front = column![nav(app), container(r).padding(pad(28.0, edge, 0.0, edge))].height(h);
    if let Some(p) = chosen_in(app, 150.0, (Color::WHITE, Color::WHITE)) {
        let p = container(p).height(h - 72.0).align_y(iced::Bottom).padding([0.0, edge]);
        return stack![front].push_under(p).push_under(back).into();
    }
    stack![front].push_under(back).into()
}

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    const H: f32 = 252.0;
    const PX: f32 = 4.0;
    let l = &app.look;
    let (w, edge) = wide(app);
    let edge = edge.max(56.0);
    let inside = w - 2.0 * edge;
    let own = l.t.skin_id.starts_with("own:");
    let c = face::chord(&l.t, l.accent);
    let inks = if own {
        ["#2f9e62", "#27885a", "#3a8fe0", "#f3dc9a", "#17623f"].map(hex)
    } else {
        let field = mix(l.p.paper, c[2], 0.42);
        [
            field,
            mix(field, Color::BLACK, 0.12),
            mix(l.p.paper, c[3], 0.75),
            mix(l.p.ink, c[1], 0.3),
            mix(field, Color::BLACK, 0.42),
        ]
    };
    let scroll = (app.route().media.scroll / PX).floor();
    // In a small window the name gets its own line.
    let tall = if inside < 760.0 { 112.0 } else { 74.0 };
    let head_h = top() + 44.0 + tall;
    let map = scene(Pic::Map, &[H / PX, -(head_h / PX).floor(), scroll, 0.0, PX], &inks);
    let play = |name: &str, on: bool, shuffled: bool| {
        choice(app, name, on, Message::PlayFrom(None, Some(shuffled)))
    };
    let mut head =
        row![press(caps(list.title), 18.0, gold(app)).within(1.0)].spacing(26).align_y(Center);
    if inside >= 900.0 {
        head = head.push(label(list.meta.clone()).font(PIXEL).size(24.0).color(l.p.ink));
    }
    if inside >= 1100.0 {
        head = head.push(container(super::super::media::filter(app, "Find")).width(220));
    }
    let keys = row![play("Play", true, false), play("Shuffle", false, true), list.more(app)]
        .spacing(26)
        .align_y(Center);
    let head: El =
        if inside < 760.0 { column![head, keys].spacing(6).into() } else { head.push(keys).into() };
    let head = frame(app, container(head).padding([0, 22]).height(tall).align_y(Center));
    let n = ((inside / 236.0).floor() as usize).clamp(2, 8);
    let cell = inside / n as f32;
    let here = (0..list.len()).find(|i| list.plays(app, *i));
    let gone = |i: usize| here.is_some_and(|h| i < h);
    let count = list.len();
    let rows = count.div_ceil(n);
    let shown = super::super::tracks::window(rows, H, app.route().media.scroll, app.size.height);
    let mut col = column![space().height(shown.start as f32 * H)];
    for r in shown.clone() {
        let back = r % 2 == 1;
        let way = |from: usize| if gone(from) { hex("#ffe27a") } else { hex("#f7f0d8") };
        let dots = |k: usize, c: Color, down: bool| -> El<'a> {
            let dot = || container(space()).width(12).height(12).style(bg(c)).into();
            if down {
                column((0..k).map(|_| dot())).spacing(6).into()
            } else {
                row((0..k).map(|_| dot())).spacing(6).into()
            }
        };
        let here_n = n.min(count - r * n);
        let mut road = row![];
        let mut stops = row![];
        for place in 0..n {
            let k = if back { n - 1 - place } else { place };
            let i = r * n + k;
            let (left, right) =
                if back { (k + 1 < here_n, k > 0) } else { (k > 0, k + 1 < here_n) };
            let half = ((cell / 2.0 + 6.0) / 18.0).floor() as usize;
            let part = |go: bool, from: usize| -> El<'a> {
                let b: El =
                    if go && k < here_n { dots(half, way(from), false) } else { space().into() };
                container(b).width(cell / 2.0).height(12).clip(true).into()
            };
            let (a, b) = if back { (i, i.max(1) - 1) } else { (i.max(1) - 1, i) };
            road = road.push(part(left, a)).push(part(right, b));
            if k >= here_n {
                stops = stops.push(space().width(cell));
                continue;
            }
            let t = list.song(i);
            let on = here == Some(i);
            let c = if on { gold(app) } else { Color::WHITE };
            let ink = if on { gold(app) } else { l.p.ink };
            let sign = label(format!("{} {}", i + 1, t.title())).font(PIXEL).size(22.0).color(ink);
            let sign = container(sign)
                .padding([3, 9])
                .max_width(cell - 14.0)
                .style(plate_bare(l.p.paper, 0.0));
            let art = t.thumbnail();
            let heart = row_heart(app, &t, (Color::WHITE, hex(RED)));
            let pic = over(
                framed(app, &art, 92.0, 6.0, c),
                container(heart).width(104).align_x(iced::Right),
            );
            let stop = column![
                pic,
                container(space())
                    .width(104)
                    .height(8)
                    .style(plate_bare(Color { a: 0.4, ..Color::BLACK }, 0.0)),
                space().height(6),
                sign
            ]
            .align_x(Center);
            let stop = reveal(list.press(app, i, stop), space()).lift(4.0);
            stops = stops.push(container(stop).center_x(cell));
        }
        let mut under = column![space().height(46), road].width(Fill);
        if (r + 1) * n < count {
            let last = r * n + n - 1;
            let down = container(dots(11, way(last), true)).padding(pad(
                4.0,
                cell / 2.0 - 6.0,
                0.0,
                cell / 2.0 - 6.0,
            ));
            let down =
                container(down).width(Fill).align_x(if back { iced::Left } else { iced::Right });
            under = under.push(down);
        }
        col = col.push(container(stack![stops].push_under(under)).height(H).clip(false));
    }
    col = col.push(space().height((rows - shown.end) as f32 * H));
    let m = &app.route().media;
    let note =
        if m.loading_more { "LOADING NEXT AREA".to_string() } else { format!("{count} STAGES") };
    let foot = container(press(note, 17.0, Color::WHITE)).padding(pad(10.0, 0.0, 40.0, 42.0));
    let page = container(col.push(foot)).padding(pad(28.0, edge, 0.0, edge));
    let head = container(head).padding(pad(4.0, edge, 14.0, edge));
    stack![column![nav(app), head, scrolled(app, page)]].push_under(map).into()
}

pub fn search(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let two = w >= 1050.0;
    let q = &app.search.query;
    let mut keys: Vec<El> = Vec::new();
    let near = q.chars().last().map(|c| c.to_ascii_uppercase());
    let key = |s: String, on: bool, wide: u16, msg: Message| -> El<'_> {
        let (paper, ink, hot) = (l.p.paper, l.p.ink, gold(app));
        let b = button(iced::widget::center(label(s).font(PRESS).size(25.0)))
            .padding(0)
            .width(Length::FillPortion(wide))
            .height(56)
            .on_press(msg);
        b.style(move |_, st| {
            let lit = on || st != looks::Status::Active;
            looks::Style {
                background: lit.then(|| hot.into()),
                text_color: if lit { paper } else { ink },
                ..looks::Style::default()
            }
        })
        .into()
    };
    let type_ = |c: char| Message::SearchQuery(format!("{q}{}", c.to_ascii_lowercase()));
    let all: Vec<char> = ('A'..='Z').chain('0'..='9').collect();
    for some in all.chunks(8) {
        let mut r: Vec<El> =
            some.iter().map(|c| key(c.to_string(), near == Some(*c), 1, type_(*c))).collect();
        if some.len() < 8 {
            let mut short = q.clone();
            short.pop();
            r.push(key("_".into(), false, 1, type_(' ')));
            r.push(key("<".into(), false, 1, Message::SearchQuery(short)));
            r.push(key("END".into(), false, 2, Message::Quick(super::super::quick::Q::Enter)));
        }
        keys.push(row(r).spacing(8).into());
    }
    let field = column![
        press("ENTER A NAME", 18.0, gold(app)),
        ask(app, 44.0, PRESS, "_"),
        space().height(6)
    ]
    .spacing(16);
    let board = frame(app, container(column(keys).spacing(8)).padding(20));
    let body: El = match found(app) {
        Err(e) => container(e).height(Fill).into(),
        Ok(f) => {
            let mut c = column![].spacing(18);
            if let Some(t) = &f.top {
                let words = column![
                    label("PLAYER FOUND").font(PRESS).size(17.0).color(gold(app)),
                    big(caps(text(t, "title")), 32.0, PRESS, 1.2, l.p.ink, 2.0),
                    label(text(t, "subtitle")).font(PIXEL).size(24.0).color(l.p.ink).fill()
                ]
                .spacing(12);
                let r = row![framed(app, text(t, "thumbnail"), 150.0, 6.0, gold(app)), words];
                c = c.push(tap(app, t, r.spacing(28).align_y(Center)));
            }
            let rows = f.songs.iter().take(8).map(|s| {
                let t = Track(s);
                let r = row![
                    label(t.title()).font(PIXEL).size(27.0).color(l.p.ink).fill(),
                    label(t.artists())
                        .font(PIXEL)
                        .size(21.0)
                        .color(l.p.ink_dim)
                        .width(200)
                        .align_right(),
                    row_heart(app, &t, (l.p.ink, hex(RED))),
                    label(t.duration())
                        .font(PRESS)
                        .size(15.0)
                        .color(l.p.ink)
                        .width(70)
                        .align_right()
                ];
                let r = container(r.spacing(12).align_y(Center))
                    .height(54)
                    .padding([0, 8])
                    .align_y(Center);
                song_press(app, s, r)
            });
            c = c.push(column(rows)).push(more_songs(app, &f));
            let mut all = column![frame(app, container(c).padding([22, 24]))].spacing(18);
            for (name, some, key) in
                [("Albums", &f.albums, "albums"), ("Worlds", &f.playlists, "playlists")]
            {
                let room = if two { w * 0.54 } else { w };
                let (n, cell) = columns(room, 150.0, 16.0, 6);
                if !some.is_empty() {
                    let cards = some.iter().take(n).map(|a| cartridge(app, a, cell, false));
                    all = all
                        .push(led(app, title(app, name), About::Things, &found_all(some, key)))
                        .push(table(cards.collect(), n, cell, 16.0, 20.0));
                }
            }
            scrolled(app, all.push(space().height(under(app))).padding(pad(0.0, 4.0, 0.0, 0.0)))
        }
    };
    if two {
        row![
            column![field, answer(app, (0.0, 0.0), board)].width(Length::FillPortion(9)),
            container(body).width(Length::FillPortion(11))
        ]
        .spacing(40)
        .padding(pad(26.0, edge, 0.0, edge))
        .into()
    } else {
        column![field, answer(app, (0.0, 0.0), body)].padding(pad(20.0, edge, 0.0, edge)).into()
    }
}

pub fn lyrics(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let t = top_song(app);
    let area = app.size.height - foot();
    let box_h = 290.0f32.min(area * 0.4);
    let pic_h = area - box_h * 0.72 - 40.0;
    let back = land(app, 0, 4.0, (18.0, (pic_h / 20.0).min(28.0), 0.74, (w / 4.0 * 0.375).floor()))
        .size(Fill, pic_h)
        .live(app.hero_live());
    let sings = sings(app);
    let said: El = if sings {
        let near = |i| {
            sung(app, i, 27.0, PIXEL, (alpha(Color::WHITE, 0.72), Color::WHITE))
                .leading(1.2)
                .within(96.0)
        };
        container(column![near(-2), near(-1)].spacing(10))
            .padding([10.0, edge])
            .max_width(980)
            .into()
    } else {
        space().into()
    };
    let words: El = if sings {
        let (words, line, of) = app.lyrics.song.score(app.lyric_pos_ms());
        let small = w < 1000.0;
        let mut top = row![label(caps(&t.by)).font(PRESS).size(17.0).color(gold(app)).fill()]
            .spacing(24)
            .align_y(Center);
        if !small {
            let press_ = |s: String, c| label(s).font(PRESS).size(17.0).color(c);
            top = top
                .push(press_(format!("LINE {line}/{of}"), l.p.ink_dim))
                .push(press_(format!("SCORE {:06}", words * 10), l.p.ink))
                .push(lyric_tools(app, l.p.ink_dim, gold(app)));
        }
        column![
            top,
            sung(
                app,
                0,
                (w * 0.019).clamp(17.0, 30.0),
                PRESS,
                (l.p.ink, mix(l.p.paper_lift, l.p.ink_dim, 0.55))
            )
            .capitals()
            .voice(Voice::Type(gold(app)))
            .leading(1.4)
            .within(box_h * 0.48),
            sung(app, 1, 23.0, PIXEL, (l.p.ink_dim, l.p.ink_dim)).leading(1.2).within(34.0)
        ]
        .spacing(14)
        .into()
    } else {
        verses(app)
    };
    let art = (box_h - 78.0).max(60.0);
    let words = container(words).width(Fill).height(Fill).clip(true);
    let pic = playing_cover(app, spot::FRONT, &t.art, art, 0.0);
    let pic = container(pic).padding(6).style(plate_bare(gold(app), 0.0));
    // The words need the whole width of a small window.
    let r = if w < 620.0 { row![words] } else { row![pic, words].spacing(34) };
    let next = container(press("v", 18.0, gold(app)))
        .width(Fill)
        .height(Fill)
        .align_x(iced::Right)
        .align_y(iced::Bottom);
    let talk =
        frame(app, stack![container(r).padding(26).height(box_h - 8.0), next.padding([10, 20])]);
    let front = column![
        nav(app),
        said,
        space::vertical(),
        container(talk).padding(pad(0.0, edge, 28.0, edge))
    ];
    let ground =
        container(space()).width(Fill).height(Fill).style(bg(mix(night(app), Color::BLACK, 0.1)));
    stack![ground, column![back], front].into()
}

pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let t = small(app);
    let pic_h = (s.height * 0.5).min(s.height - 244.0).floor();
    let art = (pic_h - 106.0).max(50.0);
    let px = 2.0;
    let back = land(app, 0, px, (5.0, 0.0, 0.5, (s.width / px * 0.35).floor()))
        .size(Fill, pic_h)
        .live(app.playing());
    let (light, dark) = wood(app);
    let wood = plate(light, dark, 0.0);
    let pic = container(playing_cover(app, spot::MINI, &t.art, art, 0.0)).padding(10).style(wood);
    let key = |n: &'static str, msg: Message| {
        let (ink, back) = (app.look.p.ink, app.look.p.paper);
        solid(n, 30.0, (72.0, 60.0), 0.0, (back, gold(app)), Some((ink, 2.0)), msg)
    };
    let c = app.look.p.ink;
    let keys = row![
        key("previous", call("prev_track")),
        play_key(app, t.icon, 62.0, toggle_play()),
        key("next", call("next_track"))
    ]
    .spacing(20);
    let low = column![
        press(caps(&t.title), 22.0, c).within(1.0).center(),
        container(label(t.by).font(PIXEL).size(21.0).color(c).fill().center()).padding([0, 20]),
        space().height(4),
        keys,
        space().height(6),
        container(seek(
            app,
            Rail::Pixels,
            22.0,
            [face::chord(&app.look.t, app.look.accent)[1], c, c]
        ))
        .padding([0, 32]),
        tools
    ]
    .spacing(5)
    .align_x(Center);
    let sky = container(pic).center_x(Fill).height(pic_h).padding(pad(22.0, 0.0, 0.0, 0.0));
    let body = column![grip(stack![sky].push_under(back)), space().height(8), low];
    let open =
        container(enlarge(Color::WHITE, gold(app))).width(Fill).align_x(iced::Right).padding(4);
    stack![body, open].into()
}
