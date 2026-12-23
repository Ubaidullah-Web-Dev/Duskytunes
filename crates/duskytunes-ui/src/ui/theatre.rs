//! Theatre: the whole screen for the sound. The statue, the picture behind it, the song's name and
//! its timeline; the buttons come when the pointer looks for them.

use super::kit::*;
use super::viz::Shape;
use crate::app::{App, Message};
use crate::playback::{fmt_time, Track};
use crate::theme::{self, alpha, fs};
use crate::widgets::{arrive, label, reveal};
use iced::widget::{column, container, image, mouse_area, row, space, stack, text as para};
use iced::{gradient, Center, Fill, Point, Radians};
use serde_json::json;

/// How tall the statue stands here.
pub fn statue_height(app: &App) -> f32 {
    (app.size.height * 0.9).round()
}

pub fn view(app: &App) -> El<'_> {
    let l = &app.look;
    let Some(now) = &app.pb.now else { return space().into() };
    let (t, pb) = (Track(now), &app.pb);
    let (w, h) = (app.size.width, app.size.height);
    let sing = app.theatre_words && !app.lyrics.song.lines.is_empty();
    let at = w * if sing { 0.74 } else { 0.64 };

    let mut pic = app.viz.picture(app.playing(), l.accent, l.p.sun, None);
    pic.shape = app.hero_shape();
    let r = if pic.shape == Shape::Radial { h * 0.3 } else { h * 0.4 };
    pic.ring = Some((Point::new(at, h * 0.43), r));
    if !pic.shape.stands() {
        pic.strength = 0.85;
    }
    let pic = pic.view(h);

    let statue: El = match &app.statue {
        Some(s) => {
            let tall = statue_height(app).min(w * if sing { 0.48 } else { 0.62 } / s.aspect);
            let wide = tall * s.aspect;
            container(image(s.handle.clone()).width(wide).height(tall))
                .padding(pad(0.0, 0.0, 0.0, (at - wide / 2.0).max(0.0)))
                .width(Fill)
                .height(h)
                .align_y(iced::Bottom)
                .clip(true)
                .into()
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
    let name = arrive(t.id(), (-24.0, 0.0), None, name);
    let name = mouse_area(name).on_right_press(Message::NowMenu);
    let words: El = if sing {
        container(super::lyrics::view(app, super::verse::Sing::Focus))
            .width(w * 0.46)
            .height(Fill)
            .into()
    } else {
        space().height(Fill).into()
    };

    let call = |m: &'static str| Some(Message::Call(m, json!({})));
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
        ib("mic").dia(42.0).active(sing).tip("Lyrics \u{b7} Y").on(l, Some(Message::TheatreWords)),
        ib("statue").dia(42.0).tip("Next statue \u{b7} G").on(l, Some(Message::StatueNext)),
        ib("dashboard")
            .dia(42.0)
            .tip("Next visualizer \u{b7} V")
            .on(l, Some(Message::HeroStyle(app.hero_shape().next()))),
        ib("close").dia(42.0).tip("Leave \u{b7} Esc").on(l, Some(Message::Theatre(false))),
    ]
    .spacing(8)
    .align_y(Center);
    let time = |s: f64| label(fmt_time(s)).font(theme::mono()).size(fs::SM).color(l.ink_muted());
    let line = row![time(pb.shown_position()), timeline(app, 64.0), time(pb.duration)]
        .spacing(16)
        .align_y(Center);
    // At rest only the name and the line are there.
    let rest = column![name, space().height(48), line].spacing(18);
    let found = column![space().height(Fill), container(tools).height(48), space().height(64)];
    let foot = reveal(rest, found.spacing(18)).from(0.0, 10.0);
    let front = container(column![words, foot].spacing(24))
        .padding(pad(48.0, 56.0, 32.0, 56.0))
        .width(Fill)
        .height(Fill);
    container(
        stack![
            pic,
            shade(std::f32::consts::FRAC_PI_2, if sing { 0.9 } else { 0.7 }, 0.6),
            statue,
            shade(0.0, 0.96, 0.42),
            front
        ]
        .width(Fill)
        .height(Fill),
    )
    .width(Fill)
    .height(Fill)
    .style(bg(paper))
    .into()
}
