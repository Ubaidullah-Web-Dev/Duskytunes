//! Search results while typing (Ctrl+K and the search fields), and the account menu.

use super::float;
use super::kit::*;
use crate::app::{text, App, Message, Modal, Page, Pending};
use crate::theme::{self, fs};
use crate::widgets::{button, icon, label};
use iced::widget::{button as looks, column, container, mouse_area, opaque, row, space, stack};
use iced::{Center, Color, Fill, Shadow, Task};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::time::Duration;

const MOST: usize = 12;
const WORDS: usize = 6;
const PALETTE_ROW: f32 = 44.0;
const PALETTE_LIST_H: f32 = 480.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Palette,
    Home,
    Search,
}

#[derive(Default)]
pub struct Quick {
    pub place: Option<Place>,
    pub query: String,
    items: Vec<Value>,
    pub words: Vec<String>,
    loading: bool,
    active: usize,
    seq: u64,
    asked: String,
}

#[derive(Debug, Clone)]
pub enum Q {
    Palette,
    Type(String),
    Look(u64),
    Hover(usize),
    Step(i32),
    Pick(usize),
    Enter,
    Close,
}

fn tidy(q: &str) -> String {
    q.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn preview_mix(res: &Value, limit: usize) -> Vec<Value> {
    let group =
        |k: &str| res.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let groups = ["songs", "artists", "albums", "playlists"].map(group);
    let longest = groups.iter().map(|g| g.len()).max().unwrap_or(0);
    let turns = (0..longest).flat_map(|i| groups.iter().filter_map(move |g| g.get(i)));
    let mut seen = HashSet::new();
    group("top")
        .iter()
        .chain(turns)
        .filter(|i| seen.insert((text(i, "kind"), text(i, "id"))))
        .take(limit)
        .cloned()
        .collect()
}

impl App {
    pub fn quick_open(&self) -> bool {
        self.quick.place.is_some()
    }
    fn quick_text(&self) -> &str {
        match self.quick.place {
            Some(Place::Palette) => &self.quick.query,
            Some(Place::Home) => &self.home.query,
            Some(Place::Search) => &self.search.query,
            None => "",
        }
    }
    pub fn quick_typed(&mut self, place: Place) -> Task<Message> {
        self.quick.place = Some(place);
        self.quick.seq += 1;
        if tidy(self.quick_text()).chars().count() < 2 {
            self.quick.items.clear();
            self.quick.words.clear();
            self.quick.loading = false;
            if place != Place::Palette {
                self.quick.place = None;
            }
            return Task::none();
        }
        self.quick.loading = true;
        let seq = self.quick.seq;
        let wait = async { tokio::time::sleep(Duration::from_millis(150)).await };
        Task::perform(wait, move |_| Message::Quick(Q::Look(seq)))
    }
    pub fn quick_reply(&mut self, q: String, res: Result<Value, String>) {
        if q != self.quick.asked || q != tidy(self.quick_text()) {
            return;
        }
        self.quick.loading = false;
        if let Ok(v) = res {
            self.quick.items = preview_mix(&v, MOST);
            self.quick.active = 0;
        }
    }
    pub fn quick_words(&mut self, q: String, res: Result<Value, String>) {
        if q != self.quick.asked || q != tidy(self.quick_text()) {
            return;
        }
        let all = res.ok().and_then(|v| serde_json::from_value::<Vec<String>>(v).ok());
        self.quick.words = all
            .unwrap_or_default()
            .into_iter()
            .filter(|w| !w.eq_ignore_ascii_case(&q))
            .take(WORDS)
            .collect();
    }
    pub fn quick_close(&mut self) {
        if self.quick.place == Some(Place::Palette) {
            self.backdrop = None;
        }
        self.quick = Quick { seq: self.quick.seq + 1, ..Quick::default() };
    }
    fn quick_rows(&self) -> usize {
        let all = self.quick.place == Some(Place::Palette)
            && tidy(&self.quick.query).chars().count() >= 2;
        self.quick.items.len() + usize::from(all)
    }

    pub fn quick(&mut self, m: Q) -> Task<Message> {
        match m {
            Q::Palette if self.quick.place == Some(Place::Palette) => self.quick_close(),
            Q::Palette => return self.open_modal(Modal::Palette),
            Q::Type(q) => {
                self.quick.query = q;
                return self.quick_typed(Place::Palette);
            }
            Q::Look(seq) => {
                let q = tidy(self.quick_text());
                if seq == self.quick.seq && !q.is_empty() {
                    self.quick.asked = q.clone();
                    self.request(
                        "search_suggestions",
                        json!({ "query": q }),
                        Pending::Words(q.clone()),
                    );
                    self.request("search_all", json!({ "query": q }), Pending::Quick(q));
                }
            }
            Q::Hover(i) => self.quick.active = i,
            Q::Step(d) => {
                let n = self.quick_rows() as i32;
                if n > 0 {
                    self.quick.active = (self.quick.active as i32 + d).rem_euclid(n) as usize;
                }
                if self.quick.place == Some(Place::Palette) {
                    let y =
                        ((self.quick.active as f32 + 1.0) * PALETTE_ROW - PALETTE_LIST_H).max(0.0);
                    let to = iced::widget::scrollable::AbsoluteOffset { x: 0.0, y };
                    return iced::widget::operation::scroll_to("palette", to);
                }
            }
            Q::Pick(i) => {
                let all = i == self.quick.items.len() && i < self.quick_rows();
                let item = self.quick.items.get(i).cloned();
                let q = tidy(&self.quick.query);
                if item.is_none() && !all {
                    return Task::none();
                }
                self.quick_close();
                return match item {
                    Some(item) => {
                        self.home.query.clear();
                        self.update(Message::OpenCard(item))
                    }
                    None => self.update(Message::SearchFor(q)),
                };
            }
            Q::Enter => {
                let ready = !self.quick.loading && self.quick.active < self.quick_rows();
                match self.quick.place {
                    Some(Place::Palette) if !ready => {
                        return self.quick(Q::Pick(self.quick.items.len()))
                    }
                    Some(_) if ready => return self.quick(Q::Pick(self.quick.active)),
                    _ => {}
                }
                self.quick_close();
                let m = if self.page() == Page::Home {
                    Message::HeroSubmit
                } else {
                    Message::SearchSubmit
                };
                return self.update(m);
            }
            Q::Close => self.quick_close(),
        }
        Task::none()
    }
}

fn result<'a>(app: &'a App, i: usize, h: f32, art: f32, side: f32) -> El<'a> {
    let l = &app.look;
    let it = &app.quick.items[i];
    let kind = text(it, "kind");
    let (glyph, radius) = match kind {
        "artist" => ("user", art / 2.0),
        "album" => ("cd", l.radius()),
        "playlist" => ("playlist", l.radius()),
        _ => ("music", l.radius()),
    };
    let sub = if text(it, "subtitle").is_empty() { kind } else { text(it, "subtitle") };
    let r = row![
        artwork(app, text(it, "thumbnail"), art, radius, glyph),
        column![
            label(text(it, "title")).size(fs::MD).color(l.p.ink).fill(),
            label(sub).size(fs::SM).color(l.ink_muted()).fill()
        ]
        .width(Fill),
        eyebrow(&sentence(&kind.to_uppercase()), l.ink_faint())
    ]
    .spacing(8)
    .align_y(Center);
    choice(l, container(r).padding([0.0, side]), h, app.quick.active == i, i)
}

fn choice<'a>(l: &Look, content: impl Into<El<'a>>, h: f32, on: bool, i: usize) -> El<'a> {
    let base = on.then(|| l.tint10());
    mouse_area(row_btn(l, content, h, base, None, Message::Quick(Q::Pick(i))))
        .on_move(move |_| Message::Quick(Q::Hover(i)))
        .into()
}

fn words(app: &App) -> El<'_> {
    let l = &app.look;
    let all = app.quick.words.iter().map(|w| chip(l, w, false, Message::SearchFor(w.clone())));
    container(row(all).spacing(6).wrap().vertical_spacing(12))
        .width(Fill)
        .height(WORDS_H)
        .padding([6, 8])
        .clip(true)
        .into()
}
const WORDS_H: f32 = 44.0;

pub fn palette(app: &App) -> El<'_> {
    let l = &app.look;
    let q = &app.quick;
    let typed = tidy(&q.query);
    let input = row![
        icon("search", fs::LG).color(l.ink_muted()),
        field(
            l,
            "palette-search",
            "Search everything\u{2026}",
            &q.query,
            fs::LG,
            |s| Message::Quick(Q::Type(s)),
            Message::Quick(Q::Enter)
        )
    ]
    .spacing(8)
    .align_y(Center);
    let mut col = column![container(input).padding(12), hline(l.line())];
    let note = |s: &str| -> El<'_> {
        container(label(s).size(fs::SM).color(l.ink_muted())).padding(12).into()
    };
    if typed.chars().count() < 2 {
        col = col.push(note("Type to search."));
    } else {
        if !q.words.is_empty() {
            col = col.push(words(app));
        }
        if !q.items.is_empty() {
            let rows = column((0..q.items.len()).map(|i| result(app, i, PALETTE_ROW, 40.0, 12.0)));
            let h = (q.items.len() as f32 * PALETTE_ROW).min(PALETTE_LIST_H);
            col = col.push(container(super::frame::vscroll(l, "palette", rows)).height(h));
        } else if !q.loading {
            col = col.push(note("Nothing quick for that."));
        }
        let i = q.items.len();
        let all = row![
            icon("search", fs::MD).color(l.ink_muted()),
            label(format!("All results for \u{201c}{typed}\u{201d}"))
                .size(fs::MD)
                .color(l.p.ink)
                .fill(),
            icon("arrow-right", fs::SM).color(l.ink_muted())
        ]
        .spacing(8)
        .align_y(Center);
        col = col.push(choice(l, container(all).padding([0, 12]), PALETTE_ROW, q.active == i, i));
    }
    let card = float::frame(l, true, col).width(640.0f32.min(app.size.width - 32.0)).clip(true);
    let card = float::opening(l, true, opaque(card)).from(0.5, 0.0);
    let card = container(card).padding(pad(80.0, 16.0, 0.0, 16.0)).center_x(Fill);
    super::overlay::modal(app, 0.45, Message::Quick(Q::Close), card)
}

pub fn under<'a>(app: &'a App, place: Place, rest: impl Into<El<'a>>) -> El<'a> {
    under_at(app, place, (0.0, 0.0), 640.0, rest)
}
/// The suggestions below a search field. `at`: how far the field is from the left and right edge.
pub fn under_at<'a>(
    app: &'a App,
    place: Place,
    at: (f32, f32),
    wide: f32,
    rest: impl Into<El<'a>>,
) -> El<'a> {
    let l = &app.look;
    let q = &app.quick;
    if q.place != Some(place) || (q.items.is_empty() && q.words.is_empty() && !q.loading) {
        return rest.into();
    }
    let mut col =
        column![container(eyebrow("Suggestions", l.ink_faint())).padding(pad(12.0, 0.0, 6.0, 8.0))];
    let mut h = 40.0;
    if !q.words.is_empty() {
        h += WORDS_H;
        col = col.push(words(app));
    }
    // End after a whole row, so that nothing is cut in half.
    let most = (app.size.height * 0.56).min(500.0);
    let mut shown = h;
    for i in 0..q.items.len() {
        let (row_h, art) = if i == 0 { (56.0, 44.0) } else { (48.0, 36.0) };
        h += row_h;
        if h <= most {
            shown = h;
        }
        col = col.push(result(app, i, row_h, art, 8.0));
    }
    let edges = if place == Place::Search { at } else { (0.0, 0.0) };
    let list = container(super::frame::vscroll(l, "suggestions", col)).padding(4);
    let panel = float::frame(l, false, list).width(Fill).height(shown + 8.0 + float::extra());
    let panel = container(opaque(panel)).max_width(wide);
    let panel = float::opening(l, true, panel).from(0.5, 0.0);
    let panel = container(panel).padding(pad(6.0, edges.1, 0.0, edges.0));
    stack![rest.into(), panel].width(Fill).into()
}

pub fn account_menu(app: &App, from: crate::app::Spot, closing: bool) -> El<'_> {
    let l = &app.look;
    let pb = &app.pb;
    let is = |v: &Value| v.get("signedIn").and_then(Value::as_bool).unwrap_or(false);
    let has = |k: &str| pb.auth.get(k).and_then(Value::as_bool).unwrap_or(false);
    let halfway = has("selectionRequired");
    let who = |v: &Value| match (is(v), text(v, "name")) {
        (true, n) if !n.is_empty() => n.to_string(),
        (true, _) => "Signed in".into(),
        _ => "Not signed in".into(),
    };
    let head = |glyph: El<'static>, name: String, sub: String| -> El<'_> {
        container(
            row![
                glyph,
                column![
                    label(name).size(fs::MD).color(l.p.ink).fill(),
                    label(sub).size(fs::SM).color(l.ink_muted()).fill()
                ]
                .width(Fill)
            ]
            .spacing(8)
            .align_y(Center),
        )
        .padding(4)
        .into()
    };
    let act = |on: bool,
               glyph: &'static str,
               name: &str,
               calls: (&'static str, &'static str)|
     -> El<'_> {
        let c = if on { l.p.alert } else { l.p.ink };
        let r = row![
            icon(if on { "close" } else { glyph }, fs::MD).color(c),
            label(if on { "Sign out" } else { name }).size(fs::MD).color(c).fill()
        ]
        .spacing(8)
        .align_y(Center);
        let msg = Message::AccountPick(if on { calls.1 } else { calls.0 });
        row_btn(l, container(r).padding([0, 8]), 36.0, None, None, msg)
    };
    let brand = |name: &'static str, lit: bool| -> El<'static> {
        icon(name, fs::LG)
            .color(if lit { theme::provider_color(name) } else { l.ink_muted() })
            .into()
    };
    let (yt, sp, td) = (is(&pb.auth), is(&pb.spotify), is(&pb.tidal));
    let avatar = text(&pb.auth, "thumbnail");
    let face: El = if yt && !avatar.is_empty() {
        artwork(app, avatar, 32.0, 16.0, "account")
    } else {
        icon("youtube-music", fs::LG).color(l.ink_muted()).into()
    };
    let yt_sub = match (halfway, yt) {
        (true, _) => "One step left: choose your channel",
        (_, true) => "YouTube Music",
        _ => "Sign in to sync your library",
    };
    let channels = (yt && (halfway || has("canSwitch"))).then(|| {
        let name = if halfway { "Choose your channel" } else { "Switch channel" };
        let c = if halfway { l.accent } else { l.p.ink };
        let r = row![icon("group", fs::MD).color(c), label(name).size(fs::MD).color(c).fill()];
        let r = container(r.spacing(8).align_y(Center)).padding([0, 8]);
        row_btn(l, r, 36.0, None, None, Message::Channels)
    });
    let me = container(
        row![
            face,
            column![
                label(who(&pb.auth)).size(fs::MD).color(l.p.ink).fill(),
                label(yt_sub).size(fs::SM).color(l.ink_muted()).fill()
            ]
            .width(Fill)
        ]
        .spacing(8)
        .align_y(Center),
    )
    .padding(4);
    let mut col = column![me]
        .push(channels)
        .push(
            column![
                act(yt, "account", "Sign in with Google", ("sign_in", "sign_out")),
                hline(l.line()),
                head(
                    brand("spotify", sp),
                    who(&pb.spotify),
                    match (sp, super::settings::free(&pb.spotify)) {
                        (false, _) => "Premium or free",
                        (_, true) => "Free \u{b7} plays from YouTube Music",
                        _ => "Premium",
                    }
                    .into()
                ),
                act(sp, "spotify", "Sign in to Spotify", ("spotify_sign_in", "spotify_sign_out")),
                hline(l.line()),
            ]
            .spacing(4),
        )
        .spacing(4);
    let code = text(&pb.tidal, "code");
    if td || !code.is_empty() {
        let or = |k: &str, d: &str| {
            if text(&pb.tidal, k).is_empty() {
                d.to_string()
            } else {
                text(&pb.tidal, k).to_string()
            }
        };
        let sub = if code.is_empty() {
            format!("Tidal \u{b7} {}", or("quality", "LOSSLESS"))
        } else {
            format!("Enter {code} at {}", or("url", "link.tidal.com"))
        };
        col = col.push(head(brand("tidal", td), who(&pb.tidal), sub));
    }
    col = col.push(act(td, "tidal", "Sign in to TIDAL", ("tidal_sign_in", "tidal_sign_out")));
    const W: f32 = 248.0;
    let menu = float::frame(l, false, container(col).padding(6)).width(W);
    let tall = if code.is_empty() && !td { 292.0 } else { 340.0 };
    let hung = super::overlay::hang(from, (W, tall), app.size, super::faces::rail(app.size.width));
    let t = l.t.clone();
    let away = button(space()).width(Fill).height(Fill).on_press(Message::CloseOverlay).style(
        move |_, _| looks::Style {
            background: None,
            text_color: t.p.ink,
            border: border(Color::TRANSPARENT, 0.0, 0.0),
            shadow: Shadow::default(),
            snap: true,
        },
    );
    let menu: El = if closing { menu.into() } else { opaque(menu) };
    let menu = float::opening(l, false, menu).from(hung.from.0, hung.from.1).closing(closing);
    let away: El = if closing { space().into() } else { away.into() };
    stack![away, hung.lay(app.size, menu)].width(Fill).height(Fill).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_mix_takes_turns_and_never_repeats() {
        let c = |kind: &str, id: &str| json!({ "kind": kind, "id": id });
        let res = json!({ "top": [c("song", "a")], "songs": [c("song", "a"), c("song", "b"), c("song", "c")],
            "artists": [c("artist", "a")], "albums": [] });
        let ids = |n| {
            preview_mix(&res, n)
                .iter()
                .map(|i| format!("{}:{}", text(i, "kind"), text(i, "id")))
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(12), ["song:a", "artist:a", "song:b", "song:c"]);
        assert_eq!(ids(2).len(), 2);
        assert!(preview_mix(&json!({}), 12).is_empty());
    }
}
