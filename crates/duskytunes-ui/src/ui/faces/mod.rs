//! The other interfaces. Each has its own pages for home, a playlist, search and lyrics, its own
//! navigation, player bar and mini player; every other page is the shared one in its type, corners
//! and colours. What they have in common is here: what a page is made of, and small parts.

mod arcade;
pub use arcade::{sky, wood};
mod comic;
mod glass;
mod ink;
mod magazine;
mod material;
mod minimal;
mod small;

pub(crate) use super::film;
pub(crate) use super::kit::*;
pub(crate) use crate::app::{text, App, MenuFor, Message, Page};
pub(crate) use crate::face::{self, Face};
pub(crate) use crate::playback::{fmt_time, Track};
pub(crate) use crate::theme::{self, alpha, fs, mix};
pub(crate) use crate::widgets::cover as spot;
pub(crate) use crate::widgets::flourish;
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
pub(crate) use iced::Size;

// --- measures ------------------------------------------------------------------------------------

/// What the navigation takes from the top of a page.
pub fn top() -> f32 {
    match face::now() {
        Face::Lithic => theme::size::TITLE_BAR_H,
        Face::Minimal => 92.0,
        Face::Material => 0.0,
        Face::Glass => 96.0,
        Face::Magazine => 74.0,
        Face::Arcade => 76.0,
        Face::Comic => 84.0,
        Face::Ink => 92.0,
    }
}
/// What the player takes from its foot; nothing where it floats over the page.
pub fn foot() -> f32 {
    match face::now() {
        Face::Lithic => theme::size::PLAYER_BAR_H,
        Face::Material | Face::Glass => 0.0,
        Face::Minimal => 88.0,
        Face::Magazine => 92.0,
        Face::Arcade => 112.0,
        Face::Comic => 104.0,
        Face::Ink => 110.0,
    }
}
/// What it takes from the left.
pub fn rail() -> f32 {
    if face::now() == Face::Material {
        112.0
    } else {
        0.0
    }
}
/// The margin beside a page `w` wide: as drawn at 1600, slimmer in a small window.
pub fn side(w: f32) -> f32 {
    let at_1600 = match face::now() {
        Face::Lithic => 40.0,
        Face::Minimal => 96.0,
        Face::Material => 32.0,
        Face::Glass => 70.0,
        Face::Magazine | Face::Comic => 44.0,
        Face::Arcade => 56.0,
        Face::Ink => 80.0,
    };
    (at_1600 * (w / 1600.0).powf(1.4)).clamp(18.0, at_1600)
}
/// Room under a page for a player that floats over it.
fn under(app: &App) -> f32 {
    match face::now() {
        Face::Material | Face::Glass if app.pb.now.is_some() => 150.0,
        _ => 64.0,
    }
}
/// The navigation lies on the page's own picture and scrolls away with it.
fn nav_on_page(app: &App) -> bool {
    let staged = app.stage && app.pb.now.is_some();
    let page = app.page();
    match face::now() {
        Face::Arcade => staged || matches!(page, Page::Home | Page::Playlist | Page::Album),
        Face::Ink => staged || page == Page::Home,
        Face::Comic => staged && app.poster,
        _ => false,
    }
}

/// The size a mini player opens in.
pub fn mini_size() -> Size {
    match face::now() {
        Face::Lithic => super::mini::DEFAULT,
        _ => Size::new(380.0, 520.0),
    }
}

/// What stands for an interface where one is chosen, in its own colours `p`.
pub fn preview<'a>(f: Face, p: &theme::Palette) -> El<'a> {
    use crate::theme::hex;
    let a = p.sun;
    let middle = |s: Scene, w: f32, h: f32| -> El<'a> { iced::widget::center(s.size(w, h)).into() };
    match f {
        Face::Lithic => {
            let art = iced::widget::center(icon("statue", 78.0).color(p.ink));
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
    }
}

// --- the window ----------------------------------------------------------------------------------

pub fn view(app: &App) -> El<'_> {
    let l = &app.look;
    let f = face::now();
    let staged = app.stage && app.pb.now.is_some();
    let poster = staged && app.poster;
    let page: El = if poster {
        if f == Face::Comic {
            comic::player(app)
        } else {
            ink::player(app)
        }
    } else if staged {
        match f {
            Face::Minimal => minimal::lyrics(app),
            Face::Material => material::lyrics(app),
            Face::Glass => glass::lyrics(app),
            Face::Magazine => magazine::lyrics(app),
            Face::Arcade => arcade::lyrics(app),
            Face::Comic => comic::lyrics(app),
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
    // Where the page stands on a picture of its own there is no one colour to come out of.
    let veil = (f != Face::Glass).then_some(l.p.paper);
    // The spectrum and scope stand over any page that has room.
    let page = if app.lab_on() && !staged && app.size.height >= 520.0 {
        let lab = super::lab::view(app, 210.0);
        let edge = side(super::home::full_width(app));
        column![container(lab).padding(pad(8.0, edge, 12.0, edge)), page].into()
    } else {
        page
    };
    let key = (app.route().uid, app.stage, poster, f as u8);
    // The way it opens is the interface's own; the page itself only moves a little.
    let page = arrive(key, (way.0 * 0.5, way.1 * 0.5), None, page);
    let ground = if f == Face::Material && staged {
        face::containers(&l.t, l.accent)[0]
    } else {
        veil.unwrap_or(Color::TRANSPARENT)
    };
    let loud = if f == Face::Comic { face::chord(&l.t, l.accent)[2] } else { l.accent };
    let page = stack![page, flourish::opened(key, [ground, loud, l.p.ink])];
    let mut middle = row![].height(Fill);
    if f == Face::Material {
        middle = middle.push(material::rail(app));
    }
    middle = middle.push(container(page).width(Fill).height(Fill));
    if app.panel_shown() {
        let side = arrive("panel", (28.0, 0.0), None, super::frame::panel(app));
        middle = middle.push(container(side).style(bg(l.p.paper)));
    }
    let mut all = column![];
    if f != Face::Material && !nav_on_page(app) {
        all = all.push(container(nav(app)).height(top()));
    }
    all = all.push(crate::widgets::wheel(app.prefs.scroll_factor(), middle));
    if app.pb.now.is_none() || poster {
        return behind(app, all.into());
    }
    if foot() > 0.0 {
        return behind(app, all.push(bar(app)).into());
    }
    let float = container(bar(app)).center_x(Fill).height(Fill).align_y(iced::Bottom);
    let below = if f == Face::Glass { 32.0 } else { 26.0 };
    behind(app, stack![all, float.padding(pad(0.0, 20.0, below, 20.0 + rail()))].into())
}

/// What the whole window stands on.
fn behind<'a>(app: &'a App, front: El<'a>) -> El<'a> {
    let l = &app.look;
    let ground = |c: Color| container(space()).width(Fill).height(Fill).style(bg(c));
    let back: El = match face::now() {
        Face::Glass => glass::light(app).into(),
        Face::Material if app.stage && app.pb.now.is_some() => {
            ground(face::containers(&l.t, l.accent)[0]).into()
        }
        _ => ground(l.p.paper).into(),
    };
    stack![back, front].push(called(app)).width(Fill).height(Fill).into()
}

/// What an interface makes of a new song.
fn called(app: &App) -> Option<flourish::Flourish> {
    let l = &app.look;
    let song = app.pb.now.as_ref().map(|n| Track(n).id()).unwrap_or_default();
    let c = face::chord(&l.t, l.accent);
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
        _ => ink::search(app),
    }
}

/// A page all interfaces share, between this one's margins.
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
    let edge = side(super::home::full_width(app));
    let up = if face::now() == Face::Material { 28.0 } else { 16.0 };
    let page = container(page).max_width(super::home::WIDEST).height(Fill);
    let float = if foot() == 0.0 && app.pb.now.is_some() { 118.0 } else { 0.0 };
    container(container(page).center_x(Fill).height(Fill))
        .padding(pad(up, edge, float, edge))
        .into()
}

pub fn mini<'a>(app: &'a App, m: &'a Mini) -> El<'a> {
    small::view(app, m)
}
/// How the corners of that window are cut.
pub fn mini_round() -> f32 {
    match face::now() {
        Face::Lithic => -14.0,
        Face::Material => 44.0,
        Face::Glass => 40.0,
        _ => 0.0,
    }
}

// --- what a page is made of ----------------------------------------------------------------------

/// What Home has to show, sorted into the parts these pages have.
#[derive(Default)]
pub struct Day {
    pub recent: Vec<Value>,
    pub mixes: (String, Vec<Value>),
    pub fresh: (String, Vec<Value>),
    pub songs: (String, Vec<Value>),
    pub artists: Vec<Value>,
    /// Their names and what stands for them.
    pub moods: Vec<(String, String)>,
    /// The mood that is open.
    pub mood: String,
    pub rest: Vec<Value>,
}

/// A title for a headline: guests are left out, the line of artists below names them.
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
        let kind = |s: &Value, want: &[&str]| {
            let all = s.get("items").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
            let n = all.iter().filter(|i| want.contains(&text(i, "kind"))).count();
            all.len() >= 3 && n * 3 >= all.len() * 2
        };
        let mut take = |test: &dyn Fn(&Value) -> bool| {
            let at = left.iter().position(test)?;
            let s = left.remove(at);
            Some((text(&s, "title").to_string(), items(&s, "items")))
        };
        let mix = |s: &Value| text(s, "title").to_lowercase().contains("mix");
        d.mixes = take(&|s| mix(s) && kind(s, &["playlist"]))
            .or_else(|| take(&|s| kind(s, &["playlist"])))
            .unwrap_or_default();
        if d.mixes.1.is_empty() {
            let own = |p: &Value| {
                json!({ "kind": "playlist", "id": text(p, "id"), "title": text(p, "title"),
                        "subtitle": text(p, "subtitle"), "thumbnail": text(p, "thumbnail") })
            };
            d.mixes = ("Your playlists".into(), app.playlists.iter().map(own).collect());
        }
        d.fresh = take(&|s| kind(s, &["album"]))
            .or_else(|| take(&|s| kind(s, &["album", "playlist"])))
            .unwrap_or_default();
        let named = |s: &Value| (text(s, "title").to_string(), items(s, "items"));
        let songs = h.again.as_ref().map(named).filter(|s| s.1.len() >= 3);
        d.songs = songs.or_else(|| take(&|s| kind(s, &["song"]))).unwrap_or_default();
        d.songs.1.retain(|i| text(i, "kind") == "song");
        if d.songs.1.is_empty() && !h.picked.is_empty() {
            d.songs = ("Picked for you".into(), h.picked.clone());
            d.songs.1.retain(|i| text(i, "kind") == "song");
        }
        d.artists = h
            .familiar
            .iter()
            .map(|a| {
                json!({ "kind": "artist", "id": text(a, "channelId"), "title": text(a, "name"),
                        "thumbnail": text(a, "thumbnail") })
            })
            .collect();
        if d.artists.is_empty() {
            d.artists = take(&|s| kind(s, &["artist"])).map(|s| s.1).unwrap_or_default();
        }
        if let Some(f) = &h.forgotten {
            left.push(f.clone());
        }
        d.rest = left;
        d
    }
    /// Its parts after the first, for a page that has nothing of its own for them.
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
            let more = text(s, "moreBrowseId");
            let p = json!({ "id": more, "title": text(s, "title"), "params": s.get("moreParams") });
            let more = (!more.is_empty()).then(|| Message::Nav(Page::List, p));
            let head = super::home::section_head(l, text(s, "title"), more);
            all = all.push(column![head, super::home::cards(app, &some, 176.0, 18.0)].spacing(14));
        }
        if h.loading_more {
            all = all.push(label("Loading more\u{2026}").size(fs::MD).color(l.ink_muted()));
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

/// The song in front: what plays, or what played last.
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
            title: hello.to_string(),
            by: "Find something to play".into(),
            album: String::new(),
            art: String::new(),
            icon: "search",
            play: go(app, Page::Search),
        },
    }
}

/// An open playlist or album.
pub struct List<'a> {
    pub title: &'a str,
    pub meta: String,
    pub art: &'a str,
    pub album: bool,
    songs: Vec<&'a Value>,
    /// Which of the collection's songs each of them is.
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
    /// The song `i` as something to press, `face` being what it looks like.
    pub fn press(&self, app: &'a App, i: usize, face: impl Into<El<'a>>) -> El<'a> {
        let menu = Message::OpenMenu(MenuFor::Track {
            song: self.songs[i].clone(),
            source: self.title.to_string(),
            remove: app.owns_playlist().then_some(self.at[i]),
        });
        mouse_area(face)
            .on_press(Message::PlayFrom(Some(self.at[i]), None))
            .on_right_press(menu)
            .interaction(iced::mouse::Interaction::Pointer)
            .into()
    }
    /// The same as a row that lights up under the pointer.
    pub fn row(&self, app: &'a App, i: usize, h: f32, face: impl Into<El<'a>>) -> El<'a> {
        let l = &app.look;
        let face = container(face).height(h).align_y(Center).width(Fill);
        self.press(app, i, hovered_row(l, face))
    }
    /// All of them, `h` tall each; only those near the view are built.
    pub fn rows(&self, app: &'a App, h: f32, build: impl Fn(usize) -> El<'a>) -> El<'a> {
        let n = self.len();
        let shown = super::tracks::window(n, h, app.route().media.scroll, app.size.height);
        let mut col = column![space().height(shown.start as f32 * h)];
        for i in shown.clone() {
            col = col.push(container(build(i)).height(h));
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
            let note = label(note).size(fs::MD).color(app.look.ink_muted());
            col = col.push(container(note).center_x(Fill).padding(20));
        }
        col.push(space().height(under(app))).width(Fill).into()
    }
    /// Shuffle, keep, find, and everything else that can be done with it.
    pub fn tools(&self, app: &'a App) -> El<'a> {
        let l = &app.look;
        let b = |n: &'static str| ib(n).dia(44.0).size(20.0);
        let mut r = row![b("shuffle").on(l, Some(Message::PlayFrom(None, Some(true))))]
            .spacing(6)
            .align_y(Center);
        let id = text(&app.route().params, "id");
        if self.album && !crate::ids::is_local(id) {
            let d = app.route().media.data.as_ref();
            let kept = d.and_then(|d| d.get("inLibrary")).and_then(Value::as_bool);
            r = r.push(b("heart").active(kept.unwrap_or(false)).on(l, Some(Message::ToggleSaved)));
        }
        r = r.push(b("more").on(l, Some(Message::OpenMenu(MenuFor::Page))));
        if !self.album {
            r = r.push(b("sort").tip("Sort").on(l, Some(Message::OpenMenu(MenuFor::Sort))));
        }
        r.into()
    }
}

/// A list's head where there is no room for a column of it: the picture with the words beside it.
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
    let play_round = if matches!(f, Face::Minimal) { 0.0 } else { 26.0 };
    let play = solid(
        "play",
        24.0,
        (if f == Face::Minimal { 80.0 } else { 52.0 }, 52.0),
        play_round,
        (l.accent, l.on_accent(l.accent)),
        None,
        Message::PlayFrom(None, Some(false)),
    );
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

/// Two columns, the left one staying while the right one scrolls; a short head over the songs
/// when the window is small.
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

/// What a search found.
pub struct Found {
    pub top: Option<Value>,
    pub songs: Vec<Value>,
    pub albums: Vec<Value>,
    pub artists: Vec<Value>,
    pub playlists: Vec<Value>,
}

/// The results, or what stands in their place.
pub fn found(app: &App) -> Result<Found, El<'_>> {
    let (l, s) = (&app.look, &app.search);
    let say = |m: String, c: Color| -> El<'_> {
        container(label(m).size(fs::LG).color(c)).padding([20, 0]).into()
    };
    if s.searching {
        return Err(say("Searching\u{2026}".into(), l.ink_muted()));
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

/// The field to search with.
pub fn ask<'a>(app: &'a App, size: f32, font: Font, hint: &str) -> El<'a> {
    let enter = Message::Quick(super::quick::Q::Enter);
    field_in(&app.look, "search", hint, &app.search.query, size, font, Message::SearchQuery, enter)
}
/// What is under the field, with the suggestions over it while typing.
pub fn answer<'a>(app: &'a App, left: f32, body: impl Into<El<'a>>) -> El<'a> {
    super::quick::under_at(app, super::quick::Place::Search, (left, 720.0), body.into())
}

/// A song found, as something to press.
pub fn song_press<'a>(app: &'a App, s: &Value, face: impl Into<El<'a>>) -> El<'a> {
    let menu = MenuFor::Track { song: s.clone(), source: String::new(), remove: None };
    mouse_area(hovered_row(&app.look, face))
        .on_press(Message::PlayCard(s.clone()))
        .on_right_press(Message::OpenMenu(menu))
        .interaction(iced::mouse::Interaction::Pointer)
        .into()
}

// --- small parts ---------------------------------------------------------------------------------

pub fn call(m: &'static str) -> Message {
    Message::Call(m, json!({}))
}
pub fn toggle_play() -> Message {
    call("toggle_pause")
}
/// The way to a page: out of the lyrics too, and nowhere from the page itself.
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
        Page::Playlist | Page::Album | Page::Artist | Page::List => Page::Library,
        p => p,
    };
    at == page && !(app.stage && app.pb.now.is_some())
}

/// The keys of a player are solid in these interfaces; the desktop's own icons are outlines.
fn full(name: &'static str) -> &'static str {
    match name {
        "next" => "next-filled",
        "previous" => "previous-filled",
        n => n,
    }
}

/// The sign itself; play and pause are one that turns from the one into the other.
fn glyph<'a>(name: &'static str, size: f32) -> El<'a> {
    match name {
        "play" | "pause" => crate::widgets::toggle(name == "pause", size).into(),
        n => icon(full(n), size).into(),
    }
}
/// What changes with the song: the new words roll in from below.
pub fn rolled<'a>(app: &App, words: impl Into<El<'a>>) -> El<'a> {
    let song = app.pb.now.as_ref().map(|n| Track(n).id()).unwrap_or_default();
    arrive(song, (0.0, 26.0), None, words).into()
}
/// Something to press with the mark of the chosen one behind it.
pub fn marked<'a>(face: impl Into<El<'a>>, mark: Option<Pill>) -> El<'a> {
    let face = stack![face.into()];
    match mark {
        Some(m) => face.push_under(m).into(),
        None => face.push_under(space()).into(),
    }
}

/// A bare sign that takes the accent under the pointer.
pub fn sign<'a>(name: &'static str, size: f32, ink: Color, hot: Color, msg: Message) -> El<'a> {
    let pad = (40.0 - size).max(8.0) / 2.0;
    button(glyph(name, size))
        .padding(pad)
        .on_press(msg)
        .style(move |_, st| looks::Style {
            text_color: if st == looks::Status::Active { ink } else { hot },
            ..looks::Style::default()
        })
        .into()
}
/// Words that take another colour under the pointer.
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
/// A filled button with a sign on it.
pub fn solid<'a>(
    name: &'static str,
    size: f32,
    (w, h): (f32, f32),
    round: impl Into<iced::border::Radius>,
    (ground, ink): (Color, Color),
    line: Option<(Color, f32)>,
    msg: Message,
) -> El<'a> {
    let radius = round.into();
    button(iced::widget::center(glyph(name, size)))
        .padding(0)
        .width(w)
        .height(h)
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

/// A card to press: opens it, or plays it when it is a song. It rises a little under the pointer.
pub fn tap<'a>(it: &Value, face: impl Into<El<'a>>) -> El<'a> {
    let base = mouse_area(face)
        .on_press(Message::OpenCard(it.clone()))
        .on_right_press(Message::OpenMenu(MenuFor::Card(it.clone())))
        .interaction(iced::mouse::Interaction::Pointer);
    reveal(base, space()).lift(5.0).into()
}
/// One of a list of songs: plays the list from there.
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
/// Something to press that opens a mood on Home.
pub fn mood_msg(d: &Day, i: usize) -> Message {
    let p = &d.moods[i].1;
    Message::HomeChip(if *p == d.mood { String::new() } else { p.clone() })
}

/// The covers and names of `n` cards in even columns.
pub fn cover<'a>(app: &App, it: &Value, px: f32, round: impl Into<iced::border::Radius>) -> El<'a> {
    let glyph = if text(it, "kind") == "artist" { "user" } else { "music" };
    artwork(app, text(it, "thumbnail"), px, round, glyph)
}
/// How many columns at least `least` wide fit, and how wide each is.
pub fn columns(w: f32, least: f32, gap: f32, most: usize) -> (usize, f32) {
    let n = (((w + gap) / (least + gap)).floor() as usize).clamp(1, most);
    (n, ((w - gap * (n - 1) as f32) / n as f32).floor())
}
/// Rows of `n`, each cell `cell` wide.
pub fn table<'a>(cells: Vec<El<'a>>, n: usize, cell: f32, gap: f32, under: f32) -> El<'a> {
    let mut col = column![].spacing(under);
    let mut it = cells.into_iter().peekable();
    while it.peek().is_some() {
        let r = it.by_ref().take(n).map(|c| container(c).width(cell).into());
        col = col.push(row(r.collect::<Vec<_>>()).spacing(gap));
    }
    col.into()
}
/// Words as large as `size`, smaller where they would need more than `lines` lines.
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
        moved: Box::new(Message::Seek),
        done: Message::SeekDone,
    }
    .into()
}
pub fn time(s: f64) -> String {
    fmt_time(s)
}

/// The last signs of a player bar, as many as there is room for.
pub fn extras(app: &App, w: f32) -> El<'_> {
    extras_in(app, w, app.look.p.ink, app.look.accent)
}
/// The same in other colours: at rest, and lit or under the pointer.
pub fn extras_in(app: &App, w: f32, ink: Color, hot: Color) -> El<'_> {
    let (l, pb) = (&app.look, &app.pb);
    let b = |n: &'static str, on: bool, tip: &str, msg: Message| {
        tipped_above(l, sign(n, 18.0, if on { hot } else { ink }, hot, msg), tip.to_string())
    };
    let mut r = row![].spacing(0).align_y(Center);
    let youtube =
        pb.now.as_ref().is_some_and(|n| crate::ids::provider_of(&Track(n).id()) == "youtube");
    if w >= 760.0 && youtube {
        let on = pb.rating == "like";
        let sign = if on { "heart-filled" } else { "heart" };
        r = r.push(b(sign, on, "Like", Message::ToggleLike));
    }
    if app.film.there() {
        let on = app.film.showing();
        r = r.push(b("film", on, "Video \u{b7} W", Message::Film(film::F::Toggle)));
    }
    if w >= 1240.0 {
        let again = if pb.repeat == "one" { "repeat-one" } else { "repeat" };
        r = r.push(b("shuffle", pb.shuffle, "Shuffle", call("toggle_shuffle"))).push(b(
            again,
            pb.repeat != "off",
            "Repeat",
            Message::CycleRepeat,
        ));
    }
    if w >= 1000.0 {
        let on = app.panel_shown() && !app.panel_lyrics;
        r = r.push(b("queue", on, "Queue \u{b7} Q", Message::Panel(false)));
    }
    let on = app.stage && !app.poster;
    r = r.push(b("mic", on, "Lyrics \u{b7} E", Message::Stage(!on)));
    if w >= 1380.0 {
        r = r.push(volume(app, ink, hot));
    }
    r.into()
}

/// The volume: a key to mute it and a line to set it.
pub fn volume(app: &App, ink: Color, hot: Color) -> El<'_> {
    let (l, pb) = (&app.look, &app.pb);
    {
        let v = pb.volume;
        let mute = if v <= 0.0 { "volume-mute" } else { "volume" };
        let bar = Seek {
            rail: match face::now() {
                Face::Arcade => Rail::Pixels,
                Face::Minimal | Face::Magazine | Face::Ink => Rail::Line(2.0),
                Face::Comic => Rail::Stripes,
                _ => Rail::Round(5.0),
            },
            max: 100.0,
            value: v,
            run: 0.0,
            height: 20.0,
            inks: match face::now() {
                Face::Comic => [face::chord(&l.t, l.accent)[2], hot, ink],
                _ => [hot, alpha(ink, 0.24), ink],
            },
            moved: Box::new(Message::Volume),
            done: Message::VolumeDone,
        };
        let bar = container(El::from(bar)).width(84);
        let mute = sign(mute, 18.0, ink, hot, Message::ToggleMute);
        row![tipped_above(l, mute, "Mute \u{b7} M".to_string()), bar].align_y(Center).into()
    }
}

/// The next `n` songs, each with its place in the queue.
pub fn coming(app: &App, n: usize) -> Vec<(usize, &Value)> {
    let from = app.pb.current_index + usize::from(app.pb.now.is_some());
    app.pb.queue_items.iter().enumerate().skip(from).take(n).collect()
}
/// One of them as something to press.
pub fn tap_next<'a>(app: &'a App, i: usize, face: impl Into<El<'a>>) -> El<'a> {
    mouse_area(hovered_row(&app.look, face))
        .on_press(Message::Call("play_index", json!({ "index": i })))
        .interaction(iced::mouse::Interaction::Pointer)
        .into()
}
/// The large cover or its song: the lyrics on a press, what can be done with it on a right one.
pub fn to_stage<'a>(content: impl Into<El<'a>>, msg: Message) -> El<'a> {
    mouse_area(content)
        .on_press(msg)
        .on_right_press(Message::NowMenu)
        .interaction(iced::mouse::Interaction::Pointer)
        .into()
}

/// A window too narrow for everything in the top bar. The mini player and the account are in the
/// menu then.
pub fn tight(app: &App) -> bool {
    face::now() != Face::Lithic && super::home::full_width(app) < 740.0
}

/// Back, the small player, the account and all the rest, at the end of the navigation.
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

/// Whether there are lines to sing one at a time.
pub fn sings(app: &App) -> bool {
    app.lyrics.synced() && !app.lyrics.song.lines.is_empty() && !app.lyrics.loading
}
/// The line being sung, or one near it.
pub fn sung(app: &App, step: i32, size: f32, font: Font, inks: (Color, Color)) -> Sung {
    let v = Verse::new(
        &app.look,
        app.lyrics.song.clone(),
        app.lyric_pos_ms(),
        app.playing() && app.pb.seek_drag.is_none(),
        false,
        Sing::Stage,
    );
    Sung::new(v, step, size, font, inks)
}
/// The song beside its words: in the middle of the height the words have.
pub fn beside_words<'a>(song: impl Into<El<'a>>) -> El<'a> {
    container(song).height(Fill).align_y(Center).into()
}
/// A card of these words, and earlier or later, where the words are not a list with a foot of its
/// own.
pub fn lyric_tools<'a>(app: &'a App, ink: Color, hot: Color) -> El<'a> {
    let ly = &app.lyrics;
    let word = |s: String| label(s).size(15.0);
    let nudge = |s: &str, d: i64| {
        container(link(word(s.into()), ink, hot, Message::LyricsNudge(d))).padding([6, 8])
    };
    let mut r = row![].spacing(6).align_y(Center);
    if let Some(d) = ly.doubt() {
        r = r.push(word(d.into()).color(alpha(ink, ink.a * 0.75)));
    }
    r.push(nudge("\u{2212}0.5", -500))
        .push(link(word(super::lyrics::offset(ly.offset_ms)), ink, hot, Message::LyricsNudge(0)))
        .push(nudge("+0.5", 500))
        .push(sign("card", 21.0, ink, hot, Message::Card(super::card::C::Open)))
        .into()
}
/// The scrolling lyrics, or why there are none.
pub fn verses(app: &App) -> El<'_> {
    super::lyrics::view(app, Sing::Stage)
}

/// The style of the sound picture chosen instead of the interface's own, if one was.
pub fn chosen(app: &App, h: f32) -> Option<El<'_>> {
    chosen_in(app, h, (app.look.accent, app.look.p.sun))
}
/// The same in another ink, where the accent would not show on what is behind it.
pub fn chosen_in(app: &App, h: f32, (ink, hot): (Color, Color)) -> Option<El<'_>> {
    let mut pic = app.viz.picture(app.hero_live(), ink, hot, None);
    pic.shape = app.viz.face?;
    Some(pic.view(h))
}

/// The mini player's song.
pub fn small(app: &App) -> Top {
    let mut t = top_song(app);
    if app.pb.now.is_none() {
        t.title = "Nothing playing".into();
        t.by = "Duskytunes is ready".into();
    }
    t
}
/// The part of a mini player that moves its window, and what a right click offers.
pub fn grip<'a>(content: impl Into<El<'a>>) -> El<'a> {
    super::mini::draggable(content)
}
/// The way back to the whole window.
pub fn enlarge<'a>(ink: Color, hot: Color) -> El<'a> {
    sign("rail-expand", 17.0, ink, hot, Message::Mini(super::mini::M::Toggle))
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn a_headline_leaves_the_guests_out() {
        assert_eq!(plain("Instant Crush (feat. Julian Casablancas)"), "Instant Crush");
        assert_eq!(plain("Song [ft. Someone] (Live)"), "Song (Live)");
        assert_eq!(plain("Defeated"), "Defeated");
        assert_eq!(plain("(With Teeth)"), "(With Teeth)");
    }
}
