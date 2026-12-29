//! The other interfaces. Each has its own home, playlist, search and lyrics pages, player bar
//! and mini player. All other pages are shared and only change fonts, shapes and colours. The parts
//! they have in common are here.

mod arcade;
pub use arcade::{sky, wood};
pub mod blueprint;
pub mod cards;
pub mod chrono;
pub mod cinema;
pub mod comic;
pub mod cosmos;
pub mod deco;
pub mod departures;
pub mod desktop;
pub mod dither;
pub mod gallery;
mod glass;
mod ink;
mod magazine;
mod material;
pub mod mercury;
mod metro;
mod minimal;
pub mod piano;
pub mod pool;
pub mod prix;
pub mod scrapbook;
pub mod side;
pub mod small;
pub mod summit;

pub(crate) use super::film;
pub(crate) use super::kit::*;
pub(crate) use crate::app::{text, App, MenuFor, Message, Page};
pub(crate) use crate::face::{self, Face};
pub(crate) use crate::playback::{fmt_time, Track};
pub(crate) use crate::theme::{self, alpha, fs, mix};
pub(crate) use crate::widgets::cover as spot;
pub(crate) use crate::widgets::flourish;
use crate::widgets::further::About;
pub(crate) use crate::widgets::pill::{pill as mark_of, Pill};
pub(crate) use crate::widgets::scene::{scene, Kind as Pic, Scene};
pub(crate) use crate::widgets::seek::{Rail, Seek};
pub(crate) use crate::widgets::{arrive, button, icon, label, reveal, shout::shout};
pub(crate) use iced::widget::{
    button as looks, column, container, image, mouse_area, row, space, stack, text as para,
};
pub(crate) use iced::{Center, Color, Fill, Font, Length};
pub(crate) use serde_json::{json, Value};

pub(crate) use super::mini::Mini;
pub(crate) use super::verse::Sing;
pub(crate) use super::verse::Voice;
use super::verse::{Sung, Verse};
use crate::widgets::label::Label;
use crate::widgets::wave;
pub(crate) use iced::Size;

pub fn top() -> f32 {
    match face::now() {
        Face::Lithic => theme::size::TITLE_BAR_H,
        Face::Minimal => 92.0,
        Face::Material | Face::Desktop => 0.0,
        Face::Glass => 96.0,
        Face::Magazine => 74.0,
        Face::Arcade => 76.0,
        Face::Comic => 84.0,
        Face::Ink => 92.0,
        Face::Metro => 85.0,
        Face::Cosmos => 96.0,
        Face::Scrapbook => 92.0,
        Face::Deco => 100.0,
        Face::Cinema => 84.0,
        Face::Mercury => 92.0,
        Face::Gallery => 96.0,
        Face::Pool => 92.0,
        Face::Summit => 92.0,
        Face::Piano => 94.0,
        Face::Departures => 84.0,
        Face::Dither => 90.0,
        // So that the squares of a page lie on those behind it.
        Face::Blueprint => 100.0,
        Face::Cards => 88.0,
        Face::Prix => 82.0,
        Face::Chrono => 88.0,
    }
}
pub fn foot() -> f32 {
    match face::now() {
        Face::Lithic => theme::size::PLAYER_BAR_H,
        Face::Material | Face::Glass => 0.0,
        Face::Minimal => 88.0,
        Face::Magazine => 92.0,
        Face::Arcade => 112.0,
        Face::Comic => 104.0,
        Face::Ink => 110.0,
        Face::Metro | Face::Cosmos => 112.0,
        Face::Scrapbook => 106.0,
        Face::Deco => 112.0,
        Face::Desktop => 62.0,
        Face::Cinema => 104.0,
        Face::Mercury => 118.0,
        Face::Gallery => 128.0,
        Face::Pool => 136.0,
        Face::Summit => summit::BAR,
        Face::Piano => 156.0,
        Face::Departures => 146.0,
        Face::Dither => 100.0,
        Face::Blueprint => 90.0,
        Face::Cards => 132.0,
        Face::Prix => 104.0,
        Face::Chrono => 108.0,
    }
}
/// What stands beside the pages of a window `w` wide.
pub fn rail(w: f32) -> f32 {
    match face::now() {
        Face::Material => 112.0,
        Face::Desktop if w < 560.0 => 60.0,
        Face::Desktop if w < 900.0 => 92.0,
        Face::Desktop => 116.0,
        _ => 0.0,
    }
}
/// Page margin for a page `w` wide. It is smaller in small windows.
pub fn side(w: f32) -> f32 {
    let at_1600 = match face::now() {
        Face::Lithic => 40.0,
        Face::Minimal => 96.0,
        Face::Material => 32.0,
        Face::Desktop => 24.0,
        Face::Glass => 70.0,
        Face::Magazine | Face::Comic => 44.0,
        Face::Arcade => 56.0,
        Face::Ink
        | Face::Metro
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
        | Face::Summit => 80.0,
    };
    (at_1600 * (w / 1600.0).powf(1.4)).clamp(18.0, at_1600)
}
fn under(app: &App) -> f32 {
    match face::now() {
        Face::Material | Face::Glass if app.pb.now.is_some() => 150.0,
        _ => 64.0,
    }
}
fn nav_on_page(app: &App) -> bool {
    let staged = app.stage && app.pb.now.is_some();
    let page = app.page();
    match face::now() {
        Face::Arcade => staged || matches!(page, Page::Home | Page::Playlist | Page::Album),
        Face::Ink => staged || page == Page::Home,
        Face::Comic => staged && app.poster,
        Face::Pool => match page {
            _ if staged => true,
            Page::Home => true,
            Page::Search => app.search.expanded.is_empty() && !super::library::gated(app),
            Page::Playlist | Page::Album => super::media::loaded(app, "songs").is_ok(),
            _ => false,
        },
        Face::Summit => staged && app.poster || !staged && page == Page::Home,
        Face::Gallery => staged || page == Page::Home,
        Face::Mercury => staged && app.poster || !staged && page == Page::Home,
        Face::Dither => staged && app.poster || !staged && page == Page::Home,
        _ => false,
    }
}

pub fn mini_size() -> Size {
    match face::now() {
        Face::Lithic => super::mini::DEFAULT,
        _ => Size::new(380.0, 520.0),
    }
}

/// What stands behind a full page of the interface that has nothing else to show.
pub fn backdrop(app: &App) -> El<'_> {
    let (w, h) = (app.size.width, app.size.height);
    match face::now() {
        Face::Glass => glass::light(app).into(),
        Face::Arcade => arcade::land(app, 0, 4.0, (h * 0.03, h * 0.022, 0.84, 0.0)).into(),
        Face::Comic => {
            // Fainter than on its own pages, because text stands right on it.
            let (paper, accent) = (app.look.p.paper, app.look.accent);
            let inks = [mix(paper, accent, 0.07), mix(paper, accent, 0.2), alpha(accent, 0.12)];
            scene(Pic::Rays, &[0.5, 0.46, 15f32.to_radians(), 1.0, 14.0, 0.32], &inks).into()
        }
        Face::Ink => {
            let r = ink::Range {
                layers: 4.0,
                seed: 5.1,
                mist: 0.7,
                fade: 1.0,
                sun: [w * 0.86, h * 0.17, 46.0],
                over: w,
            };
            ink::hills(app, r).into()
        }
        Face::Cosmos => cosmos::sky(app, false),
        Face::Scrapbook => scrapbook::page(app),
        Face::Deco => deco::house(app, app.size, false).into(),
        Face::Desktop => desktop::empty(app),
        Face::Cinema => cinema::hall(app),
        Face::Cards => cards::cloth(app),
        Face::Blueprint => blueprint::paper(&app.look, app.look.p.paper),
        Face::Summit if app.stage || app.theatre || app.focus => summit::stage(app),
        Face::Summit => summit::ground(app),
        Face::Piano if app.stage || app.theatre || app.focus => piano::stage(app),
        Face::Piano => piano::ground(app),
        Face::Departures if app.stage || app.theatre || app.focus => departures::apron(app),
        Face::Departures => departures::hall(app),
        Face::Pool if app.stage || app.theatre || app.focus => pool::ground(app),
        Face::Pool => pool::beside_it(app),
        Face::Gallery => gallery::wall(app),
        Face::Chrono => chrono::desk(app, true),
        _ => space().into(),
    }
}

pub fn preview<'a>(f: Face, p: &theme::Palette, tall: f32) -> El<'a> {
    use crate::theme::hex;
    let a = p.sun;
    let middle = |s: Scene, w: f32, h: f32| -> El<'a> { iced::widget::center(s.size(w, h)).into() };
    match f {
        Face::Lithic => {
            let art = iced::widget::center(icon("statue", tall * 0.75).color(p.ink));
            stack![
                art,
                container(space()).width(Fill).height(Fill).style(plate(
                    Color::TRANSPARENT,
                    alpha(p.ink, 0.25),
                    -12.0
                ))
            ]
            .into()
        }
        Face::Minimal => {
            let block = container(space()).width(40).height(40).style(bg(p.ink));
            let line = container(space()).width(Fill).height(2).style(bg(p.ink));
            container(
                column![row![space::horizontal(), block], space::vertical(), line].height(Fill),
            )
            .padding(16)
            .into()
        }
        Face::Material => {
            let [one, _, two, _] = ["#ecdcff", "#270058", "#ffd8e6", "#3b0720"].map(hex);
            let big = container(scene(Pic::Cookie, &[12.0, 0.03], &[a]).size(72.0, 72.0));
            let left = container(big).center(Fill).style(plate_bare(one, 22.0));
            let right = container(space()).width(56).height(Fill).style(plate_bare(two, 22.0));
            container(row![left, right].spacing(8)).padding(8).into()
        }
        Face::Glass => {
            let c = ["#51306b", "#ff3d81", "#7b3cff", "#ff9a3d", "#2f5bff", "#e23b9c", "#7b3cff"];
            let back = scene(Pic::Light, &[1.3], &c.map(hex));
            let pane = scene(Pic::Pane, &[0.4, 0.14, 0.24], &[Color::WHITE, Color::TRANSPARENT]);
            stack![back, container(pane.round(18.0)).padding([26, 34])].into()
        }
        Face::Magazine => {
            let rule = |h: f32, c: Color| container(space()).width(Fill).height(h).style(bg(c));
            let stems = scene(Pic::Bars, &[22.0, 0.3, 0.9], &[p.ink, p.ink]).size(Fill, 52.0);
            let c = column![rule(3.0, p.ink), stems, rule(1.0, p.ink), rule(5.0, a)];
            container(c.spacing(9)).padding(14).into()
        }
        Face::Arcade => {
            let c = [
                "#120b3a", "#23135c", "#43207c", "#7c2c8c", "#cf4a86", "#ff8a6b", "#4a2a86",
                "#2b1a5e",
            ];
            scene(Pic::Land, &[6.0, 8.0, 0.68, 14.0, 2.0, 1.0, 0.0, 0.0], &c.map(hex)).into()
        }
        Face::Comic => {
            let blue = hex("#17aef5");
            let dots = alpha(hex("#0a6fae"), 0.33);
            let rays = [0.5, 0.5, 15f32.to_radians(), 1.0, 10.0, 0.32];
            let back = scene(Pic::Rays, &rays, &[blue, hex("#58c6fb"), dots]);
            let star = scene(Pic::Burst, &[14.0, 0.66, 4.0], &[a, p.ink]);
            stack![back, middle(star, 116.0, 92.0)].into()
        }
        Face::Ink => {
            let r = [4.0, 3.4, 0.0, 0.0, 160.0, 34.0, 17.0, 420.0];
            scene(Pic::Hills, &r, &[p.ink, p.paper, a]).into()
        }
        Face::Metro => {
            let c = ["#e1251b", "#0a59c4", "#f7b500"].map(hex);
            scene(Pic::Mark, &[f as u8 as f32], &[p.paper, p.ink, c[0], c[1], c[2]]).into()
        }
        Face::Cosmos => scene(Pic::Mark, &[f as u8 as f32], &[a, p.ink, p.paper]).into(),
        Face::Scrapbook => {
            let [tape, blue, pic, sun] = ["#f6cf4a", "#2747c8", "#4b8fd0", "#ffd98a"].map(hex);
            let white =
                if theme::luma(p.paper) < 0.3 { mix(p.ink, p.paper, 0.07) } else { p.paper_lift };
            scene(Pic::Mark, &[f as u8 as f32], &[p.ink, white, tape, blue, pic, sun]).into()
        }
        Face::Deco => {
            let green =
                mix(p.paper, hex("#2f9a7c"), if theme::luma(p.paper) < 0.3 { 0.34 } else { 0.2 });
            scene(Pic::Mark, &[f as u8 as f32], &[a, a, green, p.paper]).into()
        }
        Face::Summit => {
            let g = face::alp(p.paper, p.ink, a);
            let inks = [g.sky, g.low, g.lit, g.shade, g.red, p.paper, p.ink, g.warm];
            scene(Pic::Mark, &[f as u8 as f32], &inks).into()
        }
        Face::Piano => {
            let g = face::grand(p.paper, p.ink, a);
            let inks = [p.paper, g.gloss, g.wood, g.brass, g.felt, g.ivory, g.ebony, p.ink];
            scene(Pic::Mark, &[f as u8 as f32], &inks).into()
        }
        Face::Departures => {
            let g = face::airport(p.paper, p.ink, a);
            let inks = [p.paper, g.sign, g.board, g.letter, g.asphalt, g.line, g.plane, g.on_sign];
            scene(Pic::Mark, &[f as u8 as f32], &inks).into()
        }
        Face::Pool => {
            let g = face::basin(p.paper, p.ink, a);
            let inks = [g.water, g.light, g.edge, p.paper, g.red, g.white, g.skin, g.line];
            scene(Pic::Mark, &[f as u8 as f32], &inks).into()
        }
        Face::Gallery => {
            let g = face::hall(p.paper, p.ink, a);
            let inks = [p.paper, p.ink, a, g.floor, g.board, g.frame, g.mat, g.light];
            scene(Pic::Mark, &[f as u8 as f32], &inks).into()
        }
        Face::Mercury => {
            let [dark, bright] = face::metal(a);
            scene(Pic::Mark, &[f as u8 as f32], &[p.paper, dark, bright]).into()
        }
        Face::Dither => scene(Pic::Mark, &[f as u8 as f32], &[p.paper, p.ink, a]).into(),
        Face::Blueprint => scene(Pic::Mark, &[f as u8 as f32], &[p.paper, p.ink, a]).into(),
        Face::Cards => {
            let dark = theme::luma(p.paper) < 0.3;
            let paper = if dark { mix(p.ink, Color::WHITE, 0.32) } else { Color::WHITE };
            let black = mix(if dark { p.paper } else { p.ink }, Color::BLACK, 0.5);
            let (red, back) = (cards::rich(a, 5.2), cards::rich(a, 7.4));
            let lines = alpha(paper, 0.8);
            scene(Pic::Mark, &[f as u8 as f32], &[paper, black, red, back, lines]).into()
        }
        Face::Prix => {
            let dark = theme::luma(p.paper) < 0.3;
            let road = if dark { mix(p.paper_lift, p.ink, 0.2) } else { mix(p.ink, p.paper, 0.1) };
            let inks = [road, a, if dark { p.ink } else { Color::WHITE }, hex("#d6202f"), p.paper];
            scene(Pic::Mark, &[f as u8 as f32], &inks).into()
        }
        Face::Chrono => {
            let dark = theme::luma(p.paper) < 0.3;
            let face = if dark { mix(p.ink, Color::WHITE, 0.3) } else { Color::WHITE };
            let blue = theme::deep(if dark { hex("#6f9be0") } else { a }, 6.4);
            let ring = mix(if dark { p.paper } else { p.ink }, Color::BLACK, 0.3);
            let inks = [
                hex("#6c737b"),
                hex("#f2f5f8"),
                face,
                ring,
                if dark { a } else { hex("#8fb0e0") },
                blue,
            ];
            scene(Pic::Mark, &[f as u8 as f32], &inks).into()
        }
        Face::Cinema => {
            let dark = theme::luma(p.paper) < 0.3;
            let bars = if dark { mix(p.paper, Color::BLACK, 0.35) } else { p.ink };
            let inks =
                [bars, a, hex("#1f6e6d"), hex("#ffd9a0"), if dark { p.ink } else { p.paper }];
            scene(Pic::Mark, &[f as u8 as f32], &inks).into()
        }
        Face::Desktop => {
            let dark = theme::luma(p.paper) < 0.3;
            let (wall, grey) = if dark { ("#123f40", "#3a3d42") } else { ("#1f7a78", "#c6c6c2") };
            let light = if dark { "#777b82" } else { "#ffffff" };
            let inks = [wall, grey, light].map(hex);
            let bar = theme::deep(a, 6.5);
            let field = if dark { p.paper } else { Color::WHITE };
            let inks = [inks[0], inks[1], field, bar, hex("#16181c"), inks[2]];
            scene(Pic::Mark, &[f as u8 as f32], &inks).into()
        }
    }
}

pub fn view(app: &App) -> El<'_> {
    let l = &app.look;
    let f = face::now();
    let staged = app.stage && app.pb.now.is_some();
    let poster = staged && app.poster;
    let page: El = if poster {
        match f {
            Face::Comic => comic::player(app),
            Face::Metro => metro::player(app),
            Face::Cosmos => cosmos::player(app),
            Face::Scrapbook => scrapbook::player(app),
            Face::Deco => deco::player(app),
            Face::Desktop => desktop::player(app),
            Face::Cinema => cinema::player(app),
            Face::Summit => summit::player(app),
            Face::Piano => piano::player(app),
            Face::Departures => departures::player(app),
            Face::Pool => pool::player(app),
            Face::Gallery => gallery::player(app),
            Face::Mercury => mercury::player(app),
            Face::Dither => dither::player(app),
            Face::Blueprint => blueprint::player(app),
            Face::Cards => cards::player(app),
            Face::Prix => prix::player(app),
            Face::Chrono => chrono::player(app),
            _ => ink::player(app),
        }
    } else if staged {
        match f {
            Face::Minimal => minimal::lyrics(app),
            Face::Material => material::lyrics(app),
            Face::Glass => glass::lyrics(app),
            Face::Magazine => magazine::lyrics(app),
            Face::Arcade => arcade::lyrics(app),
            Face::Comic => comic::lyrics(app),
            Face::Metro => metro::lyrics(app),
            Face::Cosmos => cosmos::lyrics(app),
            Face::Scrapbook => scrapbook::lyrics(app),
            Face::Deco => deco::lyrics(app),
            Face::Desktop => desktop::lyrics(app),
            Face::Cinema => cinema::lyrics(app),
            Face::Summit => summit::lyrics(app),
            Face::Piano => piano::lyrics(app),
            Face::Departures => departures::lyrics(app),
            Face::Pool => pool::lyrics(app),
            Face::Gallery => gallery::lyrics(app),
            Face::Mercury => mercury::lyrics(app),
            Face::Dither => dither::lyrics(app),
            Face::Blueprint => blueprint::lyrics(app),
            Face::Cards => cards::lyrics(app),
            Face::Prix => prix::lyrics(app),
            Face::Chrono => chrono::lyrics(app),
            _ => ink::lyrics(app),
        }
    } else {
        match app.page() {
            Page::Home => home(app),
            Page::Search if app.search.expanded.is_empty() && !super::library::gated(app) => {
                search(app)
            }
            Page::Playlist | Page::Album => list(app),
            _ => shared(app),
        }
    };
    let way = if app.stage { (0.0, 40.0) } else { (44.0 * app.way, 0.0) };
    let bare = matches!(f, Face::Glass | Face::Cosmos | Face::Scrapbook);
    let veil = (!bare).then_some(l.p.paper);
    let page = if app.lab_on() && !staged && app.size.height >= 520.0 {
        let lab = super::lab::view(app, 210.0);
        let edge = side(super::home::full_width(app));
        column![container(lab).padding(pad(8.0, edge, 12.0, edge)), page].into()
    } else {
        page
    };
    let key = (app.route().uid, app.stage, poster, f as u8);
    wave::begin((key, app.page_ready()));
    let page = arrive(key, (way.0 * 0.5, way.1 * 0.5), None, page);
    let ground = if f == Face::Material && staged {
        face::containers(&l.t, l.accent)[0]
    } else if f == Face::Scrapbook {
        l.p.paper
    } else if f == Face::Deco {
        deco::velvet(l)
    } else if f == Face::Desktop {
        desktop::wall(l)
    } else if f == Face::Departures && staged {
        departures::port(l).asphalt
    } else if f == Face::Pool && staged {
        pool::basin(l).water
    } else {
        veil.unwrap_or(Color::TRANSPARENT)
    };
    let loud = match f {
        Face::Comic => face::chord(&l.t, l.accent)[2],
        Face::Mercury => mix(l.accent, l.p.ink, 0.55),
        _ => l.accent,
    };
    // The outlines of a window have to show on the wall.
    let line = if f == Face::Desktop { Color::WHITE } else { l.p.ink };
    let page = stack![page, flourish::opened(key, [ground, loud, line])];
    let mut middle = row![].height(Fill);
    if f == Face::Material {
        middle = middle.push(material::rail(app));
    } else if f == Face::Desktop {
        middle = middle.push(desktop::rail(app));
    }
    middle = middle.push(container(page).width(Fill).height(Fill));
    if app.panel_shown() {
        middle = middle.push(arrive("panel", (60.0, 0.0), None, side::view(app)));
    }
    let mut all = column![];
    if top() > 0.0 && !nav_on_page(app) {
        all = all.push(container(nav(app)).height(top()));
    }
    all = all.push(crate::widgets::wheel(app.prefs.scroll_factor(), middle));
    // The taskbar always stays.
    if (app.pb.now.is_none() || poster) && f != Face::Desktop {
        return behind(app, all.into());
    }
    if f == Face::Summit {
        // Pages go on behind the ridge on top of the bar.
        let all = all.push(space().height(summit::solid(app)));
        let bar = container(bar(app)).width(Fill).height(Fill).align_y(iced::Bottom);
        return behind(app, stack![all, bar].into());
    }
    if foot() > 0.0 {
        return behind(app, all.push(bar(app)).into());
    }
    let float = container(bar(app)).center_x(Fill).height(Fill).align_y(iced::Bottom);
    let below = if f == Face::Glass { 32.0 } else { 26.0 };
    behind(
        app,
        stack![all, float.padding(pad(0.0, 20.0, below, 20.0 + rail(app.size.width)))].into(),
    )
}

fn behind<'a>(app: &'a App, front: El<'a>) -> El<'a> {
    let l = &app.look;
    let ground = |c: Color| container(space()).width(Fill).height(Fill).style(bg(c));
    let back: El = match face::now() {
        Face::Glass => glass::light(app).into(),
        Face::Cosmos => stack![ground(l.p.paper), cosmos::sky(app, app.hero_live())].into(),
        Face::Scrapbook => scrapbook::page(app),
        Face::Cards => cards::cloth(app),
        Face::Blueprint => blueprint::paper(&app.look, app.look.p.paper),
        Face::Desktop => desktop::back(app, app.hero_live()),
        // The mountain is on these pages themselves.
        Face::Summit if nav_on_page(app) => ground(l.p.paper).into(),
        Face::Summit if app.stage && app.pb.now.is_some() => summit::stage(app),
        Face::Summit => summit::ground(app),
        Face::Piano if app.stage && app.pb.now.is_some() => piano::stage(app),
        Face::Piano => piano::ground(app),
        Face::Departures if app.stage && app.pb.now.is_some() => departures::apron(app),
        Face::Departures => departures::hall(app),
        Face::Pool if app.stage && app.pb.now.is_some() => ground(pool::basin(l).water).into(),
        Face::Pool => pool::beside_it(app),
        Face::Material if app.stage && app.pb.now.is_some() => {
            ground(face::containers(&l.t, l.accent)[0]).into()
        }
        _ => ground(l.p.paper).into(),
    };
    stack![back, front].push(called(app)).width(Fill).height(Fill).into()
}

fn called(app: &App) -> Option<flourish::Flourish> {
    let l = &app.look;
    let song = app.pb.now.as_ref().map(|n| Track(n).id()).unwrap_or_default();
    let c = face::chord(&l.t, l.accent);
    // The player page says it large enough already, and they would lie on its timeline.
    let said = matches!(
        face::now(),
        Face::Cinema | Face::Chrono | Face::Prix | Face::Cards | Face::Blueprint
    );
    if said && app.stage && app.poster {
        return None;
    }
    Some(match face::now() {
        Face::Comic => {
            let ink = if l.paper_dark() { l.p.paper } else { l.p.ink };
            let size = (app.size.width * 0.075).clamp(48.0, 120.0);
            let word = flourish::bang_word(&song);
            flourish::boom(&song, word, (0.6, 0.42), size, face::BANG, [c[2], c[1], ink])
        }
        Face::Arcade => {
            let ground = mix(l.p.paper, Color::BLACK, if l.paper_dark() { 0.2 } else { 0.86 });
            let word = format!("STAGE {:02}", app.pb.current_index + 1);
            flourish::stage(&song, word, face::PRESS, [ground, c[0], Color::WHITE])
        }
        Face::Ink => flourish::cuts(&song, [l.p.paper, l.accent, l.p.ink]),
        Face::Metro => {
            // It runs through just above the player.
            let up = if app.stage && app.poster { 40.0 } else { foot() };
            flourish::passes(&song, up, [l.accent, l.p.ink, l.p.paper])
        }
        Face::Cosmos => flourish::falls(&song, [l.accent, l.p.ink, l.p.paper]),
        Face::Scrapbook => flourish::signed(&song, [c[1], l.p.ink, l.p.paper]),
        Face::Deco => flourish::crossed(&song, [theme::metal(l.accent)[0], l.accent, l.p.ink]),
        Face::Desktop => desktop::arrives(app, &song),
        Face::Cinema => cinema::claps(app, &song),
        Face::Summit => summit::blows(app, &song),
        Face::Piano => piano::gleams(app, &song),
        Face::Departures => departures::takes_off(app, &song),
        Face::Pool => pool::dives(app, &song),
        Face::Gallery => gallery::lamps(app, &song),
        Face::Mercury => mercury::splashes(app, &song),
        Face::Dither => dither::swells(app, &song),
        Face::Blueprint => blueprint::signs(app, &song),
        Face::Cards => cards::deals(app, &song),
        Face::Prix => prix::leads(app, &song),
        Face::Chrono => chrono::dates(app, &song),
        _ => return None,
    })
}

fn nav(app: &App) -> El<'_> {
    match face::now() {
        Face::Minimal => minimal::nav(app),
        Face::Glass => glass::nav(app),
        Face::Magazine => magazine::nav(app),
        Face::Arcade => arcade::nav(app),
        Face::Comic => comic::nav(app),
        Face::Ink => ink::nav(app),
        Face::Metro => metro::nav(app),
        Face::Cosmos => cosmos::nav(app),
        Face::Scrapbook => scrapbook::nav(app),
        Face::Deco => deco::nav(app),
        Face::Cinema => cinema::nav(app),
        Face::Summit => summit::nav(app),
        Face::Piano => piano::nav(app),
        Face::Departures => departures::nav(app),
        Face::Pool => pool::nav(app),
        Face::Gallery => gallery::nav(app),
        Face::Mercury => mercury::nav(app),
        Face::Dither => dither::nav(app),
        Face::Blueprint => blueprint::nav(app),
        Face::Cards => cards::nav(app),
        Face::Prix => prix::nav(app),
        Face::Chrono => chrono::nav(app),
        _ => space().into(),
    }
}
fn bar(app: &App) -> El<'_> {
    match face::now() {
        Face::Minimal => minimal::bar(app),
        Face::Material => material::bar(app),
        Face::Glass => glass::bar(app),
        Face::Magazine => magazine::bar(app),
        Face::Arcade => arcade::bar(app),
        Face::Comic => comic::bar(app),
        Face::Metro => metro::bar(app),
        Face::Cosmos => cosmos::bar(app),
        Face::Scrapbook => scrapbook::bar(app),
        Face::Deco => deco::bar(app),
        Face::Desktop => desktop::bar(app),
        Face::Cinema => cinema::bar(app),
        Face::Summit => summit::bar(app),
        Face::Piano => piano::bar(app),
        Face::Departures => departures::bar(app),
        Face::Pool => pool::bar(app),
        Face::Gallery => gallery::bar(app),
        Face::Mercury => mercury::bar(app),
        Face::Dither => dither::bar(app),
        Face::Blueprint => blueprint::bar(app),
        Face::Cards => cards::bar(app),
        Face::Prix => prix::bar(app),
        Face::Chrono => chrono::bar(app),
        _ => ink::bar(app),
    }
}
fn home(app: &App) -> El<'_> {
    let day = Day::of(app);
    let page = match face::now() {
        Face::Minimal => minimal::home(app, &day),
        Face::Material => material::home(app, &day),
        Face::Glass => glass::home(app, &day),
        Face::Magazine => magazine::home(app, &day),
        Face::Arcade => arcade::home(app, &day),
        Face::Comic => comic::home(app, &day),
        Face::Metro => metro::home(app, &day),
        Face::Cosmos => cosmos::home(app, &day),
        Face::Scrapbook => scrapbook::home(app, &day),
        Face::Deco => deco::home(app, &day),
        Face::Desktop => desktop::home(app, &day),
        Face::Cinema => cinema::home(app, &day),
        Face::Summit => summit::home(app, &day),
        Face::Piano => piano::home(app, &day),
        Face::Departures => departures::home(app, &day),
        Face::Pool => pool::home(app, &day),
        Face::Gallery => gallery::home(app, &day),
        Face::Mercury => mercury::home(app, &day),
        Face::Dither => dither::home(app, &day),
        Face::Blueprint => blueprint::home(app, &day),
        Face::Cards => cards::home(app, &day),
        Face::Prix => prix::home(app, &day),
        Face::Chrono => chrono::home(app, &day),
        _ => ink::home(app, &day),
    };
    scrolled(app, column![page, space().height(under(app))].width(Fill))
}
fn list(app: &App) -> El<'_> {
    let d = match super::media::loaded(app, "songs") {
        Ok(d) => d,
        Err(e) => return e,
    };
    let list = List::of(app, d);
    match face::now() {
        Face::Minimal => minimal::list(app, list),
        Face::Material => material::list(app, list),
        Face::Glass => glass::list(app, list),
        Face::Magazine => magazine::list(app, list),
        Face::Arcade => arcade::list(app, list),
        Face::Comic => comic::list(app, list),
        Face::Metro => metro::list(app, list),
        Face::Cosmos => cosmos::list(app, list),
        Face::Scrapbook => scrapbook::list(app, list),
        Face::Deco => deco::list(app, list),
        Face::Desktop => desktop::list(app, list),
        Face::Cinema => cinema::list(app, list),
        Face::Summit => summit::list(app, list),
        Face::Piano => piano::list(app, list),
        Face::Departures => departures::list(app, list),
        Face::Pool => pool::list(app, list),
        Face::Gallery => gallery::list(app, list),
        Face::Mercury => mercury::list(app, list),
        Face::Dither => dither::list(app, list),
        Face::Blueprint => blueprint::list(app, list),
        Face::Cards => cards::list(app, list),
        Face::Prix => prix::list(app, list),
        Face::Chrono => chrono::list(app, list),
        _ => ink::list(app, list),
    }
}
fn search(app: &App) -> El<'_> {
    match face::now() {
        Face::Minimal => minimal::search(app),
        Face::Material => material::search(app),
        Face::Glass => glass::search(app),
        Face::Magazine => magazine::search(app),
        Face::Arcade => arcade::search(app),
        Face::Comic => comic::search(app),
        Face::Metro => metro::search(app),
        Face::Cosmos => cosmos::search(app),
        Face::Scrapbook => scrapbook::search(app),
        Face::Deco => deco::search(app),
        Face::Desktop => desktop::search(app),
        Face::Cinema => cinema::search(app),
        Face::Summit => summit::search(app),
        Face::Piano => piano::search(app),
        Face::Departures => departures::search(app),
        Face::Pool => pool::search(app),
        Face::Gallery => gallery::search(app),
        Face::Mercury => mercury::search(app),
        Face::Dither => dither::search(app),
        Face::Blueprint => blueprint::search(app),
        Face::Cards => cards::search(app),
        Face::Prix => prix::search(app),
        Face::Chrono => chrono::search(app),
        _ => ink::search(app),
    }
}

/// Some have pages that all begin at the same edge, however wide the window is.
fn widest(app: &App) -> f32 {
    let whole = matches!(
        face::now(),
        Face::Metro
            | Face::Cosmos
            | Face::Scrapbook
            | Face::Deco
            | Face::Desktop
            | Face::Cinema
            | Face::Chrono
            | Face::Prix
            | Face::Cards
            | Face::Blueprint
            | Face::Dither
            | Face::Mercury
            | Face::Pool
            | Face::Departures
            | Face::Piano
            | Face::Summit
    );
    if whole && app.page() != Page::Settings {
        f32::INFINITY
    } else {
        super::home::WIDEST
    }
}
/// The room the pages have that all interfaces share.
pub fn shared_width(app: &App) -> f32 {
    let w = super::home::full_width(app);
    let frame = if face::now() == Face::Desktop { desktop::AROUND } else { 0.0 };
    (w - 2.0 * side(w) - frame).clamp(200.0, widest(app))
}

fn shared(app: &App) -> El<'_> {
    let page: El = match app.page() {
        Page::Artist => super::media::artist(app),
        Page::List => super::media::list(app),
        Page::Library => super::media::library(app),
        Page::Radio => super::radio::view(app),
        Page::Downloads => super::downloads::view(app),
        Page::Settings => super::settings::view(app),
        _ => super::search::view(app),
    };
    if face::now() == Face::Desktop {
        return desktop::around(app, page);
    }
    let edge = side(super::home::full_width(app));
    let up = match face::now() {
        Face::Material => 28.0,
        Face::Metro => 34.0,
        Face::Cosmos => 20.0,
        _ => 16.0,
    };
    let most = widest(app);
    let page = container(page).max_width(most).height(Fill);
    let float = if foot() == 0.0 && app.pb.now.is_some() { 118.0 } else { 0.0 };
    container(container(page).center_x(Fill).height(Fill))
        .padding(pad(up, edge, float, edge))
        .into()
}

pub use metro::badge as line_sign;

/// The timeline of an interface on the pages they all share, where others show the sound wave.
pub fn own_timeline(app: &App, height: f32) -> Option<El<'_>> {
    match face::now() {
        Face::Metro => Some(metro::plain_line(app, height)),
        Face::Cosmos => Some(cosmos::scale(app, height)),
        Face::Scrapbook => Some(scrapbook::line(app, height)),
        Face::Deco => Some(deco::line(app, height)),
        Face::Desktop => Some(desktop::line(app, height)),
        Face::Cinema => Some(cinema::line(app, height)),
        Face::Summit => Some(summit::line(app, height)),
        Face::Piano => Some(piano::line(app, height)),
        Face::Departures => Some(departures::line(app, height)),
        Face::Pool => Some(pool::line(app, height)),
        Face::Gallery => Some(gallery::line(app, height)),
        Face::Mercury => Some(mercury::line(app, height)),
        Face::Dither => Some(dither::line(app, height)),
        Face::Blueprint => Some(blueprint::line(app, height)),
        Face::Cards => Some(cards::line(app, height)),
        Face::Prix => Some(prix::line(app, height)),
        Face::Chrono => Some(chrono::line(app, height)),
        _ => None,
    }
}

pub fn mini<'a>(app: &'a App, m: &'a Mini) -> El<'a> {
    small::view(app, m)
}
pub fn mini_round() -> f32 {
    match face::now() {
        Face::Lithic => -14.0,
        Face::Material => 44.0,
        Face::Glass => 40.0,
        _ => 0.0,
    }
}

#[derive(Default)]
pub struct Day {
    pub recent: Vec<Value>,
    pub mixes: (String, Vec<Value>),
    pub fresh: (String, Vec<Value>),
    pub songs: (String, Vec<Value>),
    pub artists: Vec<Value>,
    pub moods: Vec<(String, String)>,
    pub mood: String,
    pub rest: Vec<Value>,
    pub ways: Ways,
}
/// Where the rows lead that show only a part of what they have.
#[derive(Default)]
pub struct Ways {
    recent: Option<Message>,
    mixes: Option<Message>,
    fresh: Option<Message>,
    songs: Option<Message>,
    artists: Option<Message>,
}
/// The name of a row, and the key that opens all of it.
fn led<'a>(app: &App, name: impl Into<El<'a>>, about: About, way: &Option<Message>) -> El<'a> {
    let Some(m) = way else { return name.into() };
    let at = match face::now() {
        Face::Material | Face::Arcade | Face::Magazine => iced::Alignment::End,
        _ => Center,
    };
    let key = further(&app.look, about, m.clone());
    row![container(name).width(Fill), key].spacing(20).align_y(at).into()
}
/// Under the songs a search found.
fn more_songs<'a>(app: &App, f: &Found) -> Option<El<'a>> {
    let key = further(&app.look, About::Things, found_all(&f.songs, "songs")?);
    let key = container(key).padding(pad(16.0, 0.0, 6.0, 0.0)).width(Fill);
    Some(
        match face::now() {
            Face::Deco => key.align_x(Center),
            _ => key,
        }
        .into(),
    )
}
/// Everything the search found of one kind.
fn found_all(of: &[Value], key: &'static str) -> Option<Message> {
    (of.len() >= 3).then_some(Message::SearchMore(key))
}
/// The artists the listener hears most, as cards.
pub fn known_artists(app: &App) -> Vec<Value> {
    let card = |a: &Value| {
        json!({ "kind": "artist", "id": text(a, "channelId"), "title": text(a, "name"),
                "thumbnail": text(a, "thumbnail") })
    };
    app.home.familiar.iter().map(card).collect()
}

/// A number that is always the same for the same name.
fn number(name: &str) -> u32 {
    let n = name.bytes().fold(7u32, |n, b| n.wrapping_mul(131).wrapping_add(b as u32));
    n ^ (n >> 11)
}
/// Which of `of` pictures each one gets: the one it asks for, or the next that is still free. Two
/// are only alike when there are more of them than pictures.
fn apart(asked: impl Iterator<Item = usize>, of: usize) -> Vec<usize> {
    let mut used = vec![0; of];
    asked
        .map(|n| {
            let least = used.iter().min().copied().unwrap_or(0);
            let at = (0..of).map(|k| (n + k) % of).find(|k| used[*k] == least).unwrap_or(0);
            used[at] += 1;
            at
        })
        .collect()
}

/// Drops "(feat. ...)" from a headline. The artist line below already names the guests.
fn plain(title: &str) -> String {
    let low = title.to_ascii_lowercase();
    let guests = ["(feat", "[feat", "(ft.", "[ft.", "(with ", "[with "];
    let Some(from) = guests.iter().filter_map(|g| low.find(g)).min().filter(|i| *i > 0) else {
        return title.to_string();
    };
    let to = title[from..].find([')', ']']).map_or(title.len(), |i| from + i + 1);
    format!("{} {}", title[..from].trim_end(), title[to..].trim_start()).trim_end().to_string()
}

fn items(v: &Value, k: &str) -> Vec<Value> {
    v.get(k).and_then(Value::as_array).cloned().unwrap_or_default()
}

impl Day {
    pub fn of(app: &App) -> Day {
        let h = &app.home;
        let mut d = Day { mood: h.selected.clone(), ..Day::default() };
        d.moods = (h.chips.iter())
            .map(|c| (text(c, "title").to_string(), text(c, "params").to_string()))
            .filter(|(t, _)| !t.is_empty())
            .collect();
        let mut left: Vec<Value> = h.sections.clone();
        if !d.mood.is_empty() {
            d.rest = left;
            return d;
        }
        d.recent = super::home::recents_of(&app.personal, Some(&app.pb.provider), 8);
        let page = super::home::on_a_page;
        d.ways.recent = (d.recent.len() >= 5).then(|| page("@recent", "Recently played"));
        let kind = |s: &Value, want: &[&str]| {
            let all = s.get("items").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
            let n = all.iter().filter(|i| want.contains(&text(i, "kind"))).count();
            all.len() >= 3 && n * 3 >= all.len() * 2
        };
        let mut take = |test: &dyn Fn(&Value) -> bool| {
            let at = left.iter().position(test)?;
            let s = left.remove(at);
            Some(((text(&s, "title").to_string(), items(&s, "items")), super::home::whole(&s)))
        };
        let mix = |s: &Value| text(s, "title").to_lowercase().contains("mix");
        (d.mixes, d.ways.mixes) = take(&|s| mix(s) && kind(s, &["playlist"]))
            .or_else(|| take(&|s| kind(s, &["playlist"])))
            .unwrap_or_default();
        if d.mixes.1.is_empty() {
            let own = |p: &Value| {
                json!({ "kind": "playlist", "id": text(p, "id"), "title": text(p, "title"),
                        "subtitle": text(p, "subtitle"), "thumbnail": text(p, "thumbnail") })
            };
            d.mixes = ("Your playlists".into(), app.playlists.iter().map(own).collect());
            d.ways.mixes = Some(Message::Nav(Page::Library, json!({})));
        }
        (d.fresh, d.ways.fresh) = take(&|s| kind(s, &["album"]))
            .or_else(|| take(&|s| kind(s, &["album", "playlist"])))
            .unwrap_or_default();
        let named =
            |s: &Value| ((text(s, "title").to_string(), items(s, "items")), super::home::whole(s));
        let songs = h.again.as_ref().map(named).filter(|s| s.0 .1.len() >= 3);
        (d.songs, d.ways.songs) =
            songs.or_else(|| take(&|s| kind(s, &["song"]))).unwrap_or_default();
        d.songs.1.retain(|i| text(i, "kind") == "song");
        if d.songs.1.is_empty() && !h.picked.is_empty() {
            d.songs = ("Picked for you".into(), h.picked.clone());
            d.ways.songs = Some(page("@picked", "Picked for you"));
            d.songs.1.retain(|i| text(i, "kind") == "song");
        }
        d.artists = known_artists(app);
        d.ways.artists = super::home::all_artists(app);
        if d.artists.is_empty() {
            let found = take(&|s| kind(s, &["artist"])).unwrap_or_default();
            (d.artists, d.ways.artists) = (found.0 .1, found.1);
        }
        if let Some(f) = &h.forgotten {
            left.push(f.clone());
        }
        d.rest = left;
        d
    }
    pub fn more<'a>(&self, app: &'a App) -> El<'a> {
        let l = &app.look;
        let mut all = column![].spacing(36).width(Fill);
        let h = &app.home;
        if h.loading {
            return column![super::home::waiting(app)].into();
        }
        if !h.error.is_empty() {
            let again = btn(l, None, "Try again", false, Message::HomeChip(h.selected.clone()));
            let what = label(h.error.as_str()).size(fs::MD).color(l.p.alert);
            all = all.push(row![what, again].spacing(16).align_y(Center));
        } else if h.sections.is_empty() && self.recent.is_empty() {
            all = all.push(super::home::empty(app));
        }
        for s in &self.rest {
            let some = items(s, "items");
            if some.is_empty() {
                continue;
            }
            let head = super::home::section_head(l, text(s, "title"), super::home::whole(s));
            all = all.push(column![head, super::home::cards(app, &some, 176.0, 18.0)].spacing(14));
        }
        if h.loading_more {
            all = all.push(busy("Loading more\u{2026}", l.ink_muted()));
        }
        all.into()
    }
    pub fn has_more(&self, app: &App) -> bool {
        !self.rest.is_empty()
            || app.home.loading
            || !app.home.error.is_empty()
            || self.recent.is_empty() && app.home.sections.is_empty()
    }
}

pub struct Top {
    pub hello: &'static str,
    pub title: String,
    pub by: String,
    pub album: String,
    pub art: String,
    pub icon: &'static str,
    pub play: Message,
}

pub fn top_song(app: &App) -> Top {
    let hello = super::home::greeting(crate::clock::hour());
    if let Some(n) = &app.pb.now {
        let t = Track(n);
        let i = app.pb.queue_items.get(app.pb.current_index);
        return Top {
            hello,
            title: plain(&t.title()),
            by: t.artists(),
            album: i.map(|i| text(i, "album").to_string()).unwrap_or_default(),
            art: t.thumbnail(),
            icon: if app.pb.paused { "play" } else { "pause" },
            play: toggle_play(),
        };
    }
    let last = super::home::recents_of(&app.personal, Some(&app.pb.provider), 4);
    match last.into_iter().find(|i| text(i, "kind") != "artist") {
        Some(it) => Top {
            hello,
            title: plain(text(&it, "title")),
            by: text(&it, "subtitle").to_string(),
            album: String::new(),
            art: text(&it, "thumbnail").to_string(),
            icon: "play",
            play: Message::PlayCard(it),
        },
        None => Top {
            hello,
            title: "Nothing playing yet".into(),
            by: "Find something to play".into(),
            album: String::new(),
            art: String::new(),
            icon: "search",
            play: go(app, Page::Search),
        },
    }
}

pub struct List<'a> {
    pub title: &'a str,
    pub meta: String,
    pub art: &'a str,
    pub album: bool,
    songs: Vec<&'a Value>,
    at: Vec<usize>,
}

impl<'a> List<'a> {
    fn of(app: &'a App, d: &'a Value) -> List<'a> {
        let all = d.get("items").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
        let at = crate::app::matching(all, &app.route().media.query);
        let album = app.page() == Page::Album;
        let count = format!("{} song{}", all.len(), if all.len() == 1 { "" } else { "s" });
        let by = text(d, "artist");
        let meta = match (album, text(d, "subtitle"), text(d, "secondSubtitle")) {
            (false, "", _) => count,
            (false, s, _) => s.to_string(),
            (true, _, "") if by.is_empty() => count,
            (true, _, "") => format!("{by}, {count}"),
            (true, _, s) if by.is_empty() => s.to_string(),
            (true, _, s) => format!("{by}, {s}"),
        };
        let cover = text(d, "cover");
        List {
            title: text(d, "title"),
            meta: meta.replace(" \u{2022} ", ", ").replace(" \u{b7} ", ", "),
            art: if cover.is_empty() { text(d, "thumbnail") } else { cover },
            album,
            songs: at.iter().map(|i| &all[*i]).collect(),
            at,
        }
    }
    pub fn len(&self) -> usize {
        self.songs.len()
    }
    pub fn song(&self, i: usize) -> Track<'a> {
        Track(self.songs[i])
    }
    pub fn plays(&self, app: &App, i: usize) -> bool {
        let id = self.song(i).id();
        app.pb.now.as_ref().is_some_and(|n| text(n, "videoId") == id)
    }
    pub fn press(&self, app: &'a App, i: usize, face: impl Into<El<'a>>) -> El<'a> {
        let menu = Message::OpenMenu(MenuFor::Track {
            song: self.songs[i].clone(),
            source: self.title.to_string(),
            remove: app.owns_playlist().then_some(self.at[i]),
        });
        mouse_area(reachable(app, self.songs[i], face))
            .on_press(Message::PlayFrom(Some(self.at[i]), None))
            .on_right_press(menu)
            .interaction(iced::mouse::Interaction::Pointer)
            .into()
    }
    pub fn row(&self, app: &'a App, i: usize, h: f32, face: impl Into<El<'a>>) -> El<'a> {
        let l = &app.look;
        let face = container(face).height(h).align_y(Center).width(Fill);
        self.press(app, i, hovered_row(l, face))
    }
    /// Only the rows near the visible part are built.
    pub fn rows(&self, app: &'a App, h: f32, build: impl Fn(usize) -> El<'a>) -> El<'a> {
        let n = self.len();
        let shown = super::tracks::window(n, h, app.route().media.scroll, app.size.height);
        let mut col = column![space().height(shown.start as f32 * h)];
        for i in shown.clone() {
            col = col.push(container(wave(build(i))).height(h));
        }
        let m = &app.route().media;
        let note = if m.loading_more {
            "Loading more\u{2026}"
        } else if n == 0 {
            "Nothing here by that name."
        } else {
            ""
        };
        col = col.push(space().height((n - shown.end) as f32 * h));
        if !note.is_empty() {
            let c = app.look.ink_muted();
            let note: El = match m.loading_more {
                true => busy(note, c),
                false => label(note).size(fs::MD).color(c).into(),
            };
            col = col.push(container(note).center_x(Fill).padding(20));
        }
        col.push(space().height(under(app))).width(Fill).into()
    }
    pub fn tools(&self, app: &'a App) -> El<'a> {
        let shuffle = Message::PlayFrom(None, Some(true));
        let shuffle = ib("shuffle").dia(44.0).size(20.0).on(&app.look, Some(shuffle));
        row![shuffle, self.more(app)].spacing(6).align_y(Center).into()
    }
    /// The same for a page with a large shuffle button of its own.
    pub fn more(&self, app: &'a App) -> El<'a> {
        self.more_on(app, &app.look)
    }
    /// In other colours than those of the page.
    pub fn more_on(&self, app: &'a App, l: &Look) -> El<'a> {
        let b = |n: &'static str| ib(n).dia(44.0).size(20.0);
        let mut r = row![].spacing(6).align_y(Center);
        let id = text(&app.route().params, "id");
        if self.album && !crate::ids::is_local(id) {
            let d = app.route().media.data.as_ref();
            let kept = d.and_then(|d| d.get("inLibrary")).and_then(Value::as_bool);
            r = r.push(
                like_btn(SAVED, kept.unwrap_or(false))
                    .dia(44.0)
                    .size(20.0)
                    .on(l, Some(Message::ToggleSaved)),
            );
        }
        r = r.push(b("more").on(l, Some(Message::OpenMenu(MenuFor::Page))));
        if !self.album {
            r = r.push(b("sort").tip("Sort").on(l, Some(Message::OpenMenu(MenuFor::Sort))));
        }
        r.into()
    }
}

fn short_head<'a>(app: &'a App, list: &List<'a>) -> El<'a> {
    let l = &app.look;
    let f = face::now();
    let (small, large) = f.corners().unwrap_or_default();
    let slab = matches!(f, Face::Material | Face::Glass | Face::Comic);
    let (ground, ink) = match f {
        Face::Material => {
            let [a, b, ..] = face::containers(&l.t, l.accent);
            (a, b)
        }
        Face::Glass => (alpha(l.p.ink, 0.1), l.p.ink),
        Face::Comic => (l.p.paper_lift, l.p.ink),
        _ => (Color::TRANSPARENT, l.p.ink),
    };
    let art = 148.0;
    let round = match f {
        Face::Material => face::lobes(12.0, 2.2),
        Face::Ink => (art / 2.0).into(),
        _ => small.into(),
    };
    let go = Message::PlayFrom(None, Some(false));
    let play = if f == Face::Minimal {
        let look = (l.accent, l.on_accent(l.accent));
        solid("play", 24.0, (80.0, 52.0), 0.0, look, None, go)
    } else {
        sealed(l, "play", 54.0, None, go)
    };
    let words = column![
        big(list.title, 38.0, f.title().unwrap_or(theme::bold()), 1.06, ink, 2.0),
        label(list.meta.clone()).size(17.0).color(alpha(ink, 0.8)).fill(),
        row![play, list.tools(app)].spacing(12).align_y(Center),
    ]
    .spacing(10)
    .width(Fill);
    let r = row![artwork(app, list.art, art, round, "playlist"), words].spacing(24).align_y(Center);
    let r = container(r).width(Fill);
    let r = if slab {
        let line = if f == Face::Comic { (l.p.ink, 4.0) } else { (Color::TRANSPARENT, 0.0) };
        r.padding(20).style(move |_| iced::widget::container::Style {
            background: Some(ground.into()),
            border: iced::Border { color: line.0, width: line.1, radius: large.min(28.0).into() },
            ..Default::default()
        })
    } else {
        r
    };
    column![r, super::media::filter(app, "Find in it")].spacing(14).into()
}

pub fn beside<'a>(
    app: &'a App,
    list: &List<'a>,
    left_w: f32,
    gap: f32,
    up: f32,
    left: El<'a>,
    right: El<'a>,
) -> El<'a> {
    let w = super::home::full_width(app);
    let edge = side(w);
    if w - 2.0 * edge < left_w + gap + 420.0 {
        let all = column![short_head(app, list), right].spacing(24).padding(pad(
            up.min(24.0),
            edge,
            0.0,
            edge,
        ));
        return scrolled(app, all);
    }
    let right = container(right).padding(pad(up, edge, 0.0, 0.0));
    let left =
        container(super::frame::vscroll(&app.look, "beside", left)).padding(pad(up, 0.0, 0.0, 0.0));
    row![container(left).width(left_w), container(scrolled(app, right)).width(Fill)]
        .spacing(gap)
        .padding(pad(0.0, 0.0, 0.0, edge))
        .into()
}

pub fn scrolled<'a>(app: &App, content: impl Into<El<'a>>) -> El<'a> {
    super::media::scroll(app, content)
}

pub struct Found {
    pub top: Option<Value>,
    pub songs: Vec<Value>,
    pub albums: Vec<Value>,
    pub artists: Vec<Value>,
    pub playlists: Vec<Value>,
}

pub fn found(app: &App) -> Result<Found, El<'_>> {
    let (l, s) = (&app.look, &app.search);
    let say = |m: String, c: Color| -> El<'_> {
        container(label(m).size(fs::LG).color(c)).padding([20, 0]).into()
    };
    if s.searching {
        let wait = busy("Searching\u{2026}", l.ink_muted());
        return Err(container(wait).padding([20, 0]).into());
    }
    if !s.error.is_empty() {
        return Err(say(s.error.clone(), l.p.alert));
    }
    let Some(r) = &s.res else { return Err(super::search::landing(app)) };
    let mut f = Found {
        top: items(r, "top").into_iter().next(),
        songs: s.songs.clone(),
        albums: items(r, "albums"),
        artists: items(r, "artists"),
        playlists: items(r, "playlists"),
    };
    if f.songs.is_empty() {
        f.songs = items(r, "songs").iter().map(crate::ids::as_song).collect();
    }
    if f.top.is_none() {
        f.top = f.artists.first().or(f.albums.first()).or(f.playlists.first()).cloned();
    }
    if f.top.is_none() && f.songs.is_empty() {
        return Err(say(
            format!("Nothing found for \u{201c}{}\u{201d}.", s.searched),
            l.ink_muted(),
        ));
    }
    Ok(f)
}

/// The colours for what stands on the ground of the music views, where that is not the paper.
pub fn outside(l: &Look) -> Look {
    match face::now() {
        Face::Pool => pool::afloat(l),
        Face::Departures => departures::outside(l),
        _ => l.clone(),
    }
}

pub fn ask<'a>(app: &'a App, size: f32, font: Font, hint: &str) -> El<'a> {
    let enter = Message::Quick(super::quick::Q::Enter);
    let own = match face::now() {
        // On its board.
        Face::Departures => departures::aboard(&app.look),
        _ => outside(&app.look),
    };
    let l = &own;
    field_in(l, "search", hint, &app.search.query, size, font, Message::SearchQuery, enter)
}
/// Suggestions over the results, as wide as the search field above them.
pub fn answer<'a>(app: &'a App, at: (f32, f32), body: impl Into<El<'a>>) -> El<'a> {
    super::quick::under_at(app, super::quick::Place::Search, at, f32::INFINITY, body.into())
}

/// The heart of a song in a list. It shows up with the pointer and stays once the song is liked.
pub fn row_heart<'a>(app: &App, t: &Track, (ink, full): (Color, Color)) -> El<'a> {
    let id = t.id();
    if id.is_empty() || crate::ids::is_local(&id) || crate::ids::is_radio(&id) {
        return space().width(36).into();
    }
    let on = app.ratings.get(&id).map(String::as_str).unwrap_or(text(t.0, "rating")) == "like";
    let pic = crate::widgets::heart(&id, on, 19.0, full);
    let b = button(iced::widget::center(pic))
        .width(36)
        .height(36)
        .quiet(true)
        .on_press(Message::Rate(id, !on))
        .style(move |_, st| looks::Style {
            text_color: if st == looks::Status::Active { alpha(ink, 0.7) } else { full },
            ..looks::Style::default()
        });
    let b: El = if face::now() == Face::Arcade && app.page() != Page::Search {
        // On a cover, so it needs a ground of its own.
        container(b).style(plate_bare(Color { a: 0.72, ..Color::BLACK }, 0.0)).into()
    } else {
        b.into()
    };
    crate::widgets::shy(b, on, 0.0).into()
}
pub fn song_press<'a>(app: &'a App, s: &Value, face: impl Into<El<'a>>) -> El<'a> {
    let menu = MenuFor::Track { song: s.clone(), source: String::new(), remove: None };
    mouse_area(hovered_row(&app.look, reachable(app, s, face)))
        .on_press(Message::PlayCard(s.clone()))
        .on_right_press(Message::OpenMenu(menu))
        .interaction(iced::mouse::Interaction::Pointer)
        .into()
}

pub fn call(m: &'static str) -> Message {
    Message::Call(m, json!({}))
}
pub fn toggle_play() -> Message {
    call("toggle_pause")
}
pub fn go(app: &App, page: Page) -> Message {
    if app.page() == page {
        return if app.stage { Message::Stage(false) } else { Message::Noop };
    }
    let p = if page == Page::Library { json!({ "tab": "playlists" }) } else { json!({}) };
    Message::Nav(page, p)
}
pub const PAGES: [(&str, &str, Page); 4] = [
    ("Home", "home", Page::Home),
    ("Search", "search", Page::Search),
    ("Library", "library", Page::Library),
    ("Radio", "radio", Page::Radio),
];
pub fn here(app: &App, page: Page) -> bool {
    let at = match app.page() {
        // All of a row of the home page.
        Page::List if !text(&app.route().params, "row").is_empty() => Page::Home,
        Page::Playlist | Page::Album | Page::Artist | Page::List => Page::Library,
        p => p,
    };
    at == page && !(app.stage && app.pb.now.is_some())
}

fn glyph<'a>(name: &'static str, size: f32) -> El<'a> {
    icon(name, size).into()
}
/// Beside the song that plays, moving with it.
fn sounding<'a>(app: &App, size: f32, c: Color) -> El<'a> {
    icon("sounds", size).color(c).live(app.playing()).into()
}
pub fn rolled<'a>(app: &App, words: impl Into<El<'a>>) -> El<'a> {
    let song = app.pb.now.as_ref().map(|n| Track(n).id()).unwrap_or_default();
    arrive(song, (0.0, 26.0), None, words).into()
}
pub fn marked<'a>(face: impl Into<El<'a>>, mark: Option<Pill>) -> El<'a> {
    let face = stack![face.into()];
    match mark {
        Some(m) => face.push_under(m).into(),
        None => face.push_under(space()).into(),
    }
}

pub fn sign<'a>(name: &'static str, size: f32, ink: Color, hot: Color, msg: Message) -> El<'a> {
    signed(glyph(name, size).into(), size, ink, hot, msg)
}
/// The heart of the song that plays: its colour, under the pointer, and once it is liked.
pub fn like<'a>(app: &App, size: f32, (ink, hot, full): (Color, Color, Color)) -> El<'a> {
    signed(heart_now(app, size, full), size, ink, hot, Message::ToggleLike)
}
pub fn heart_now<'a>(app: &App, size: f32, full: Color) -> El<'a> {
    let id = app.pb.now.as_ref().map(|n| Track(n).id()).unwrap_or_default();
    crate::widgets::heart(&id, app.pb.rating == "like", size, full).into()
}
fn signed<'a>(pic: El<'a>, size: f32, ink: Color, hot: Color, msg: Message) -> El<'a> {
    let pad = (40.0 - size).max(8.0) / 2.0;
    button(pic)
        .padding(pad)
        .quiet(matches!(msg, Message::ToggleLike))
        .on_press(msg)
        .style(move |_, st| looks::Style {
            text_color: if st == looks::Status::Active { ink } else { hot },
            ..looks::Style::default()
        })
        .into()
}
pub fn link<'a>(words: Label, ink: Color, hot: Color, msg: Message) -> El<'a> {
    button(words)
        .padding(0)
        .on_press(msg)
        .style(move |_, st| looks::Style {
            text_color: if st == looks::Status::Active { ink } else { hot },
            ..looks::Style::default()
        })
        .into()
}
pub fn solid<'a>(
    name: &'static str,
    size: f32,
    wide: (f32, f32),
    round: impl Into<iced::border::Radius>,
    look: (Color, Color),
    line: Option<(Color, f32)>,
    msg: Message,
) -> El<'a> {
    solid_with(glyph(name, size).into(), wide, round, look, line, msg)
}
/// What the player bar lies on, in the colours of the song: every interface has its own.
pub fn floor<'a>(app: &App, ground: Color, round: f32, bar: impl Into<El<'a>>) -> El<'a> {
    let live = pattern(app, 1.0).round(round);
    let edge = iced::Border { radius: round.into(), ..Default::default() };
    let under =
        container(space()).width(Fill).height(Fill).style(move |_| fill_style(ground, edge));
    stack![bar.into()].push_under(live).push_under(under).into()
}
/// What lives on it while the song plays. `k`: how strong it is.
pub fn pattern(app: &App, k: f32) -> Scene {
    let l = &app.look;
    let c = face::chord(&l.t, l.accent);
    let main = match face::now() {
        Face::Glass => c[0],
        Face::Piano => piano::grand(l).brass,
        Face::Departures => departures::port(l).bright,
        Face::Pool => pool::basin(l).light,
        Face::Desktop => mix(desktop::wall(l), Color::WHITE, 0.4),
        _ => l.accent,
    };
    let x = if app.pb.duration > 0.0 { app.pb.shown_position() / app.pb.duration } else { 0.0 };
    let p = [face::now() as u8 as f32, x.clamp(0.0, 1.0) as f32, k];
    scene(Pic::Floor, &p, &[main, c[1]]).live(app.playing())
}

/// Play, on the button only this interface has.
pub fn play_key<'a>(app: &App, name: &'static str, d: f32, msg: Message) -> El<'a> {
    sealed(&app.look, name, d, None, msg)
}
/// `look`: another ground, and the sign on it.
pub fn sealed<'a>(
    l: &Look,
    name: &'static str,
    d: f32,
    look: Option<(Color, Color)>,
    msg: Message,
) -> El<'a> {
    let f = face::now();
    let playing = name == "pause";
    let (hot, on) = (l.accent, l.on_accent(l.accent));
    let (ground, ink) = look.unwrap_or(match f {
        Face::Metro if !playing => (l.p.ink, l.p.paper),
        Face::Summit => summit::key(l),
        Face::Piano => piano::key(l),
        Face::Departures => departures::key(l),
        // Nothing is filled in on a drawing.
        Face::Blueprint => (l.p.ink, l.p.ink),
        Face::Cards => (cards::paper(l), cards::red(l)),
        // By day the gold is lighter than the one for words, with dark signs on it.
        Face::Deco if !l.paper_dark() => (mix(theme::metal(hot)[0], hot, 0.2), l.p.ink),
        _ => (hot, on),
    });
    let plays = if f == Face::Metro { hot } else { ground };
    // How much of it the sign takes. What has rays or spikes has less room inside.
    let k = match f {
        Face::Cosmos | Face::Deco => 0.5,
        Face::Blueprint | Face::Dither => 0.5,
        Face::Summit => 0.47,
        Face::Cards => 0.46,
        Face::Comic => 0.52,
        Face::Lithic | Face::Arcade | Face::Magazine => 0.54,
        _ => 0.58,
    };
    button(iced::widget::center(icon(name, (d * k).round())))
        .padding(0)
        .width(d)
        .height(d)
        .on_press(msg)
        .style(move |_, _| looks::Style { text_color: ink, ..looks::Style::default() })
        .seal(crate::widgets::button::Seal { inks: [ground, l.p.ink, ink, plays], playing })
        .into()
}
pub fn solid_with<'a>(
    pic: El<'a>,
    (w, h): (f32, f32),
    round: impl Into<iced::border::Radius>,
    (ground, ink): (Color, Color),
    line: Option<(Color, f32)>,
    msg: Message,
) -> El<'a> {
    let radius = round.into();
    button(iced::widget::center(pic))
        .padding(0)
        .width(w)
        .height(h)
        .quiet(matches!(msg, Message::ToggleLike))
        .on_press(msg)
        .style(move |_, st| {
            let k = match st {
                looks::Status::Hovered => 0.12,
                looks::Status::Pressed => 0.24,
                _ => 0.0,
            };
            let (color, width) = line.unwrap_or((Color::TRANSPARENT, 0.0));
            looks::Style {
                background: Some(mix(ground, ink, k).into()),
                text_color: ink,
                border: iced::Border { color, width, radius },
                ..looks::Style::default()
            }
        })
        .into()
}

pub fn tap<'a>(app: &App, it: &Value, face: impl Into<El<'a>>) -> El<'a> {
    wave(reveal(tap_still(app, it, face), space()).lift(5.0)).into()
}
/// For what hangs together with its neighbours, so that it may not move alone.
pub fn tap_still<'a>(app: &App, it: &Value, face: impl Into<El<'a>>) -> El<'a> {
    let base = mouse_area(reachable(app, it, face))
        .on_press(Message::OpenCard(it.clone()))
        .on_right_press(Message::OpenMenu(MenuFor::Card(it.clone())))
        .interaction(iced::mouse::Interaction::Pointer);
    base.into()
}
pub fn tap_song<'a>(
    app: &'a App,
    all: &(String, Vec<Value>),
    i: usize,
    face: impl Into<El<'a>>,
) -> El<'a> {
    let songs: Vec<Value> = all.1.iter().map(crate::ids::as_song).collect();
    let play = json!({ "items": songs, "start": i, "sourceName": all.0 });
    mouse_area(hovered_row(&app.look, face))
        .on_press(Message::Call("play_playlist", play))
        .on_right_press(Message::OpenMenu(MenuFor::Card(all.1[i].clone())))
        .interaction(iced::mouse::Interaction::Pointer)
        .into()
}
pub fn mood_msg(d: &Day, i: usize) -> Message {
    let p = &d.moods[i].1;
    Message::HomeChip(if *p == d.mood { String::new() } else { p.clone() })
}

pub fn cover<'a>(app: &App, it: &Value, px: f32, round: impl Into<iced::border::Radius>) -> El<'a> {
    let glyph = if text(it, "kind") == "artist" { "user" } else { "music" };
    artwork(app, text(it, "thumbnail"), px, round, glyph)
}
pub fn columns(w: f32, least: f32, gap: f32, most: usize) -> (usize, f32) {
    let n = (((w + gap) / (least + gap)).floor() as usize).clamp(1, most);
    (n, ((w - gap * (n - 1) as f32) / n as f32).floor())
}
pub fn table<'a>(cells: Vec<El<'a>>, n: usize, cell: f32, gap: f32, under: f32) -> El<'a> {
    let mut col = column![].spacing(under);
    let mut it = cells.into_iter().peekable();
    while it.peek().is_some() {
        let r = it.by_ref().take(n).map(|c| container(c).width(cell).into());
        col = col.push(row(r.collect::<Vec<_>>()).spacing(gap));
    }
    col.into()
}
/// How long a name and its longest word are, counted in letters like `n`, which are `one` of the size
/// wide. Chinese, Japanese and Korean letters are as wide as they are high, and marks take no room.
fn letters(s: &str, one: f32) -> (f32, f32) {
    let (mut all, mut word, mut most) = (0.0f32, 0.0f32, 1.0f32);
    for c in s.chars() {
        let long = match c as u32 {
            0x300..=0x36f | 0x64b..=0x65f | 0x93c..=0x94d => 0.0,
            0x1100..=0x11ff | 0x2e80..=0xd7ff | 0xf900..=0xfaff | 0xff00..=0xff60 => 1.0 / one,
            _ => 1.0,
        };
        // A line may end after every one of these.
        let apart = matches!(c as u32, 0x3040..=0x30ff | 0x3400..=0x9fff);
        word = if c.is_whitespace() || apart { 0.0 } else { word + long };
        most = most.max(if apart { long } else { word });
        all += long;
    }
    (all.max(1.0), most)
}
/// Whether its letters reach far below the line.
fn deep(s: &str) -> bool {
    s.chars().any(|c| matches!(c as u32, 0x600..=0x8ff | 0x900..=0xdff | 0xe00..=0xeff))
}
pub fn big<'a>(
    s: impl Into<String>,
    size: f32,
    font: Font,
    leading: f32,
    c: Color,
    lines: f32,
) -> El<'a> {
    shout(s, size, c, c).thick(0.0).font(font, leading).within(lines).into()
}
pub fn big_middle<'a>(
    s: impl Into<String>,
    size: f32,
    font: Font,
    leading: f32,
    c: Color,
    lines: f32,
) -> El<'a> {
    shout(s, size, c, c).thick(0.0).font(font, leading).within(lines).center().into()
}

pub fn seek<'a>(app: &'a App, rail: Rail, height: f32, inks: [Color; 3]) -> El<'a> {
    let pb = &app.pb;
    Seek {
        rail,
        max: pb.duration.max(0.001),
        value: if pb.duration > 0.0 { pb.shown_position() } else { 0.0 },
        run: if app.playing() && pb.duration > 0.0 { pb.speed() } else { 0.0 },
        height,
        inks,
        reel: (rail == Rail::Strip).then(|| cinema::reel(app)).flatten(),
        moved: Box::new(Message::Seek),
        done: Message::SeekDone,
    }
    .into()
}
pub fn time(s: f64) -> String {
    fmt_time(s)
}

pub fn extras(app: &App, w: f32) -> El<'_> {
    extras_in(app, w, app.look.p.ink, app.look.accent)
}
pub fn extras_in(app: &App, w: f32, ink: Color, hot: Color) -> El<'_> {
    use crate::keys::{hint, Act};
    let (l, pb) = (&app.look, &app.pb);
    let b = |n: &'static str, on: bool, tip: &str, msg: Message| {
        tipped_above(l, sign(n, 18.0, if on { hot } else { ink }, hot, msg), tip.to_string())
    };
    let mut r = row![].spacing(0).align_y(Center);
    let youtube =
        pb.now.as_ref().is_some_and(|n| crate::ids::provider_of(&Track(n).id()) == "youtube");
    if w >= 760.0 && youtube {
        r = r.push(tipped_above(l, like(app, 18.0, (ink, hot, hot)), hint("Like", Act::Like)));
    }
    if app.film.there() && w >= 520.0 {
        let on = app.film.showing();
        r = r.push(b("film", on, &hint("Video", Act::Video), Message::Film(film::F::Toggle)));
    }
    if w >= 1240.0 {
        let again = if pb.repeat == "one" { "repeat-one" } else { "repeat" };
        r = r
            .push(b("shuffle", pb.shuffle, &hint("Shuffle", Act::Shuffle), call("toggle_shuffle")))
            .push(b(again, pb.repeat != "off", &hint("Repeat", Act::Repeat), Message::CycleRepeat));
    }
    if w >= 1000.0 {
        let on = app.panel_shown() && !app.panel_lyrics;
        r = r.push(b("queue", on, &hint("Queue", Act::Queue), Message::Panel(false)));
    }
    if !slim(app) {
        let on = app.stage && !app.poster;
        let tip = hint("Now Playing and lyrics", Act::NowPlaying);
        r = r.push(b("mic", on, &tip, Message::Stage(!on)));
    }
    if w >= 1380.0 {
        r = r.push(volume(app, ink, hot));
    }
    r.into()
}

pub fn volume(app: &App, ink: Color, hot: Color) -> El<'_> {
    let (l, pb) = (&app.look, &app.pb);
    let v = pb.volume;
    let own = match face::now() {
        Face::Arcade => Some(Rail::Pixels),
        Face::Comic => Some(Rail::Stripes),
        Face::Cosmos => Some(Rail::Planet),
        Face::Scrapbook => Some(Rail::Squiggle),
        Face::Deco => Some(Rail::Gems { ground: l.p.paper }),
        _ => None,
    };
    let bar: El = match own {
        Some(rail) => Seek {
            rail,
            max: 100.0,
            value: v,
            run: 0.0,
            height: 20.0,
            inks: match face::now() {
                Face::Comic => [face::chord(&l.t, l.accent)[2], hot, ink],
                Face::Deco => [hot, alpha(hot, 0.5), ink],
                Face::Scrapbook => {
                    let c = face::chord(&l.t, l.accent);
                    [c[1], ink, c[2]]
                }
                _ => [hot, alpha(ink, 0.24), ink],
            },
            reel: None,
            moved: Box::new(Message::Volume),
            done: Message::VolumeDone,
        }
        .into(),
        // The same as in the settings, in the colours of where it is.
        None => {
            let hot = match face::now() {
                Face::Pool => pool::basin(l).red,
                Face::Piano => piano::grand(l).brass,
                Face::Departures => departures::port(l).sign,
                _ => hot,
            };
            let inks = crate::widgets::slider::Inks { accent: hot, ink, ..slider_inks(l) };
            crate::widgets::blade(100.0, v, Message::Volume, Message::VolumeDone, inks).into()
        }
    };
    let mute = if v <= 0.0 { "volume-mute" } else { "volume" };
    let mute = sign(mute, 18.0, ink, hot, Message::ToggleMute);
    let mute = tipped_above(l, mute, crate::keys::hint("Mute", crate::keys::Act::Mute));
    row![mute, container(bar).width(84)].spacing(2).align_y(Center).into()
}

pub fn coming(app: &App, n: usize) -> Vec<(usize, &Value)> {
    let from = app.pb.current_index + usize::from(app.pb.now.is_some());
    app.pb.queue_items.iter().enumerate().skip(from).take(n).collect()
}
pub fn tap_next<'a>(app: &'a App, i: usize, face: impl Into<El<'a>>) -> El<'a> {
    let face: El = match app.pb.queue_items.get(i) {
        Some(song) => reachable(app, song, face),
        None => face.into(),
    };
    mouse_area(hovered_row(&app.look, face))
        .on_press(Message::Call("play_index", json!({ "index": i })))
        .interaction(iced::mouse::Interaction::Pointer)
        .into()
}
pub fn to_stage<'a>(content: impl Into<El<'a>>, msg: Message) -> El<'a> {
    mouse_area(content)
        .on_press(msg)
        .on_right_press(Message::NowMenu)
        .interaction(iced::mouse::Interaction::Pointer)
        .into()
}

/// True if the window is too narrow for the whole top bar. The mini player and account buttons then
/// move into the menu.
pub fn tight(app: &App) -> bool {
    face::now() != Face::Lithic && super::home::full_width(app) < 740.0
}

/// As narrow as a phone. What is there twice makes room for words.
pub fn slim(app: &App) -> bool {
    app.size.width < 520.0
}
/// The key back to the song before, in the bar.
pub fn back_key<'a>(app: &App, size: f32, ink: Color, hot: Color) -> El<'a> {
    if slim(app) {
        return space().into();
    }
    sign("previous", size, ink, hot, call("prev_track"))
}

pub fn corner<'a>(app: &'a App, ink: Color, hot: Color) -> El<'a> {
    let mut r = row![].spacing(0).align_y(Center);
    if app.stack.len() > 1 {
        r = r.push(sign("arrow-left", 22.0, ink, hot, Message::Back));
    }
    if !tight(app) {
        r = r
            .push(sign("minimize", 21.0, ink, hot, Message::Mini(super::mini::M::Toggle)))
            .push(sign("account", 22.0, ink, hot, Message::AccountMenu));
    }
    r.push(sign("more", 24.0, ink, hot, Message::OpenMenu(MenuFor::App))).into()
}

pub fn sings(app: &App) -> bool {
    app.lyrics.synced() && !app.lyrics.song.lines.is_empty() && !app.lyrics.loading
}
pub fn sung(app: &App, step: i32, size: f32, font: Font, inks: (Color, Color)) -> Sung {
    let v = Verse::new(
        &app.look,
        app.lyrics.song.clone(),
        app.lyric_pos_ms(),
        app.playing() && app.pb.seek_drag.is_none(),
        false,
        Sing::Stage,
    )
    .pace(app.pb.speed());
    Sung::new(v, step, size, font, inks)
}
pub fn beside_words<'a>(song: impl Into<El<'a>>) -> El<'a> {
    container(song).height(Fill).align_y(Center).into()
}
pub fn lyric_tools<'a>(app: &'a App, ink: Color, hot: Color) -> El<'a> {
    let ly = &app.lyrics;
    let word = |s: String| label(s).size(15.0);
    let nudge = |s: &str, d: i64| {
        container(link(word(s.into()), ink, hot, Message::LyricsNudge(d))).padding([6, 6])
    };
    let mut r = row![].spacing(6).align_y(Center);
    if let Some(d) = ly.doubt().filter(|_| !slim(app)) {
        r = r.push(word(d.into()).color(alpha(ink, ink.a * 0.75)));
    }
    r = r.push(link(word(super::lyrics::credit(ly)), ink, hot, super::lyrics::sources(ly)));
    r.push(space().width(6))
        .push(nudge("\u{2212}", -100))
        .push(link(word(super::lyrics::offset(ly.offset_ms)), ink, hot, Message::LyricsNudge(0)))
        .push(nudge("+", 100))
        .push(sign("card", 21.0, ink, hot, Message::Card(super::card::C::Open)))
        .into()
}
pub fn verses(app: &App) -> El<'_> {
    super::lyrics::view(app, Sing::Stage)
}

pub fn chosen(app: &App, h: f32) -> Option<El<'_>> {
    chosen_in(app, h, (app.look.accent, app.look.p.sun))
}
pub fn chosen_in(app: &App, h: f32, (ink, hot): (Color, Color)) -> Option<El<'_>> {
    let mut pic = app.viz.picture(app.hero_live(), ink, hot, None);
    pic.shape = app.viz.face?;
    Some(pic.view(h))
}

pub fn small(app: &App) -> Top {
    let mut t = top_song(app);
    if app.pb.now.is_none() && !matches!(t.play, Message::PlayCard(_)) {
        t.title = "Nothing playing".into();
        t.by = "Duskytunes is ready".into();
    }
    t
}
pub fn grip<'a>(content: impl Into<El<'a>>) -> El<'a> {
    super::mini::draggable(content)
}
pub fn enlarge<'a>(ink: Color, hot: Color) -> El<'a> {
    sign("rail-expand", 17.0, ink, hot, Message::Mini(super::mini::M::Toggle))
}

#[cfg(test)]
mod tests {
    use super::{apart, plain};

    #[test]
    fn neighbours_get_different_pictures() {
        assert_eq!(apart([3, 3, 9, 3].into_iter(), 4), [3, 0, 1, 2]);
        let more = apart([5; 9].into_iter(), 4);
        assert!((0..4).all(|k| more.iter().filter(|m| **m == k).count() >= 2));
    }

    #[test]
    fn a_headline_leaves_the_guests_out() {
        assert_eq!(plain("Instant Crush (feat. Julian Casablancas)"), "Instant Crush");
        assert_eq!(plain("Song [ft. Someone] (Live)"), "Song (Live)");
        assert_eq!(plain("Defeated"), "Defeated");
        assert_eq!(plain("(With Teeth)"), "(With Teeth)");
    }
}

#[cfg(test)]
mod length_tests {
    use super::{deep, letters};

    #[test]
    fn wide_letters_count_as_wide() {
        assert_eq!(letters("Back To Black", 0.5), (13.0, 5.0));
        // Korean words stay whole, Japanese ones may break anywhere.
        assert_eq!(letters("아이와 나의", 0.5), (11.0, 6.0));
        assert_eq!(letters("打上花火", 0.5), (8.0, 2.0));
        assert_eq!(letters("", 0.5), (1.0, 1.0));
        assert!(deep("تاجدار") && !deep("Creep"));
    }
}
