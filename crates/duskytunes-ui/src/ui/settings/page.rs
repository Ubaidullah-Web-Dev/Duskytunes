//! What the settings page looks like. Everything on it is an `Item` in a `Group`, so the search can
//! go through all of them.

use super::*;
use crate::keys::{self, Act};
use crate::theme::alpha;
use crate::ui::film::Shown;
use crate::ui::float::{choose, segments};
use crate::ui::keycaps;
use crate::widgets::pill::pill as marker;
use iced::widget::{column, mouse_area, stack};
use iced::Border;

/// Key, name, icon, and one line about it.
pub(super) const SECTIONS: [(&str, &str, &str, &str); 9] = [
    ("look", "Look", "theatre", "Interface, colours, size and motion"),
    ("sound", "Sound and playback", "sound", "Quality, crossfade and what plays next"),
    ("lyrics", "Lyrics and video", "mic", "Where words and pictures come from"),
    ("library", "Library and files", "library", "Your folders, files and playlists"),
    ("accounts", "Accounts", "account", "YouTube Music, Spotify, SoundCloud and TIDAL"),
    ("desktop", "Desktop", "dashboard", "Tray, start-up and Discord"),
    ("keys", "Keyboard", "keyboard", "Choose which key does what"),
    ("advanced", "Advanced", "settings", "Network, storage and problem solving"),
    ("about", "About", "info", "Version, updates and shortcuts"),
];

/// Other pages still ask for sections by their old names.
pub(super) fn section(k: &str) -> &'static str {
    let k = match k {
        "general" | "" => "look",
        "playback" | "audiophile" => "sound",
        "downloads" | "local" | "playlists" => "library",
        "account" => "accounts",
        "data" | "diagnostics" => "advanced",
        k => k,
    };
    SECTIONS.iter().find(|s| s.0 == k).map_or("look", |s| s.0)
}

enum Body<'a> {
    /// The control stands to the right of the words.
    Side(El<'a>),
    /// It needs the whole width and stands below them.
    Under(El<'a>),
    /// No words at all.
    Bare(El<'a>),
}
struct Item<'a> {
    name: String,
    desc: String,
    /// More words the search should find it by.
    also: &'static str,
    body: Body<'a>,
    /// What a click anywhere on the row does.
    click: Option<Message>,
    /// Lights up under the pointer.
    lit: bool,
}
struct Group<'a> {
    title: &'static str,
    items: Vec<Item<'a>>,
}

fn item<'a>(name: &str, desc: impl Into<String>, body: Body<'a>) -> Item<'a> {
    let lit = !matches!(body, Body::Bare(_));
    Item { name: name.into(), desc: desc.into(), also: "", body, click: None, lit }
}
impl Item<'_> {
    fn also(mut self, words: &'static str) -> Self {
        self.also = words;
        self
    }
    /// For a whole gallery or list, which is too large to light up.
    fn unlit(mut self) -> Self {
        self.lit = false;
        self
    }
    fn matches(&self, group: &str, find: &str) -> bool {
        let all = format!("{} {} {} {group}", self.name, self.desc, self.also).to_lowercase();
        find.split_whitespace().all(|w| all.contains(w))
    }
}
fn group<'a>(title: &'static str, items: Vec<Item<'a>>) -> Group<'a> {
    Group { title, items }
}

fn flip<'a>(l: &Look, name: &str, desc: impl Into<String>, on: bool, msg: Set) -> Item<'a> {
    let msg = Message::Set(msg);
    let body = Body::Side(toggle(l, on, msg.clone()));
    Item { click: Some(msg), ..item(name, desc, body) }
}
fn press(act: Act, what: &str) -> String {
    match crate::keys::key_of(act).as_str() {
        "" => String::new(),
        key => format!("Press {key} {what}"),
    }
}
/// A setting of the daemon that is on or off.
fn switch<'a>(app: &App, key: &'static str, usual: bool, name: &str, desc: &str) -> Item<'a> {
    let on = match app.setting(key) {
        "" => usual,
        v => v == "true",
    };
    flip(&app.look, name, desc, on, Set::Put(key, tf(!on)))
}

type Choice = (String, bool, Message);
fn choices(
    all: &[(&'static str, &str)],
    now: &str,
    msg: impl Fn(&'static str) -> Set,
) -> Vec<Choice> {
    all.iter().map(|(k, name)| (name.to_string(), now == *k, Message::Set(msg(k)))).collect()
}
/// A drop-down list. Its button shows what is chosen.
fn list<'a>(l: &Look, all: Vec<Choice>) -> El<'a> {
    let now = all.iter().find(|c| c.1).map_or("Choose", |c| c.0.as_str()).to_string();
    choose(l, &now, all)
}

/// Below this width the sections are a row on top.
const SLIM: f32 = 900.0;

/// Scrolls that row to the open section.
pub fn show_place(section: &str) -> iced::Task<Message> {
    let i = SECTIONS.iter().position(|x| x.0 == section).unwrap_or(0);
    let x = i as f32 / (SECTIONS.len() - 1) as f32;
    let to = iced::widget::scrollable::RelativeOffset { x, y: 0.0 };
    iced::widget::operation::snap_to("settings-places", to)
}

pub fn view(app: &App) -> El<'_> {
    let l = &app.look;
    let s = &app.settings;
    let slim = app.size.width < SLIM;
    let find = s.find.trim().to_lowercase();
    let search = row![
        icon("search", fs::MD).color(l.ink_muted()),
        field(
            l,
            "settings-search",
            "Find a setting",
            &s.find,
            fs::MD,
            |q| Message::Set(Set::Find(q)),
            Message::Noop
        )
    ]
    .spacing(8)
    .align_y(Center);
    let search = typed(l, boxed(l, search.into()).width(Fill));
    let places = SECTIONS.iter().map(|(k, name, glyph, _)| {
        place(
            l,
            name,
            glyph,
            s.section == *k && find.is_empty(),
            slim,
            Message::Set(Set::Section(k)),
        )
    });

    let (key, name, about) = SECTIONS
        .iter()
        .find(|x| x.0 == s.section)
        .map_or(("look", "Look", ""), |x| (x.0, x.1, x.3));
    let mut col = column![].spacing(if face::now() == Face::Minimal { 34 } else { 26 });
    if !s.loaded {
        col = col.push(small(l, "Loading\u{2026}"));
    } else if find.is_empty() {
        col = col.push(head(l, name, about));
        for g in groups(app, key) {
            col = col.push(card(app, g.title, g.items));
        }
    } else {
        col = col.push(head(l, "Search", "Settings from every section"));
        let mut any = false;
        for (k, name, ..) in SECTIONS {
            let mut hits = Vec::new();
            for g in groups(app, k) {
                let title = g.title;
                hits.extend(g.items.into_iter().filter(|i| i.matches(title, &find)));
            }
            if !hits.is_empty() {
                any = true;
                col = col.push(card(app, name, hits));
            }
        }
        if !any {
            col = col.push(small(l, "Nothing by that name. Try a shorter word."));
        }
    }
    let shown = if find.is_empty() { key } else { "search" };
    let page = crate::widgets::arrive(("settings", shown), (0.0, 22.0), Some(l.p.paper), col);
    let sides = if slim { 16.0 } else { 28.0 };
    let page = container(page).max_width(900).padding(pad(18.0, sides, 72.0, sides));
    // In a window the page begins where the list of places ends.
    let page = match face::now() {
        Face::Desktop => container(page).width(Fill),
        _ => container(page).center_x(Fill),
    };
    let page = scroll_bare(l, "page", page);
    if slim {
        let bar = iced::widget::scrollable(row(places).spacing(4))
            .id("settings-places")
            .direction(iced::widget::scrollable::Direction::Horizontal(
                iced::widget::scrollable::Scrollbar::hidden(),
            ))
            .width(Fill);
        let top = column![search, bar].spacing(8).padding(pad(10.0, 16.0, 6.0, 16.0));
        return column![top, hline(l.line_soft()), page].height(Fill).into();
    }
    let size = if face::now() == Face::Arcade { 20.0 } else { fs::XL + 6.0 };
    let title = label("Settings").font(theme::display()).size(theme::head(size)).color(l.p.ink);
    let rail = column![title, space().height(6), search, space().height(8)]
        .extend(places)
        .spacing(4)
        .padding(pad(14.0, 12.0, 12.0, 12.0));
    // Wide letters.
    let wide = if face::now() == Face::Blueprint { 262 } else { 236 };
    row![container(rail).width(wide), page].height(Fill).into()
}

fn head<'a>(l: &Look, name: &str, about: &str) -> El<'a> {
    let size = match face::now() {
        Face::Arcade => 26.0,
        Face::Comic => 48.0,
        Face::Metro | Face::Cosmos | Face::Deco => 46.0,
        Face::Scrapbook => 72.0,
        Face::Desktop => 32.0,
        Face::Cinema => 48.0,
        Face::Summit => 50.0,
        Face::Piano => 50.0,
        Face::Departures => 54.0,
        Face::Pool => 54.0,
        Face::Gallery => 62.0,
        Face::Mercury => 60.0,
        Face::Dither => 56.0,
        Face::Blueprint => 42.0,
        Face::Cards => 44.0,
        Face::Prix => 50.0,
        Face::Chrono => 42.0,
        _ => 38.0,
    };
    column![
        label(name).font(theme::display()).size(theme::head(size)).color(l.p.ink).fill(),
        label(about).size(fs::MD).color(l.ink_muted()).fill()
    ]
    .spacing(6)
    .into()
}

/// A section in the list on the left, or in the row on top of a narrow window.
fn place<'a>(
    l: &Look,
    name: &str,
    glyph: &'static str,
    on: bool,
    slim: bool,
    msg: Message,
) -> El<'a> {
    let f = face::now();
    let (accent, ink, dim) = (l.accent, l.p.ink, l.ink_muted());
    let loud = face::chord(&l.t, accent)[2];
    // The marker, and the colour of the words on it.
    let (back, on_it, line, bar) = match f {
        Face::Lithic => (accent, l.on_accent(accent), border(accent, 0.0, l.radius()), false),
        Face::Material => (alpha(accent, 0.24), ink, border(accent, 0.0, 20.0), false),
        Face::Glass => (alpha(ink, 0.18), ink, border(alpha(ink, 0.25), 1.0, 18.0), false),
        Face::Arcade => (loud, face::on(loud), Border::default(), false),
        Face::Comic => (loud, face::on(loud), border(Color::BLACK, 1.0, 0.0), false),
        Face::Ink => (accent, ink, border(accent, 0.0, 2.0), true),
        Face::Metro => (ink, l.p.paper, border(ink, 0.0, 20.0), false),
        Face::Cinema => (ink, l.p.paper, border(ink, 0.0, 2.0), false),
        Face::Summit => {
            let (ground, on_it) = filled(l);
            (ground, on_it, border(ground, 0.0, 3.0), false)
        }
        Face::Piano => {
            let (ground, on_it) = filled(l);
            (ground, on_it, border(ground, 0.0, 5.0), false)
        }
        Face::Departures => {
            let (ground, on_it) = filled(l);
            (ground, on_it, border(ground, 0.0, 6.0), false)
        }
        Face::Pool => (accent, l.on_accent(accent), border(accent, 0.0, 12.0), false),
        Face::Gallery => (ink, l.p.paper, border(ink, 0.0, 1.0), false),
        Face::Mercury => (ink, l.p.paper, border(ink, 0.0, 22.0), false),
        Face::Dither => (accent, l.on_accent(accent), border(accent, 0.0, 0.0), false),
        Face::Blueprint => (ink, l.p.paper, border(ink, 0.0, 0.0), false),
        Face::Cards => {
            use crate::ui::faces::cards::{black, paper};
            (paper(l), black(l), border(accent, 0.0, 6.0), false)
        }
        Face::Prix => (accent, l.on_accent(accent), border(accent, 0.0, 1.0), false),
        Face::Chrono => (alpha(accent, 0.16), ink, border(alpha(accent, 0.7), 1.2, 9.0), false),
        Face::Cosmos => (alpha(accent, 0.13), accent, border(alpha(accent, 0.7), 1.0, 20.0), false),
        Face::Scrapbook => {
            (crate::ui::faces::scrapbook::marker(l), ink, border(accent, 0.0, 2.0), false)
        }
        Face::Deco => {
            (alpha(accent, 0.14), accent, border(alpha(accent, 0.8), 1.0, face::steps(5.0)), false)
        }
        Face::Minimal | Face::Magazine => (accent, ink, Border::default(), true),
        Face::Desktop => {
            (crate::ui::faces::desktop::select(l), Color::WHITE, Border::default(), false)
        }
    };
    let c = if on { on_it } else { dim };
    let mut words = label(name).size(fs::MD).color(c);
    if on {
        words = words.font(theme::bold());
    }
    if !slim {
        words = words.fill();
    }
    let mut r = row![].spacing(12).align_y(Center);
    if !matches!(f, Face::Minimal | Face::Magazine) {
        r = r.push(icon(glyph, fs::LG).color(if on && bar { accent } else { c }));
    }
    let b = button(container(r.push(words)).height(Fill).align_y(Center))
        .padding([0, 14])
        .width(if slim { iced::Shrink } else { Fill })
        .height(40)
        .on_press(msg)
        .style(move |_, _| looks::Style { text_color: c, ..looks::Style::default() });
    if !on {
        return hovered_row(l, b);
    }
    let m = marker("settings", back, line);
    let m: El = match (bar, slim) {
        (true, true) => container(m.height(3)).height(Fill).align_y(iced::Bottom).into(),
        (true, false) => container(m).width(3).height(Fill).padding([8, 0]).into(),
        _ => m.into(),
    };
    stack![b].push_under(m).into()
}

/// What colour the tiles of Material have.
fn tile(l: &Look) -> Color {
    alpha(l.accent, if l.paper_dark() { 0.09 } else { 0.07 })
}
/// The surface under a group of things. `tiles`: they bring their own. `n` makes torn paper differ.
pub fn surface<'a>(
    l: &Look,
    n: usize,
    tiles: bool,
    body: container::Container<'a, Message>,
) -> El<'a> {
    // What is inside keeps its own distance from the edge.
    let body = container(body).width(Fill);
    let dark = l.paper_dark();
    let edge = |color, width: f32, radius: f32| Border { color, width, radius: radius.into() };
    let black = if dark { Color::BLACK } else { l.p.ink };
    let (paper, lift, ink) = (l.p.paper, l.p.paper_lift, l.p.ink);
    let hard = move |by: f32| Shadow {
        color: alpha(black, 0.9),
        offset: iced::Vector::new(by, by),
        blur_radius: 0.0,
    };
    match face::now() {
        Face::Lithic => body.style(plate(lift, l.line(), l.slab())).into(),
        Face::Material if tiles => body.into(),
        Face::Material => body.style(plate_bare(tile(l), 24.0)).into(),
        Face::Minimal => column![hline(l.p.ink), body].into(),
        Face::Magazine => {
            column![container(space()).width(Fill).height(4).style(bg(l.p.ink)), body].into()
        }
        Face::Glass => {
            let back = alpha(l.p.ink, if dark { 0.09 } else { 0.05 });
            body.style(plate(back, alpha(l.p.ink, 0.18), 28.0)).into()
        }
        Face::Arcade => {
            body.padding(4).style(move |_| fill_style(paper, edge(ink, 4.0, 0.0))).into()
        }
        Face::Comic => body
            .padding(3)
            .style(move |_| container::Style {
                shadow: hard(6.0),
                ..fill_style(lift, edge(black, 3.0, 0.0))
            })
            .into(),
        Face::Ink => body.style(plate(alpha(lift, 0.7), alpha(ink, 0.16), 8.0)).into(),
        Face::Metro => body.style(plate_bare(lift, 6.0)).into(),
        Face::Summit => {
            let line = alpha(l.p.ink, if l.paper_dark() { 0.16 } else { 0.12 });
            body.style(plate(alpha(lift, 0.94), line, 5.0)).into()
        }
        Face::Piano => {
            let g = crate::ui::faces::piano::grand(l);
            let line = alpha(g.brass, if g.night { 0.26 } else { 0.4 });
            body.style(plate(alpha(lift, 0.94), line, 7.0)).into()
        }
        Face::Departures => {
            let line = alpha(ink, if l.paper_dark() { 0.14 } else { 0.1 });
            body.style(plate(alpha(lift, 0.96), line, 9.0)).into()
        }
        Face::Pool => {
            let g = crate::ui::faces::pool::basin(l);
            body.style(plate(alpha(lift, 0.94), alpha(g.edge, 0.9), 16.0)).into()
        }
        Face::Gallery => {
            let g = crate::ui::faces::gallery::hall(l);
            container(body.style(plate_bare(alpha(lift, 0.9), 0.0)))
                .style(plate(lift, g.frame, 0.0))
                .padding(1)
                .into()
        }
        Face::Mercury => body.style(plate_bare(alpha(lift, 0.75), 26.0)).into(),
        Face::Dither => {
            crate::ui::faces::dither::based(l, body.style(plate_bare(alpha(lift, 0.72), 0.0)))
        }
        Face::Blueprint => {
            let inside = body.style(plate_bare(Color::TRANSPARENT, 0.0));
            let framed = crate::ui::faces::blueprint::margin(l, inside, 5.0);
            container(framed).style(plate(alpha(lift, 0.8), alpha(ink, 0.7), 0.0)).into()
        }
        Face::Cards => {
            let inside = body.style(plate_bare(Color::TRANSPARENT, 0.0));
            let framed = crate::ui::faces::cards::corners(l, 1, inside, 7.0);
            container(framed).style(plate_bare(alpha(lift, 0.8), 12.0)).into()
        }
        Face::Prix => {
            let band = crate::ui::faces::prix::band(l, 6.0);
            column![band, body.style(plate_bare(lift, 0.0))].into()
        }
        Face::Chrono => {
            let track = crate::ui::faces::chrono::minutes(l, 10.0);
            let edge = plate(lift, alpha(ink, 0.2), 10.0);
            container(column![track, body]).width(Fill).style(edge).into()
        }
        Face::Cinema => {
            let edge = crate::ui::faces::cinema::holes(l, 8.0);
            column![edge, body.style(plate_bare(lift, 0.0))].into()
        }
        Face::Cosmos => {
            let back = plate_bare(alpha(lift, 0.8), 0.0);
            container(crate::ui::faces::cosmos::framed(l, body)).style(back).into()
        }
        Face::Deco => {
            let line = plate(lift, alpha(l.accent, 0.4), face::steps(12.0));
            let rim = plate(Color::TRANSPARENT, alpha(l.accent, 0.85), face::steps(12.0));
            container(body.padding([4, 6]).style(line)).padding(5).style(rim).into()
        }
        Face::Desktop => {
            let grey = crate::ui::faces::desktop::grey(l);
            body.padding(4).style(move |_| fill_style(grey, edge(ink, 2.0, face::RAISED))).into()
        }
        Face::Scrapbook => {
            let body = body.padding(pad(16.0, 0.0, 14.0, 0.0));
            crate::ui::faces::scrapbook::card(l, n, body)
        }
    }
}

/// The items of a group on one surface.
fn card<'a>(app: &'a App, title: &'a str, items: Vec<Item<'a>>) -> El<'a> {
    let l = &app.look;
    let f = face::now();
    let n = items.len();
    let side = match f {
        Face::Minimal => 0.0,
        // Room for the bar at the edge.
        Face::Magazine => 14.0,
        Face::Material | Face::Glass => 22.0,
        _ => 18.0,
    };
    // Material has a tile for every item. The others draw a line between them.
    let tiles = f == Face::Material;
    let tile = tile(l);
    let rows = items.into_iter().enumerate().map(|(i, it)| {
        let r = line(l, it, side, ends(l, i == 0, i + 1 == n));
        if tiles {
            let (big, little) = (24.0, 6.0);
            let (top, end) =
                (if i == 0 { big } else { little }, if i + 1 == n { big } else { little });
            let round = iced::border::Radius::default().top(top).bottom(end);
            return container(r).width(Fill).style(plate_bare(tile, round)).into();
        }
        if i + 1 == n {
            return r;
        }
        let rule = container(hline(if f == Face::Comic || f == Face::Arcade {
            alpha(l.p.ink, 0.35)
        } else {
            l.line_soft()
        }));
        column![r, rule.padding([0.0, side])].into()
    });
    let body = container(column(rows).spacing(if tiles { 4 } else { 0 })).width(Fill);
    let body = surface(l, title.len(), tiles, body);
    let name = if matches!(f, Face::Cosmos | Face::Deco | Face::Chrono) {
        label(title).font(theme::display()).size(27.0)
    } else if f == Face::Cinema {
        label(title.to_uppercase()).font(theme::display()).size(32.0)
    } else if f == Face::Summit {
        label(title).font(theme::display()).size(22.0)
    } else if f == Face::Piano {
        label(title).font(theme::display()).size(27.0)
    } else if f == Face::Departures {
        label(title).font(theme::display()).size(29.0)
    } else if f == Face::Pool {
        label(title).font(theme::display()).size(25.0)
    } else if f == Face::Gallery {
        label(title).font(theme::display()).size(28.0)
    } else if f == Face::Mercury {
        label(title).font(face::CHROME_LIGHT).size(22.0)
    } else if f == Face::Dither {
        label(title).font(theme::display()).size(31.0)
    } else if f == Face::Blueprint {
        label(title).font(theme::display()).size(22.0)
    } else if f == Face::Cards {
        label(title).font(theme::display()).size(26.0)
    } else if f == Face::Prix {
        label(title).font(theme::display()).size(30.0)
    } else if f == Face::Scrapbook {
        label(title).font(theme::display()).size(48.0)
    } else {
        label(title).font(theme::bold()).size(fs::LG)
    };
    let name =
        name.color(if matches!(f, Face::Material | Face::Deco) { l.accent } else { l.p.ink });
    if f == Face::Metro {
        // Every group is a line of its own, with its letter.
        let first = title.chars().next().map_or(0, char::len_utf8);
        let c = face::chord(&l.t, l.accent)[title.len() % 6];
        let line = container(space()).width(Fill).height(8).style(plate_bare(c, 4.0));
        let name = name.size(fs::XL).fill();
        let head = row![crate::ui::faces::line_sign(&title[..first], c, 32.0), name];
        return column![head.spacing(12).align_y(Center), line, body].spacing(10).into();
    }
    column![name, body].spacing(if f == Face::Comic { 12 } else { 10 }).into()
}

/// The corners of the highlight in a row that is the first or the last of its panel.
fn ends(l: &Look, first: bool, last: bool) -> (f32, f32) {
    let (panel, between) = match face::now() {
        Face::Lithic => (l.slab(), 0.0),
        Face::Material => (24.0, 6.0),
        Face::Glass => (28.0, l.radius()),
        Face::Ink => (8.0, l.radius()),
        Face::Metro => (6.0, l.radius()),
        Face::Summit => (5.0, l.radius()),
        Face::Piano => (7.0, l.radius()),
        Face::Departures => (9.0, l.radius()),
        Face::Pool => (16.0, l.radius()),
        Face::Mercury => (26.0, 14.0),
        Face::Cards => (7.0, 7.0),
        // The scale of minutes lies above the first row.
        Face::Chrono => return (l.radius(), if last { 10.0 } else { l.radius() }),
        _ => (l.radius(), l.radius()),
    };
    (if first { panel } else { between }, if last { panel } else { between })
}

fn line<'a>(l: &Look, it: Item<'a>, side: f32, ends: (f32, f32)) -> El<'a> {
    let mut words = column![].spacing(3).width(Fill);
    if !it.name.is_empty() {
        words = words.push(title(l, it.name));
    }
    if !it.desc.is_empty() {
        words = words.push(small(l, it.desc));
    }
    let body: El = match it.body {
        Body::Side(control) => row![words, control].spacing(20).align_y(Center).into(),
        Body::Under(control) => column![words, control].spacing(12).into(),
        Body::Bare(control) => control,
    };
    let body = container(body).width(Fill).padding([14.0, side.max(4.0)]);
    match it.click {
        Some(msg) => mouse_area(firm_row(l, body, ends, false))
            .on_press(msg)
            .interaction(iced::mouse::Interaction::Pointer)
            .into(),
        None if it.lit => firm_row(l, body, ends, true),
        None => body.into(),
    }
}

fn groups<'a>(app: &'a App, section: &str) -> Vec<Group<'a>> {
    match section {
        "sound" => sound(app),
        "lyrics" => lyrics(app),
        "library" => library(app),
        "accounts" => accounts(app),
        "desktop" => desktop(app),
        "keys" => shortcuts(app),
        "advanced" => advanced(app),
        "about" => about(app),
        _ => look(app),
    }
}

// --- look ---------------------------------------------------------------------------------------

fn look(app: &App) -> Vec<Group<'_>> {
    let l = &app.look;
    let s = &app.settings;
    let worn = face::now();
    let own = app.prefs.own_colours();
    let across = columns(app);
    let previews = bento(app, across);
    let mut out = vec![group(
        "Interface",
        vec![Item { also: "theme skin layout", ..item("", "", Body::Bare(previews)) }],
    )];

    let colours = [("own", "Its own"), ("skin", "My skin")];
    let key = app.prefs.colours_key();
    let now = if own { "own" } else { "skin" };
    let tones = [("system", "Follow the desktop"), ("light", "Light"), ("dark", "Dark")];
    let (tone_key, tone) = if own {
        ("interfaceTone", app.prefs.interface_tone())
    } else {
        ("themeMode", app.prefs.theme_mode())
    };
    let album = app.prefs.get("albumColors").and_then(Value::as_bool).unwrap_or(false);
    let mut paint = vec![
        item(
            "Colours",
            format!("Wear the colours made for {}, or those of a skin.", worn.name()),
            Body::Side(segments(
                l,
                "set-colours",
                choices(&colours, now, |k| Set::Pref(key, json!(k))),
            )),
        )
        .also("palette theme"),
        item(
            "Light or dark",
            press(Act::Tone, "anywhere to switch."),
            Body::Side(segments(
                l,
                "set-tone",
                choices(&tones, &tone, |k| Set::Pref(tone_key, json!(k))),
            )),
        )
        .also("theme mode night day"),
        flip(
            l,
            "Colours from the album cover",
            "The window takes on the colours of the song that plays.",
            album,
            Set::Pref("albumColors", json!(!album)),
        ),
    ];
    if !own {
        paint.insert(1, skins(app));
    }
    out.push(group("Colours", paint));

    if worn == Face::Lithic {
        let choice = app.statue_choice();
        let mut all = vec![("", "By itself"), ("each", "One for each song")];
        all.extend(crate::stone::FIGURES.iter().map(|f| (f.key, f.name)));
        all.push(("cover", "Album cover and video"));
        let all = all.into_iter().map(|(k, n)| (n.into(), choice == k, Message::StatueIs(k)));
        out.push(group(
            "Home",
            vec![item(
                "Who stands on Home",
                "A statue, or the cover of the song with its video. ".to_string()
                    + &press(Act::Statue(false), "to go through them."),
                Body::Side(list(l, all.collect())),
            )
            .also("statue cover video")],
        ));
    }

    let scale = if app.setting("ui_scale").is_empty() { "110" } else { app.setting("ui_scale") };
    let scales = ["80", "90", "100", "110", "120", "130", "140"]
        .map(|n| (format!("{n}%"), scale == n, Message::Set(Set::Put("ui_scale", n.into()))));
    let factor = app.prefs.scroll_factor();
    let round = |v: f64| json!((v * 10.0).round() / 10.0);
    let speed = track(
        l,
        4.5,
        factor as f64 - 0.5,
        move |v| Message::Set(Set::Drag("scrollFactor", round(v + 0.5))),
        Message::Set(Set::SavePrefs),
    );
    let speed = row![
        container(speed).width(200),
        container(label(format!("{factor:.1}x")).size(fs::MD).color(l.p.ink)).width(38)
    ];
    let moves = app.prefs.animations();
    let still = app.setting("low_resource_mode") == "true";
    out.push(group(
        "Size and motion",
        vec![
            item("Size", "Of everything in the window.", Body::Side(list(l, scales.into())))
                .also("interface scale zoom"),
            item("Scroll speed", "", Body::Side(speed.spacing(12).align_y(Center).into()))
                .also("wheel trackpad factor"),
            flip(
                l,
                "Animations",
                if still {
                    "Off, because low resource mode is on."
                } else {
                    "Menus, pages and lyrics move."
                },
                moves && !still,
                Set::Animations(!moves),
            )
            .also("motion transitions"),
        ],
    ));
    if !s.skin_error.is_empty() {
        out[1].items.push(item("", "", Body::Bare(prose(s.skin_error.clone(), fs::SM, l.p.alert))));
    }
    out
}

/// How the tiles of the interfaces lie: how wide each one in a row is, in columns. `Tall` is a large
/// one beside two rows of two small ones, on the left or on the right.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Tiles {
    Row(&'static [u16]),
    Tall(bool),
}
impl Tiles {
    fn holds(self) -> usize {
        match self {
            Tiles::Row(all) => all.len(),
            Tiles::Tall(_) => 5,
        }
    }
}
/// Uneven on purpose, and full to the last row for any number of tiles.
fn tiled(n: usize, across: usize) -> Vec<Tiles> {
    use Tiles::{Row, Tall};
    let (all, rest): (&[Tiles], &[Tiles]) = match across {
        4 => (
            &[Tall(false), Row(&[1, 1, 2]), Row(&[1, 1, 1, 1]), Tall(true), Row(&[3, 1])],
            &[Row(&[4]), Row(&[1, 3]), Row(&[1, 2, 1]), Row(&[1, 1, 1, 1])],
        ),
        2 => (&[Row(&[2]), Row(&[1, 1]), Row(&[1, 1])], &[Row(&[2])]),
        _ => (&[Row(&[1])], &[]),
    };
    let (mut out, mut left) = (Vec::new(), n);
    for t in all.iter().cycle() {
        if left == 0 {
            break;
        }
        // One alone in the last row would be far too wide next to the others.
        let fits = t.holds() <= left && (across < 4 || left - t.holds() != 1);
        let t = if fits { *t } else { rest[left.min(rest.len()) - 1] };
        left -= t.holds();
        out.push(t);
    }
    out
}

/// As many in a row as fit.
fn columns(app: &App) -> usize {
    match app.size.width - if app.panel_shown() { 340.0 } else { 0.0 } {
        w if w >= 1240.0 => 4,
        w if w >= 760.0 => 2,
        _ => 1,
    }
}

fn bento(app: &App, across: usize) -> El<'_> {
    const GAP: f32 = 14.0;
    const LOW: f32 = 104.0;
    let worn = face::now();
    // How wide a column is, more or less: only the gaps next to it depend on it.
    let all = (app.size.width - 330.0).clamp(300.0, 816.0);
    let one = (all - GAP * (across as f32 - 1.0)) / across as f32;
    let mut faces = Face::ALL.into_iter();
    let mut card = |tall: f32| {
        let f = faces.next().unwrap_or_default();
        face_card(app, f, f == worn, tall)
    };
    let mut col = column![].spacing(GAP);
    for t in tiled(Face::ALL.len(), across) {
        col = match t {
            Tiles::Row(all) => col.push(
                row(all.iter().map(|w| {
                    // A wide one also has the gaps it covers, so that the columns stay in line.
                    let own = one * *w as f32 + GAP * (*w - 1) as f32;
                    let wide = iced::Length::FillPortion((own * 10.0) as u16);
                    container(card(LOW)).width(wide).into()
                }))
                .spacing(GAP),
            ),
            Tiles::Tall(right) => {
                let high = 2.0 * LOW + GAP + card_words();
                let mut some =
                    |tall: f32, n: usize| -> Vec<El<'_>> { (0..n).map(|_| card(tall)).collect() };
                let first = if right { Vec::new() } else { some(high, 1) };
                let two = [some(LOW, 2), some(LOW, 2)].map(|t| row(t).spacing(GAP).into());
                let small = column(two).spacing(GAP).width(Fill);
                let large = first.into_iter().chain(if right { some(high, 1) } else { Vec::new() });
                let large = column(large).width(Fill);
                col.push(if right { row![small, large] } else { row![large, small] }.spacing(GAP))
            }
        };
    }
    col.into()
}

fn skins(app: &App) -> Item<'_> {
    let l = &app.look;
    let s = &app.settings;
    let across = columns(app).min(3);
    // Two rows, and the way to the rest.
    let few = 2 * across.max(2) - 1;
    let skin = app.prefs.skin();
    let pick = |id: &str| Message::Set(Set::Pref("skin", json!(id)));
    let desk = "Your Dusky desktop and its wallpaper.";
    let own = [s.desk.unwrap_or(l.p)];
    let mut cards =
        vec![skin_card(l, "System", desk, &own, 8.0, "", skin == "system", pick("system"))];
    let chosen = s.skins.iter().position(|f| f.id == skin);
    for (i, f) in s.skins.iter().enumerate() {
        // The chosen one is always there, in the last place if it comes later.
        let last = chosen.filter(|c| *c >= few).unwrap_or(few - 1);
        if !s.all_skins && i >= few - 1 && i != last {
            continue;
        }
        let made = f.manifest.get("generated");
        let made = made.is_some_and(|g| !matches!(g, Value::Null | Value::Bool(false)));
        let badge = match f.source {
            _ if made => "Generated".into(),
            "shipped" => String::new(),
            other => sentence(&other.to_uppercase()),
        };
        let about = match text(&f.manifest, "description") {
            "" => text(&f.manifest, "author"),
            about => about,
        };
        let on = skin == f.id;
        cards.push(skin_card(l, &f.name, about, &f.palettes(), f.round(), &badge, on, pick(&f.id)));
    }
    let mut rows = column![].spacing(12);
    let mut cards = cards.into_iter().peekable();
    while cards.peek().is_some() {
        rows = rows.push(row(cards.by_ref().take(across)).spacing(12));
    }
    let mut col = column![rows].spacing(12);
    let mode = app.prefs.theme_mode();
    match chosen.map(|i| &s.skins[i]) {
        None if skin != "system" => {
            let m = format!("Skin \u{201c}{skin}\u{201d} is not installed; showing Paper.");
            col = col.push(prose(m, fs::SM, l.p.alert));
        }
        Some(f) if mode != "system" && !f.has_mode(&mode) => {
            let other = if mode == "dark" { "light" } else { "dark" };
            col = col.push(faint(l, format!("This skin has no {mode} mode; showing its {other}.")));
        }
        _ => {}
    }
    let mut tools = Vec::new();
    if s.skins.len() > few {
        let words = if s.all_skins {
            "Show fewer".to_string()
        } else {
            format!("Show all {}", s.skins.len() + 1)
        };
        tools.push(btn(l, None, &words, false, Message::Set(Set::AllSkins)));
    }
    tools.extend([
        btn(l, Some("add"), "New from these colours", false, Message::Set(Set::Fork)),
        btn(l, Some("folder"), "Open folder", false, Message::Set(Set::OpenSkins)),
        btn(l, Some("repeat"), "Reload", false, Message::ThemeChanged),
        link(l, "Guide", &format!("{REPO}/blob/main/docs/SKINS.md")),
    ]);
    col = col.push(wrapped(tools, 8.0));
    if let Some(name) = &s.fork {
        let f = field(
            l,
            "fork",
            "my-skin-name",
            name,
            fs::MD,
            |n| Message::Set(Set::ForkName(n)),
            Message::Set(Set::ForkCreate),
        );
        let go = btn(l, None, "Create", true, Message::Set(Set::ForkCreate));
        col = col.push(row![typed(l, boxed(l, f).max_width(320)), go].spacing(8));
    }
    let about = "The palette of the window. System follows your Dusky desktop and its wallpaper. "
        .to_string()
        + &press(Act::Colours(false), "to go through them.");
    item("Skin", about, Body::Under(col.into())).also("theme matugen palette").unlit()
}

// --- sound --------------------------------------------------------------------------------------

fn sound(app: &App) -> Vec<Group<'_>> {
    let l = &app.look;
    let or = |k: &str, d: &'static str| match app.setting(k) {
        "" => d.to_string(),
        v => v.to_string(),
    };
    let qualities = [("AUTO", "Auto"), ("MAX", "Best"), ("HIGH", "High"), ("LOW", "Save data")];
    let fades =
        [("0", "Off"), ("2", "2 s"), ("4", "4 s"), ("6", "6 s"), ("8", "8 s"), ("12", "12 s")];
    let now = app.stream_words().map_or("Nothing is playing.".into(), |w| format!("Now: {w}"));
    let lab = app.prefs.audiophile_mode();
    let show = |m| pill(l, None, "Show", false, Some(Message::LabMode(m)));
    let mut tools = vec![
        item(
            "Equalizer and effects",
            "Curves, bass, width, headphone blend, tempo, pitch and reverb.",
            Body::Side(btn(l, Some("sound"), "Open", false, Message::Sound(Snd::Open))),
        )
        .also("eq parametric 20-band"),
        flip(
            l,
            "Audio lab",
            "Extra instruments on every page: spectrum, oscilloscope and vectorscope. ".to_string()
                + &press(Act::Lab, "to show or hide them."),
            lab,
            Set::Pref("audiophileMode", json!(!lab)),
        )
        .also("audiophile mode visualiser visualizer"),
    ];
    if lab {
        tools.push(item(
            "Spectrum analyser",
            "40 real bands, as bars or a curve.",
            Body::Side(show(Lab::Spectrum)),
        ));
        tools.push(item(
            "Oscilloscope and vectorscope",
            "Drawn from the real stereo signal.",
            Body::Side(show(Lab::Oscilloscope)),
        ));
    }
    vec![
        group(
            "Quality",
            vec![
                item(
                    "Audio quality",
                    format!("Best is 256 kbps with YouTube Premium and about 160 without. {now}"),
                    Body::Side(segments(
                        l,
                        "set-quality",
                        choices(&qualities, &or("quality", "MAX"), Set::Quality),
                    )),
                )
                .also("bitrate engine stream"),
                switch(
                    app,
                    "official_audio",
                    false,
                    "Prefer the song over its video",
                    "Plays the song's own recording when a music video comes up. No intros, and usually a better master.",
                )
                .also("official audio"),
                switch(
                    app,
                    "sponsorblock",
                    false,
                    "Skip parts without music",
                    "Jumps over intros and talking in videos. Asks sponsor.ajay.app without telling it which video.",
                )
                .also("sponsorblock"),
            ],
        ),
        group(
            "Between songs",
            vec![
                item(
                    "Crossfade",
                    "The end of one song runs into the next. Albums played in order keep their own transitions.",
                    Body::Side(list(
                        l,
                        choices(&fades, &or("crossfade", "0"), |s| Set::Put("crossfade", s.into())),
                    )),
                )
                .also("fade gapless"),
                switch(app, "autoplay", true, "Autoplay", "Goes on with similar songs when the queue ends."),
                switch(
                    app,
                    "prevent_duplicates",
                    false,
                    "No duplicates in the queue",
                    "Adding a song that is already there moves it instead.",
                ),
                switch(
                    app,
                    "enable_history",
                    true,
                    "Watch history",
                    if app.signed_in() {
                        "Songs you finish show up in your YouTube Music history."
                    } else {
                        "Songs you finish show up in your YouTube Music history, once you sign in."
                    },
                ),
                switch(
                    app,
                    "keep_listens",
                    true,
                    "Count for the recap",
                    "Remembers what you play and for how long, for Recap in the library. It never leaves this computer.",
                )
                .also("recap wrapped statistics stats history"),
                item(
                    "Forget what I played",
                    "Empties Recap, On Repeat and Recently Played on this computer.",
                    Body::Side(btn(l, None, "Forget", false, Message::OpenDialog(crate::app::Dialog::Forget))),
                )
                .also("recap clear delete history privacy"),
            ],
        ),
        group("Tools", tools),
    ]
}

// --- lyrics and video ---------------------------------------------------------------------------

fn lyrics(app: &App) -> Vec<Group<'_>> {
    let l = &app.look;
    let height = app.film_height().to_string();
    vec![
        group(
            "Lyrics",
            vec![
                switch(
                    app,
                    "lyrics_boidu",
                    true,
                    "Word by word",
                    "Asks LyricsPlus, Boidu, Unison and Kugou when each word is sung. Turned off, those services never see what you play; lyrics then follow line by line.",
                )
                .also("sync karaoke source provider"),
                switch(
                    app,
                    "lyrics_romanize",
                    false,
                    "Latin letters below",
                    "For Japanese, Korean, Chinese, Cyrillic, Hindi and Punjabi. Worked out on this computer.",
                )
                .also("romanized romanization"),
                item(
                    "Timing and source",
                    "Are the words early or late? Press [ or ] while a song plays. It is remembered for each song. The name of the source under the lyrics lets you pick another one.",
                    Body::Side(space().into()),
                )
                .also("sync offset delay"),
            ],
        ),
        group(
            "Video",
            vec![
                item(
                    "Cover and video switch",
                    "On the cover of songs that have a video. ".to_string()
                        + &press(Act::Switch, "to change this anywhere."),
                    Body::Side(segments(
                        l,
                        "set-switch",
                        choices(&Shown::ALL, app.prefs.film_switch().key(), |k| {
                            Set::Pref("videoSwitch", json!(k))
                        }),
                    )),
                )
                .also("hide show hover button music video toggle"),
                item(
                "Video quality",
                "At most. Lower needs less internet and memory; the sound always comes from the song.",
                Body::Side(segments(
                    l,
                    "set-video",
                    choices(&VIDEO, &height, |s| {
                        Set::Pref("videoHeight", json!(s.parse::<i64>().unwrap_or(720)))
                    }),
                )),
            )
            .also("resolution 1080p 720p")],
        ),
    ]
}

// --- library ------------------------------------------------------------------------------------

fn library(app: &App) -> Vec<Group<'_>> {
    let l = &app.look;
    let s = &app.settings;
    let mut col = column![].spacing(8);
    for f in &s.folders {
        let r = row![
            icon("folder", fs::MD).color(l.ink_muted()),
            label(f.as_str()).font(theme::mono()).size(fs::SM).color(l.p.ink_dim).fill(),
            ib("close")
                .size(fs::SM)
                .dia(28.0)
                .tip("Stop watching this folder")
                .on(l, Some(Message::Set(Set::RemoveFolder(f.clone()))))
        ];
        col = col.push(boxed(l, r.spacing(8).align_y(Center).into()).width(Fill));
    }
    let tools = row![
        pill(
            l,
            Some("add"),
            "Add folder",
            true,
            Some(Message::Set(Set::Browse(Pick::MusicFolder)))
        ),
        pill(l, Some("repeat"), "Look again", false, Some(Message::Set(Set::Rescan)))
    ];
    let about = if s.folders.is_empty() {
        "Add the folder your own music is in, and it joins your library."
    } else {
        "The music in these is part of your library."
    };
    let folders = item("Music folders", about, Body::Under(col.push(tools.spacing(8)).into()))
        .also("local files watched rescan");

    let import = if s.importing { "Importing\u{2026}" } else { "Choose a file" };
    let export = if s.exporting { "Exporting\u{2026}" } else { "Save as file" };
    let can_import =
        (!s.importing && app.signed_in()).then_some(Message::Set(Set::Browse(Pick::Import)));
    let can_export = (!s.exporting && !app.pb.queue_items.is_empty())
        .then_some(Message::Set(Set::Browse(Pick::Export)));
    vec![
        group("On this computer", vec![folders]),
        group("Downloads", downloads(app)),
        group(
            "Playlist files",
            vec![
                item(
                    "Import a playlist",
                    if app.signed_in() {
                        "Its songs land in a new playlist in your library."
                    } else {
                        "Its songs land in a new playlist in your library. Sign in first."
                    },
                    Body::Side(pill(l, Some("add"), import, false, can_import)),
                ),
                item(
                    "Export the queue",
                    "Writes the songs in the queue to a file you can keep or share.",
                    Body::Side(pill(l, Some("playlist"), export, false, can_export)),
                ),
            ],
        ),
    ]
}

fn downloads(app: &App) -> Vec<Item<'_>> {
    let l = &app.look;
    let s = &app.settings;
    let online = app.connected();
    let open = online.then(|| Message::Call("open_download_folder", json!({})));
    let history = Message::Nav(Page::Downloads, json!({}));
    let mut out = vec![
        item(
            "Your downloads",
            "The arrow beside a song's heart saves it. Downloads go on when you close the window.",
            Body::Side(
                row![
                    btn(l, Some("download"), "Show", false, history),
                    maybe_btn(l, Some("folder"), "Open folder", open)
                ]
                .spacing(8)
                .into(),
            ),
        ),
        switch(
            app,
            "download_liked",
            false,
            "Download what you like",
            "A song you give a heart is also kept on this computer.",
        ),
    ];
    let (extra, much) = s.extra;
    if extra > 0 && !s.form_saved.get("separateFiles").and_then(Value::as_bool).unwrap_or(false) {
        let word = if s.tidying { "Cleaning up\u{2026}" } else { "Clean up" };
        let go = (online && !s.tidying).then_some(Message::OpenDialog(crate::app::Dialog::Tidy));
        let files = match extra {
            1 => "1 cover or lyrics file".to_string(),
            n => format!("{n} cover and lyrics files"),
        };
        let about = format!(
            "{files} beside your songs, {}. Songs carry those inside now.",
            super::fmt_bytes(much)
        );
        out.push(
            item("Extra files", about, Body::Side(maybe_btn(l, None, word, go)))
                .also("tidy delete lrc jpg sidecar"),
        );
    }
    if !online {
        let m = "Reconnect to Duskytunes to change how files are saved.";
        out.push(item("", "", Body::Bare(small(l, m))));
    } else if !s.form_error.is_empty() {
        out.push(item("", "", Body::Bare(prose(s.form_error.clone(), fs::SM, l.p.alert))));
    }
    if !s.form.is_object() {
        out.push(item("", "", Body::Bare(small(l, "Loading\u{2026}"))));
        return out;
    }
    let form = |k: &'static str, v: Value| Message::Set(Set::Form(k, v));
    let path = field(
        l,
        "folder",
        "~/Music/Duskytunes",
        text(&s.form, "path"),
        fs::MD,
        move |p| form("path", json!(p)),
        Message::Set(Set::FormSave),
    );
    let browse =
        btn(l, Some("folder"), "Browse", false, Message::Set(Set::Browse(Pick::DownloadFolder)));
    let format = text(&s.form, "format");
    let about = match format {
        "mp3" => "Plays everywhere. Converted to 320 kbps, which cannot improve the source.",
        "flac" => {
            "For players that want FLAC. Several times larger, but only as good as the source."
        }
        "opus" => "Small files. Opus sources are kept as they are, others become 160 kbps.",
        _ => "The source as it is. Fastest, and nothing is lost.",
    };
    let formats = [("original", "Original"), ("mp3", "MP3"), ("opus", "Opus"), ("flac", "FLAC")];
    let formats = choices(&formats, format, |f| Set::Form("format", json!(f)));
    let workers = s.form.get("workers").and_then(Value::as_u64).unwrap_or(1);
    let count =
        (1..=4u64).map(|n| (n.to_string(), workers == n, form("workers", json!(n)))).collect();
    let is = |k: &str| s.form.get(k).and_then(Value::as_bool).unwrap_or(false);
    let part = |k: &'static str, name: &str, desc: &str| {
        flip(l, name, desc, is(k), Set::Form(k, json!(!is(k))))
    };
    let dirty = s.form != s.form_saved;
    let can_save = (dirty && !s.form_busy).then_some(Message::Set(Set::FormSave));
    let save = if s.form_busy { "Saving\u{2026}" } else { "Save" };
    out.extend([
        item(
            "Folder",
            "",
            Body::Under(row![typed(l, boxed(l, path).width(Fill)), browse].spacing(8).into()),
        )
        .also("download path"),
        item("Format", about, Body::Side(segments(l, "set-format", formats))).also("mp3 flac opus"),
        item(
            "At the same time",
            "More are faster, one is the quietest.",
            Body::Side(segments(l, "set-workers", count)),
        )
        .also("simultaneous downloads workers parallel"),
        part("organizeByArtist", "A folder for each artist", ""),
        part(
            "embedMetadata",
            "Cover and lyrics in the file",
            "What is missing is fetched from free services.",
        ),
    ]);
    if is("embedMetadata") {
        out.push(part(
            "separateFiles",
            "Cover and lyrics as files too",
            "Saves a picture and a lyrics file beside every song, for players that look for them.",
        ));
    }
    out.extend([
        item(
            if dirty { "Not saved yet" } else { "Saved" },
            "These apply to new downloads.",
            Body::Side(maybe_primary(l, None, save, can_save)),
        ),
        item("", "", Body::Bare(faint(l, "Spotify songs are matched on YouTube and can be another version. Radio cannot be saved. Needs yt-dlp and FFmpeg. Only download music you have permission to save."))),
    ]);
    out
}

// --- accounts -----------------------------------------------------------------------------------

fn accounts(app: &App) -> Vec<Group<'_>> {
    let l = &app.look;
    let mut all = services(app);
    let bridge = app.prefs.soloist_bridge();
    all.push(
        flip(
            l,
            "Control Spotify Soloist",
            "Plays Spotify through a Spotify Soloist app that runs on this computer, instead of here.",
            bridge,
            Set::Pref("soloistBridge", json!(!bridge)),
        )
        .also("bridge"),
    );
    let mut out = vec![group("Music services", all)];
    let ids = &app.settings.identities;
    if ids.is_empty() {
        return out;
    }
    let rows = ids.iter().map(|id| {
        item("", "", Body::Bare(channel(app, id))).also("channel brand account library playlists")
    });
    out.push(group("YouTube channels", rows.collect()));
    out
}

fn channel<'a>(app: &'a App, id: &'a Value) -> El<'a> {
    let (l, s) = (&app.look, &app.settings);
    let on = id.get("selected").and_then(Value::as_bool).unwrap_or(false);
    let key = text(id, "selectionKey");
    let mut words = column![title(l, text(id, "name"))].width(Fill);
    let more = [text(id, "handle"), text(id, "email")];
    if let Some(m) = more.into_iter().find(|m| !m.is_empty()) {
        words = words.push(small(l, m));
    }
    let free = !on && s.switching.is_empty();
    let go = free.then(|| Message::Set(Set::UseAccount(key.into())));
    let word = match on {
        true => "In use",
        _ if s.switching == key => "One moment\u{2026}",
        _ => "Use",
    };
    let r = row![
        artwork(app, text(id, "thumbnail"), 36.0, 18.0, "account"),
        words,
        pill(l, None, word, false, go)
    ];
    r.spacing(12).align_y(Center).into()
}

/// Asked after signing in to a Google account with several channels.
pub fn channels(app: &App) -> El<'_> {
    let (l, s) = (&app.look, &app.settings);
    let again = || btn(l, None, "Try again", false, Message::Channels);
    let list: El = if !s.identities.is_empty() {
        let high = s.identities.len() as f32 * 56.0;
        let rows = column(
            s.identities
                .iter()
                .map(|id| container(channel(app, id)).height(56).align_y(Center).into()),
        );
        let room = (app.size.height - 330.0).clamp(112.0, 392.0);
        if high > room {
            let rows = container(rows).padding(iced::Padding::ZERO.right(14.0));
            container(super::super::frame::vscroll(l, "channels", rows)).height(room).into()
        } else {
            rows.into()
        }
    } else if s.identities_wait {
        container(small(l, "Looking for your channels\u{2026}")).center_y(56).into()
    } else if s.identities_error.is_empty() {
        let none = small(l, "YouTube did not name any channel.");
        column![none, again()].spacing(12).into()
    } else {
        again()
    };
    let mut col = column![
        super::super::float::head(l, "Which channel is yours?", Message::CloseOverlay),
        prose(
            "Your Google account has more than one YouTube channel, and each has its own \
             playlists and likes. Take the one you listen with. You can change it later in \
             Settings \u{25b8} Accounts.",
            fs::MD,
            l.ink_muted()
        ),
        list,
    ]
    .spacing(14);
    if !s.identities_error.is_empty() {
        col = col.push(prose(s.identities_error.clone(), fs::SM, l.p.alert));
    }
    col.into()
}

/// The music services alone, for the welcome.
pub fn service_rows(app: &App) -> Vec<El<'_>> {
    fn bare(i: Item<'_>) -> El<'_> {
        match i.body {
            Body::Side(e) | Body::Under(e) | Body::Bare(e) => e,
        }
    }
    services(app).into_iter().map(bare).collect()
}

fn services<'a>(app: &'a App) -> Vec<Item<'a>> {
    let l = &app.look;
    let pb = &app.pb;
    let is = |v: &Value| v.get("signedIn").and_then(Value::as_bool).unwrap_or(false);
    let glyph = |name: &'static str, lit: bool| -> El<'a> {
        let c = if lit { theme::provider_color(name) } else { l.ink_muted() };
        container(icon(name, 34.0).color(c)).center(44).into()
    };
    let named = |v: &Value, guest: &str| match (is(v), text(v, "name")) {
        (true, "") => "Signed in".to_string(),
        (true, n) => n.to_string(),
        _ => guest.to_string(),
    };
    let avatar = text(&pb.auth, "thumbnail");
    let (yt, sp, sc, td) = (is(&pb.auth), is(&pb.spotify), is(&pb.soundcloud), is(&pb.tidal));
    let err = |v: &Value| text(v, "error").to_string();
    let row = |glyph: El<'a>,
               service: &str,
               who: String,
               state: String,
               bad: bool,
               on: bool,
               calls: (&'static str, &'static str)| {
        let words = column![
            title(l, format!("{service} \u{b7} {who}")),
            prose(state, fs::SM, if bad { l.p.alert } else { l.ink_muted() })
        ];
        let b = if on {
            pill(l, None, "Sign out", false, Some(Message::Call(calls.1, json!({}))))
        } else {
            pill(l, None, "Sign in", true, Some(Message::Call(calls.0, json!({}))))
        };
        let r = row![glyph, words.spacing(3).width(Fill), b].spacing(14).align_y(Center);
        // The words are inside the body, so the search is told about them here.
        item("", "", Body::Bare(r.into()))
            .also("account sign in youtube google spotify soundcloud tidal")
    };
    vec![
        row(
            if avatar.is_empty() {
                glyph("youtube-music", yt)
            } else {
                artwork(app, avatar, 44.0, 22.0, "account")
            },
            "YouTube Music",
            named(&pb.auth, "Not signed in"),
            match (yt, pb.auth.get("selectionRequired").and_then(Value::as_bool)) {
                (true, Some(true)) => "One step left: choose your channel",
                (true, _) => "Your library, likes and mixes",
                _ => "Sign in to bring your library",
            }
            .into(),
            false,
            yt,
            ("sign_in", "sign_out"),
        ),
        row(
            glyph("spotify", sp),
            "Spotify",
            named(&pb.spotify, "Not signed in"),
            match (sp, err(&pb.spotify), text(&pb.spotify, "flow")) {
                (true, ..) if free(&pb.spotify) => "Free account, played from YouTube Music".into(),
                (true, ..) => "Premium".into(),
                (_, e, _) if !e.is_empty() => e,
                (_, _, "browser") => "Waiting for your browser\u{2026}".into(),
                _ => "Works with Premium and with free accounts".into(),
            },
            !sp && !err(&pb.spotify).is_empty(),
            sp,
            ("spotify_sign_in", "spotify_sign_out"),
        ),
        row(
            glyph("soundcloud", pb.provider == "soundcloud" || sc),
            "SoundCloud",
            named(&pb.soundcloud, "Guest"),
            match (sc, err(&pb.soundcloud)) {
                (true, _) => "Your playlists and likes are on Home".into(),
                (_, e) if !e.is_empty() => e,
                _ => "Plays without an account. Sign in for your playlists".into(),
            },
            !sc && !err(&pb.soundcloud).is_empty(),
            sc,
            ("soundcloud_sign_in", "soundcloud_sign_out"),
        ),
        row(
            glyph("tidal", td),
            "TIDAL",
            named(&pb.tidal, "Not signed in"),
            match (text(&pb.tidal, "code"), td, err(&pb.tidal)) {
                (code, ..) if !code.is_empty() => {
                    let url = text(&pb.tidal, "url");
                    format!(
                        "Enter {code} at {}",
                        if url.is_empty() { "link.tidal.com" } else { url }
                    )
                }
                (_, true, _) => {
                    let q = text(&pb.tidal, "quality");
                    format!("Best quality: {}", if q.is_empty() { "unknown" } else { q })
                }
                (_, _, e) if !e.is_empty() => e,
                _ => "Needs an account to browse and play".into(),
            },
            !td && !err(&pb.tidal).is_empty(),
            td,
            ("tidal_sign_in", "tidal_sign_out"),
        ),
    ]
}

// --- desktop ------------------------------------------------------------------------------------

fn desktop(app: &App) -> Vec<Group<'_>> {
    let l = &app.look;
    let s = &app.settings;
    let auto = app.setting("autostart") == "true";
    let state = match s.discord.as_str() {
        "connected" => "Connected.",
        "connecting" => "Connecting\u{2026}",
        "unavailable" => "Discord is not running.",
        _ => "",
    };
    let on = app.setting("discord_rpc") == "true";
    let name = field(
        l,
        "discord-name",
        DEFAULT_NAME,
        &s.discord_name,
        fs::MD,
        |n| Message::Set(Set::DiscordName(n)),
        Message::Set(Set::DiscordSave),
    );
    let shown = if s.discord_name.trim().is_empty() { DEFAULT_NAME } else { s.discord_name.trim() };
    let save = (!s.discord_name.trim().is_empty()).then_some(Message::Set(Set::DiscordSave));
    let reset = (s.discord_name != DEFAULT_NAME).then_some(Message::Set(Set::DiscordReset));
    let mut discord = vec![flip(
        l,
        "Show what you listen to",
        format!("On your Discord profile. {state}").trim_end(),
        on,
        Set::Discord(!on),
    )
    .also("discord rich presence")];
    if on {
        let r = row![
            typed(l, boxed(l, name).width(240)),
            pill(l, None, "Save", false, save),
            pill(l, None, "Reset", false, reset)
        ];
        discord.push(
            item(
                "Name on your profile",
                format!("Friends see \u{201c}Listening to {shown}\u{201d}."),
                Body::Under(r.spacing(8).align_y(Center).into()),
            )
            .also("presence title"),
        );
    }
    vec![
        group(
            "Window",
            vec![
                switch(
                    app,
                    "close_to_tray",
                    true,
                    "Close to tray",
                    "The music goes on when you close the window.",
                ),
                flip(
                    l,
                    "Start on login",
                    "Duskytunes is there when you log in.",
                    auto,
                    Set::Autostart(!auto),
                )
                .also("autostart boot"),
                switch(
                    app,
                    "low_resource_mode",
                    false,
                    "Low resource mode",
                    "For slow computers. No animations, and less is loaded ahead.",
                )
                .also("performance memory ram cpu"),
            ],
        ),
        group("Discord", discord),
    ]
}

// --- advanced -----------------------------------------------------------------------------------

fn advanced(app: &App) -> Vec<Group<'_>> {
    let l = &app.look;
    let s = &app.settings;
    let proxy = field(
        l,
        "proxy",
        "http://host:port",
        &s.proxy,
        fs::MD,
        |p| Message::Set(Set::Proxy(p)),
        Message::Set(Set::ProxySave),
    );
    let save = pill(l, None, "Save", false, Some(Message::Set(Set::ProxySave)));
    let clear = if s.clearing { "Clearing\u{2026}" } else { "Clear" };
    let off: Vec<&str> = app.setting("disabled_stream_clients").split(',').map(str::trim).collect();
    let mut out = vec![group(
        "Network and storage",
        vec![
            item(
                "Proxy",
                "For everything from YouTube. Leave it empty for none; takes effect after a restart.",
                Body::Under(row![typed(l, boxed(l, proxy).max_width(420)), save].spacing(8).into()),
            ),
            item(
                "Playback cache",
                "Clear it when songs refuse to play. Your library stays as it is.",
                Body::Side(pill(
                    l,
                    Some("trash"),
                    clear,
                    false,
                    (!s.clearing).then_some(Message::Set(Set::ClearCaches)),
                )),
            )
            .also("storage reset its stream link was refused"),
        ],
    )];
    if !s.clients.is_empty() {
        let all = s.clients.iter().map(|c| {
            flip(l, c, "", !off.contains(&c.as_str()), Set::Client(c.clone()))
                .also("stream clients")
        });
        let mut all: Vec<Item> = all.collect();
        let m = "The ways Duskytunes asks YouTube for a song. Turn one off to skip it.";
        all.insert(0, item("", "", Body::Bare(small(l, m))));
        out.push(group("Stream clients", all));
    }
    out.push(group("Problems", vec![log(app)]));
    out
}

fn log(app: &App) -> Item<'_> {
    let l = &app.look;
    let s = &app.settings;
    let all = entries(&s.log);
    let n = |k: &str| s.log.get(k).and_then(Value::as_u64).unwrap_or(0);
    let counts = if s.log.is_object() {
        format!("{} errors and {} warnings, newest first.", n("errors"), n("warnings"))
    } else {
        "What went wrong, newest first.".into()
    };
    let file = match text(&s.log, "path") {
        "" => String::new(),
        p => format!("{p} ({})", fmt_bytes(n("fileBytes"))),
    };
    let level = if s.log_level.is_empty() { "warn" } else { s.log_level };
    let source = if s.log_source.is_empty() { "all" } else { s.log_source };
    let query = field(
        l,
        "log-search",
        "Search messages",
        &s.log_query,
        fs::SM,
        |q| Message::Set(Set::LogQuery(q)),
        Message::Set(Set::LogRefresh),
    );
    let levels = [("all", "Everything"), ("warn", "Warnings"), ("error", "Errors")];
    let sources = [("all", "Both"), ("daemon", "Background"), ("client", "Window")];
    let refresh = if s.log_loading { "Refreshing\u{2026}" } else { "Refresh" };
    let tools = wrapped(
        vec![
            segments(l, "set-level", choices(&levels, level, Set::LogLevel)),
            segments(l, "set-from", choices(&sources, source, Set::LogSource)),
            typed(l, boxed(l, query).width(200)),
        ],
        10.0,
    );
    let more = wrapped(
        vec![
            maybe_btn(
                l,
                Some("repeat"),
                refresh,
                (!s.log_loading).then_some(Message::Set(Set::LogRefresh)),
            ),
            maybe_btn(
                l,
                Some("link"),
                "Copy all",
                (!all.is_empty()).then_some(Message::Set(Set::LogCopy)),
            ),
            btn(
                l,
                Some("folder"),
                "Open folder",
                false,
                Message::Call("open_logs_folder", json!({})),
            ),
        ],
        8.0,
    );
    let mut col = column![tools, more].spacing(12);
    if !file.is_empty() {
        col = col.push(label(file).font(theme::mono()).size(fs::XS).color(l.ink_faint()).fill());
    }
    if !s.log_error.is_empty() {
        col = col.push(prose(s.log_error.clone(), fs::SM, l.p.alert));
    } else if !s.log_loading && all.is_empty() {
        col = col.push(small(l, "Nothing went wrong. That is good news."));
    }
    let mono = |t: String, c: Color| label(t).font(theme::mono()).size(fs::XS).color(c);
    // The same thing again right after itself is one row with a number.
    let same = |a: &Value, b: &Value| ["target", "message", "level"].iter().all(|k| a[k] == b[k]);
    let runs: Vec<_> = all.chunk_by(same).collect();
    let panel = if app.panel_shown() { theme::size::PANEL_W } else { 0.0 };
    let wide = app.size.width - panel >= 1200.0;
    let rows = runs.iter().take(200).map(|run| {
        let e = &run[0];
        let c = if text(e, "level") == "error" { l.p.alert } else { l.p.sun };
        let dot = container(container(space()).width(8).height(8).style(plate_bare(c, 4.0)))
            .padding(pad(4.0, 0.0, 0.0, 0.0));
        let at = crate::clock::stamp(e.get("ts").and_then(Value::as_f64).unwrap_or(0.0));
        let from = format!("{} {}", text(e, "source"), text(e, "target"));
        let times = if run.len() > 1 { format!("  ({} times)", run.len()) } else { "".into() };
        // Web addresses have no spaces to break at.
        let message = para(format!("{}{times}", text(e, "message")))
            .font(theme::mono())
            .size(fs::XS)
            .color(l.p.ink)
            .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
            .width(Fill);
        let (at, from) = (mono(at, l.ink_faint()), mono(from, l.p.ink_dim).fill());
        if wide {
            row![dot, at.width(96), container(from).width(200), message].spacing(8).into()
        } else {
            let head = row![at, container(from).width(Fill)].spacing(8);
            row![dot, column![head, message].spacing(1).width(Fill)].spacing(8).into()
        }
    });
    col = col.push(column(rows).spacing(4));
    if runs.len() > 200 {
        let m = format!("The newest 200 of {}. The filters or the file show the rest.", runs.len());
        col = col.push(faint(l, m));
    }
    item("Log", counts, Body::Under(col.into())).also("diagnostics errors warnings").unlit()
}

// --- about --------------------------------------------------------------------------------------

fn shortcuts(app: &App) -> Vec<Group<'_>> {
    let l = &app.look;
    let all = Message::Set(Set::UsualKey(None));
    let all = maybe_btn(l, None, "Reset all", keys::any_changed().then_some(all));
    let how = "Then press the new one. Esc leaves it as it was, Backspace switches it off.";
    let mut out =
        vec![group("Your own keys", vec![item("Click a key to change it", how, Body::Side(all))])];
    for (n, (title, rows)) in keys::SHEET.iter().enumerate() {
        let loud = keycaps::loud(l, n);
        let items = rows.iter().filter(|r| r.listed()).map(|r| {
            let mut own = r.places().map(|p| own_key(app, p, loud)).peekable();
            let side: El = if own.peek().is_some() {
                row(own).spacing(6).align_y(Center).into()
            } else {
                container(keycaps::caps(l, &r.shown(), loud)).padding([0, 9]).into()
            };
            item(r.what, "", Body::Side(side)).also("shortcut key")
        });
        out.push(group(title, items.collect()));
    }
    out
}

/// A key that can be changed, with the way back beside it once it was.
fn own_key<'a>(app: &App, place: &'static str, loud: Color) -> El<'a> {
    let l = &app.look;
    let hears = app.settings.hearing == Some(place);
    let inside: El = if hears {
        label("Press a key\u{2026}").size(fs::SM).color(l.accent).into()
    } else {
        keycaps::caps(l, &keys::now(place), loud)
    };
    let (ink, accent, radius) = (l.p.ink, l.accent, l.radius());
    let b = button(container(inside).height(Fill).align_y(Center))
        .height(38)
        .padding([0, 9])
        .on_press(Message::Set(Set::Hear(place)))
        .style(move |_, st| {
            let near = matches!(st, looks::Status::Hovered | looks::Status::Pressed);
            let line = match (hears, near) {
                (true, _) => accent,
                (_, true) => alpha(ink, 0.45),
                _ => alpha(ink, 0.12),
            };
            let back = if hears { alpha(accent, 0.12) } else { alpha(ink, 0.0) };
            looks::Style {
                background: Some(back.into()),
                text_color: ink,
                border: Border { color: line, width: 1.0, radius: radius.into() },
                ..looks::Style::default()
            }
        });
    if !keys::changed(place) || hears {
        return b.into();
    }
    let back = ib("jump-back").size(fs::SM).dia(28.0).tip(format!("Back to {place}"));
    row![back.on(l, Some(Message::Set(Set::UsualKey(Some(place))))), b]
        .spacing(2)
        .align_y(Center)
        .into()
}

fn about(app: &App) -> Vec<Group<'_>> {
    let l = &app.look;
    let s = &app.settings;
    let info = s.update_info.as_ref();
    let is = |k: &str| info.and_then(|i| i.get(k)).and_then(Value::as_bool).unwrap_or(false);
    let idle = !matches!(s.update, Update::Checking | Update::Installing | Update::Installed);
    let checking =
        if s.update == Update::Checking { "Checking\u{2026}" } else { "Check for updates" };
    let releases = info
        .map(|i| text(i, "releaseUrl"))
        .filter(|u| !u.is_empty())
        .map_or(format!("{REPO}/releases"), str::to_string);
    let mut buttons = vec![
        maybe_btn(l, Some("repeat"), checking, idle.then_some(Message::Set(Set::CheckUpdate))),
        link(l, "What changed", &releases),
    ];
    if s.update == Update::Installed || (is("available") && is("restartPending")) {
        buttons.push(btn(l, Some("repeat"), "Restart now", true, Message::Set(Set::Restart)));
    } else if is("available") && is("canInstall") {
        let latest = info.map(|i| text(i, "latestVersion")).unwrap_or_default();
        let word = if s.update == Update::Installing {
            "Installing\u{2026}".into()
        } else {
            format!("Update to {latest}")
        };
        let go = idle.then_some(Message::Set(Set::Install));
        buttons.push(maybe_primary(l, Some("download"), &word, go));
    }
    let mut col = column![wrapped(buttons, 8.0)].spacing(10);
    let words = update_message(s);
    if !words.is_empty() {
        let c = match s.update {
            Update::Failed => l.p.alert,
            Update::Idle if is("available") => l.p.sun,
            _ => l.ink_muted(),
        };
        col = col.push(prose(words, fs::SM, c));
    }
    let notes = info.map(|i| text(i, "notes")).unwrap_or_default();
    if !notes.is_empty() {
        let word = if s.notes { "Hide the notes" } else { "Show the notes" };
        col = col.push(btn(l, None, word, false, Message::Set(Set::Notes)));
        if s.notes {
            let style = plate(Color::TRANSPARENT, l.line(), l.radius());
            col = col.push(container(small(l, notes)).padding(12).width(Fill).style(style));
        }
    }
    let fact = |k: &str, v: String| -> Item<'_> {
        item(k, "", Body::Side(label(v).size(fs::MD).color(l.ink_muted()).into()))
    };
    vec![
        group(
            "Updates",
            vec![item(
                &format!("Duskytunes {VERSION}"),
                "Looks for a new version only when you ask.",
                Body::Under(col.into()),
            )
            .also("update version release")],
        ),
        group(
            "Help",
            vec![
                item(
                    "Keyboard shortcuts",
                    press(Act::Keys, "anywhere to see them."),
                    Body::Side(btn(
                        l,
                        None,
                        "Show",
                        false,
                        Message::OpenDialog(crate::app::Dialog::Keys),
                    )),
                )
                .also("keys"),
                item(
                    "What's new",
                    "What the last update brought.",
                    Body::Side(btn(l, None, "Show", false, Message::News(None))),
                )
                .also("changes news changelog"),
                item(
                    "Welcome tour",
                    "Looks, music services and keys, step by step.",
                    Body::Side(btn(
                        l,
                        None,
                        "Start",
                        false,
                        Message::Welcome(crate::ui::welcome::W::Open),
                    )),
                )
                .also("onboarding introduction help"),
                item(
                    "Project page",
                    "Source code, guides and bug reports.",
                    Body::Side(link(l, "Open", REPO)),
                ),
            ],
        ),
        group(
            "Versions",
            vec![
                fact("Window", format!("{VERSION}, Rust and iced")),
                fact("Background service", format!("{}, Rust and mpv", app.daemon_version)),
            ],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tiles_always_fill_their_rows() {
        for across in [1, 2, 4] {
            for n in 1..60 {
                let all = tiled(n, across);
                assert_eq!(all.iter().map(|t| t.holds()).sum::<usize>(), n, "{across} {n}");
                for t in all {
                    if let Tiles::Row(r) = t {
                        assert_eq!(r.iter().sum::<u16>() as usize, across, "{across} {n}");
                    }
                }
            }
        }
    }
}
