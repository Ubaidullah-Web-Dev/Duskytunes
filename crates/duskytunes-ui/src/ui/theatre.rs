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
    let live = app.playing() && app.pb.seek_drag.is_none();
    let (song, at) = (app.lyrics.song.clone(), app.lyric_pos_ms());
    let v = super::verse::Verse::new(&app.look, song, at, live, false, super::verse::Sing::Stage);
    super::kinetic::Kinetic::new(&app.look, v.pace(app.pb.speed()), film, app.density())
}

/// How high the name of the song and its line are, below the moving words.
const FOOT: f32 = 184.0;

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
    let mut pic = pattern(app, 1.7);
    if moves {
        // Not split where the song is, that would show behind the words.
        pic = pic.with(1, 1.0);
    }
    let low = container(pic).width(Fill).height((h * tall).round());
    let low = container(low).width(Fill).height(Fill).align_y(iced::Bottom);
    stack![backdrop(app), low].width(Fill).height(Fill).into()
}

pub fn statue_height(app: &App) -> f32 {
    (app.size.height * 0.9).round()
}

pub fn view(app: &App) -> El<'_> {
    let l = &app.look;
    let Some(now) = &app.pb.now else { return space().into() };
    let (t, pb) = (Track(now), &app.pb);
    let (w, h) = (app.size.width, app.size.height);
    if app.film.showing() {
        return watch(app, t, w, h);
    }
    let shown = words(app);
    let (sing, moves) = (shown != Words::Off, shown == Words::Moving);
    let stone = face::now() == Face::Lithic;
    let at = w * if moves {
        0.8
    } else if sing {
        0.74
    } else {
        0.64
    };

    let mut pic = app.viz.picture(app.playing(), l.accent, l.p.sun, None);
    pic.shape = app.hero_shape();
    let r = if pic.shape == Shape::Radial { h * 0.3 } else { h * 0.4 };
    pic.ring = Some((Point::new(at, h * 0.43), r));
    if !pic.shape.stands() {
        pic.strength = 0.85;
    }
    let own = face::now() != Face::Lithic && app.viz.hero.is_none();
    let pic: El = if own { ground(app, h, moves) } else { pic.view(h) };

    let framed = face::now() == Face::Lithic && app.statue_choice() == "cover";
    let statue: El = match &app.statue {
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
        None if !stone && !moves => {
            let px = (r * 1.12).min(w * 0.5).round();
            let (x, y) = ((at - px / 2.0).max(0.0), (h * 0.43 - px / 2.0).max(0.0));
            let pic = if face::now() == Face::Deco {
                super::faces::deco::framed_now(app, cover::FRONT, &t.thumbnail(), px)
            } else if face::now() == Face::Scrapbook {
                super::faces::scrapbook::large(app, &t.thumbnail(), (px * 0.9).round())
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

    let small = h < 700.0;
    let title = super::stage::two_lines(&t.title(), if small { 64.0 } else { 104.0 }, w * 0.5);
    let tight = if l.paper_dark() { 0.9 } else { 0.96 };
    let name = column![
        para(title.0)
            .font(theme::display())
            .size(title.1)
            .line_height(tight)
            .color(l.p.ink)
            .width(w * 0.5),
        label(t.artists()).size(fs::XL).color(l.p.ink).width(w * 0.5)
    ]
    .spacing(10);
    // The words need the room, so the song is only named in a corner.
    let small = row![
        playing_cover(app, cover::FRONT, &t.thumbnail(), 76.0, round(76.0)),
        column![
            label(t.title()).font(theme::bold()).size(24.0).color(l.p.ink).width(w * 0.5),
            label(t.artists()).size(fs::LG).color(l.ink_muted()).width(w * 0.5)
        ]
        .spacing(4)
    ]
    .spacing(18)
    .align_y(Center);
    let name: El = if moves { small.into() } else { name.into() };
    let name = arrive(t.id(), (-24.0, 0.0), None, name);
    let name = mouse_area(name).on_right_press(Message::NowMenu);
    let words: El = if moves {
        let edge = if stone { 0.0 } else { (w * 0.05).min(90.0) };
        container(moving(app, false))
            .padding(pad(0.0, edge, if face::now() == Face::Comic { 88.0 } else { 52.0 }, edge))
            .width(if stone { w * 0.56 } else { w - 112.0 })
            .height(Fill)
            .into()
    } else if sing {
        container(super::lyrics::view(app, super::verse::Sing::Focus))
            .width(w * 0.46)
            .height(Fill)
            .into()
    } else {
        space().height(Fill).into()
    };

    let call = |m: &'static str| Some(Message::Call(m, json!({})));
    let figure: El = if face::now() == Face::Lithic {
        ib("statue")
            .dia(42.0)
            .tip(crate::keys::hint("Next statue", crate::keys::Act::Statue(false)))
            .on(l, Some(Message::StatueNext(false)))
    } else {
        space().into()
    };
    let tools = row![
        ib(if pb.paused { "play" } else { "pause" })
            .size(24.0)
            .dia(48.0)
            .wide(96.0)
            .primary()
            .on(l, call("toggle_pause")),
        ib("previous").dia(48.0).plated().on(l, call("prev_track")),
        ib("next").dia(48.0).plated().on(l, call("next_track")),
        space::horizontal(),
        super::film::switch(app, 400.0).unwrap_or_else(|| space().into()),
        ib("mic")
            .dia(42.0)
            .active(sing)
            .tip(crate::keys::hint("Lyrics", crate::keys::Act::Lyrics))
            .on(l, Some(Message::TheatreWords)),
        figure,
        ib("dashboard")
            .dia(42.0)
            .tip(crate::keys::hint("Next visualizer", crate::keys::Act::Style(false)))
            .on(l, Some(Message::HeroStyle(app.hero_step(false)))),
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
    let rest = column![name, space().height(if moves { 8 } else { 48 }), line].spacing(18);
    let found = column![space().height(Fill), container(tools).height(48), space().height(64)];
    let foot = reveal(rest, found.spacing(18)).from(0.0, 10.0);
    let side: El = if moves && !stone {
        container(space()).width(Fill).height(h).style(bg(alpha(paper, 0.3))).into()
    } else {
        shade(std::f32::consts::FRAC_PI_2, if sing { 0.9 } else { 0.7 }, 0.6).into()
    };
    // The words fly below the name of the song, never over it.
    let (words, front): (El, El) = if moves {
        let room = container(column![words, space().height(FOOT)].spacing(24));
        (room.padding(pad(48.0, 56.0, 32.0, 56.0)).into(), space().height(Fill).into())
    } else {
        (space().into(), words)
    };
    let front = container(column![front, foot].spacing(24))
        .padding(pad(48.0, 56.0, 32.0, 56.0))
        .width(Fill)
        .height(Fill);
    container(
        stack![pic, side, statue, shade(0.0, 0.96, 0.42), words, front].width(Fill).height(Fill),
    )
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
        .push(super::film::switch(app, if w >= 800.0 { 400.0 } else { 100.0 }))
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
