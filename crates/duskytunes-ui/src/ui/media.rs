//! Playlist, album, artist, list and Library pages.

use super::frame::{hscroll, scroll_bare, vscroll};
use super::home::{card, cards, page_width, section_head, shelf};
use super::kit::*;
use super::tracks::{self, Opts};
use crate::app::{matching, text, App, MenuFor, Message, Page};
use crate::face::{self, Face};
use crate::ids;
use crate::theme::{self, fs, size};
use crate::widgets::{icon, label};
use iced::widget::{column, container, mouse_area, row, space, text as para};
use iced::{Center, Fill};
use serde_json::{json, Value};

pub const LIBRARY_TABS: [(&str, &str); 6] = [
    ("playlists", "Playlists"),
    ("songs", "Songs"),
    ("albums", "Albums"),
    ("artists", "Artists"),
    ("local", "Local"),
    ("recap", "Recap"),
];

fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
}

pub fn scroll<'a>(app: &App, content: impl Into<El<'a>>) -> El<'a> {
    // Pages that are made of windows, or fill one, begin where they want to.
    let own = matches!(app.page(), Page::Home | Page::Playlist | Page::Album);
    let content = content.into();
    let page = if own {
        scroll_bare(&app.look, "page", content)
    } else {
        vscroll(&app.look, "page", content)
    };
    page.on_scroll(|v| {
        let y = v.absolute_offset().y;
        Message::Scrolled(y, v.content_bounds().height - y - v.bounds().height)
    })
    .into()
}

pub fn centred<'a>(app: &App, s: &str, retry: bool) -> El<'a> {
    let l = &app.look;
    let mut c = column![].spacing(18).align_x(Center);
    if s.ends_with('\u{2026}') {
        c = c.push(icon("loading", 40.0).color(l.accent));
    }
    c = c.push(label(s).size(fs::MD).color(l.ink_muted()));
    if retry {
        c = c.push(btn(l, None, "Try again", false, Message::Reload));
    }
    container(c).center(Fill).into()
}

pub fn loaded<'a>(app: &'a App, what: &str) -> Result<&'a Value, El<'a>> {
    let m = &app.route().media;
    match &m.data {
        _ if m.loading => Err(centred(app, &format!("Loading {what}\u{2026}"), false)),
        _ if !m.error.is_empty() => Err(centred(app, &m.error, true)),
        Some(d) => Ok(d),
        None => Err(space().into()),
    }
}

pub struct Hero<'a> {
    pub eyebrow: &'a str,
    pub title: &'a str,
    pub meta: String,
    pub art: &'a str,
    pub round: bool,
    pub glyph: &'static str,
    pub saved: Option<bool>,
    pub primary: Option<(&'static str, Message)>,
    pub more: bool,
}
impl Default for Hero<'_> {
    fn default() -> Self {
        Hero {
            eyebrow: "",
            title: "",
            meta: String::new(),
            art: "",
            round: false,
            glyph: "music",
            saved: None,
            primary: None,
            more: true,
        }
    }
}

pub fn hero<'a>(app: &'a App, h: Hero<'a>) -> El<'a> {
    let l = &app.look;
    let art = size::HERO_ART;
    let mut words = column![].spacing(8).width(Fill);
    if !h.eyebrow.is_empty() {
        words = words.push(eyebrow(&h.eyebrow, l.ink_faint()));
    }
    let lh = theme::natural_line(theme::display()) * 1.05;
    words = words.push(
        container(
            para(h.title)
                .font(theme::display())
                .size(fs::TITLE)
                .line_height(lh)
                .color(l.p.ink)
                .width(Fill),
        )
        .max_height((fs::TITLE * lh * 2.0).ceil())
        .clip(true),
    );
    if !h.meta.is_empty() {
        words = words.push(label(h.meta).size(fs::SM).color(l.ink_muted()).fill());
    }
    let (name, go) = h.primary.unwrap_or(("Play", Message::PlayFrom(None, Some(false))));
    let mut buttons = row![btn(l, Some("play"), name, true, go)].spacing(8);
    if let Some(saved) = h.saved {
        buttons = buttons.push(
            like_btn(SAVED, saved)
                .size(fs::MD)
                .dia(36.0)
                .outlined()
                .on(l, Some(Message::ToggleSaved)),
        );
    }
    if h.more {
        buttons = buttons.push(
            ib("more")
                .size(fs::MD)
                .dia(36.0)
                .outlined()
                .on(l, Some(Message::OpenMenu(MenuFor::Page))),
        );
    }
    words = words.push(container(buttons).padding(pad(8.0, 0.0, 0.0, 0.0)));
    let radius = if h.round { art / 2.0 } else { l.radius() };
    container(row![artwork(app, h.art, art, radius, h.glyph), words].spacing(24).align_y(Center))
        .padding(pad(0.0, 0.0, 16.0, 0.0))
        .into()
}

pub fn filter<'a>(app: &'a App, hint: &'a str) -> El<'a> {
    let l = &app.look;
    let b = container(
        row![
            icon("search", fs::SM).color(l.ink_muted()),
            field(
                l,
                "filter",
                hint,
                &app.route().media.query,
                fs::SM,
                Message::MediaQuery,
                Message::Noop
            )
        ]
        .spacing(8)
        .align_y(Center),
    )
    .padding([0, 8])
    .width(208)
    .height(size::CTL_H)
    .align_y(Center)
    .style(plate(l.p.paper_lift, l.line(), l.radius()));
    typed(l, b)
}

fn description<'a>(app: &'a App, d: &'a Value) -> Option<El<'a>> {
    let l = &app.look;
    let s = text(d, "description");
    if s.is_empty() {
        return None;
    }
    let open = app.route().media.expanded;
    // Tall letters reach out of a tight line, and would show below the last one.
    let lh = theme::natural_line(theme::ui()).max(1.28);
    let body = para(s).size(fs::SM).line_height(lh).color(l.p.ink_dim).width(Fill);
    let body = container(body).clip(true).max_height(if open {
        f32::INFINITY
    } else {
        (fs::SM * lh * 2.0).floor()
    });
    let more = mouse_area(eyebrow(if open { "Less" } else { "More" }, l.ink_muted()))
        .on_press(Message::MediaExpand)
        .interaction(iced::mouse::Interaction::Pointer);
    Some(if s.len() > 120 { column![body, more].spacing(2).into() } else { body.into() })
}

pub fn collection<'a>(
    app: &'a App,
    d: &'a Value,
    head: El<'a>,
    controls: El<'a>,
    o: Opts,
    tail: Option<El<'a>>,
) -> El<'a> {
    let l = &app.look;
    let m = &app.route().media;
    let items = arr(d, "items");
    let shown = matching(items, &m.query);
    let mut top = column![head, controls].spacing(16);
    if let Some(x) = description(app, d) {
        top = top.push(x);
    }
    let rows: Vec<&Value> = shown.iter().map(|i| &items[*i]).collect();
    let o = Opts { scroll: Some(m.scroll), ..o };
    let table = tracks::table(app, &rows, o, |i| Message::PlayFrom(Some(shown[i]), None));
    let q = m.query.trim();
    let note = if m.loading_more {
        "Loading more\u{2026}".to_string()
    } else if !q.is_empty() && rows.is_empty() {
        format!("No tracks match \u{201c}{q}\u{201d}.")
    } else if m.more_error {
        "Could not load more tracks.".into()
    } else if q.is_empty() && text(d, "continuation").is_empty() {
        format!("{} tracks", items.len())
    } else {
        String::new()
    };
    let foot = tail.unwrap_or_else(|| {
        let note = match m.loading_more {
            true => busy(&note, l.ink_faint()),
            false => eyebrow(&note, l.ink_faint()),
        };
        container(note).center_x(Fill).center_y(96).into()
    });
    scroll(app, column![container(top).padding(pad(0.0, 0.0, 12.0, 0.0)), table, foot])
}

pub fn playlist(app: &App) -> El<'_> {
    let d = match loaded(app, "playlist") {
        Ok(d) => d,
        Err(e) => return e,
    };
    let l = &app.look;
    let id = text(&app.route().params, "id");
    let n = arr(d, "items").len();
    let meta = match text(d, "subtitle") {
        "" if n > 0 => format!("{n} track{}", if n == 1 { "" } else { "s" }),
        s => s.to_string(),
    };
    let smart = ids::is_smart_playlist(id);
    let kind = match id {
        _ if smart => "Smart playlist",
        i if i.starts_with(ids::LOCAL_PLAYLIST) => "Local playlist",
        "VLLM" => "Your library",
        _ => "Playlist",
    };
    let art = if text(d, "cover").is_empty() { text(d, "thumbnail") } else { text(d, "cover") };
    let head = hero(
        app,
        Hero {
            eyebrow: kind,
            title: text(d, "title"),
            meta,
            art,
            glyph: if smart { "on-repeat" } else { "playlist" },
            ..Hero::default()
        },
    );
    let mut controls =
        row![btn(l, Some("shuffle"), "Shuffle", false, Message::PlayFrom(None, Some(true)))]
            .spacing(12);
    if d.get("sortMenu").is_some_and(|s| !s.is_null()) {
        let now = app.route().media.sort.as_str();
        let name = crate::app::SORTS.iter().find(|s| s.0 == now).map_or("Default", |s| s.1);
        controls =
            controls.push(btn(l, Some("sort"), name, false, Message::OpenMenu(MenuFor::Sort)));
    }
    let controls = controls.push(space::horizontal()).push(filter(app, "Filter")).align_y(Center);
    let o =
        Opts { source: text(d, "title").into(), removable: app.owns_playlist(), ..Opts::default() };
    collection(app, d, head, controls.into(), o, None)
}

pub fn album(app: &App) -> El<'_> {
    let d = match loaded(app, "album") {
        Ok(d) => d,
        Err(e) => return e,
    };
    let l = &app.look;
    let n = arr(d, "items").len();
    let count = format!("{n} track{}", if n == 1 { "" } else { "s" });
    let second = match text(d, "secondSubtitle") {
        "" if n > 0 => count.as_str(),
        s => s,
    };
    let meta = [text(d, "artist"), second]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("  \u{b7}  ");
    let local = ids::is_local(text(&app.route().params, "id"));
    let saved = d.get("inLibrary").and_then(Value::as_bool).unwrap_or(false);
    let head = hero(
        app,
        Hero {
            eyebrow: if text(d, "subtitle").is_empty() { "Album" } else { text(d, "subtitle") },
            title: text(d, "title"),
            meta,
            art: text(d, "thumbnail"),
            glyph: "cd",
            saved: (!local).then_some(saved),
            ..Hero::default()
        },
    );
    let controls = row![
        btn(l, Some("shuffle"), "Shuffle", false, Message::PlayFrom(None, Some(true))),
        space::horizontal(),
        filter(app, "Search this album")
    ]
    .align_y(Center);
    let shelves = column(arr(d, "sections").iter().map(|s| shelf(app, s)))
        .spacing(36)
        .padding(pad(24.0, 0.0, 80.0, 0.0));
    let o =
        Opts { thumbs: false, album: false, source: text(d, "title").into(), ..Opts::default() };
    collection(app, d, head, controls.into(), o, Some(shelves.into()))
}

pub fn artist(app: &App) -> El<'_> {
    let d = match loaded(app, "artist") {
        Ok(d) => d,
        Err(e) => return e,
    };
    let l = &app.look;
    let sc = text(d, "kind") == "soundcloud";
    let count = |k: &str, unit: &str| {
        d.get(k)
            .and_then(Value::as_u64)
            .filter(|n| *n > 0)
            .map(|n| format!("{} {unit}", fmt_count(n)))
    };
    let meta: Vec<String> = if sc {
        [
            Some(text(d, "city").to_string()),
            count("followers", "followers"),
            count("trackCount", "tracks"),
        ]
        .into_iter()
        .flatten()
        .collect()
    } else {
        vec![text(d, "subscribers").into(), text(d, "monthlyListeners").into()]
    };
    let meta = meta.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  \u{b7}  ");
    let name = text(d, "name");
    let head = hero(
        app,
        Hero {
            eyebrow: "Artist",
            title: name,
            meta,
            art: text(d, "thumbnail"),
            round: true,
            glyph: "user",
            ..Hero::default()
        },
    );
    let mut controls =
        row![btn(l, Some("shuffle"), "Shuffle", false, Message::PlayFrom(None, Some(true)))]
            .spacing(12);
    if !sc {
        let subscribed = d.get("subscribed").and_then(Value::as_bool).unwrap_or(false);
        let sub = match (app.signed_in(), subscribed) {
            (false, _) => "Save to library",
            (_, true) => "Subscribed",
            _ => "Subscribe",
        };
        let id = text(&app.route().params, "id").to_string();
        controls = controls
            .push(btn(
                l,
                Some("radio"),
                "Radio",
                false,
                Message::StartRadio("artist", id, name.into()),
            ))
            .push(btn(
                l,
                Some(if subscribed { "check-circle" } else { "add" }),
                sub,
                false,
                Message::ToggleSub,
            ));
    }
    let mut col = column![head, controls].spacing(16);
    if let Some(x) = description(app, d) {
        col = col.push(x);
    }
    let songs = arr(d, if sc { "tracks" } else { "topSongs" });
    if !songs.is_empty() {
        let all = text(d, "topSongsId");
        let more = (!all.is_empty())
            .then(|| Message::Nav(Page::Playlist, json!({ "id": all, "title": "Top songs" })));
        let rows: Vec<&Value> = songs.iter().take(if sc { usize::MAX } else { 5 }).collect();
        let o = Opts {
            source: name.into(),
            scroll: sc.then_some(app.route().media.scroll),
            album: !sc,
            ..Opts::default()
        };
        col =
            col.push(container(section_head(l, "Popular", more)).padding(pad(8.0, 0.0, 0.0, 0.0)));
        col = col.push(tracks::table(app, &rows, o, |i| Message::PlayFrom(Some(i), None)));
    }
    let mut shelves = column![].spacing(36).padding(pad(24.0, 0.0, 80.0, 0.0));
    if sc {
        for (k, title) in [("albums", "Albums"), ("playlists", "Playlists")] {
            if !arr(d, k).is_empty() {
                let rail = cards(app, arr(d, k), size::CARD_W, 16.0);
                shelves = shelves.push(column![section_head(l, title, None), rail].spacing(16));
            }
        }
    }
    for s in arr(d, "sections").iter().filter(|s| !is_video_shelf(text(s, "title"))) {
        shelves = shelves.push(shelf(app, s));
    }
    scroll(app, col.push(shelves))
}

fn is_video_shelf(title: &str) -> bool {
    let t = title.to_lowercase();
    t.contains("music video") || t.contains("musicvideo") || t.contains("video for you")
}

pub fn fmt_count(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1_000..=999_999 => format!("{:.1}K", n as f64 / 1e3).replace(".0K", "K"),
        _ => format!("{:.1}M", n as f64 / 1e6).replace(".0M", "M"),
    }
}

pub fn grid<'a>(app: &'a App, items: &[Value]) -> El<'a> {
    let w = page_width(app);
    let gap = 16.0;
    let cols = (((w + gap) / (size::CARD_W + gap)).floor() as usize).max(2);
    let cell = ((w + gap) / cols as f32).floor() - gap;
    // Only the rows of cards near the visible part are built.
    let rows: Vec<&[Value]> = items.chunks(cols).collect();
    let h = cell + 80.0;
    let shown = tracks::window(rows.len(), h, app.route().media.scroll, app.size.height);
    let mut col = column![space().height(shown.start as f32 * h)];
    for r in &rows[shown.clone()] {
        let cards = row(r.iter().map(|i| card(app, i, cell))).spacing(gap);
        col = col.push(container(cards).height(h));
    }
    col.push(space().height((rows.len() - shown.end) as f32 * h + 80.0)).into()
}

pub fn list(app: &App) -> El<'_> {
    let l = &app.look;
    let title = match text(&app.route().params, "title") {
        "" => "More",
        t => t,
    };
    let head =
        label(title).font(theme::display()).size(theme::head(fs::TITLE)).color(l.p.ink).fill();
    let d = match loaded(app, "") {
        Ok(d) if d.is_object() => {
            let controls = row![
                btn(l, Some("play"), "Play", true, Message::PlayFrom(None, Some(false))),
                btn(l, Some("shuffle"), "Shuffle", false, Message::PlayFrom(None, Some(true))),
                space::horizontal(),
                filter(app, "Filter")
            ];
            let controls = controls.spacing(12).align_y(Center);
            let o = Opts { source: title.into(), ..Opts::default() };
            return collection(app, d, head.into(), controls.into(), o, None);
        }
        Ok(d) => d.as_array().map(Vec::as_slice).unwrap_or_default(),
        Err(e) => return column![head, e].into(),
    };
    if d.is_empty() {
        return column![head, centred(app, "Nothing here.", false)].into();
    }
    scroll(app, column![head, grid(app, d)].spacing(24))
}

pub fn library(app: &App) -> El<'_> {
    let l = &app.look;
    let tab = app.library_tab();
    if super::library::gated(app) && tab != "recap" {
        return super::library::spotify_gate(app);
    }
    let data = app.route().media.data.as_ref();
    let grid_items: &[Value] = match tab {
        "playlists" => &app.playlists,
        "albums" | "artists" => {
            data.and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
        }
        _ => &[],
    };
    let is_grid = matches!(tab, "playlists" | "albums" | "artists");
    // Pixel letters are much wider than normal ones.
    let size = if face::now() == Face::Arcade { fs::TITLE * 0.7 } else { fs::TITLE };
    let mut names =
        column![label("Library").font(theme::display()).size(theme::head(size)).color(l.p.ink)]
            .spacing(4);
    if is_grid {
        let unit = tab.trim_end_matches('s');
        let n = grid_items.len();
        let meta = format!("{n} {unit}{}", if n == 1 { "" } else { "s" });
        names = names.push(label(meta).size(fs::SM).color(l.ink_muted()));
    }
    let new = Message::OpenDialog(crate::app::Dialog::NewPlaylist {
        name: String::new(),
        songs: Vec::new(),
    });
    let head = row![
        names,
        space::horizontal(),
        btn(
            l,
            Some("add"),
            "Import",
            false,
            Message::Set(super::settings::Set::Browse(super::settings::Pick::Import))
        ),
        btn(l, Some("playlist"), "New playlist", true, new)
    ]
    .spacing(16)
    .align_y(Center);
    let tabs = LIBRARY_TABS.iter().map(|(k, name)| {
        chip(l, name, tab == *k, Message::Nav(Page::Library, json!({ "tab": k })))
    });
    let top = column![head, hscroll(l, row(tabs).spacing(8)), hline(l.line())].spacing(16);
    let body: El = match tab {
        "songs" => match loaded(app, "your songs") {
            Err(e) => e,
            Ok(d) => {
                let n = arr(d, "items").len();
                let controls = row![
                    btn(l, Some("play"), "Play", true, Message::PlayFrom(None, Some(false))),
                    btn(l, Some("shuffle"), "Shuffle", false, Message::PlayFrom(None, Some(true))),
                    space::horizontal(),
                    filter(app, "Filter")
                ]
                .spacing(12)
                .align_y(Center);
                if n == 0 {
                    centred(
                        app,
                        "No liked songs yet. Tap the heart on a track to keep it here.",
                        false,
                    )
                } else {
                    let o = Opts { source: app.library_songs().1.into(), ..Opts::default() };
                    collection(app, d, space().into(), controls.into(), o, None)
                }
            }
        },
        "local" => super::library::local(app),
        "recap" => super::recap::view(app),
        _ if tab != "playlists" && app.route().media.loading => {
            centred(app, "Loading\u{2026}", false)
        }
        _ if grid_items.is_empty() => centred(
            app,
            if app.signed_in() { "Nothing saved yet." } else { "Sign in to see your library." },
            false,
        ),
        _ => scroll(app, container(grid(app, grid_items)).padding(pad(16.0, 0.0, 0.0, 0.0))),
    };
    column![top, body].into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_read_like_the_old_client() {
        assert_eq!(fmt_count(950), "950");
        assert_eq!(fmt_count(12_300), "12.3K");
        assert_eq!(fmt_count(2_000_000), "2M");
    }
    #[test]
    fn video_shelves_are_left_out() {
        assert!(is_video_shelf("Music videos"));
        assert!(!is_video_shelf("Albums"));
    }
}
