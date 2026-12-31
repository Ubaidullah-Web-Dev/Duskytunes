//! What floats above a page or opens from it: menus, lists of choices, dialogs, tooltips and messages.
//! Each interface frames them its own way.

use super::kit::*;
use crate::app::{MenuFor, MenuItem, Message};
use crate::face::{self, Face};
use crate::theme::{alpha, fs, mix};
use crate::widgets::pill::pill;
use crate::widgets::{button, icon, label, pop};
use iced::widget::{button as looks, center, column, container, row, space, stack};
use iced::{Border, Center, Color, Fill, Shadow, Vector};

fn hard(c: Color, by: f32) -> Shadow {
    Shadow { color: c, offset: Vector::new(by, by), blur_radius: 0.0 }
}
fn soft(a: f32, down: f32, blur: f32) -> Shadow {
    Shadow { color: alpha(Color::BLACK, a), offset: Vector::new(0.0, down), blur_radius: blur }
}

/// The corner of something floating. `large`: a dialog.
pub fn corner(l: &Look, large: bool) -> f32 {
    match face::now() {
        Face::Material if large => 32.0,
        Face::Material => 22.0,
        Face::Summit if large => 6.0,
        Face::Summit => 4.0,
        Face::Piano if large => 9.0,
        Face::Piano => 6.0,
        Face::Departures if large => 11.0,
        Face::Departures => 7.0,
        Face::Pool if large => 16.0,
        Face::Pool => 12.0,
        Face::Gallery => 2.0,
        Face::Mercury if large => 30.0,
        Face::Mercury => 20.0,
        Face::Glass if large => 34.0,
        Face::Glass => 22.0,
        Face::Deco if large => l.slab(),
        Face::Deco => face::steps(9.0),
        _ => l.radius(),
    }
}
fn ground(l: &Look) -> Color {
    match face::now() {
        Face::Material => mix(l.p.paper_lift, l.accent, 0.08),
        Face::Desktop => super::faces::desktop::grey(l),
        Face::Minimal | Face::Magazine => l.p.paper,
        _ => l.p.paper_lift,
    }
}

fn frame_style(l: &Look, large: bool) -> container::Style {
    let edge = |color, width| Border { color, width, radius: corner(l, large).into() };
    let none = Shadow::default();
    let (border, shadow) = match face::now() {
        Face::Lithic => (edge(l.line_strong(), 1.0), none),
        Face::Minimal => (edge(l.p.ink, 1.0), none),
        Face::Material => (edge(Color::TRANSPARENT, 0.0), soft(0.34, 6.0, 22.0)),
        Face::Glass => (edge(alpha(l.p.ink, 0.3), 1.0), soft(0.36, 14.0, 44.0)),
        Face::Magazine => (edge(l.p.ink, 1.0), soft(0.2, 8.0, 26.0)),
        Face::Arcade => (edge(l.p.ink, 4.0), hard(alpha(Color::BLACK, 0.6), 6.0)),
        Face::Comic => (edge(outline(l), 3.0), hard(outline(l), 6.0)),
        Face::Ink => (edge(alpha(l.p.ink, 0.35), 1.0), soft(0.24, 6.0, 24.0)),
        Face::Metro => (edge(l.p.ink, 3.0), soft(0.26, 8.0, 26.0)),
        Face::Cosmos => (edge(alpha(l.accent, 0.75), 1.0), soft(0.34, 10.0, 34.0)),
        Face::Scrapbook => (edge(alpha(l.p.ink, 0.12), 1.0), soft(0.3, 9.0, 24.0)),
        Face::Deco => (edge(l.accent, 1.6), soft(0.36, 10.0, 34.0)),
        Face::Cinema => {
            let dark = if l.paper_dark() { 0.55 } else { 0.24 };
            (edge(alpha(l.p.ink, 0.2), 1.0), soft(dark, 14.0, 40.0))
        }
        // A sheet of a map.
        Face::Summit => {
            let g = super::faces::summit::alp(l);
            let (dark, line) = if g.night { (0.66, 0.2) } else { (0.24, 0.16) };
            (edge(alpha(l.p.ink, line), 1.0), soft(dark, 16.0, 44.0))
        }
        // Lacquer with a thin edge of brass.
        Face::Piano => {
            let g = super::faces::piano::grand(l);
            let (dark, line) = if g.night { (0.7, 0.5) } else { (0.3, 0.7) };
            (edge(alpha(g.brass, line), if large { 1.5 } else { 1.0 }), soft(dark, 16.0, 44.0))
        }
        // The dark edge of a sign.
        Face::Departures => {
            let g = super::faces::departures::port(l);
            let dark = if g.night { 0.6 } else { 0.32 };
            (
                edge(if g.night { g.gap } else { g.frame }, if large { 5.0 } else { 3.0 }),
                soft(dark, 14.0, 36.0),
            )
        }
        // White stone, as along the water.
        Face::Pool => {
            let g = super::faces::pool::basin(l);
            let dark = if g.night { 0.56 } else { 0.28 };
            (edge(g.edge, if large { 5.0 } else { 3.0 }), soft(dark, 16.0, 40.0))
        }
        Face::Gallery => {
            let dark = if l.paper_dark() { 0.66 } else { 0.34 };
            (
                edge(super::faces::gallery::hall(l).frame, if large { 7.0 } else { 4.0 }),
                soft(dark, 18.0, 40.0),
            )
        }
        Face::Mercury => {
            let (dark, line) = if l.paper_dark() { (0.6, 0.12) } else { (0.26, 0.0) };
            (edge(alpha(l.p.ink, line), 1.0), soft(dark, 16.0, 48.0))
        }
        Face::Dither => {
            let dark = if l.paper_dark() { 0.6 } else { 0.22 };
            (edge(alpha(l.p.ink, 0.22), 1.0), soft(dark, 12.0, 34.0))
        }
        Face::Blueprint => {
            let dark = if l.paper_dark() { 0.42 } else { 0.2 };
            (edge(alpha(l.p.ink, 0.9), 1.5), soft(dark, 10.0, 28.0))
        }
        Face::Cards => {
            let dark = if l.paper_dark() { 0.5 } else { 0.24 };
            (edge(alpha(l.p.ink, 0.12), 1.0), soft(dark, 12.0, 34.0))
        }
        Face::Prix => {
            let dark = if l.paper_dark() { 0.5 } else { 0.24 };
            (
                edge(alpha(l.p.ink, if l.paper_dark() { 0.14 } else { 0.1 }), 1.0),
                soft(dark, 10.0, 32.0),
            )
        }
        Face::Chrono => {
            let [dark, bright] = super::faces::chrono::steel(l);
            let rim = if l.paper_dark() { dark } else { mix(dark, bright, 0.45) };
            (edge(rim, 1.5), soft(if l.paper_dark() { 0.46 } else { 0.22 }, 12.0, 36.0))
        }
        Face::Desktop => (edge(l.p.ink, 2.0), none),
    };
    container::Style { background: Some(ground(l).into()), border, shadow, ..Default::default() }
}
/// Comics are drawn with black lines, also at night.
fn outline(l: &Look) -> Color {
    if l.paper_dark() {
        Color::BLACK
    } else {
        l.p.ink
    }
}

/// How far a message travels when it comes and goes.
pub fn toast_way() -> f32 {
    match face::now() {
        Face::Material | Face::Glass | Face::Comic => 130.0,
        _ => 70.0,
    }
}

/// Something floating with its frame around it.
pub fn frame<'a>(
    l: &Look,
    large: bool,
    content: impl Into<El<'a>>,
) -> container::Container<'a, Message> {
    let style = frame_style(l, large);
    let content = content.into();
    let content: El = match face::now() {
        // A thick rule above, like the head of a column.
        Face::Magazine => {
            column![container(space()).width(Fill).height(5).style(bg(l.accent)), content].into()
        }
        Face::Arcade => container(content).padding(4).into(),
        Face::Comic | Face::Metro => container(content).padding(3).into(),
        Face::Desktop => container(content).padding(4).into(),
        // Cut out of a film: the holes run along above and below.
        Face::Cinema => {
            let edge = || super::faces::cinema::holes(l, 9.0);
            column![edge(), content, edge()].into()
        }
        // The upper edge runs out into dots.
        Face::Dither => super::faces::dither::based(l, content),
        // The second line inside the edge of a sheet.
        Face::Blueprint => super::faces::blueprint::margin(l, content, 5.0),
        // The frame of a card, with its suit in two corners.
        Face::Cards => super::faces::cards::corners(l, 1, content, 6.0),
        // The colour of the team along the top, and the flag at its end.
        Face::Prix => column![super::faces::prix::band(l, 6.0), content].into(),
        // The minutes run along the upper edge.
        Face::Chrono => column![super::faces::chrono::minutes(l, 10.0), content].into(),
        // A second thin line inside the first, like a plate in an atlas.
        Face::Cosmos => {
            let line = plate(Color::TRANSPARENT, alpha(l.accent, 0.32), 0.0);
            container(container(content).padding(1).style(line)).padding(5).into()
        }
        // The double line of gold.
        Face::Deco => {
            let line = plate(Color::TRANSPARENT, alpha(l.accent, 0.5), corner(l, large));
            container(container(content).padding(1).style(line)).padding(5).into()
        }
        // Nothing stands below the tape.
        Face::Scrapbook => {
            let all = container(content).padding(pad(extra(), 0.0, 0.0, 0.0));
            super::faces::scrapbook::taped(l, all)
        }
        _ => content,
    };
    container(content).style(move |_| style)
}

/// Lets it open the way the interface does.
pub fn opening<'a>(
    l: &Look,
    large: bool,
    content: impl Into<El<'a>>,
) -> crate::widgets::pop::Pop<'a, Message> {
    let edge = match face::now() {
        Face::Magazine => l.accent,
        Face::Ink => mix(l.p.ink, l.p.paper, 0.25),
        Face::Arcade => face::chord(&l.t, l.accent)[2],
        Face::Metro
        | Face::Cosmos
        | Face::Deco
        | Face::Cinema
        | Face::Chrono
        | Face::Cards
        | Face::Blueprint
        | Face::Dither
        | Face::Mercury
        | Face::Pool
        | Face::Departures
        | Face::Piano
        | Face::Summit
        | Face::Prix => l.accent,
        // The wires it is let down on.
        Face::Gallery => l.p.ink,
        _ => l.p.ink,
    };
    pop(content).as_worn(edge, large).veil(ground(l), corner(l, large))
}

/// The name of a dialog.
pub fn title<'a>(l: &Look, words: &str) -> El<'a> {
    let set = |font, size: f32| label(words).font(font).size(size).color(l.p.ink).fill();
    let loud =
        |font, size: f32, c: Color| label(words.to_uppercase()).font(font).size(size).color(c);
    match face::now() {
        Face::Lithic => set(crate::theme::display(), 25.0).into(),
        Face::Minimal => set(crate::theme::ui(), 22.0).into(),
        Face::Material => set(crate::theme::display(), 25.0).into(),
        Face::Glass => set(face::ROUND_BOLD, 23.0).into(),
        Face::Magazine => set(face::DIDONE_IT, 33.0).into(),
        Face::Arcade => {
            let gold = face::chord(&l.t, l.accent)[2];
            container(loud(face::PRESS, 17.0, gold).fill()).padding([4, 0]).into()
        }
        Face::Comic => {
            let c = face::chord(&l.t, l.accent)[2];
            let edge = Border { color: Color::BLACK, width: 3.0, radius: 0.0.into() };
            let style = container::Style {
                background: Some(c.into()),
                border: edge,
                shadow: hard(Color::BLACK, 4.0),
                ..Default::default()
            };
            let words = loud(face::BANG, 25.0, face::on(c));
            let tag = container(words).padding([4, 14]).style(move |_| style);
            container(tag).width(Fill).into()
        }
        Face::Ink => {
            let seal = container(space()).width(14).height(14).style(plate_bare(l.accent, 3.0));
            row![seal, set(crate::theme::display(), 26.0)].spacing(12).align_y(Center).into()
        }
        Face::Cosmos => {
            let star = super::faces::cosmos::star(11.0, l.accent);
            row![star, set(face::STARS, 30.0)].spacing(9).align_y(Center).into()
        }
        Face::Scrapbook => set(face::PEN, 48.0).line_height(0.94).into(),
        Face::Deco => {
            let gem = super::faces::deco::gem(11.0, l.accent);
            row![gem, set(face::MARQUEE, 28.0)].spacing(11).align_y(Center).into()
        }
        Face::Desktop => bar(l, words, None),
        Face::Cinema => loud(face::TITLE, 36.0, l.p.ink).fill().into(),
        Face::Summit => set(face::PEAK, 21.0).into(),
        Face::Piano => set(face::GRAND, 27.0).into(),
        Face::Departures => set(face::FLAP, 31.0).into(),
        Face::Pool => set(face::SWIM, 28.0).into(),
        Face::Gallery => set(face::WALL, 31.0).into(),
        Face::Mercury => {
            let drop = super::faces::mercury::drop(l, 2, 30.0);
            row![drop, set(face::CHROME_LIGHT, 24.0)].spacing(12).align_y(Center).into()
        }
        Face::Dither => {
            let ball = super::faces::dither::ball(24.0, l.accent);
            row![ball, set(face::GRAIN, 34.0)].spacing(12).align_y(Center).into()
        }
        Face::Blueprint => {
            let mark = super::faces::blueprint::centre(24.0, l.accent);
            row![mark, set(face::PLAN_BOLD, 27.0)].spacing(12).align_y(Center).into()
        }
        Face::Cards => {
            let suit = super::faces::cards::pip(1, 19.0, l.accent);
            row![suit, set(face::CARD, 29.0)].spacing(11).align_y(Center).into()
        }
        Face::Prix => set(face::RACE_LOUD, 34.0).into(),
        Face::Chrono => set(face::DIAL, 29.0).into(),
        // The round sign of a line, with the first letter.
        Face::Metro => {
            let sign = super::faces::line_sign(
                &words[..words.chars().next().map_or(0, char::len_utf8)],
                l.accent,
                34.0,
            );
            row![sign, set(face::SIGNS_BOLD, 26.0)].spacing(13).align_y(Center).into()
        }
    }
}
/// The bar of a window, with what stands at its right end.
fn bar<'a>(l: &Look, words: &str, keys: Option<El<'a>>) -> El<'a> {
    let [from, to] = super::faces::desktop::bars(l, true);
    let words = label(words).font(face::SYSTEM_BOLD).size(17.0).color(Color::WHITE).fill();
    let r = row![super::faces::desktop::drawn(l, 0, 22.0), words].push(keys);
    let r = container(r.spacing(9).align_y(Center)).padding(pad(0.0, 5.0, 0.0, 8.0));
    r.height(34)
        .align_y(Center)
        .width(Fill)
        .style(move |_| {
            let g = iced::gradient::Linear::new(iced::Radians(std::f32::consts::FRAC_PI_2));
            fill_style(g.add_stop(0.0, from).add_stop(1.0, to), Border::default())
        })
        .into()
}
/// The same with a button to close it.
pub fn head<'a>(l: &Look, words: &str, close: Message) -> El<'a> {
    head_with(l, words, None, close)
}
/// With something to do beside the way out.
pub fn head_with<'a>(l: &Look, words: &str, more: Option<El<'a>>, close: Message) -> El<'a> {
    if face::now() == Face::Desktop {
        let cross = super::faces::desktop::cross(l, close);
        return bar(
            l,
            words,
            Some(row![].push(more).push(cross).spacing(8).align_y(Center).into()),
        );
    }
    let close = ib("close").size(fs::MD).on(l, Some(close));
    let r = row![container(title(l, words)).width(Fill)].push(more).push(close);
    r.spacing(8).align_y(Center).into()
}

pub fn row_h() -> f32 {
    match face::now() {
        Face::Lithic | Face::Desktop => 34.0,
        Face::Material => 44.0,
        Face::Minimal | Face::Arcade => 36.0,
        _ => 40.0,
    }
}
pub fn menu_w() -> f32 {
    match face::now() {
        Face::Lithic => 224.0,
        Face::Material | Face::Magazine => 256.0,
        _ => 244.0,
    }
}
fn side() -> f32 {
    match face::now() {
        Face::Material | Face::Glass => 14.0,
        Face::Minimal | Face::Magazine => 14.0,
        _ => 10.0,
    }
}
/// What a menu's frame adds to the height of its rows.
pub fn menu_pad() -> f32 {
    match face::now() {
        Face::Lithic => 8.0,
        Face::Magazine => 17.0,
        Face::Arcade => 20.0,
        Face::Comic => 18.0,
        Face::Desktop => 12.0,
        Face::Metro => 22.0,
        Face::Cosmos | Face::Deco => 24.0,
        Face::Scrapbook => 26.0,
        Face::Cinema => 34.0,
        Face::Summit => 24.0,
        Face::Piano => 24.0,
        Face::Departures => 24.0,
        Face::Pool => 25.0,
        Face::Gallery => 26.0,
        Face::Mercury => 24.0,
        Face::Dither => 24.0,
        Face::Blueprint => 26.0,
        Face::Cards => 25.0,
        Face::Prix => 26.0,
        Face::Chrono => 26.0,
        _ => 16.0,
    }
}

/// The sign beside the choice that is taken.
fn mark<'a>(l: &Look) -> El<'a> {
    let on = taken(l).1;
    let dot = |w: f32, h: f32, c: Color, r: f32| -> El<'a> {
        container(space()).width(w).height(h).style(plate_bare(c, r)).into()
    };
    match face::now() {
        Face::Lithic => dot(9.0, 9.0, l.accent, -4.5),
        Face::Minimal => dot(7.0, 7.0, on, 3.5),
        Face::Material | Face::Glass => icon("check-circle", fs::LG).color(l.accent).into(),
        Face::Magazine => dot(18.0, 3.0, l.accent, 0.0),
        Face::Arcade => dot(10.0, 10.0, on, 0.0),
        Face::Comic => icon("heart-filled", fs::LG).color(l.accent).into(),
        Face::Ink => dot(11.0, 11.0, l.accent, 2.0),
        Face::Metro => icon("check", fs::LG).color(l.accent).into(),
        Face::Desktop => icon("check", fs::LG).color(on).into(),
        // The dot in the corner of a film that calls for the next reel.
        Face::Cinema => dot(9.0, 9.0, l.accent, 4.5),
        Face::Summit => super::faces::summit::pin(l, 17.0),
        Face::Piano => super::faces::piano::pin(l, 11.0),
        Face::Departures => super::faces::departures::lamp(l, 11.0),
        Face::Pool => super::faces::pool::ball(l, 13.0),
        Face::Gallery => dot(9.0, 9.0, l.accent, 4.5),
        Face::Mercury => super::faces::mercury::drop(l, 0, 20.0),
        Face::Dither => super::faces::dither::ball(14.0, l.accent),
        Face::Blueprint => super::faces::blueprint::tick(15.0, l.accent),
        Face::Cards => super::faces::cards::pip(1, 14.0, l.accent),
        Face::Prix => super::faces::prix::plate_of(4.0, on).size(12.0, 14.0).into(),
        // An hour mark.
        Face::Chrono => dot(4.0, 15.0, l.accent, 1.0),
        Face::Cosmos => super::faces::cosmos::star(8.0, on),
        Face::Scrapbook => super::faces::scrapbook::tick(18.0, l.accent),
        Face::Deco => super::faces::deco::gem(8.0, l.accent),
    }
}

/// The ground of the choice that is taken, and the ink on it.
fn taken(l: &Look) -> (Color, Color) {
    let c = l.accent;
    let k = if l.paper_dark() { 1.0 } else { 0.8 };
    let ground = match face::now() {
        Face::Material => mix(l.p.paper_lift, c, 0.26),
        Face::Glass => alpha(l.p.ink, 0.16),
        // These are filled, with the words cut out.
        Face::Minimal => return (l.p.ink, l.p.paper),
        Face::Cosmos => return (c, l.on_accent(c)),
        Face::Desktop => return (super::faces::desktop::select(l), Color::WHITE),
        Face::Comic | Face::Arcade => {
            let c = face::chord(&l.t, c)[2];
            return (c, face::on(c));
        }
        // Gone over with a highlighter.
        Face::Scrapbook => alpha(face::chord(&l.t, c)[2], 0.34),
        Face::Deco => alpha(c, 0.3 * k),
        _ => alpha(c, 0.2 * k),
    };
    (ground, l.p.ink)
}

pub fn menu_rows<'a>(l: &Look, items: &'a [MenuItem]) -> El<'a> {
    let f = face::now();
    let choices = items.iter().any(|i| i.on);
    let last = items.len();
    let rows = items.iter().enumerate().map(|(i, it)| {
        let (ground, on_it) = taken(l);
        let (ink, dim) = match (it.danger, it.on) {
            (true, _) => (l.p.alert, l.p.alert),
            (_, true) if on_it != l.p.ink => (on_it, on_it),
            (_, true) => (on_it, l.accent),
            _ => (l.p.ink, l.p.ink_dim),
        };
        let mut words = label(it.label.as_str()).size(fs::MD).color(ink).fill();
        if it.on {
            words = words.font(crate::theme::bold());
        }
        let mut r = row![].spacing(10).align_y(Center);
        if f == Face::Metro {
            r = r.push(stop(l, (i, last), it.on, it.danger));
        }
        // Minimal and Magazine speak through type alone.
        if !it.icon.is_empty() && !matches!(f, Face::Minimal | Face::Magazine) {
            r = r.push(icon(it.icon, fs::MD).color(dim));
        }
        r = r.push(words);
        if choices && it.on {
            r = r.push(mark(l));
        }
        let c = container(r).padding([0.0, side()]);
        let ground = it.on.then_some(ground);
        let b = row_btn(l, c, row_h(), ground, None, Message::MenuPick(i));
        if f == Face::Magazine && i + 1 < last {
            return stack![
                b,
                container(hline(l.line_soft()))
                    .height(Fill)
                    .align_y(iced::Bottom)
                    .padding([0.0, side()])
            ]
            .into();
        }
        b
    });
    container(column(rows)).padding(((menu_pad() - extra()) / 2.0).max(0.0)).into()
}
/// Every row of a menu is a station on one line.
fn stop<'a>(l: &Look, (i, n): (usize, usize), on: bool, danger: bool) -> El<'a> {
    let c = if danger { l.p.alert } else { l.accent };
    let half = |there: bool| {
        let c = if there { l.accent } else { Color::TRANSPARENT };
        container(space()).width(5).height(Fill).style(plate_bare(c, 0.0))
    };
    let d = if on { 15.0 } else { 13.0 };
    let edge = Border { color: if on { c } else { l.p.ink }, width: 3.0, radius: (d / 2.0).into() };
    let back = if on { c } else { ground(l) };
    let ring = container(space()).width(d).height(d).style(move |_| fill_style(back, edge));
    let line = column![half(i > 0), half(i + 1 < n)].width(5);
    container(stack![center(line), center(ring)]).width(15).height(Fill).into()
}
/// The part of it that the frame's own lines take.
pub fn extra() -> f32 {
    match face::now() {
        Face::Magazine => 5.0,
        Face::Arcade => 8.0,
        Face::Comic | Face::Metro => 6.0,
        Face::Desktop => 8.0,
        Face::Cosmos | Face::Deco => 12.0,
        Face::Cinema => 18.0,
        Face::Summit => 13.0,
        Face::Piano => 13.0,
        Face::Departures => 11.0,
        Face::Pool => 12.0,
        Face::Gallery => 14.0,
        Face::Mercury => 13.0,
        Face::Dither => 11.0,
        Face::Blueprint => 12.0,
        Face::Cards => 14.0,
        Face::Prix => 6.0,
        Face::Chrono => 10.0,
        Face::Scrapbook => 10.0,
        _ => 0.0,
    }
}

pub fn tip<'a>(l: &Look, words: String, size: f32) -> container::Container<'a, Message> {
    let f = face::now();
    let (back, ink) = match f {
        Face::Lithic | Face::Arcade | Face::Ink | Face::Cosmos | Face::Deco => {
            (l.p.paper_lift, l.p.ink)
        }
        Face::Glass => (l.p.paper_lift, l.p.ink),
        Face::Comic => (face::chord(&l.t, l.accent)[2], Color::BLACK),
        // The yellow note of old help texts.
        Face::Desktop => {
            (mix(face::chord(&l.t, l.accent)[2], Color::WHITE, 0.76), Color::from_rgb8(16, 16, 20))
        }
        // Turned around, so it stands out without a frame.
        _ => (l.p.ink, l.p.paper),
    };
    let line = match f {
        Face::Lithic => Border { color: l.line_strong(), width: 1.0, radius: l.radius().into() },
        Face::Material => Border { radius: 9.0.into(), ..Border::default() },
        Face::Metro => Border { radius: 4.0.into(), ..Border::default() },
        Face::Glass => Border { color: alpha(l.p.ink, 0.3), width: 1.0, radius: 13.0.into() },
        Face::Arcade => Border { color: l.p.ink, width: 3.0, radius: 0.0.into() },
        Face::Comic => Border { color: Color::BLACK, width: 2.0, radius: 0.0.into() },
        Face::Desktop => Border { color: Color::BLACK, width: 1.0, radius: 0.0.into() },
        Face::Cinema => Border { radius: 2.0.into(), ..Border::default() },
        Face::Summit => Border { radius: 3.0.into(), ..Border::default() },
        Face::Piano => Border { radius: 4.0.into(), ..Border::default() },
        Face::Departures => Border { radius: 4.0.into(), ..Border::default() },
        Face::Pool => Border { radius: 9.0.into(), ..Border::default() },
        Face::Gallery => Border { radius: 1.0.into(), ..Border::default() },
        Face::Mercury => Border { radius: 14.0.into(), ..Border::default() },
        Face::Dither => Border::default(),
        Face::Blueprint => Border { color: l.p.paper, width: 1.0, radius: 0.0.into() },
        Face::Cards => Border { radius: 6.0.into(), ..Border::default() },
        Face::Prix => Border { radius: 2.0.into(), ..Border::default() },
        Face::Chrono => Border { radius: 6.0.into(), ..Border::default() },
        Face::Ink => Border { color: l.accent, width: 1.0, radius: 2.0.into() },
        Face::Cosmos => Border { color: l.accent, width: 1.0, radius: 14.0.into() },
        Face::Scrapbook => Border { radius: 2.0.into(), ..Border::default() },
        Face::Deco => Border { color: l.accent, width: 1.0, radius: face::steps(4.0).into() },
        _ => Border::default(),
    };
    let shadow = if f == Face::Comic { hard(Color::BLACK, 3.0) } else { Shadow::default() };
    let style = container::Style {
        background: Some(back.into()),
        border: line,
        shadow,
        ..Default::default()
    };
    container(label(words).size(size).color(ink)).padding([5, 10]).style(move |_| style)
}

/// A button that shows what is chosen and drops down the list of choices.
pub fn choose<'a>(l: &Look, now: &str, all: Vec<(String, bool, Message)>) -> El<'a> {
    let f = face::now();
    let (t, accent, loud) = (l.t.clone(), l.accent, face::chord(&l.t, l.accent)[2]);
    let black = outline(l);
    let r = row![
        label(now).size(fs::MD).color(if f == Face::Comic && l.paper_dark() {
            Color::WHITE
        } else {
            l.p.ink
        }),
        if f == Face::Desktop {
            let (grey, ink) = (super::faces::desktop::grey(l), l.p.ink);
            let edge = Border { color: ink, width: 1.0, radius: face::RAISED.into() };
            let key = container(icon("chevron-down", fs::SM).color(ink)).center(26);
            El::from(key.style(move |_| fill_style(grey, edge)))
        } else {
            icon("chevron-down", fs::SM).color(l.ink_muted()).into()
        }
    ]
    .spacing(10)
    .align_y(Center);
    let b = button(center(r).width(iced::Shrink).height(Fill))
        .padding(if f == Face::Desktop {
            pad(0.0, 5.0, 0.0, 12.0)
        } else {
            pad(0.0, side() + 2.0, 0.0, side() + 2.0)
        })
        .height(36)
        .on_press(Message::OpenMenu(MenuFor::Pick(all)))
        .style(move |_, st| {
            let hot = matches!(st, looks::Status::Hovered | looks::Status::Pressed);
            let edge =
                |color, width: f32, radius: f32| Border { color, width, radius: radius.into() };
            let line = if hot { accent } else { t.line() };
            let (back, border, shadow) = match f {
                Face::Lithic => (t.p.paper_lift, edge(line, 1.0, t.radius()), Shadow::default()),
                Face::Minimal | Face::Magazine => (
                    if hot { t.tint5() } else { Color::TRANSPARENT },
                    edge(if hot { accent } else { t.p.ink }, 1.0, 0.0),
                    Shadow::default(),
                ),
                Face::Material => (
                    alpha(accent, if hot { 0.26 } else { 0.16 }),
                    edge(Color::TRANSPARENT, 0.0, if hot { 11.0 } else { 18.0 }),
                    Shadow::default(),
                ),
                Face::Glass => (
                    alpha(t.p.ink, if hot { 0.2 } else { 0.12 }),
                    edge(alpha(t.p.ink, 0.22), 1.0, 18.0),
                    Shadow::default(),
                ),
                Face::Arcade => {
                    (t.p.paper, edge(if hot { loud } else { t.p.ink }, 3.0, 0.0), Shadow::default())
                }
                Face::Comic => (
                    t.p.paper_lift,
                    edge(black, 3.0, 0.0),
                    hard(black, if hot { 5.0 } else { 3.0 }),
                ),
                Face::Ink => (
                    if hot { t.tint5() } else { Color::TRANSPARENT },
                    edge(if hot { accent } else { alpha(t.p.ink, 0.4) }, 1.0, 3.0),
                    Shadow::default(),
                ),
                Face::Cosmos => (
                    alpha(accent, if hot { 0.16 } else { 0.05 }),
                    edge(alpha(accent, if hot { 1.0 } else { 0.5 }), 1.0, 18.0),
                    Shadow::default(),
                ),
                // A label out of a label maker.
                Face::Scrapbook => (
                    if hot { mix(t.p.paper_lift, loud, 0.3) } else { t.p.paper_lift },
                    edge(alpha(t.p.ink, if hot { 0.8 } else { 0.4 }), 1.5, 3.0),
                    Shadow::default(),
                ),
                Face::Deco => (
                    alpha(accent, if hot { 0.2 } else { 0.07 }),
                    edge(alpha(accent, if hot { 1.0 } else { 0.7 }), 1.2, face::steps(5.0)),
                    Shadow::default(),
                ),
                Face::Desktop => (t.p.paper, edge(t.p.ink, 2.0, face::FIELD), Shadow::default()),
                Face::Cinema => (
                    if hot { mix(t.p.paper_lift, accent, 0.16) } else { t.p.paper_lift },
                    edge(if hot { accent } else { alpha(t.p.ink, 0.3) }, 1.0, 2.0),
                    Shadow::default(),
                ),
                Face::Summit => (
                    if hot { mix(t.p.paper_lift, accent, 0.1) } else { alpha(t.p.ink, 0.06) },
                    edge(if hot { accent } else { alpha(t.p.ink, 0.2) }, 1.0, 3.0),
                    Shadow::default(),
                ),
                Face::Piano => (
                    if hot { mix(t.p.paper_lift, accent, 0.1) } else { alpha(t.p.ink, 0.06) },
                    edge(if hot { accent } else { alpha(t.p.ink, 0.2) }, 1.0, 4.0),
                    Shadow::default(),
                ),
                Face::Departures => (
                    if hot { mix(t.p.paper_lift, accent, 0.12) } else { alpha(t.p.ink, 0.065) },
                    edge(if hot { accent } else { alpha(t.p.ink, 0.24) }, 1.2, 5.0),
                    Shadow::default(),
                ),
                Face::Pool => (
                    if hot { mix(t.p.paper_lift, accent, 0.12) } else { alpha(t.p.ink, 0.055) },
                    edge(if hot { accent } else { alpha(t.p.ink, 0.2) }, 1.2, 10.0),
                    Shadow::default(),
                ),
                Face::Gallery => (
                    if hot { mix(t.p.paper_lift, accent, 0.1) } else { alpha(t.p.ink, 0.06) },
                    edge(if hot { accent } else { alpha(t.p.ink, 0.3) }, 1.0, 1.0),
                    Shadow::default(),
                ),
                Face::Mercury => (
                    if hot { mix(t.p.paper_lift, accent, 0.14) } else { alpha(t.p.ink, 0.07) },
                    edge(Color::TRANSPARENT, 0.0, 18.0),
                    Shadow::default(),
                ),
                Face::Dither => (
                    if hot { mix(t.p.paper_lift, accent, 0.12) } else { t.p.paper_lift },
                    edge(if hot { accent } else { alpha(t.p.ink, 0.42) }, 1.0, 0.0),
                    Shadow::default(),
                ),
                Face::Blueprint => (
                    if hot { mix(t.p.paper_lift, accent, 0.14) } else { t.p.paper_lift },
                    edge(if hot { accent } else { alpha(t.p.ink, 0.66) }, 1.3, 0.0),
                    Shadow::default(),
                ),
                Face::Cards => (
                    if hot { mix(t.p.paper_lift, accent, 0.1) } else { t.p.paper_lift },
                    edge(if hot { accent } else { alpha(t.p.ink, 0.34) }, 1.0, 7.0),
                    Shadow::default(),
                ),
                Face::Prix => (
                    if hot { accent } else { t.p.paper_lift },
                    edge(if hot { accent } else { alpha(t.p.ink, 0.5) }, 1.5, 1.0),
                    Shadow::default(),
                ),
                Face::Chrono => (
                    if hot { mix(t.p.paper_lift, accent, 0.14) } else { t.p.paper_lift },
                    edge(if hot { accent } else { alpha(t.p.ink, 0.34) }, 1.2, 8.0),
                    Shadow::default(),
                ),
                // Drawn like a station where lines meet.
                Face::Metro => (
                    t.p.paper_lift,
                    edge(if hot { accent } else { t.p.ink }, 3.0, 18.0),
                    Shadow::default(),
                ),
            };
            looks::Style {
                background: Some(back.into()),
                text_color: t.p.ink,
                border,
                shadow,
                snap: true,
            }
        });
    b.into()
}

/// A few choices side by side. The marker slides to the one that is taken; `name` tells the markers
/// of different rows apart.
pub fn segments<'a>(l: &Look, name: &'static str, all: Vec<(String, bool, Message)>) -> El<'a> {
    let f = face::now();
    let loud = face::chord(&l.t, l.accent)[2];
    let edge = |color, width: f32, radius: f32| Border { color, width, radius: radius.into() };
    let none = Border::default();
    // The marker: its colour, its border, and whether it is only a line below.
    let (mark, line, under) = match f {
        Face::Lithic => (l.accent, edge(Color::TRANSPARENT, 0.0, -6.0), None),
        Face::Minimal => (l.accent, none, Some(2.0)),
        Face::Material => (l.accent, edge(Color::TRANSPARENT, 0.0, 16.0), None),
        Face::Glass => (alpha(l.accent, 0.92), edge(Color::TRANSPARENT, 0.0, 16.0), None),
        Face::Magazine => (l.accent, none, Some(4.0)),
        Face::Arcade => (loud, none, None),
        Face::Comic => (loud, edge(outline(l), 3.0, 0.0), None),
        Face::Ink => (l.accent, edge(Color::TRANSPARENT, 0.0, 1.5), Some(3.0)),
        Face::Metro => (l.accent, edge(Color::TRANSPARENT, 0.0, 16.0), None),
        Face::Cosmos => (alpha(l.accent, 0.16), edge(l.accent, 1.2, 16.0), None),
        Face::Scrapbook => {
            (super::faces::scrapbook::marker(l), edge(Color::TRANSPARENT, 0.0, 2.0), None)
        }
        Face::Deco => (l.accent, edge(Color::TRANSPARENT, 0.0, face::steps(4.0)), None),
        Face::Cinema => (l.accent, edge(Color::TRANSPARENT, 0.0, 2.0), None),
        Face::Summit => (filled(l).0, edge(Color::TRANSPARENT, 0.0, 3.0), None),
        Face::Piano => (filled(l).0, edge(Color::TRANSPARENT, 0.0, 5.0), None),
        Face::Departures => (filled(l).0, edge(Color::TRANSPARENT, 0.0, 5.0), None),
        Face::Pool => (l.accent, edge(Color::TRANSPARENT, 0.0, 10.0), None),
        Face::Gallery => (l.accent, edge(Color::TRANSPARENT, 0.0, 1.0), None),
        Face::Mercury => (l.accent, edge(Color::TRANSPARENT, 0.0, 16.0), None),
        Face::Dither => (l.accent, none, Some(3.0)),
        Face::Blueprint => (l.p.ink, none, None),
        Face::Cards => (super::faces::cards::paper(l), edge(Color::TRANSPARENT, 0.0, 5.0), None),
        Face::Prix => (l.accent, edge(Color::TRANSPARENT, 0.0, 1.0), None),
        Face::Chrono => (l.accent, edge(Color::TRANSPARENT, 0.0, 7.0), None),
        Face::Desktop => {
            let c = mix(super::faces::desktop::grey(l), Color::WHITE, 0.12);
            (c, edge(l.p.ink, 1.0, face::RAISED), None)
        }
    };
    let on_mark = match f {
        _ if under.is_some() => l.p.ink,
        Face::Arcade | Face::Comic => face::on(loud),
        Face::Scrapbook | Face::Desktop => l.p.ink,
        Face::Cosmos => l.accent,
        Face::Cards => super::faces::cards::black(l),
        Face::Blueprint => l.p.paper,
        _ => filled(l).1,
    };
    let dim = l.ink_muted();
    let ink = l.p.ink;
    let cells = all.into_iter().map(|(words, on, msg)| -> El<'a> {
        let mut text = label(words).size(fs::MD);
        if on && under.is_some() {
            text = text.font(crate::theme::bold());
        }
        let b = button(center(text).width(iced::Shrink).height(Fill))
            .padding([0, 14])
            .height(32)
            .on_press(msg)
            .grounded()
            .style(move |_, st| looks::Style {
                background: None,
                text_color: match (on, st) {
                    (true, _) => on_mark,
                    (_, looks::Status::Hovered | looks::Status::Pressed) => ink,
                    _ => dim,
                },
                border: Border::default(),
                shadow: Shadow::default(),
                snap: true,
            });
        if !on {
            return b.into();
        }
        let m = pill(name, mark, line);
        let m: El = match under {
            Some(h) => container(m.height(h)).height(Fill).align_y(iced::Bottom).into(),
            None => m.into(),
        };
        stack![b].push_under(m).into()
    });
    let r = container(row(cells).spacing(if under.is_some() { 4 } else { 0 }));
    match f {
        Face::Lithic => r.padding(2).style(plate(l.p.paper_lift, l.line(), l.radius())),
        Face::Material => r.padding(2).style(plate_bare(alpha(l.accent, 0.14), 18.0)),
        Face::Glass => r.padding(2).style(plate(alpha(l.p.ink, 0.1), alpha(l.p.ink, 0.2), 18.0)),
        Face::Cosmos => r.padding(2).style(plate(Color::TRANSPARENT, alpha(l.accent, 0.34), 18.0)),
        Face::Cinema => r.padding(3).style(plate(l.p.paper, alpha(l.p.ink, 0.24), 3.0)),
        Face::Blueprint => r.padding(3).style(plate(l.p.paper, alpha(l.p.ink, 0.62), 0.0)),
        Face::Cards => r.padding(3).style(plate(alpha(l.p.paper, 0.6), alpha(l.p.ink, 0.28), 8.0)),
        Face::Prix => r.padding(3).style(plate(l.p.paper, alpha(l.p.ink, 0.28), 2.0)),
        Face::Chrono => r.padding(3).style(plate(l.p.paper, alpha(l.p.ink, 0.3), 10.0)),
        Face::Deco => {
            r.padding(3).style(plate(Color::TRANSPARENT, alpha(l.accent, 0.6), face::steps(5.0)))
        }
        Face::Desktop => r.padding(2).style({
            let (well, ink) = (mix(super::faces::desktop::grey(l), l.p.ink, 0.14), l.p.ink);
            let edge = Border { color: ink, width: 1.0, radius: face::SUNK.into() };
            move |_| fill_style(well, edge)
        }),
        Face::Arcade => r.padding(3).style(|_| Default::default()).style({
            let (paper, ink) = (l.p.paper, l.p.ink);
            move |_| fill_style(paper, Border { color: ink, width: 3.0, radius: 0.0.into() })
        }),
        Face::Metro => r.padding(3).style({
            let (paper, ink) = (l.p.paper_lift, l.p.ink);
            move |_| fill_style(paper, Border { color: ink, width: 3.0, radius: 19.0.into() })
        }),
        Face::Comic => r.style({
            let (paper, black) = (l.p.paper_lift, outline(l));
            move |_| container::Style {
                shadow: hard(black, 3.0),
                ..fill_style(paper, Border { color: black, width: 3.0, radius: 0.0.into() })
            }
        }),
        _ => r,
    }
    .into()
}
