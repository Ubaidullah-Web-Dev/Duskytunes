//! The list of keyboard shortcuts. Every interface has its own keys and its own way to set the list.

use super::float;
use super::kit::*;
use crate::app::{App, Message, Page};
use crate::face::{
    self, Face, BANG, CHROME_LIGHT, DIDONE_IT, FLAP, GATE_BOLD, GRAIN, GRAND, LABEL_BOLD,
    LANE_BOLD, PLAN_BOLD, PRESS, SCORE_BOLD, SHADE_BOLD, SWIM, WALL,
};
use crate::keys::SHEET;
use crate::theme::{self, alpha, fs};
use crate::widgets::label;
use iced::widget::{column, container, row, space, text as para};
use iced::{Border, Center, Color, Fill, Font, Length, Shadow, Vector};
use serde_json::json;

const GAP: f32 = 28.0;
/// Room for the longest combination.
fn keys_w() -> f32 {
    if face::now() == Face::Arcade {
        146.0
    } else {
        132.0
    }
}

fn columns(app: &App) -> usize {
    match app.size.width {
        w if w >= 1160.0 => 3,
        w if w >= 800.0 => 2,
        _ => 1,
    }
}

pub fn width(app: &App) -> f32 {
    let most = [460.0, 840.0, 1180.0][columns(app) - 1];
    (app.size.width - 48.0).min(most)
}

/// One key. `loud`: the colour its group has where an interface uses several.
pub fn cap<'a>(l: &Look, key: &str, loud: Color) -> El<'a> {
    let f = face::now();
    let one = key.chars().count() == 1;
    let (font, size, ink): (Font, f32, Color) = match f {
        Face::Minimal => (theme::bold(), 15.0, l.p.ink),
        Face::Magazine => (DIDONE_IT, 21.0, l.accent),
        Face::Arcade => (PRESS, 11.0, face::on(loud)),
        Face::Comic => (BANG, 18.0, face::on(loud)),
        Face::Ink => (theme::bold(), 15.0, l.accent),
        Face::Metro => (theme::bold(), 14.0, face::on(loud)),
        Face::Cosmos => (theme::bold(), 14.0, l.accent),
        Face::Scrapbook => (theme::ui(), 14.0, l.p.ink),
        Face::Deco => (theme::bold(), 15.0, l.accent),
        Face::Material => (theme::bold(), 13.0, l.p.ink),
        Face::Glass => (theme::bold(), 13.0, l.p.ink),
        Face::Lithic => (theme::ui(), 13.0, l.p.ink),
        Face::Desktop => (theme::ui(), 14.0, l.p.ink),
        Face::Cinema => (theme::bold(), 14.0, super::faces::cinema::screen(l).0),
        Face::Summit => (crate::face::TRAIL_BOLD, 13.5, super::faces::summit::alp(l).dark),
        Face::Piano => (SCORE_BOLD, 14.5, super::faces::piano::grand(l).print),
        Face::Departures => (GATE_BOLD, 14.5, super::faces::departures::port(l).letter),
        Face::Pool => (LANE_BOLD, 13.5, l.p.ink),
        Face::Gallery => (LABEL_BOLD, 14.0, l.p.ink),
        Face::Mercury => (SHADE_BOLD, 13.5, l.p.ink),
        Face::Dither => (SHADE_BOLD, 13.5, l.p.paper),
        Face::Blueprint => (PLAN_BOLD, 14.5, l.p.ink),
        Face::Cards => (theme::display(), 15.0, super::faces::cards::black(l)),
        Face::Prix => (theme::bold(), 15.0, super::faces::prix::chalk(l)),
        Face::Chrono => (theme::ui(), 15.0, super::faces::chrono::printed(l)),
    };
    let word = label(key.to_string()).font(font).size(size).color(ink);
    if key == "\u{2013}" {
        return label("to").size(14.0).color(l.ink_faint()).into();
    }
    if matches!(f, Face::Minimal | Face::Magazine) {
        // Type alone, a thin line stands for the edge of the key.
        let line = if f == Face::Minimal { l.accent } else { Color::TRANSPARENT };
        let line = container(space()).height(1).width(Fill).style(bg(line));
        let c = container(column![container(word).center_x(iced::Shrink), line].spacing(1));
        return c.width(iced::Shrink).padding([0, 3]).into();
    }
    let edge = |color, width: f32, radius: f32| Border { color, width, radius: radius.into() };
    // Colour, border and how thick the key is below.
    let (back, border, deep, under) = match f {
        Face::Lithic => (l.p.paper, edge(l.line_strong(), 1.0, -5.0), 2.5, alpha(l.p.ink, 0.28)),
        Face::Material => {
            (alpha(l.accent, 0.24), edge(Color::TRANSPARENT, 0.0, 10.0), 0.0, Color::TRANSPARENT)
        }
        Face::Glass => {
            (alpha(l.p.ink, 0.13), edge(alpha(l.p.ink, 0.3), 1.0, 9.0), 0.0, Color::TRANSPARENT)
        }
        Face::Arcade => (loud, edge(Color::TRANSPARENT, 0.0, 0.0), 4.0, dark(loud)),
        Face::Comic => (loud, edge(Color::BLACK, 2.0, 0.0), 0.0, Color::BLACK),
        Face::Metro => (loud, edge(Color::TRANSPARENT, 0.0, 12.0), 0.0, Color::TRANSPARENT),
        Face::Cosmos => {
            (alpha(l.accent, 0.07), edge(alpha(l.accent, 0.8), 1.0, 12.0), 0.0, Color::TRANSPARENT)
        }
        Face::Deco => (alpha(l.accent, 0.1), edge(l.accent, 1.0, -7.0), 0.0, Color::TRANSPARENT),
        // A small board.
        Face::Summit => {
            let g = super::faces::summit::alp(l);
            (
                g.board,
                edge(alpha(g.dark, 0.3), 1.0, 3.0),
                3.0,
                crate::theme::mix(g.board, g.shade, 0.6),
            )
        }
        // A white key.
        Face::Piano => {
            let g = super::faces::piano::grand(l);
            (g.ivory, edge(alpha(g.ebony, 0.35), 1.0, 4.0), 3.0, theme::mix(g.ivory, g.ebony, 0.42))
        }
        // One flap.
        Face::Departures => {
            let g = super::faces::departures::port(l);
            (g.upper, edge(g.gap, 1.0, 4.0), 2.0, g.gap)
        }
        // A white tile.
        Face::Pool => {
            let g = super::faces::pool::basin(l);
            let tile = if g.night {
                crate::theme::mix(l.p.paper_lift, l.p.ink, 0.14)
            } else {
                Color::WHITE
            };
            (tile, edge(alpha(l.p.ink, 0.16), 1.0, 6.0), 2.0, alpha(g.line, 0.5))
        }
        // A little card on the wall.
        Face::Gallery => {
            let lift = if l.paper_dark() {
                theme::mix(l.p.paper_lift, l.p.ink, 0.1)
            } else {
                Color::WHITE
            };
            (lift, edge(alpha(l.p.ink, 0.2), 1.0, 1.0), 2.0, alpha(l.p.ink, 0.28))
        }
        Face::Mercury => {
            (alpha(l.p.ink, 0.1), edge(Color::TRANSPARENT, 0.0, 10.0), 0.0, Color::TRANSPARENT)
        }
        // Printed in full.
        Face::Dither => (l.p.ink, edge(Color::TRANSPARENT, 0.0, 0.0), 0.0, Color::TRANSPARENT),
        // Seen from the side, so that its edge shows.
        Face::Blueprint => {
            (l.p.paper_lift, edge(alpha(l.p.ink, 0.85), 1.2, 0.0), 3.0, alpha(l.p.ink, 0.45))
        }
        // Little cards.
        Face::Cards => {
            use super::faces::cards::{back, paper};
            (paper(l), edge(Color::TRANSPARENT, 0.0, 4.5), 2.5, back(l))
        }
        // Like the keys on a steering wheel, with the light of the team below.
        Face::Prix => {
            (super::faces::prix::tar(l), edge(Color::TRANSPARENT, 0.0, 2.0), 2.5, l.accent)
        }
        // Little dials in steel.
        Face::Chrono => {
            use super::faces::chrono::{enamel, steel};
            let [dark, bright] = steel(l);
            (enamel(l), edge(theme::mix(dark, bright, 0.5), 1.6, 12.0), 0.0, Color::TRANSPARENT)
        }
        // White on black, like the slate.
        Face::Cinema => {
            let film = super::faces::cinema::celluloid(l);
            (film, edge(alpha(l.p.ink, 0.36), 1.0, 2.0), 0.0, Color::TRANSPARENT)
        }
        Face::Desktop => {
            let grey = crate::theme::mix(super::faces::desktop::grey(l), Color::WHITE, 0.14);
            (grey, edge(l.p.ink, 1.0, face::RAISED), 0.0, Color::TRANSPARENT)
        }
        // The round keys of a typewriter.
        Face::Scrapbook => (l.p.paper_lift, edge(l.p.ink, 2.0, 12.0), 2.5, alpha(l.p.ink, 0.55)),
        _ => (alpha(l.accent, 0.08), edge(alpha(l.accent, 0.7), 1.5, 3.0), 0.0, Color::TRANSPARENT),
    };
    let shadow = if f == Face::Comic {
        Shadow { color: Color::BLACK, offset: Vector::new(2.5, 2.5), blur_radius: 0.0 }
    } else {
        Shadow::default()
    };
    let style =
        container::Style { background: Some(back.into()), border, shadow, ..Default::default() };
    let top = container(word).height(24).align_y(Center).align_x(Center).style(move |_| style);
    let top = if one { top.width(26) } else { top.padding([0, 8]) };
    if deep <= 0.0 {
        return top.into();
    }
    let radius = border.radius;
    container(top)
        .padding(pad(0.0, 0.0, deep, 0.0))
        .style(move |_| container::Style {
            background: Some(under.into()),
            border: Border { radius, ..Border::default() },
            ..Default::default()
        })
        .into()
}
fn dark(c: Color) -> Color {
    Color { r: c.r * 0.55, g: c.g * 0.55, b: c.b * 0.55, a: 1.0 }
}

/// Two spaces part keys that do different things, one space keys that are pressed together.
pub fn caps<'a>(l: &Look, keys: &str, loud: Color) -> El<'a> {
    if keys.is_empty() {
        return label("None").size(fs::SM).color(l.ink_faint()).into();
    }
    let sets = keys.split("  ").map(|set| {
        if set == crate::keys::NO_KEY {
            return container(label(set).size(fs::MD).color(l.ink_faint())).padding([0, 6]).into();
        }
        let set = set.split(' ').map(|k| cap(l, k, loud));
        row(set).spacing(4).align_y(Center).into()
    });
    row(sets).spacing(9).align_y(Center).wrap().vertical_spacing(4).into()
}

/// The colour of a group's keys where an interface uses several.
pub fn loud(l: &Look, group: usize) -> Color {
    face::chord(&l.t, l.accent)[[0, 2, 4, 1][group % 4]]
}

fn group<'a>(l: &Look, n: usize) -> El<'a> {
    let f = face::now();
    let (name, rows) = SHEET[n];
    let loud = loud(l, n);
    let title = |font: Font, size: f32, c: Color| label(name).font(font).size(size).color(c);
    let head: El = match f {
        Face::Lithic => title(theme::display(), 19.0, l.p.ink).into(),
        Face::Minimal => title(theme::ui(), 14.0, l.ink_muted()).into(),
        Face::Magazine => {
            column![title(theme::display(), 25.0, l.p.ink), hline(l.p.ink)].spacing(6).into()
        }
        Face::Arcade => label(name.to_uppercase()).font(PRESS).size(12.0).color(loud).into(),
        Face::Comic => {
            container(label(name.to_uppercase()).font(BANG).size(20.0).color(face::on(l.p.ink)))
                .padding([2, 10])
                .style(bg(l.p.ink))
                .into()
        }
        Face::Ink => title(theme::display(), 21.0, l.p.ink).into(),
        Face::Cosmos | Face::Deco => title(theme::display(), 25.0, l.accent).into(),
        Face::Scrapbook => title(theme::display(), 40.0, l.p.ink).into(),
        Face::Metro => {
            let line = container(space()).width(Fill).height(6).style(plate_bare(loud, 3.0));
            column![title(theme::display(), 21.0, l.p.ink), line].spacing(6).into()
        }
        Face::Material | Face::Glass => title(theme::bold(), 16.0, l.accent).into(),
        Face::Desktop => title(theme::bold(), 16.0, l.p.ink).into(),
        Face::Summit => title(crate::face::PEAK, 20.0, l.p.ink).into(),
        Face::Piano => title(GRAND, 24.0, l.p.ink).into(),
        Face::Departures => title(FLAP, 25.0, l.p.ink).into(),
        Face::Pool => title(SWIM, 23.0, l.p.ink).into(),
        Face::Gallery => title(WALL, 25.0, l.p.ink).into(),
        Face::Mercury => title(CHROME_LIGHT, 18.0, l.p.ink).into(),
        Face::Dither => title(GRAIN, 28.0, l.p.ink).into(),
        Face::Blueprint => title(PLAN_BOLD, 20.0, l.p.ink).into(),
        Face::Cards => title(theme::display(), 23.0, l.p.ink).into(),
        Face::Prix => title(theme::display(), 27.0, l.p.ink).into(),
        Face::Chrono => title(theme::display(), 24.0, l.p.ink).into(),
        Face::Cinema => {
            label(name.to_uppercase()).font(theme::display()).size(28.0).color(l.p.ink).into()
        }
    };
    let ruled = matches!(
        f,
        Face::Magazine
            | Face::Ink
            | Face::Cosmos
            | Face::Scrapbook
            | Face::Deco
            | Face::Cinema
            | Face::Chrono
            | Face::Prix
            | Face::Cards
            | Face::Blueprint
            | Face::Dither
            | Face::Mercury
            | Face::Gallery
            | Face::Pool
            | Face::Departures
            | Face::Piano
            | Face::Summit
    );
    let mut c = column![head, space().height(if f == Face::Magazine { 2 } else { 10 })];
    for r in rows.iter().filter(|r| r.listed()) {
        let what = para(r.what).font(theme::ui()).size(fs::MD).line_height(1.2).color(l.p.ink_dim);
        let r = row![container(caps(l, &r.shown(), loud)).width(keys_w()), what.width(Fill)]
            .spacing(10)
            .align_y(Center);
        c = c.push(container(r).padding([3, 0]).height(Length::Shrink));
        if ruled {
            c = c.push(hline(l.line_soft()));
        }
    }
    let c = container(c).width(Fill);
    match f {
        Face::Material => c.padding([16, 18]).style(plate_bare(alpha(l.accent, 0.09), 24.0)).into(),
        Face::Glass => c
            .padding([16, 18])
            .style(plate(alpha(l.p.ink, 0.06), alpha(l.p.ink, 0.12), 22.0))
            .into(),
        Face::Desktop => {
            let line = Border { color: l.p.ink, width: 1.0, radius: face::GROOVE.into() };
            c.padding([14, 16]).style(move |_| fill_style(Color::TRANSPARENT, line)).into()
        }
        _ => c.into(),
    }
}

pub fn view(app: &App) -> El<'_> {
    let l = &app.look;
    let cards = matches!(face::now(), Face::Material | Face::Glass | Face::Desktop);
    let gap = if cards { 12.0 } else { GAP };
    let pile = |all: &[usize]| {
        column(all.iter().map(|n| group(l, *n)))
            .spacing(if cards { 12.0 } else { 22.0 })
            .width(Fill)
    };
    let body: El = match columns(app) {
        3 => row![pile(&[0]), pile(&[1]), pile(&[2, 3])].spacing(gap).into(),
        2 => row![pile(&[0, 2]), pile(&[1, 3])].spacing(gap).into(),
        _ => pile(&[0, 1, 2, 3]).into(),
    };
    let count = |n: usize| SHEET[n].1.len() as f32 * if cards { 31.0 } else { 33.0 } + 84.0;
    let high = match columns(app) {
        3 => count(1).max(count(2) + count(3)),
        2 => (count(0) + count(2)).max(count(1) + count(3)),
        _ => (0..4).map(count).sum(),
    };
    let room = app.size.height - 170.0;
    let body: El = if high > room {
        let body = container(body).padding(pad(0.0, 14.0, 0.0, 0.0));
        container(super::frame::vscroll(l, "keys", body)).height(room.max(160.0)).into()
    } else {
        body
    };
    let to = Message::Nav(Page::Settings, json!({ "section": "keys" }));
    let change = btn(l, None, "Change keys", false, to);
    let head = float::head_with(l, "Keyboard", Some(change), Message::CloseOverlay);
    column![head, body].spacing(18).into()
}
