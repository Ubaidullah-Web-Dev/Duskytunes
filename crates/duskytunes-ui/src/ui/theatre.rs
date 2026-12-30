//! Full screen for the visualizer. The buttons show when the pointer moves.

use super::kit::*;
use super::viz::Shape;
use crate::app::{App, Message};
use crate::face::{self, Face};
use crate::playback::{fmt_time, Track};
use crate::theme::{self, alpha, fs};
use crate::widgets::{arrive, cover, label, reveal};
use iced::widget::{column, container, image, mouse_area, row, space, stack, text as para};
use iced::{gradient, Center, Fill, Point, Radians};
use serde_json::json;

/// How the lyrics are shown on the whole screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Words {
    Off,
    /// Every word flies in when it is sung.
    Moving,
    List,
}

impl Words {
    pub fn key(self) -> &'static str {
        match self {
            Words::Off => "off",
            Words::Moving => "moving",
            Words::List => "list",
        }
    }
    pub fn parse(v: Option<&serde_json::Value>) -> Words {
        match v.and_then(|v| v.as_str()) {
            Some("off") => Words::Off,
            Some("list") => Words::List,
            _ => Words::Moving,
        }
    }
    pub fn next(self, app: &App) -> Words {
        match self {
            Words::Off if app.lyrics.synced() => Words::Moving,
            Words::Off | Words::Moving => Words::List,
            Words::List => Words::Off,
        }
    }
}

/// What this song can show of what was chosen.
pub fn words(app: &App) -> Words {
    match app.theatre_words {
        _ if app.lyrics.song.lines.is_empty() => Words::Off,
        Words::Moving if !app.lyrics.synced() => Words::List,
        w => w,
    }
}

fn moving(app: &App, film: bool) -> super::kinetic::Kinetic {
    let look = &super::faces::outside(&app.look);
    let live = app.playing() && app.pb.seek_drag.is_none();
    let (song, at) = (app.lyrics.song.clone(), app.lyric_pos_ms());
    let v = super::verse::Verse::new(look, song, at, live, false, super::verse::Sing::Stage);
    super::kinetic::Kinetic::new(look, v.pace(app.pb.speed()), film, app.density())
}

/// The cover next to the name of the song, below the moving words.
const SMALL: f32 = 76.0;
/// The keys of the player next to each other, with what stands between them and the name.
const KEYS: f32 = 600.0;
/// The same in a low window, which only has the most important ones.
const FEW_KEYS: f32 = 512.0;

/// The corners of the large cover.
pub fn round(px: f32) -> iced::border::Radius {
    match face::now() {
        Face::Material => face::lobes(12.0, 2.2),
        Face::Glass => 44.0.into(),
        Face::Ink | Face::Cosmos => (px / 2.0).into(),
        Face::Deco => face::steps((px * 0.055).round()).into(),
        _ => 0.0.into(),
    }
}

/// The scene of the interface, with the living pattern of its bar over the whole width.
fn ground(app: &App, h: f32, moves: bool) -> El<'_> {
    use super::faces::{backdrop, pattern};
    // Some rise from the ground, the others fill everything.
    let tall = if matches!(face::now(), Face::Arcade | Face::Scrapbook) { 0.42 } else { 1.0 };
    if moves && face::now() == Face::Minimal {
        // Nothing but the words.
        return backdrop(app);
    }
    if face::now() == Face::Desktop {
        let wall = super::faces::desktop::back(app, true);
        if moves {
            return wall;
        }
        let low = container(pattern(app, 1.7)).width(Fill).height((h * 0.6).round());
        let low = container(low).width(Fill).height(Fill).align_y(iced::Bottom);
        return stack![wall, low].width(Fill).height(Fill).into();
    }
    let mut pic = pattern(app, 1.7);
    if moves {
        // Not split where the song is, that would show behind the words. The wash of Ink ends in a
        // torn edge, which has to be outside of the window.
        pic = pic.with(1, if face::now() == Face::Ink { 1.2 } else { 1.0 });
    }
    let low = container(pic).width(Fill).height((h * tall).round());
    let low = container(low).width(Fill).height(Fill).align_y(iced::Bottom);
    stack![backdrop(app), low].width(Fill).height(Fill).into()
}

pub fn statue_height(app: &App) -> f32 {
    (app.size.height * 0.9).round()
}

/// Between the name of the song and its line: the keys, with room for the word that the line shows
/// where the pointer is.
const GAP: f32 = 68.0;

/// Where the large cover is, and what is left for the name of the song next to it or below it.
struct Spots {
    /// The middle of the cover and its size. `None`: there is no room for it.
    cover: Option<(Point, f32)>,
    /// How wide the name may be, and the words above it.
    name: f32,
    largest: f32,
}
/// `edge`: around everything.
fn spots(w: f32, h: f32, edge: f32, sing: bool) -> Spots {
    let at = w * if sing { 0.74 } else { 0.64 };
    // Some frames are wider than the cover in them, and a watch has more around it.
    let (part, half) = if face::now() == Face::Chrono { (0.68, 0.47) } else { (0.448, 0.53) };
    let px = (h * part).min(w * 0.5).round();
    let left = at - px * half - 32.0;
    let largest = if h < 700.0 { 64.0 } else { 104.0 };
    if left - edge >= 320.0 {
        let cover = Some((Point::new(at, h * 0.43), px));
        return Spots { cover, name: (left - edge).min(w * 0.5), largest };
    }
    let (across, largest) = (w - 2.0 * edge, (w * 0.11).clamp(34.0, 64.0));
    // The cover stands above the name, which has two lines at most.
    let foot = 32.0 + 64.0 + GAP + 36.0 + 2.0 * largest + 40.0;
    let room = h - foot - 40.0 - 28.0;
    let px = room.min(across * 0.86).min(460.0).round();
    let cover = (!sing && px >= 120.0).then(|| (Point::new(w / 2.0, 40.0 + room / 2.0), px));
    Spots { cover, name: across, largest }
}

pub fn view(app: &App) -> El<'_> {
    let l = &super::faces::outside(&app.look);
    let Some(now) = &app.pb.now else { return space().into() };
    let (t, pb) = (Track(now), &app.pb);
    let (w, h) = (app.size.width, app.size.height);
    if app.film.showing() {
        return watch(app, t, w, h);
    }
    let shown = words(app);
    let (sing, moves) = (shown != Words::Off, shown == Words::Moving);
    let stone = face::now() == Face::Lithic;
    let old = face::now() == Face::Desktop;
    let at = w * if moves {
        0.8
    } else if sing {
        0.74
    } else {
        0.64
    };

    let edge = if w < 760.0 { 24.0 } else { 56.0 };
    let mut spots = spots(w, h, edge, sing);
    if old {
        // The name stands on the panel, not free on the wall.
        spots.largest = spots.largest.min(52.0);
    }
    let mut pic = app.viz.picture(app.playing(), l.accent, l.p.sun, None);
    pic.shape = app.hero_shape();
    let r = if pic.shape == Shape::Radial { h * 0.3 } else { h * 0.4 };
    let mid = match spots.cover {
        Some((mid, _)) if !stone && !moves => mid,
        _ => Point::new(at, h * 0.43),
    };
    pic.ring = Some((mid, r));
    if !pic.shape.stands() {
        pic.strength = 0.85;
    }
    if stone && shown == Words::List && w < 760.0 {
        pic.strength = 0.3;
    }
    let own = face::now() != Face::Lithic && app.viz.hero.is_none();
    let pic: El = if own { ground(app, h, moves) } else { pic.view(h) };

    let framed = face::now() == Face::Lithic && app.statue_choice() == "cover";
    // In a narrow window the list needs all of the width.
    let alone = stone && shown == Words::List && w < 760.0;
    let statue: El = match &app.statue {
        _ if alone => space().into(),
        _ if framed => {
            let px = (h * 0.52).min(w * 0.34).round();
            let pic = playing_cover(app, cover::FRONT, &t.thumbnail(), px, l.slab());
            let wide = super::film::size(app, px).0 + 2.0 * super::home::MAT;
            // The lowest step is 74 wider than the frame.
            let x = (at - wide / 2.0 - 37.0).max(0.0);
            container(super::home::on_plinth(l, pic, wide - 2.0 * super::home::MAT))
                .padding(pad((h * 0.43 - px / 2.0).max(0.0), 0.0, 0.0, x))
                .width(Fill)
                .height(h)
                .clip(true)
                .into()
        }
        Some(s) => {
            let most = if moves {
                0.4
            } else if sing {
                0.48
            } else {
                0.62
            };
            let tall = statue_height(app).min(w * most / s.aspect);
            let wide = tall * s.aspect;
            container(image(s.handle.clone()).width(wide).height(tall))
                .padding(pad(0.0, 0.0, 0.0, (at - wide / 2.0).max(0.0)))
                .width(Fill)
                .height(h)
                .align_y(iced::Bottom)
                .clip(true)
                .into()
        }
        None if old && !moves && spots.cover.is_some() => {
            let (mid, px) = spots.cover.unwrap_or_default();
            // In the middle of what the panel leaves free, with some wall on every side.
            let (_, size) = super::stage::two_lines(&t.title(), spots.largest, spots.name);
            let free = h - (2.0 * size + 300.0);
            let px = px.min(free - 46.0 - 40.0).max(120.0).round();
            let pic = playing_cover(app, cover::FRONT, &t.thumbnail(), px, round(px));
            let wide = super::film::size(app, px).0 + 2.0 * crate::widgets::pane::EDGE;
            let name = (super::faces::desktop::DISC, &*t.title(), true);
            let pane = super::faces::desktop::window(app, name, pic, (wide, iced::Shrink));
            let mid = if sing { mid.x } else { w / 2.0 };
            let (x, y) = ((mid - wide / 2.0).max(0.0), ((free - px - 46.0) / 2.0).max(0.0));
            container(pane).padding(pad(y, 0.0, 0.0, x)).width(Fill).height(h).clip(true).into()
        }
        None if !stone && !moves && spots.cover.is_some() => {
            let (mid, px) = spots.cover.unwrap_or_default();
            let (x, y) = ((mid.x - px / 2.0).max(0.0), (mid.y - px / 2.0).max(0.0));
            let pic = if face::now() == Face::Deco {
                super::faces::deco::framed_now(app, cover::FRONT, &t.thumbnail(), px)
            } else if face::now() == Face::Scrapbook {
                super::faces::scrapbook::large(app, &t.thumbnail(), (px * 0.9).round())
            } else if face::now() == Face::Chrono {
                super::faces::chrono::watch(app, cover::FRONT, px, app.playing())
            } else if face::now() == Face::Blueprint {
                super::faces::blueprint::held(app, cover::FRONT, px)
            } else if face::now() == Face::Summit {
                super::faces::summit::shown_large(app, cover::FRONT, &t.thumbnail(), px)
            } else if face::now() == Face::Piano {
                super::faces::piano::shown_small(app, cover::FRONT, &t.thumbnail(), px)
            } else if face::now() == Face::Departures {
                super::faces::departures::shown_small(app, cover::FRONT, &t.thumbnail(), px)
            } else if face::now() == Face::Pool {
                super::faces::pool::shown_small(app, cover::FRONT, &t.thumbnail(), px)
            } else if face::now() == Face::Cards {
                super::faces::cards::held(app, cover::FRONT, px)
            } else {
                playing_cover(app, cover::FRONT, &t.thumbnail(), px, round(px))
            };
            container(pic).padding(pad(y, 0.0, 0.0, x)).width(Fill).height(h).clip(true).into()
        }
        None => space().into(),
    };
    let paper = l.p.paper;
    let shade = |angle: f32, a: f32, reach: f32| {
        container(space()).width(Fill).height(h).style(move |_| {
            let g = gradient::Linear::new(Radians(angle))
                .add_stop(0.0, alpha(paper, a))
                .add_stop(reach, alpha(paper, 0.0));
            fill_style(g, iced::Border::default())
        })
    };

    let title = super::stage::two_lines(&t.title(), spots.largest, spots.name);
    let tight = if l.paper_dark() { 0.9 } else { 0.96 };
    let name = column![
        para(title.0)
            .font(theme::display())
            .size(title.1)
            .line_height(tight)
            .color(l.p.ink)
            .width(spots.name),
        label(t.artists()).size(fs::XL).color(l.p.ink).width(spots.name)
    ]
    .spacing(10);
    // The words need the room, so the song is only named in a corner. The keys come up to the right
    // of it, or below it where the window is narrow.
    let across = w - 2.0 * edge;
    // A low window has no height to spare for a second row.
    let low = moves && h < 640.0 && across - KEYS < 260.0 && across - FEW_KEYS >= 170.0;
    let keys = if low { FEW_KEYS } else { KEYS };
    let beside = low || across - keys >= 260.0;
    let named = if beside { across - keys } else { across } - SMALL - 18.0;
    let small = row![
        playing_cover(app, cover::FRONT, &t.thumbnail(), SMALL, round(SMALL)),
        column![
            label(t.title()).font(theme::bold()).size(24.0).color(l.p.ink).width(named),
            label(t.artists()).size(fs::LG).color(l.ink_muted()).width(named)
        ]
        .spacing(4)
    ]
    .spacing(18)
    .align_y(Center);
    let name: El = if moves { small.into() } else { name.into() };
    let name = arrive(t.id(), (-24.0, 0.0), None, name);
    let name = mouse_area(name).on_right_press(Message::NowMenu);
    let words: El = if moves {
        let side = if stone { 0.0 } else { (w * 0.05).min(90.0) };
        container(moving(app, false))
            .padding({
                let foot = if face::now() == Face::Comic { 88.0 } else { 52.0 };
                pad(0.0, side, foot * (h / 800.0).clamp(0.3, 1.0), side)
            })
            .width(if stone { w * 0.56 } else { across })
            .height(Fill)
            .into()
    } else if sing && old {
        let words = super::lyrics::view(app, super::verse::Sing::Focus);
        let words = super::faces::desktop::field(l, words).height(Fill);
        let name = (super::faces::desktop::NOTE, "Lyrics", true);
        let wide = spots.name - if spots.cover.is_some() { 24.0 } else { 0.0 };
        super::faces::desktop::window(app, name, words, (wide, Fill)).into()
    } else if sing {
        container(super::lyrics::view(app, super::verse::Sing::Focus))
            .width(spots.name)
            .height(Fill)
            .into()
    } else {
        space().height(Fill).into()
    };

    let call = |m: &'static str| Some(Message::Call(m, json!({})));
    // A narrow window keeps what is needed most.
    let (slim, few) = (low || across < 620.0, low || across < 480.0);
    let figure: El = if face::now() == Face::Lithic && !few {
        ib("statue")
            .dia(42.0)
            .tip(crate::keys::hint("Next statue", crate::keys::Act::Statue(false)))
            .on(l, Some(Message::StatueNext(false)))
    } else {
        space().into()
    };
    let shape: El = if few {
        space().into()
    } else {
        ib("dashboard")
            .dia(42.0)
            .tip(crate::keys::hint("Next visualizer", crate::keys::Act::Style(false)))
            .on(l, Some(Message::HeroStyle(app.hero_step(false))))
    };
    let right = moves && beside;
    let front: El = if right { space::horizontal().into() } else { space().into() };
    let between: El = if right { space().width(14).into() } else { space::horizontal().into() };
    let tools = row![
        front,
        ib(if pb.paused { "play" } else { "pause" })
            .size(24.0)
            .dia(48.0)
            .wide(if few { 64.0 } else { 96.0 })
            .primary()
            .on(l, call("toggle_pause")),
        ib("previous").dia(48.0).plated().on(l, call("prev_track")),
        ib("next").dia(48.0).plated().on(l, call("next_track")),
        between,
        super::film::switch_in_bar(app, if slim { 200.0 } else { 400.0 })
            .filter(|_| !few || moves)
            .unwrap_or_else(|| space().into()),
        ib("mic")
            .dia(42.0)
            .active(sing)
            .tip(crate::keys::hint("Lyrics", crate::keys::Act::Lyrics))
            .on(l, Some(Message::TheatreWords)),
        figure,
        shape,
        ib("close")
            .dia(42.0)
            .tip(crate::keys::hint("Leave", crate::keys::Act::Close))
            .on(l, Some(Message::Theatre(false))),
    ]
    .spacing(8)
    .align_y(Center);
    let time = |s: f64| label(fmt_time(s)).font(theme::mono()).size(fs::SM).color(l.ink_muted());
    let line = row![time(pb.shown_position()), timeline(app, 64.0), time(pb.duration)]
        .spacing(16)
        .align_y(Center);
    let gap = if right { 8.0 } else { GAP };
    // Every interface has its own line, and not all are as high.
    let line = container(line).center_y(64);
    let rest = column![name, space().height(gap), line].spacing(18);
    let found = if right {
        let tools = container(tools).center_y(SMALL);
        column![tools, space().height(Fill)]
    } else {
        let below = space().height(64.0 + GAP - 48.0);
        column![space().height(Fill), container(tools).height(48), below]
    };
    let foot = reveal(rest, found.spacing(18)).from(0.0, 10.0);
    let foot_h = SMALL + gap + 64.0 + 2.0 * 18.0 + if old { 2.0 * 18.0 } else { 0.0 };
    // The panel of an old player, so the wall can have any colour.
    let foot: El = if old {
        let (grey, ink) = (super::faces::desktop::grey(l), l.p.ink);
        let edge = iced::Border { color: ink, width: 2.0, radius: face::RAISED.into() };
        container(foot).padding([18, 24]).style(move |_| fill_style(grey, edge)).into()
    } else {
        foot.into()
    };
    // The hall of Cinema has its own dark.
    let hall = matches!(face::now(), Face::Cinema | Face::Pool | Face::Departures);
    let side: El = if old || (hall && moves) || matches!(face::now(), Face::Pool | Face::Departures)
    {
        space().into()
    } else if moves && !stone {
        container(space()).width(Fill).height(h).style(bg(alpha(paper, 0.3))).into()
    } else {
        shade(std::f32::consts::FRAC_PI_2, if sing { 0.9 } else { 0.7 }, 0.6).into()
    };
    // The words fly below the name of the song, never over it.
    let (words, front): (El, El) = if moves {
        let room = container(column![words, space().height(foot_h)].spacing(24));
        let top = (h * 0.06).clamp(20.0, 48.0);
        (room.padding(pad(top, edge, 32.0, edge)).into(), space().height(Fill).into())
    } else {
        (space().into(), words)
    };
    let front = container(column![front, foot].spacing(24))
        .padding(if old {
            pad(28.0, edge * 0.5, 24.0, edge * 0.5)
        } else {
            pad(48.0, edge, 32.0, edge)
        })
        .width(Fill)
        .height(Fill);
    let low = if w < 760.0 { 0.62 } else { 0.42 };
    let low: El = if old || hall { space().into() } else { shade(0.0, 0.96, low).into() };
    // It only fades the foot of a statue. A cover stands in front of it.
    let (behind, over): (El, El) =
        if app.statue.is_some() { (space().into(), low) } else { (low, space().into()) };
    container(stack![pic, side, behind, statue, over, words, front].width(Fill).height(Fill))
        .width(Fill)
        .height(Fill)
        .style(bg(paper))
        .into()
}

fn watch<'a>(app: &'a App, t: Track<'_>, w: f32, h: f32) -> El<'a> {
    use super::faces::{sung, volume};
    use iced::Color;
    let (l, pb) = (&app.look, &app.pb);
    let white = Color::WHITE;
    let pic = super::film::screen(app, cover::FRONT, &t.thumbnail(), w, h);
    let dark = container(space()).width(Fill).height(Fill).style(move |_| {
        let g = gradient::Linear::new(Radians(0.0))
            .add_stop(0.0, alpha(Color::BLACK, 0.78))
            .add_stop(0.42, alpha(Color::BLACK, 0.0));
        fill_style(g, iced::Border::default())
    });
    let sing = words(app) != Words::Off;
    let words: El = if words(app) == Words::Moving {
        // Low enough to leave the picture its middle.
        container(moving(app, true)).padding([0.0, w * 0.06]).height(h * 0.36).into()
    } else if sing {
        let size = (w * 0.026).clamp(20.0, 44.0);
        let line = sung(app, 0, size, theme::display(), (white, alpha(white, 0.5)))
            .centred()
            .leading(1.2)
            .within(size * 2.6);
        container(line).center_x(Fill).padding([0.0, w * 0.12]).into()
    } else {
        space().into()
    };
    let call = |m: &'static str| Message::Call(m, json!({}));
    let key = |n: &'static str, size: f32, msg: Message| {
        super::faces::sign(n, size, white, l.accent, msg)
    };
    let mic = super::faces::sign(
        "mic",
        22.0,
        if sing { l.accent } else { white },
        l.accent,
        Message::TheatreWords,
    );
    let name = column![
        label(t.title()).size(22.0).color(white).fill(),
        label(t.artists()).size(fs::MD).color(alpha(white, 0.75)).fill()
    ]
    .spacing(2)
    .width(Fill);
    let mut keys = row![
        key("previous", 24.0, call("prev_track")),
        key(if pb.paused { "play" } else { "pause" }, 34.0, call("toggle_pause")),
        key("next", 24.0, call("next_track")),
        space().width(8),
        name,
    ]
    .spacing(10)
    .align_y(Center);
    if w >= 1000.0 {
        keys = keys.push(volume(app, white, l.accent));
    }
    let keys = keys
        .push(super::film::switch_in_bar(app, if w >= 800.0 { 400.0 } else { 100.0 }))
        .push(mic)
        .push(key("close", 22.0, Message::Theatre(false)));
    let time = |s: f64| label(fmt_time(s)).size(fs::MD).color(white);
    let line = row![
        time(pb.shown_position()),
        super::faces::small::line_on(app, 24.0, white, theme::metal(l.accent)[0], Color::BLACK),
        time(pb.duration)
    ]
    .spacing(14)
    .align_y(Center);
    let rest = column![space().height(82)];
    let foot = reveal(rest, column![line, keys].spacing(10).height(82)).from(0.0, 10.0);
    let front = column![space().height(Fill), words, foot].spacing(18);
    let front = container(front).padding(pad(0.0, 44.0, 30.0, 44.0)).width(Fill).height(Fill);
    let all = stack![pic, dark, front].width(Fill).height(Fill);
    container(mouse_area(all).on_right_press(Message::NowMenu)).style(bg(Color::BLACK)).into()
}
