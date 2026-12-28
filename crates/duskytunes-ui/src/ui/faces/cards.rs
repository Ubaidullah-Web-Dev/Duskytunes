//! Cards: a table with a blue cloth and a deck on it. The queue is a hand of cards with the song in
//! front, its timeline is the whole deck in one row, playlists lie there as cards, and new albums
//! are boxes that were not opened yet.

use super::*;
use crate::face::{CARD, TABLE};
use crate::widgets::deck::{self, dealt, film_in, shown as laid, width_in, Card, Hand, Lying};
use crate::widgets::wave::wave;
use iced::widget::column;

fn quiet(app: &App) -> Color {
    app.look.p.ink_dim
}
fn wide(app: &App) -> (f32, f32) {
    let w = super::super::home::full_width(app);
    (w, side(w))
}

/// What cards are made of.
pub fn paper(l: &Look) -> Color {
    if l.paper_dark() {
        mix(l.p.ink, Color::WHITE, 0.32)
    } else {
        mix(l.p.paper_lift, Color::WHITE, 0.6)
    }
}
/// The two colours printed on them.
pub fn black(l: &Look) -> Color {
    mix(if l.paper_dark() { l.p.paper } else { l.p.ink }, Color::BLACK, 0.5)
}
pub fn red(l: &Look) -> Color {
    rich(l.accent, 5.2)
}
/// The colour of their backs.
pub fn back(l: &Look) -> Color {
    rich(l.accent, 7.4)
}
/// As strong as printed ink, and dark enough for white lines.
pub fn rich(c: Color, least: f32) -> Color {
    let grey = theme::luma(c);
    // Only pale colours need more of it.
    let most = c.r.max(c.g).max(c.b).max(0.01);
    let pale = c.r.min(c.g).min(c.b) / most;
    let more = |v: f32| (grey + (v - grey) * (1.0 + 1.15 * pale)).clamp(0.0, 1.0);
    theme::deep(Color::from_rgb(more(c.r), more(c.g), more(c.b)), least)
}
pub fn inks(l: &Look) -> deck::Inks {
    let shadow = alpha(Color::BLACK, if l.paper_dark() { 0.5 } else { 0.26 });
    let p = paper(l);
    [p, black(l), red(l), back(l), alpha(mix(p, l.accent, 0.16), 0.8), shadow]
}
/// The cloth right below the lower edge, where the deck lies.
pub fn edge_of(l: &Look) -> Color {
    if l.paper_dark() {
        mix(l.p.paper, Color::BLACK, 0.3)
    } else {
        mix(l.p.paper_lift, l.p.paper, 0.35)
    }
}
/// Light falls on the table from above.
pub fn cloth<'a>(app: &App) -> El<'a> {
    let l = &app.look;
    let (dark, light) = if l.paper_dark() {
        (mix(l.p.paper, Color::BLACK, 0.26), mix(l.p.paper, l.p.paper_lift, 0.9))
    } else {
        (mix(l.p.paper, l.p.ink, 0.05), mix(l.p.paper, l.p.paper_lift, 0.5))
    };
    let shine = iced::gradient::Linear::new(iced::Radians(1.1))
        .add_stop(0.0, dark)
        .add_stop(0.62, light)
        .add_stop(1.0, l.p.paper);
    container(space())
        .width(Fill)
        .height(Fill)
        .style(move |_| fill_style(shine, iced::Border::default()))
        .into()
}

/// One of the four suits.
pub fn pip<'a>(n: u8, size: f32, c: Color) -> El<'a> {
    scene(Pic::Suit, &[n as f32], &[c]).size(size, size).into()
}
/// Rank and suit beside each other, as large as the text around them.
fn rank_of(rank: u8) -> &'static str {
    ["A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K"]
        [(rank.clamp(1, 13) - 1) as usize]
}
/// On the cloth the black suits are as bright as the text.
fn on_cloth(l: &Look, suit: u8) -> Color {
    if suit % 2 == 1 {
        l.accent
    } else {
        l.p.ink
    }
}
fn index<'a>(l: &Look, (rank, suit): (u8, u8), size: f32, hot: bool) -> El<'a> {
    let c = if hot { l.accent } else { on_cloth(l, suit) };
    let rank = label(rank_of(rank)).font(CARD).size(size).line_height(1.0).color(c);
    row![container(rank).width(size * 1.25).align_x(iced::Right), pip(suit, size * 0.86, c)]
        .spacing(size * 0.16)
        .align_y(Center)
        .into()
}
/// A place in the queue beside a page: its card, small.
pub fn place<'a>(l: &Look, pic: El<'a>, n: usize, now: usize) -> El<'a> {
    let which = index(l, dealt(now + n), 17.0, false);
    row![container(which).width(44), bordered(l, pic, 2.0)].spacing(8).align_y(Center).into()
}
/// A picture with the edge of a card around it.
pub fn bordered<'a>(l: &Look, pic: El<'a>, rim: f32) -> El<'a> {
    container(pic).padding(rim).style(plate_bare(paper(l), rim + 1.5)).into()
}
/// A cover with the edge of a card. Without a picture it lies on its face.
pub fn cover<'a>(app: &App, url: &str, px: f32, sign: &str) -> El<'a> {
    let l = &app.look;
    let rim = (px * 0.028).round().clamp(3.0, 6.0);
    let p = px - 2.0 * rim;
    let pic = plain_art(app, url, p, 0.0, sign);
    if app.art.get(&cover_key(app, url, p)).is_some() {
        return bordered(l, pic, rim);
    }
    let lines = alpha(paper(l), 0.4);
    let back =
        scene(crate::widgets::scene::Kind::Lattice, &[(p / 9.0).round(), 5.0], &[back(l), lines])
            .size(p, p);
    let plate = container(space()).width(p * 0.44).height(p * 0.44);
    let plate = plate.style(plate_bare(self::back(l), p * 0.22));
    bordered(l, stack![Element::from(back), container(plate).center(p), pic].into(), rim)
}
/// A card that stands upright, with its rank above the picture. `pic` is `px` wide.
pub fn upright<'a>(l: &Look, pic: El<'a>, px: f32, (rank, suit): (u8, u8)) -> El<'a> {
    let c = if suit % 2 == 1 { red(l) } else { black(l) };
    let size = (px * 0.29).round();
    let rank = label(rank_of(rank)).font(CARD).size(size).line_height(1.0).color(c);
    let head = row![rank, space::horizontal(), pip(suit, size * 0.9, c)].align_y(Center);
    let rim = (px * 0.09).round().max(4.0);
    let all = column![container(head).padding([0.0, rim * 0.5]).width(px), pic].spacing(rim * 0.7);
    let shadow =
        iced::Shadow { color: inks(l)[5], offset: iced::Vector::new(0.0, 3.0), blur_radius: 10.0 };
    let style = container::Style {
        shadow,
        ..fill_style(paper(l), border(Color::TRANSPARENT, 0.0, (px * 0.1).round()))
    };
    container(all).padding(pad(rim * 0.8, rim, rim, rim)).style(move |_| style).into()
}
/// The song that plays on one large card, in a room `px` wide and high.
pub fn held<'a>(app: &App, name: &'static str, px: f32) -> El<'a> {
    let url = app.pb.now.as_ref().map(|n| Track(n).thumbnail()).unwrap_or_default();
    if app.film.showing() {
        return playing_cover(app, name, &url, px, 8.0);
    }
    let p = (px * 0.68).round();
    let card = upright(&app.look, playing_cover(app, name, &url, p, 0.0), p, now_card(app));
    container(card).center(px).into()
}
/// The queue place of the song that plays.
pub fn now_card(app: &App) -> (u8, u8) {
    dealt(app.pb.current_index)
}

fn fanned<'a>(app: &'a App, size: Size, open: &Message) -> El<'a> {
    let l = &app.look;
    let playing = app.pb.now.is_some();
    let t = top_song(app);
    let film = app.film.showing().then(|| film_in(size));
    let w = width_in(size);
    let px = match film {
        Some(f) => (f / 1.42).round(),
        None => (w * deck::PICTURE).round(),
    };
    let now = if playing { app.pb.current_index as i64 } else { 0 };
    let art = |url: &str| {
        let src = cover_key(app, url, w * deck::PICTURE);
        let art = app.art.get(&src).map(|a| {
            a.seen.touch();
            a.handle.clone()
        });
        let want = (art.is_none() && !src.is_empty()).then_some(src);
        (art, want)
    };
    let mut cards = Vec::new();
    let (one, want) = art(&t.art);
    cards.push(Card { at: now, art: one, want, press: Some(open.clone()) });
    if playing {
        let near = (now - 2).max(0) as usize;
        let all = app.pb.queue_items.iter().enumerate().skip(near).take(7);
        for (i, it) in all.filter(|(i, _)| *i as i64 != now) {
            let (art, want) = art(&Track(it).thumbnail());
            let press = Some(Message::Call("play_index", json!({ "index": i })));
            cards.push(Card { at: i as i64, art, want, press });
        }
    }
    let key = match &app.pb.now {
        Some(n) => number(&Track(n).id()) as u64,
        None => number(&t.title) as u64,
    };
    let front = bare_cover(app, spot::FRONT, &t.art, px, 0.0);
    let film = film.map(|_| {
        let (w, h) = film::size(app, px);
        Size::new(w, h)
    });
    Hand { cards, now, key, front, film, size, inks: inks(l) }.into()
}

/// The whole deck in one row, and its three colours.
pub fn rail(l: &Look) -> (Rail, [Color; 3]) {
    let [paper, black, red, back, lines, _] = inks(l);
    (Rail::Ribbon { back, lines }, [paper, black, red])
}
fn ribbon(app: &App, h: f32) -> El<'_> {
    let (rail, inks) = rail(&app.look);
    seek(app, rail, h, inks)
}
/// On pages that all interfaces share.
pub fn line(app: &App, h: f32) -> El<'_> {
    ribbon(app, h.min(52.0))
}

fn loud<'a>(s: impl Into<String>, size: f32, c: Color) -> El<'a> {
    label(s.into()).font(CARD).size(size).line_height(1.12).color(c).fill().into()
}
fn title<'a>(app: &App, s: &str) -> El<'a> {
    loud(s, if slim(app) { 29.0 } else { 38.0 }, app.look.p.ink)
}
/// The largest size at which this fits into `lines` lines.
fn fits(s: &str, w: f32, lines: f32, most: f32) -> f32 {
    let chars = s.chars().count().max(1) as f32;
    let word = s.split_whitespace().map(|w| w.chars().count()).max().unwrap_or(1) as f32;
    let room = if lines > 1.0 { lines * 0.8 } else { 1.0 };
    (w * room / (chars * 0.55)).min(w / (word * 0.6)).min(most)
}

/// Every page has a suit of its own.
const SUITS: [u8; 4] = [0, 1, 2, 3];

pub fn nav(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let small = w < 600.0;
    let mut r = row![].align_y(Center).spacing(match w {
        w if w < 600.0 => 10.0,
        w if w < 900.0 => 20.0,
        _ => 34.0,
    });
    if !tight(app) {
        let brand = label("Duskytunes").font(CARD).size(29.0);
        r = r.push(link(brand, l.p.ink, l.accent, go(app, Page::Home)));
        r = r.push(space::horizontal());
    }
    for (i, (name, _, page)) in PAGES.into_iter().enumerate() {
        let on = here(app, page);
        let size = if small { 17.0 } else { 20.0 };
        let c = if on { l.p.ink } else { quiet(app) };
        let word = link(label(name).font(TABLE).size(size), c, l.p.ink, go(app, page));
        // The page that is open shows its suit.
        let suit = SUITS[i % 4];
        let sign: El = match on {
            true => {
                crate::widgets::pop(pip(suit, size * 0.82, on_cloth(l, suit))).small(0.2).into()
            }
            false => space().width(0).into(),
        };
        r = r.push(row![sign, word].spacing(if on { 7 } else { 0 }).align_y(Center));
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
    let (ink, hot) = (l.p.ink, l.accent);
    let small = w < 740.0;
    let open = if app.stage { Message::Stage(false) } else { Message::Poster };
    let px = 62.0;
    let pic = upright(l, bare_cover(app, spot::BAR, &t.art, px, 0.0), px, now_card(app));
    let words = column![
        label(t.title).font(CARD).size(20.0).line_height(1.15).color(ink).fill(),
        label(t.by).size(15.5).color(quiet(app)).fill()
    ];
    let clock = |s: f64, c: Color| label(time(s)).font(CARD).size(17.0).color(c);
    let mut low = row![
        container(to_stage(rolled(app, words), open.clone())).width(Fill),
        back_key(app, 20.0, ink, hot),
        play_key(app, t.icon, 55.0, toggle_play()),
        sign("next", 20.0, ink, hot, call("next_track")),
    ]
    .spacing(if small { 6 } else { 14 })
    .align_y(Center);
    let more = extras_in(app, w, ink, hot);
    // The keys stay in the middle, whatever stands beside them.
    let clocks = (w >= 1100.0).then(|| {
        row![
            clock(app.pb.shown_position(), ink),
            label("of").size(15.0).color(quiet(app)),
            clock(app.pb.duration, quiet(app))
        ]
        .spacing(6)
        .align_y(Center)
    });
    let right = row![space::horizontal()].push(clocks).push(more).spacing(16).align_y(Center);
    low = low.push(if small { container(right) } else { container(right).width(Fill) });
    let right = column![ribbon(app, 54.0), low.height(58)].spacing(2).width(Fill);
    let r = row![to_stage(pic, open), right].spacing(if small { 14 } else { 26 }).align_y(Center);
    let r = container(r).padding([0.0, edge]).height(foot()).width(Fill).align_y(Center);
    let line = container(space()).width(Fill).height(1).style(bg(alpha(l.p.ink, 0.12)));
    let r = stack![r, line];
    floor(app, edge_of(l), 0.0, r)
}

/// The start, stop and time of the song.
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
        .push(like(app, 24.0, (l.p.ink, l.accent, l.accent)));
    if app.pb.duration > 0.0 && room >= 390.0 {
        r = r.push(clock(app, 22.0));
    }
    r.into()
}
fn clock<'a>(app: &App, size: f32) -> El<'a> {
    let now = label(time(app.pb.shown_position())).font(CARD).size(size).color(app.look.p.ink);
    let of = label("of").size(size * 0.8).color(quiet(app));
    let all = label(time(app.pb.duration)).font(CARD).size(size).color(quiet(app));
    row![now, of, all].spacing(size * 0.34).align_y(Center).into()
}

fn hero<'a>(app: &'a App, full: f32, edge: f32) -> El<'a> {
    let l = &app.look;
    let t = top_song(app);
    let w = full - 2.0 * edge;
    let plays = app.pb.now.is_some();
    let room = (app.size.height - top() - if plays { foot() } else { 0.0 }).max(260.0);
    let own = chosen(app, 64.0);
    let open = if plays { Message::Poster } else { t.play.clone() };
    let hello = |size: f32| label(t.hello).size(size).color(l.accent);
    let by = |size: f32| label(t.by.clone()).size(size).color(quiet(app)).fill();
    if full < 860.0 {
        // The hand first, and below it whose it is.
        let size = fits(&t.title, w, 2.0, (w * 0.13).clamp(36.0, 68.0)).max(28.0);
        let lines = if t.title.chars().count() as f32 * size * 0.5 > w { 2.0 } else { 1.0 };
        let choose = film::switch(app, 260.0);
        let rest = lines * size * 1.04 + 30.0 + 76.0 + 3.0 * 16.0;
        let rest = rest + if choose.is_some() { 56.0 } else { 0.0 };
        let high = (w * 0.66).min(room - rest - 12.0).max(150.0);
        let name = big(t.title.clone(), size, CARD, 1.04, l.p.ink, 2.0);
        let hand = Size::new(w.min(high * 1.7), high);
        let words = column![name, by(20.0)].spacing(4);
        let all = column![
            container(fanned(app, hand, &open)).center_x(Fill),
            rolled(app, words),
            keys(app, &t, 76.0, w)
        ]
        .push(choose)
        .push(own)
        .spacing(16);
        return container(all).padding(pad(6.0, edge, 0.0, edge)).into();
    }
    // The next row should be seen below it.
    let low = room >= 640.0;
    let high = if low { (room - 118.0).min(720.0) } else { room };
    let hand = Size::new((w * 0.6).min(high * 1.68).round(), high);
    let left_w = w - hand.width - (w * 0.03).clamp(20.0, 50.0);
    let switch = film::switch(app, 260.0).filter(|_| high >= 340.0);
    let spare = high - 30.0 - 44.0 - 96.0 - 40.0
        + if switch.is_some() { -52.0 } else { 0.0 }
        + if own.is_some() { -80.0 } else { 0.0 };
    let most = (spare / 2.1).clamp(40.0, 132.0);
    let size = fits(&t.title, left_w, 2.0, most).max(34.0);
    let name = big(t.title.clone(), size, CARD, 1.02, l.p.ink, 2.0);
    let words = column![name, by((size * 0.3).clamp(20.0, 31.0))].spacing(8);
    let d = if high < 340.0 { 72.0 } else { 92.0 };
    let left = column![hello(23.0), rolled(app, words), keys(app, &t, d, left_w)]
        .push(switch)
        .push(own)
        .spacing(if high < 400.0 { 12 } else { 22 })
        .width(left_w);
    let left = container(left).height(Fill).align_y(Center);
    let all = row![left, space::horizontal(), fanned(app, hand, &open)].height(high);
    container(all).padding([0.0, edge]).height(high).align_y(Center).into()
}

/// Cards that lie on the table, with their names below.
fn spread<'a>(app: &'a App, all: &[Value], w: f32, from: usize, rows: usize) -> El<'a> {
    let l = &app.look;
    let gap = 34.0;
    let (n, cell) = columns(w, 172.0, gap, 7);
    let cell = cell.min(236.0);
    let gap = if n > 1 { ((w - cell * n as f32) / (n - 1) as f32).min(56.0) } else { gap };
    let some = if n >= 4 { n * rows } else { (n * 2).max(2) };
    let cards = all.iter().take(some).enumerate().map(|(i, it)| {
        let px = Lying::picture(cell, false);
        let glyph = if text(it, "kind") == "artist" { "user" } else { "music" };
        let pic = plain_art(app, text(it, "thumbnail"), px, 0.0, glyph);
        let card = Lying {
            pic,
            px,
            wide: cell,
            card: laid(from + i),
            boxed: false,
            words: 66.0,
            inks: inks(l),
        };
        tap(app, it, column![Element::from(card), below(app, it, cell)].spacing(16).width(cell))
    });
    table(cards.collect(), n, cell, gap, 34.0)
}
type Element<'a> = iced::Element<'a, Message>;

fn below<'a>(app: &App, it: &Value, w: f32) -> El<'a> {
    let l = &app.look;
    column![
        label(text(it, "title")).font(CARD).size(19.0).line_height(1.2).color(l.p.ink).fill(),
        label(text(it, "subtitle")).size(15.5).color(quiet(app)).fill()
    ]
    .spacing(2)
    .width(w)
    .into()
}

/// New albums come in boxes that were not opened yet.
fn boxes<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let gap = 34.0;
    let (n, cell) = columns(w, 176.0, gap, 7);
    let cell = cell.min(240.0);
    let gap = if n > 1 { ((w - cell * n as f32) / (n - 1) as f32).min(56.0) } else { gap };
    let some = if n >= 4 { n } else { (n * 2).max(2) };
    let cards = all.iter().take(some).enumerate().map(|(i, it)| {
        let px = Lying::picture(cell, true);
        let pic = plain_art(app, text(it, "thumbnail"), px, 0.0, "music");
        let card = laid(i * 3 + 1);
        let card = Lying { pic, px, wide: cell, card, boxed: true, words: 66.0, inks: inks(l) };
        tap(app, it, column![Element::from(card), below(app, it, cell)].spacing(14).width(cell))
    });
    table(cards.collect(), n, cell, gap, 34.0)
}

/// One song on the score sheet.
fn line_up<'a>(app: &App, t: &Track, n: usize, w: f32, plays: bool, h: f32) -> El<'a> {
    let l = &app.look;
    let ink = if plays { l.accent } else { l.p.ink };
    let dim = if plays { l.accent } else { quiet(app) };
    let px = (h - 14.0).round();
    let pic = bordered(l, artwork(app, &t.thumbnail(), px, 1.5, "music"), 2.0);
    let name = label(t.title()).font(CARD).size(18.0).color(ink).fill();
    let by = label(t.artists()).size(15.5).color(dim).fill();
    let words: El = if w < 620.0 {
        column![name, by].width(Fill).into()
    } else {
        row![container(name).width(Fill), container(by).width(Fill)]
            .spacing(24)
            .align_y(Center)
            .into()
    };
    let r = row![
        container(index(l, dealt(n), 20.0, plays)).width(if slim(app) { 40 } else { 50 }),
        pic,
        words
    ]
    .push(label(t.duration()).font(CARD).size(16.0).color(dim).width(50).align_right())
    .spacing(18)
    .align_y(Center);
    container(r).height(h).align_y(Center).padding([0, 16]).width(Fill).into()
}
/// Thin lines between the rows.
fn ruled<'a>(app: &App, rows: Vec<El<'a>>) -> El<'a> {
    let mut all = column![].width(Fill);
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 {
            all = all.push(hline(alpha(app.look.p.ink, 0.13)));
        }
        all = all.push(r);
    }
    all.into()
}

/// Everybody who plays along is a court card.
fn court<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let gap = 26.0;
    let (n, cell) = columns(w, 140.0, gap, all.len().clamp(1, 8));
    let cell = cell.min(236.0).round();
    let gap = if n > 1 { ((w - cell * n as f32) / (n - 1) as f32).min(80.0) } else { gap };
    let cards = all.iter().take(n).enumerate().map(|(i, a)| {
        let px = Lying::picture(cell, false);
        let pic = plain_art(app, text(a, "thumbnail"), px, 0.0, "user");
        let card = (13 - (i % 3) as u8, (i % 4) as u8);
        let card = Lying { pic, px, wide: cell, card, boxed: false, words: 44.0, inks: inks(l) };
        let name = label(text(a, "title")).font(CARD).size(19.0).color(l.p.ink);
        let name = container(name).center_x(Fill).clip(true);
        tap(app, a, column![Element::from(card), name].spacing(14).width(cell))
    });
    table(cards.collect(), n, cell, gap, 24.0)
}

/// Every mood is a chip that is put on the table.
fn moods<'a>(app: &'a App, d: &Day) -> El<'a> {
    let l = &app.look;
    let c = face::chord(&l.t, l.accent);
    let all = d.moods.iter().enumerate().map(|(i, (name, key))| {
        let on = !d.mood.is_empty() && *key == d.mood;
        let c = theme::deep(c[i % 6], 5.0);
        let (middle, ink) = if on { (paper(l), black(l)) } else { (c, Color::WHITE) };
        let word = label(name.clone()).font(CARD).size(18.0);
        let word = link(word, ink, if on { ink } else { paper(l) }, mood_msg(d, i));
        let h = 60.0;
        let r = container(word).height(h).align_y(Center).padding([0, 34]);
        let back = scene(Pic::Chip, &[0.0], &[c, paper(l), middle, alpha(paper(l), 0.6)]);
        let hot = scene(Pic::Chip, &[0.5], &[c, paper(l), middle, paper(l)]);
        let hot = container(hot).width(Fill).height(Fill);
        stack![r].push_under(reveal(container(back).width(Fill).height(Fill), hot)).into()
    });
    row(all.collect::<Vec<_>>()).spacing(14).wrap().vertical_spacing(14).into()
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let part = |name: &str, about: About, way: &Option<Message>, body: El<'a>| -> El<'a> {
        let head = led(app, title(app, name), about, way);
        container(column![head, body].spacing(24)).padding([0.0, edge]).into()
    };
    let mut all = column![].spacing(62).width(Fill);
    if !d.mood.is_empty() {
        let all = all.push(container(moods(app, d)).padding([0.0, edge]));
        let more = d.has_more(app).then(|| container(d.more(app)).padding([0.0, edge]));
        return container(all.push(more).spacing(40)).padding(pad(26.0, 0.0, 0.0, 0.0)).into();
    }
    if !d.mixes.1.is_empty() {
        let own = d.mixes.0 == "Your playlists";
        let name = if own { "Your hand for tonight" } else { "Dealt for you" };
        all = all.push(part(name, About::Lists, &d.ways.mixes, spread(app, &d.mixes.1, w, 0, 1)));
    }
    if !d.recent.is_empty() {
        let body = spread(app, &d.recent, w, 5, 1);
        all = all.push(part("Played before", About::Things, &d.ways.recent, body));
    }
    if d.songs.1.len() >= 3 {
        let rows = (0..d.songs.1.len().min(8)).map(|i| {
            let it = crate::ids::as_song(&d.songs.1[i]);
            let t = Track(&it);
            let plays = app.pb.now.as_ref().is_some_and(|n| Track(n).id() == t.id());
            tap_song(app, &d.songs, i, wave(line_up(app, &t, i, w, plays, 58.0)))
        });
        let body = ruled(app, rows.collect());
        all = all.push(part(&d.songs.0, About::Things, &d.ways.songs, body));
    }
    if !d.artists.is_empty() {
        let body = court(app, &d.artists, w);
        all = all.push(part("The court", About::People, &d.ways.artists, body));
    }
    if d.fresh.1.len() >= 2 {
        let body = boxes(app, &d.fresh.1, w);
        all = all.push(part("Fresh decks", About::Things, &d.ways.fresh, body));
    }
    if !d.moods.is_empty() {
        let body = column![title(app, "Place a chip"), moods(app, d)].spacing(24);
        all = all.push(container(body).padding([0.0, edge]));
    }
    if d.has_more(app) {
        all = all.push(container(d.more(app)).padding([0.0, edge]));
    }
    column![hero(app, full, edge), space().height(36), all].into()
}

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let room = app.size.height - top() - if app.pb.now.is_some() { foot() } else { 0.0 };
    let left_w = (full * 0.225).clamp(240.0, 340.0).round();
    // The keys below must be there without scrolling.
    let most = (room - 290.0) / if list.album { 1.15 } else { deck::TALL };
    let wide = left_w.min(most).max(120.0).round();
    let px = Lying::picture(wide, list.album);
    let pic = plain_art(app, list.art, px, 0.0, "playlist");
    let which = laid(number(list.title) as usize);
    let pic = Lying { pic, px, wide, card: which, boxed: list.album, words: 0.0, inks: inks(l) };
    let size = fits(list.title, left_w, 2.0, 42.0).max(25.0);
    let words = column![
        big(list.title.to_string(), size, CARD, 1.08, l.p.ink, 2.0),
        label(list.meta.clone()).size(16.5).color(quiet(app)).fill()
    ]
    .spacing(8);
    let mix = Message::PlayFrom(None, Some(true));
    let keys = row![
        play_key(app, "play", 84.0, Message::PlayFrom(None, Some(false))),
        sign("shuffle", 23.0, l.p.ink, l.accent, mix),
        list.more(app),
    ]
    .spacing(8)
    .align_y(Center);
    let filter = super::super::media::filter(app, "Find in it");
    let left = column![Element::from(pic), words, keys, filter].spacing(16).width(left_w);
    let gap = (full * 0.045).clamp(26.0, 72.0);
    let w = full - 2.0 * edge - left_w - gap;
    let h = 60.0;
    let right = list.rows(app, h, |i| {
        let t = list.song(i);
        let on = list.plays(app, i);
        let r = row![
            line_up(app, &t, i, w - 40.0, on, h - 1.0),
            row_heart(app, &t, (quiet(app), l.accent)),
            space().width(8)
        ];
        let r = column![r.align_y(Center), hline(alpha(l.p.ink, 0.13))];
        container(list.press(app, i, hovered_row(l, r))).height(h).into()
    });
    beside(app, &list, left_w, gap, 26.0, left.into(), right)
}

pub fn search(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let size = (w * 0.05).clamp(32.0, 68.0);
    // The same line as around the picture of a card, with a suit in its middle.
    let rule = || container(hline(alpha(l.p.ink, 0.4))).width(Fill);
    let line = row![rule(), pip(1, 15.0, l.accent), rule()].spacing(12).align_y(Center);
    let head = column![ask(app, size, CARD, "Pick a card"), line].spacing(8);
    let head = container(head).padding(pad(12.0, edge, 0.0, edge));
    let body: El = match found(app) {
        Err(e) => container(e).padding(pad(24.0, edge, 0.0, edge)).height(Fill).into(),
        Ok(f) => {
            let gap = (w * 0.05).clamp(26.0, 72.0);
            let mut r = row![].spacing(gap);
            let left = (w * 0.22).clamp(210.0, 300.0).round();
            let two = w >= 780.0 && f.top.is_some();
            if let Some(t) = f.top.as_ref().filter(|_| two) {
                r = r.push(best(app, t, left));
            }
            let inside = if two { w - left - gap } else { w };
            let songs = f.songs.iter().take(8).enumerate().map(|(i, s)| {
                let t = Track(s);
                let plays = app.pb.now.as_ref().is_some_and(|n| Track(n).id() == t.id());
                let line = row![
                    line_up(app, &t, i, inside - 40.0, plays, 58.0),
                    row_heart(app, &t, (quiet(app), l.accent)),
                    space().width(8)
                ];
                song_press(app, s, line.align_y(Center))
            });
            let songs = ruled(app, songs.collect());
            r = r.push(container(column![songs].push(more_songs(app, &f)).spacing(12)).width(Fill));
            let mut all = column![r].spacing(56);
            if !f.albums.is_empty() {
                let way = found_all(&f.albums, "albums");
                let head = led(app, title(app, "Albums"), About::Things, &way);
                all = all.push(column![head, boxes(app, &f.albums, w)].spacing(22));
            }
            if !f.playlists.is_empty() {
                let way = found_all(&f.playlists, "playlists");
                let head = led(app, title(app, "Playlists"), About::Lists, &way);
                all = all.push(column![head, spread(app, &f.playlists, w, 0, 1)].spacing(22));
            }
            scrolled(app, all.push(space().height(under(app))).padding(pad(28.0, edge, 0.0, edge)))
        }
    };
    column![head, answer(app, (edge, edge), body)].into()
}
/// The best answer is the ace.
fn best<'a>(app: &'a App, t: &Value, w: f32) -> El<'a> {
    let l = &app.look;
    let name = text(t, "title").to_string();
    let size = fits(&name, w, 2.0, 38.0).max(25.0);
    let px = Lying::picture(w, false);
    let glyph = if text(t, "kind") == "artist" { "user" } else { "music" };
    let pic = plain_art(app, text(t, "thumbnail"), px, 0.0, glyph);
    let card = Lying { pic, px, wide: w, card: (1, 1), boxed: false, words: 110.0, inks: inks(l) };
    let words = column![
        big(name, size, CARD, 1.08, l.p.ink, 2.0),
        label(text(t, "subtitle")).size(17.0).color(quiet(app)).fill()
    ];
    tap(app, t, column![Element::from(card), words.spacing(4)].spacing(18).width(w))
}

pub fn lyrics(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let h = app.size.height - foot() - top();
    let t = top_song(app);
    let tools = container(lyric_tools(app, l.p.ink, l.accent)).width(Fill).align_x(iced::Right);
    let slim = full < 860.0;
    let gap = (w * 0.05).clamp(26.0, 80.0);
    let left_w = if slim { 0.0 } else { (w * 0.38).clamp(260.0, 620.0).round() };
    let inside = w - left_w - if slim { 0.0 } else { gap };
    let body: El = if sings(app) {
        let size = (inside * 0.08).min(h * 0.115).clamp(29.0, 76.0);
        let less = (size * 0.5).clamp(19.0, 34.0);
        let near = |step: i32, a: f32| {
            let c = alpha(l.p.ink, a);
            sung(app, step, less, CARD, (c, c)).leading(1.24).within(h * 0.16)
        };
        let now = sung(app, 0, size, CARD, (l.p.ink, alpha(l.p.ink, 0.32)))
            .leading(1.34)
            .voice(Voice::Hops(l.accent))
            .within(h * 0.5);
        column![
            space().height(Fill),
            container(near(-1, 0.32)).width(Fill),
            container(now).width(Fill),
            container(near(1, 0.52)).width(Fill),
            container(near(2, 0.28)).width(Fill),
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
    let hand = Size::new(left_w, (left_w * 0.66).min(h - 190.0).max(120.0));
    let size = fits(&t.title, left_w, 1.0, 38.0).max(24.0);
    let words = column![
        label(t.title.clone()).font(CARD).size(size).line_height(1.15).color(l.p.ink).fill(),
        label(t.by.clone()).size(18.5).color(quiet(app)).fill()
    ]
    .spacing(2);
    let left = column![fanned(app, hand, &Message::Poster), rolled(app, words)]
        .push(film::switch(app, 260.0))
        .spacing(20)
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
    let open = Message::Stage(false);
    let more = |d: f32, room: f32| {
        let key = |n: &'static str, size: f32, msg| sign(n, size, l.p.ink, l.accent, msg);
        row![
            key("previous", 25.0, call("prev_track")),
            play_key(app, t.icon, d, toggle_play()),
            key("next", 25.0, call("next_track")),
            like(app, 23.0, (l.p.ink, l.accent, l.accent)),
            key("mic", 22.0, Message::Stage(true)),
            key("chevron-down", 24.0, Message::Stage(false)),
        ]
        .spacing(if room < 420.0 { 2 } else { 12 })
        .align_y(Center)
    };
    let choose = film::switch(app, 260.0);
    let low = h < 520.0;
    let front: El = if w < 620.0 || w < 1000.0 && !low {
        let d = if low { 60.0 } else { 80.0 };
        let ribbon_h = if low { 46.0 } else { 64.0 };
        let lines = if w < 480.0 && !low { 2.0 } else { 1.0 };
        let size = fits(&t.title, w, lines, if lines > 1.0 { 42.0 } else { 54.0 }).max(24.0);
        let words = column![
            big(t.title.clone(), size, CARD, 1.1, l.p.ink, lines),
            label(t.by.clone()).size(19.0).color(quiet(app)).fill()
        ];
        let rest =
            d + ribbon_h + size * 1.1 * lines + 26.0 + if choose.is_some() { 52.0 } else { 0.0 };
        let gaps = if low { 40.0 } else { 90.0 };
        let high = (h - rest - gaps).min(w * 0.72).max(100.0);
        let hand = Size::new(w.min(high * 1.7), high);
        let mut last = row![more(d, w)].align_y(Center).spacing(24);
        if w >= 560.0 && app.pb.duration > 0.0 {
            last = last.push(space::horizontal()).push(clock(app, 22.0));
        }
        column![container(fanned(app, hand, &open)).center_x(Fill), rolled(app, words)]
            .push(ribbon(app, ribbon_h))
            .push(last)
            .push(choose)
            .spacing(if low { 6 } else { 16 })
            .into()
    } else {
        // The whole deck lies along the lower edge.
        let deck = (h * 0.13).clamp(if low { 54.0 } else { 70.0 }, 108.0);
        let high = h - deck - 96.0;
        let hand = Size::new((w * 0.6).min(high * 1.7).round(), high);
        let left_w = w - hand.width - 40.0;
        let size =
            fits(&t.title, left_w, if low { 1.0 } else { 2.0 }, (h * 0.13).clamp(44.0, 116.0));
        let size = size.max(if low { 28.0 } else { 34.0 });
        let words = column![
            big(t.title.clone(), size, CARD, 1.02, l.p.ink, 2.0),
            label(t.by.clone()).size(if low { 20.0 } else { 27.0 }).color(l.accent).fill()
        ]
        .push(
            (!t.album.is_empty() && !low)
                .then(|| label(t.album.clone()).size(19.0).color(quiet(app)).fill()),
        )
        .spacing(8);
        let left = column![rolled(app, words), more(if low { 62.0 } else { 88.0 }, left_w)]
            .push(choose)
            .push(chosen(app, 60.0).filter(|_| !low))
            .spacing(if low { 10 } else { 24 })
            .width(left_w);
        let up = row![
            container(left).height(Fill).align_y(Center),
            space::horizontal(),
            fanned(app, hand, &open)
        ]
        .height(high);
        let times = row![
            label(time(app.pb.shown_position())).font(CARD).size(20.0).color(l.p.ink),
            space::horizontal(),
            label(time(app.pb.duration)).font(CARD).size(20.0).color(quiet(app))
        ];
        column![up, ribbon(app, deck), times].spacing(10).into()
    };
    let front = container(front).padding(pad(0.0, edge, 0.0, edge));
    front.width(Fill).height(Fill).align_y(Center).into()
}

pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let l = &app.look;
    let t = small(app);
    let low = s.height < 400.0;
    let beside = low && s.width >= 440.0;
    let film = app.film.showing();
    let names = |room: f32, most: f32| {
        let size = fits(&t.title, room, 1.0, most).max(18.0);
        column![
            label(t.title.clone()).font(CARD).size(size).line_height(1.15).color(l.p.ink).fill(),
            label(t.by.clone()).size(if low { 14.5 } else { 16.5 }).color(quiet(app)).fill()
        ]
    };
    let keys = |d: f32| {
        row![
            sign("previous", 22.0, l.p.ink, l.accent, call("prev_track")),
            play_key(app, t.icon, d, toggle_play()),
            sign("next", 22.0, l.p.ink, l.accent, call("next_track"))
        ]
        .spacing(16)
        .align_y(Center)
    };
    let open = container(enlarge(l.p.ink, l.accent)).width(Fill).align_x(iced::Right).padding(4);
    // One card with the song, or its film on a wide one.
    let card = |room: Size| -> El<'a> {
        let tall = 1.42;
        let px = if film {
            (room.width / 1.5).min(room.height / 0.9)
        } else {
            (room.height / tall).min(room.width * 0.74)
        };
        let px = px.clamp(60.0, 420.0).round();
        let pic = bare_cover(app, spot::MINI, &t.art, px, 0.0);
        if film {
            return bordered(l, pic, 6.0);
        }
        upright(l, pic, px, now_card(app))
    };
    if beside {
        let px = mini_px(s);
        let room = s.width - px - 56.0;
        let right = column![
            grip(names(room - 30.0, 30.0)),
            ribbon(app, 44.0),
            container(keys(54.0)).center_x(Fill),
            tools
        ]
        .spacing(6);
        let pic = card(Size::new(px, s.height - 40.0));
        let all = row![container(grip(pic)).center_x(px), right]
            .spacing(20)
            .padding([0, 16])
            .align_y(Center);
        return stack![container(all).height(Fill).align_y(Center), open].into();
    }
    let edge = 18.0;
    let w = s.width - 2.0 * edge;
    let there = app.film.there() && !low;
    let rest = small::TOOLS + if low { 150.0 } else { 236.0 } + if there { 46.0 } else { 0.0 };
    let pic = card(Size::new(w, (s.height - rest).max(80.0)));
    let choose = there.then(|| film::switch(app, 170.0)).flatten();
    let mut all = column![].spacing(if low { 6 } else { 11 });
    if s.height - rest >= 80.0 {
        all = all.push(container(grip(pic)).center_x(Fill)).push(grip(names(w, 29.0)));
    } else {
        // Too low for a card above, so it stands beside the name.
        let px = 52.0;
        let pic = upright(l, bare_cover(app, spot::MINI, &t.art, px, 0.0), px, now_card(app));
        let head = row![pic, names(w - px - 60.0, 26.0)].spacing(14).align_y(Center);
        all = all.push(grip(head));
    }
    let all = all
        .push(ribbon(app, if low { 40.0 } else { 56.0 }))
        .push(container(keys(if low { 52.0 } else { 66.0 })).center_x(Fill))
        .push(choose.map(|f| container(f).center_x(Fill)))
        .push(tools);
    let all = container(all).padding(pad(edge, edge, 6.0, edge)).width(Fill).height(Fill);
    stack![all.align_y(Center), open].into()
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
    ((s.height - 40.0) * 0.72).min(s.width - 300.0).max(100.0).round()
}

/// The next card is dealt and turned over.
pub fn deals(app: &App, song: &str) -> flourish::Flourish {
    let l = &app.look;
    let t = small(app);
    let up = if app.stage && app.poster { 34.0 } else { foot() + 22.0 };
    let art = app.art.get(&cover_key(app, &t.art, 62.0)).map(|a| a.handle.clone());
    let card = flourish::Dealt {
        card: now_card(app),
        art,
        inks: inks(l),
        title: plain(&t.title),
        by: t.by,
        up,
    };
    flourish::deals(song, card, [edge_of(l), l.p.ink, alpha(l.p.ink, 0.34)])
}

/// The two pips in the corners of a slab, and the line inside it.
pub fn corners<'a>(l: &Look, suit: u8, content: impl Into<El<'a>>, inset: f32) -> El<'a> {
    let c = alpha(l.accent, 0.9);
    let line = plate(Color::TRANSPARENT, alpha(l.p.ink, 0.22), 7.0);
    let body = container(content).padding(1).style(line);
    let one = container(pip(suit, 11.0, c)).padding(inset * 0.1).width(Fill).height(Fill);
    let two = container(scene(Pic::Suit, &[suit as f32, std::f32::consts::PI], &[c]).size(11, 11))
        .padding(inset * 0.1)
        .width(Fill)
        .height(Fill)
        .align_x(iced::Right)
        .align_y(iced::Bottom);
    stack![container(body).padding(inset), one, two].into()
}
