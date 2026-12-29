//! The line at the top of the window while there is no internet.

use super::kit::*;
use crate::app::{App, Message, Page};
use crate::face::{self, Face};
use crate::ids;
use crate::theme::{alpha, fs, mix};
use crate::widgets::{button, icon, label, unfold::unfold};
use iced::widget::{button as looks, container, row, space};
use iced::{Border, Center, Fill};
use serde_json::json;

const H: f32 = 34.0;

/// What the line takes away from the page.
pub fn height(app: &App) -> f32 {
    if app.pb.offline {
        H
    } else {
        0.0
    }
}

pub fn strip(app: &App) -> El<'_> {
    let l = &app.look;
    let (ground, ink) = match face::now() {
        Face::Lithic | Face::Glass => (alpha(l.p.ink, 0.07), l.p.ink),
        Face::Minimal | Face::Magazine | Face::Ink => (l.p.ink, l.p.paper),
        Face::Material => {
            let [back, front, ..] = face::containers(&l.t, l.accent);
            (back, front)
        }
        Face::Arcade | Face::Cosmos | Face::Deco => (l.p.paper_lift, l.accent),
        Face::Summit => super::faces::summit::key(l),
        // The keys are covered.
        Face::Piano => super::faces::piano::plate(l),
        // A sign that says that nothing leaves today.
        Face::Departures => {
            let g = super::faces::departures::port(l);
            (g.sign, g.on_sign)
        }
        // The red ball that says where not to swim.
        Face::Pool => {
            let g = super::faces::pool::basin(l);
            (g.line, iced::Color::WHITE)
        }
        Face::Gallery => (l.p.ink, l.p.paper),
        Face::Mercury => (l.p.ink, l.p.paper),
        Face::Dither => (l.p.ink, l.p.paper),
        // Gone over with the coloured pencil.
        Face::Blueprint => (l.accent, l.on_accent(l.accent)),
        Face::Cards => {
            use super::faces::cards::{paper, red};
            (paper(l), red(l))
        }
        // The yellow flag.
        Face::Prix => {
            let c = face::chord(&l.t, l.accent)[4];
            (c, face::on(c))
        }
        Face::Chrono => {
            use super::faces::chrono::{enamel, printed};
            (enamel(l), printed(l))
        }
        Face::Cinema => {
            use super::faces::cinema::{celluloid, lamp};
            (celluloid(l), lamp(l))
        }
        Face::Desktop => {
            (mix(face::chord(&l.t, l.accent)[2], iced::Color::WHITE, 0.7), iced::Color::BLACK)
        }
        Face::Scrapbook => (mix(l.p.paper_lift, face::chord(&l.t, l.accent)[2], 0.3), l.p.ink),
        Face::Comic | Face::Metro => {
            let c = face::chord(&l.t, l.accent)[2];
            (c, face::on(c))
        }
    };
    let some = !app.pb.saved.is_empty();
    let words = match some {
        _ if app.size.width < 620.0 => "You are offline",
        true => "You are offline. Your saved songs still play.",
        false => "You are offline. Songs you download play without internet.",
    };
    let mut line = row![icon("offline", fs::MD).color(ink), label(words).size(fs::SM).color(ink)]
        .spacing(8)
        .align_y(Center);
    if some {
        let open = button(label("Saved songs").size(fs::SM).color(ink))
            .padding([3, 10])
            .on_press(Message::Nav(Page::Playlist, json!({ "id": ids::SAVED })))
            .style(move |_, st| looks::Style {
                background: Some(
                    if st == looks::Status::Active { ground } else { mix(ground, ink, 0.2) }.into(),
                ),
                text_color: ink,
                border: Border { color: alpha(ink, 0.5), width: 1.0, radius: l.radius().into() },
                ..looks::Style::default()
            });
        line = line.push(space().width(6)).push(open);
    }
    let line = container(line).center_x(Fill).center_y(H).style(bg(ground));
    unfold(app.pb.offline, line).down().into()
}
