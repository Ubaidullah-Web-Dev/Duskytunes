//! The application: state, messages and what each does. Views live in `ui/`.

use crate::daemon::{self, Link};
use crate::playback::{Playback, ToastKind};
use crate::ui::kit::Look;
use crate::{art, ids, live, prefs::Prefs, room, theme, ui};
use iced::keyboard::{self, key::Named, Key};
use iced::widget::image::Handle;
use iced::{window, Element, Size, Subscription, Task};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    Home,
    Search,
    Library,
    Playlist,
    Album,
    Artist,
    List,
    Radio,
    Downloads,
    Settings,
}

impl Page {
    pub fn parse(s: &str) -> Option<Page> {
        Some(match s {
            "home" => Page::Home,
            "search" => Page::Search,
            "library" => Page::Library,
            "playlist" => Page::Playlist,
            "album" => Page::Album,
            "artist" => Page::Artist,
            "list" => Page::List,
            "radio" => Page::Radio,
            "downloads" => Page::Downloads,
            "settings" => Page::Settings,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            Page::Home => "Home",
            Page::Search => "Search",
            Page::Library => "Library",
            Page::Playlist => "Playlist",
            Page::Album => "Album",
            Page::Artist => "Artist",
            Page::List => "List",
            Page::Radio => "Radio",
            Page::Downloads => "Downloads",
            Page::Settings => "Settings",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Route {
    pub page: Page,
    pub params: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lab {
    Spectrum,
    Oscilloscope,
    Vectorscope,
}

/// What to do with a reply.
#[derive(Debug, Clone)]
enum Pending {
    /// Say so when it fails.
    Report,
    Quiet,
    Snapshot,
    Home(u64),
    HomeMore(u64),
    SearchAll(String),
    SearchSongs(String),
    Expanded(String),
    ExpandedMore(String),
    Library,
    Personal,
    /// An album or playlist fetched in order to be played.
    PlayMedia(Value),
}

#[derive(Debug, Clone)]
pub enum Message {
    Daemon(daemon::Event),
    ThemeChanged,
    Levels(Vec<f32>),
    Ctl(String),
    Opened(window::Id),
    Monitor(Option<Size>),
    Resized(Size),
    Key(keyboard::Event),
    WantArt(String),
    ArtLoaded(String, Result<art::Art, String>),
    RoomReady(room::Spec, Handle),
    ToastGone(u64),

    Nav(Page, Value),
    Back,
    ToggleSidebar,
    TogglePanel,
    ToggleLab,
    LabMode(Lab),
    LabCurve(bool),
    /// A daemon method whose only visible answer is an error.
    Call(&'static str, Value),
    SetProvider(&'static str),
    /// Something the QML client has and this one does not yet.
    NotYet(&'static str),

    OpenCard(Value),
    PlayCard(Value),
    Seek(f64),
    SeekDone,
    Volume(f64),
    VolumeDone,
    VolumeStep(f64),
    ToggleMute,
    CycleRepeat,
    ToggleLike,
    /// Like or unlike a track in a list.
    Rate(String, bool),

    QueueQuery(String),
    HeroQuery(String),
    HeroSubmit,
    HomeChip(String),
    HomeScrolled(f32),
    SearchQuery(String),
    SearchSubmit,
    SearchFor(String),
    SearchMore(&'static str),
    SearchBack,
    ExpandedScrolled(f32),
    Noop,
}

#[derive(Default)]
pub struct Home {
    pub request: u64,
    pub selected: String,
    pub chips: Vec<Value>,
    pub sections: Vec<Value>,
    pub continuation: Option<String>,
    pub loading: bool,
    pub loading_more: bool,
    pub more_error: bool,
    pub error: String,
    pub query: String,
}

#[derive(Default)]
pub struct Search {
    pub query: String,
    pub searched: String,
    pub searching: bool,
    pub error: String,
    pub res: Option<Value>,
    pub songs: Vec<Value>,
    pub history: Vec<String>,
    pub expanded: &'static str,
    pub items: Vec<Value>,
    pub continuation: Option<String>,
    pub expanded_loading: bool,
}

pub struct App {
    pub look: Look,
    pub prefs: Prefs,
    pub pb: Playback,
    pub art: art::Cache,
    pub size: Size,
    pub stack: Vec<Route>,
    pub sidebar_open: bool,
    pub panel_open: bool,
    pub queue_query: String,
    pub playlists: Vec<Value>,
    /// Ratings given in this session, over what the lists came with.
    pub ratings: HashMap<String, String>,
    pub personal: Value,
    pub home: Home,
    pub search: Search,
    pub lab: Lab,
    pub lab_curve: bool,
    pub levels: Vec<f32>,
    pub toast: Option<(String, ToastKind)>,
    pub room: Option<Handle>,
    toast_id: u64,
    room_spec: Option<room::Spec>,
    room_busy: bool,
    muted_from: f64,
    window: Option<window::Id>,
    link: Option<Link>,
    next_id: u64,
    pending: HashMap<u64, Pending>,
}

pub const DEFAULT_SIZE: Size = Size::new(1600.0, 886.0);

/// App.qml's opening size for a screen.
pub fn window_size(screen: Size) -> Size {
    Size::new(
        (screen.width * 0.86).round().clamp(900.0, 1600.0),
        (screen.height * 0.82).round().clamp(620.0, 1000.0),
    )
}

pub fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or_default()
}

fn list(v: &Value, k: &str) -> Vec<Value> {
    v.get(k).and_then(Value::as_array).cloned().unwrap_or_default()
}

fn token(v: &Value) -> Option<String> {
    v.get("continuation").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string)
}

impl App {
    pub fn new() -> (App, Task<Message>) {
        let prefs = Prefs::load();
        let t = theme::resolve(&prefs.skin(), &prefs.theme_mode(), &prefs.decor());
        let accent = t.accent("youtube", None, false);
        let app = App {
            look: Look { t, accent },
            prefs,
            pb: Playback::default(),
            art: art::Cache::default(),
            size: DEFAULT_SIZE,
            stack: vec![Route { page: Page::Home, params: json!({}) }],
            sidebar_open: false,
            panel_open: true,
            queue_query: String::new(),
            playlists: Vec::new(),
            ratings: HashMap::new(),
            personal: Value::Null,
            home: Home { loading: true, ..Home::default() },
            search: Search::default(),
            lab: Lab::Spectrum,
            lab_curve: false,
            levels: Vec::new(),
            toast: None,
            room: None,
            toast_id: 0,
            room_spec: None,
            room_busy: false,
            muted_from: 0.0,
            window: None,
            link: None,
            next_id: 0,
            pending: HashMap::new(),
        };
        (app, Task::none())
    }

    pub fn route(&self) -> &Route {
        self.stack.last().expect("the stack always holds a page")
    }
    pub fn page(&self) -> Page {
        self.route().page
    }
    pub fn lab_on(&self) -> bool {
        self.prefs.audiophile_mode()
    }
    pub fn panel_shown(&self) -> bool {
        self.panel_open && self.size.width >= 1100.0
    }
    pub fn playing(&self) -> bool {
        self.pb.now.is_some() && !self.pb.paused
    }

    fn request(&mut self, method: &str, params: Value, then: Pending) {
        self.next_id += 1;
        let sent = self.link.as_ref().is_some_and(|l| l.send(self.next_id, method, params));
        if sent {
            self.pending.insert(self.next_id, then);
        }
    }

    fn say(&mut self, msg: impl Into<String>, kind: ToastKind) -> Task<Message> {
        self.toast = Some((msg.into(), kind));
        self.toast_id += 1;
        let id = self.toast_id;
        Task::perform(tokio::time::sleep(Duration::from_millis(3400)), move |_| Message::ToastGone(id))
    }

    pub fn update(&mut self, msg: Message) -> Task<Message> {
        let task = self.apply(msg);
        self.look.accent = self.accent();
        Task::batch([task, self.refresh_room()])
    }

    fn now_art(&self) -> Option<&art::Art> {
        let now = self.pb.now.as_ref()?;
        self.art.get(&art::thumb(text(now, "thumbnail"), 96.0))
    }

    fn accent(&self) -> iced::Color {
        let art = self.now_art().and_then(|a| a.accent);
        self.look.t.accent(&self.pb.provider, art, self.pb.now.is_some())
    }

    /// Recompose the backdrop when anything it depends on changed.
    fn refresh_room(&mut self) -> Task<Message> {
        if self.room_busy {
            return Task::none();
        }
        let t = &self.look.t;
        let spec = room::Spec {
            w: self.size.width as u32,
            h: self.size.height as u32,
            paper: t.p.paper,
            glow: t.room_color(self.look.accent, &self.pb.provider),
            cover_strength: if t.paper_dark() { 0.22 } else { 0.14 } * t.wash,
            cover: self.now_art().map(|a| a.small.clone()),
            paper_dark: t.paper_dark(),
        }
        .bucketed();
        if self.room_spec.as_ref() == Some(&spec) {
            return Task::none();
        }
        self.room_busy = true;
        Task::perform(room::compose(spec), |(s, h)| Message::RoomReady(s, h))
    }

    fn apply(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Noop => {}
            Message::Daemon(ev) => return self.daemon_event(ev),
            Message::ThemeChanged => {
                self.look.t =
                    theme::resolve(&self.prefs.skin(), &self.prefs.theme_mode(), &self.prefs.decor());
            }
            Message::Levels(v) => self.levels = v,
            Message::Ctl(line) => return self.ctl(&line),
            Message::Opened(id) => {
                self.window = Some(id);
                return window::monitor_size(id).map(Message::Monitor);
            }
            Message::Monitor(Some(screen)) => {
                let want = window_size(screen);
                if let Some(id) = self.window.filter(|_| want != DEFAULT_SIZE) {
                    return window::resize(id, want);
                }
            }
            Message::Monitor(None) => {}
            Message::Resized(s) => self.size = s,
            Message::Key(ev) => return self.key(ev),
            Message::WantArt(url) => {
                if self.art.begin(&url) {
                    return Task::perform(art::load(url), |(u, r)| Message::ArtLoaded(u, r));
                }
            }
            Message::ArtLoaded(url, art) => self.art.insert(url, art),
            Message::RoomReady(spec, handle) => {
                self.room_busy = false;
                self.room_spec = Some(spec);
                self.room = Some(handle);
            }
            Message::ToastGone(id) => {
                if id == self.toast_id {
                    self.toast = None;
                }
            }

            Message::Nav(page, params) => self.navigate(page, params),
            Message::Back => {
                if self.stack.len() > 1 {
                    self.stack.pop();
                }
            }
            Message::ToggleSidebar => self.sidebar_open = !self.sidebar_open,
            Message::TogglePanel => self.panel_open = !self.panel_open,
            Message::ToggleLab => {
                let on = !self.prefs.audiophile_mode();
                self.prefs.set("audiophileMode", on);
                self.prefs.save();
            }
            Message::LabMode(m) => self.lab = m,
            Message::LabCurve(c) => self.lab_curve = c,
            Message::Call(method, params) => self.request(method, params, Pending::Report),
            Message::SetProvider(p) => {
                self.request("set_provider", json!({ "provider": p }), Pending::Report);
            }
            Message::NotYet(what) => {
                return self.say(format!("{what} is not in the Rust interface yet"), ToastKind::Info)
            }

            Message::OpenCard(item) => match Page::parse(text(&item, "kind")) {
                Some(page) => {
                    let params = json!({ "id": text(&item, "id"), "title": text(&item, "title") });
                    self.navigate(page, params);
                }
                None => self.play_card(item),
            },
            Message::PlayCard(item) => self.play_card(item),
            Message::Seek(p) => self.pb.seek_drag = Some(p),
            Message::SeekDone => {
                if let Some(p) = self.pb.seek_drag.take() {
                    self.pb.position = p;
                    self.request("seek", json!({ "position": p }), Pending::Report);
                }
            }
            Message::Volume(v) => {
                self.pb.vol_drag = true;
                self.set_volume(v);
            }
            Message::VolumeDone => {
                self.pb.vol_drag = false;
                self.save_volume();
            }
            Message::VolumeStep(d) => {
                self.set_volume(self.pb.volume + d);
                self.save_volume();
            }
            Message::ToggleMute => {
                if self.pb.volume > 0.0 {
                    self.muted_from = self.pb.volume;
                    self.set_volume(0.0);
                } else {
                    self.set_volume(if self.muted_from > 0.0 { self.muted_from } else { 100.0 });
                }
                self.save_volume();
            }
            Message::CycleRepeat => {
                let mode = match self.pb.repeat.as_str() {
                    "off" => "all",
                    "all" => "one",
                    _ => "off",
                };
                self.request("set_repeat", json!({ "mode": mode }), Pending::Report);
            }
            Message::ToggleLike => {
                if let Some(id) = self.pb.now.as_ref().map(|n| text(n, "videoId").to_string()) {
                    let like = self.pb.rating != "like";
                    return self.apply(Message::Rate(id, like));
                }
            }
            Message::Rate(id, like) => {
                let next = if like { "like" } else { "indifferent" };
                if self.pb.now.as_ref().is_some_and(|n| text(n, "videoId") == id) {
                    self.pb.rating = next.into();
                }
                self.ratings.insert(id.clone(), next.into());
                self.request("rate", json!({ "videoId": id, "rating": next }), Pending::Report);
            }

            Message::QueueQuery(q) => self.queue_query = q,
            Message::HeroQuery(q) => self.home.query = q,
            Message::HeroSubmit => {
                let q = std::mem::take(&mut self.home.query);
                return self.apply(Message::SearchFor(q));
            }
            Message::HomeChip(params) => {
                let params = if self.home.selected == params { String::new() } else { params };
                self.load_home(params);
            }
            Message::HomeScrolled(left) => {
                if left < 400.0 {
                    self.home_more();
                }
            }
            Message::SearchQuery(q) => self.search.query = q,
            Message::SearchSubmit => self.run_search(),
            Message::SearchFor(q) => {
                if !q.trim().is_empty() {
                    self.navigate(Page::Search, json!({ "q": q.trim() }));
                }
            }
            Message::SearchMore(key) => {
                let q = self.search.searched.clone();
                self.search.expanded = key;
                self.search.items.clear();
                self.search.continuation = None;
                self.search.expanded_loading = true;
                let then = Pending::Expanded(key.into());
                if key == "songs" {
                    self.request("search_page", json!({ "query": q }), then);
                } else {
                    self.request("search_cards", json!({ "query": q, "category": key }), then);
                }
            }
            Message::SearchBack => self.search.expanded = "",
            Message::ExpandedScrolled(left) => {
                if left < 400.0 && !self.search.expanded_loading {
                    if let Some(t) = self.search.continuation.take() {
                        self.search.expanded_loading = true;
                        let then = Pending::ExpandedMore(self.search.expanded.into());
                        self.request("search_page_more", json!({ "token": t }), then);
                    }
                }
            }
        }
        Task::none()
    }

    fn set_volume(&mut self, v: f64) {
        self.pb.volume = v.clamp(0.0, 100.0).round();
        self.request("set_volume", json!({ "volume": self.pb.volume }), Pending::Quiet);
    }
    fn save_volume(&mut self) {
        let value = format!("{}", self.pb.volume as i64);
        self.request("set_setting", json!({ "key": "volume", "value": value }), Pending::Quiet);
    }

    fn navigate(&mut self, page: Page, params: Value) {
        let q = text(&params, "q").to_string();
        self.stack.push(Route { page, params });
        if self.stack.len() > 50 {
            self.stack.remove(1);
        }
        if page == Page::Search && !q.is_empty() && q != self.search.searched {
            self.search.query = q;
            self.run_search();
        }
    }

    /// MediaCard.playNow.
    fn play_card(&mut self, item: Value) {
        let id = text(&item, "id").to_string();
        match text(&item, "kind") {
            "album" => self.request("get_album", json!({ "id": id }), Pending::PlayMedia(item)),
            "playlist" => self.request("get_playlist", json!({ "id": id }), Pending::PlayMedia(item)),
            "artist" => self.navigate(Page::Artist, json!({ "id": id, "title": text(&item, "title") })),
            // A card says "song"; a search or queue row is a song already.
            "song" => self.request("play", json!({ "item": ids::as_song(&item) }), Pending::Report),
            _ => self.request("play", json!({ "item": item }), Pending::Report),
        }
    }

    fn load_home(&mut self, selected: String) {
        let h = &mut self.home;
        h.request += 1;
        h.sections.clear();
        h.continuation = None;
        h.loading = true;
        h.loading_more = false;
        h.more_error = false;
        h.error.clear();
        h.selected = selected.clone();
        let (req, params) = (h.request, if selected.is_empty() { Value::Null } else { json!(selected) });
        self.request("get_home", json!({ "params": params }), Pending::Home(req));
    }

    fn home_more(&mut self) {
        let h = &mut self.home;
        if h.loading || h.loading_more || h.more_error {
            return;
        }
        if let Some(t) = h.continuation.clone() {
            h.loading_more = true;
            let req = h.request;
            self.request("get_home_more", json!({ "token": t }), Pending::HomeMore(req));
        }
    }

    fn run_search(&mut self) {
        let q = self.search.query.split_whitespace().collect::<Vec<_>>().join(" ");
        if q.is_empty() {
            return;
        }
        let s = &mut self.search;
        s.history.retain(|h| !h.eq_ignore_ascii_case(&q));
        s.history.insert(0, q.clone());
        s.history.truncate(6);
        s.searched = q.clone();
        s.expanded = "";
        s.searching = true;
        s.error.clear();
        s.songs.clear();
        self.request("search_all", json!({ "query": q }), Pending::SearchAll(q.clone()));
        self.request("search_page", json!({ "query": q }), Pending::SearchSongs(q));
    }

    fn daemon_event(&mut self, ev: daemon::Event) -> Task<Message> {
        match ev {
            daemon::Event::Connected(link) => {
                self.link = Some(link);
                self.pending.clear();
                self.art.retry_failed();
                self.request("hello", json!({}), Pending::Quiet);
                self.request("subscribe", json!({ "events": ["*"] }), Pending::Snapshot);
                self.request("get_library", json!({}), Pending::Library);
                self.request("get_personal", json!({}), Pending::Personal);
            }
            daemon::Event::Disconnected => {
                self.link = None;
                self.pending.clear();
            }
            daemon::Event::Push(name, data) => {
                match name.as_str() {
                    "show" => {
                        if let Some(id) = self.window {
                            return Task::batch([window::minimize(id, false), window::gain_focus(id)]);
                        }
                    }
                    "library-changed" => self.request("get_library", json!({}), Pending::Library),
                    "personal-changed" => self.request("get_personal", json!({}), Pending::Personal),
                    _ => {}
                }
                let before = self.pb.provider.clone();
                let effect = self.pb.apply_event(&name, &data);
                if self.pb.provider != before {
                    self.load_home(self.home.selected.clone());
                    if !self.search.searched.is_empty() {
                        self.search.query = self.search.searched.clone();
                        self.search.res = None;
                        self.run_search();
                    }
                }
                if let Some(e) = effect {
                    if let Some(url) = e.open_url {
                        self.request("open_external", json!({ "url": url }), Pending::Report);
                    }
                    if let Some((m, k)) = e.toast {
                        return self.say(m, k);
                    }
                }
            }
            daemon::Event::Reply(id, res) => {
                if let Some(p) = self.pending.remove(&id) {
                    return self.reply(p, res);
                }
            }
        }
        Task::none()
    }

    fn reply(&mut self, p: Pending, res: Result<Value, String>) -> Task<Message> {
        match (p, res) {
            (Pending::Quiet, _) | (Pending::Report, Ok(_)) => {}
            (Pending::Report, Err(e)) => return self.say(e, ToastKind::Error),
            (Pending::Snapshot, Ok(v)) => {
                self.pb.load_snapshot(&v, false);
                self.load_home(self.home.selected.clone());
            }
            (Pending::Snapshot, Err(e)) => return self.say(e, ToastKind::Error),
            (Pending::Home(req), res) if req == self.home.request => {
                self.home.loading = false;
                match res {
                    Ok(v) => {
                        let chips = list(&v, "chips");
                        if !chips.is_empty() {
                            self.home.chips =
                                chips.into_iter().filter(|c| text(c, "title") != "Podcasts").collect();
                        }
                        self.home.sections = list(&v, "sections");
                        self.home.continuation = token(&v);
                    }
                    Err(e) => self.home.error = e,
                }
            }
            (Pending::HomeMore(req), res) if req == self.home.request => {
                self.home.loading_more = false;
                match res {
                    Ok(v) => {
                        let more = list(&v, "sections");
                        self.home.continuation = if more.is_empty() { None } else { token(&v) };
                        self.home.sections.extend(more);
                    }
                    Err(_) => {
                        self.home.more_error = true;
                        return self.say("Could not load more", ToastKind::Error);
                    }
                }
            }
            (Pending::Home(_) | Pending::HomeMore(_), _) => {}
            (Pending::SearchAll(q), res) => {
                if q == self.search.searched {
                    self.search.searching = false;
                    match res {
                        Ok(v) => self.search.res = Some(v),
                        Err(e) => {
                            self.search.res = None;
                            self.search.error = e;
                        }
                    }
                }
            }
            (Pending::SearchSongs(q), Ok(v)) if q == self.search.searched => self.search.songs = tracks(&v),
            (Pending::SearchSongs(_), _) => {}
            (Pending::Expanded(key), res) => {
                if key == self.search.expanded {
                    self.search.expanded_loading = false;
                    if let Ok(v) = res {
                        self.search.continuation = token(&v);
                        self.search.items =
                            if key == "songs" { tracks(&v) } else { v.as_array().cloned().unwrap_or_default() };
                    }
                }
            }
            (Pending::ExpandedMore(key), res) => {
                if key == self.search.expanded {
                    self.search.expanded_loading = false;
                    if let Ok(v) = res {
                        self.search.continuation = token(&v);
                        self.search.items.extend(tracks(&v));
                    }
                }
            }
            (Pending::Library, Ok(v)) => {
                self.playlists = v
                    .as_array()
                    .map(|a| a.iter().filter(|i| text(i, "kind") == "playlist").cloned().collect())
                    .unwrap_or_default();
            }
            (Pending::Personal, Ok(v)) => self.personal = v.get("personal").cloned().unwrap_or(Value::Null),
            (Pending::Library | Pending::Personal, Err(_)) => {}
            (Pending::PlayMedia(item), Ok(m)) => {
                let id = text(&item, "id");
                let source = if text(&item, "kind") == "album" {
                    m.get("playlistId").cloned().unwrap_or(Value::Null)
                } else if ids::is_smart_playlist(id) {
                    Value::Null
                } else {
                    json!(id)
                };
                let mut p = json!({ "items": list(&m, "items"), "sourceId": source,
                    "sourceName": text(&item, "title"), "continuation": m.get("continuation"), "shuffle": false });
                if let Some(o) = p.as_object_mut() {
                    o.retain(|_, v| !v.is_null());
                }
                self.request("play_playlist", p, Pending::Report);
            }
            (Pending::PlayMedia(_), Err(_)) => {
                return self.say("Could not play \u{2014} try opening it", ToastKind::Error)
            }
        }
        Task::none()
    }

    fn key(&mut self, ev: keyboard::Event) -> Task<Message> {
        let keyboard::Event::KeyPressed { key, modifiers, .. } = ev else { return Task::none() };
        match key.as_ref() {
            Key::Character("k") if modifiers.control() => {
                if self.page() != Page::Search {
                    self.navigate(Page::Search, json!({}));
                }
                iced::widget::operation::focus("search")
            }
            Key::Named(Named::Escape) if !self.search.expanded.is_empty() => {
                self.search.expanded = "";
                Task::none()
            }
            _ => Task::none(),
        }
    }

    /// One line of `$DUSKYTUNES_CTL`.
    fn ctl(&mut self, line: &str) -> Task<Message> {
        let (cmd, arg) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
        match cmd {
            "nav" => {
                let (page, params) = arg.split_once(' ').unwrap_or((arg, "{}"));
                if let Some(p) = Page::parse(page) {
                    self.navigate(p, serde_json::from_str(params).unwrap_or(json!({})));
                }
            }
            "sidebar" => self.sidebar_open = arg == "on",
            "panel" => self.panel_open = arg == "on",
            "more" => {
                if let Some(k) = ["songs", "albums", "artists", "playlists"].into_iter().find(|k| *k == arg) {
                    return self.apply(Message::SearchMore(k));
                }
            }
            "scroll" => {
                let y = arg.parse().unwrap_or(0.0);
                return iced::widget::operation::scroll_to(
                    "page",
                    iced::widget::scrollable::AbsoluteOffset { x: 0.0, y },
                );
            }
            "theme" => {
                self.prefs.set("skin", arg);
                return self.apply(Message::ThemeChanged);
            }
            _ => {}
        }
        Task::none()
    }

    pub fn view(&self) -> Element<'_, Message> {
        ui::frame::view(self)
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            daemon::connection().map(Message::Daemon),
            live::theme_changes().map(|_| Message::ThemeChanged),
            live::ctl().map(Message::Ctl),
            window::open_events().map(Message::Opened),
            window::resize_events().map(|(_, s)| Message::Resized(s)),
            keyboard::listen().map(Message::Key),
        ];
        // The analyser runs only while its picture is on screen and there is sound to draw.
        if self.lab_on() && self.lab == Lab::Spectrum && self.playing() {
            subs.push(live::spectrum().map(Message::Levels));
        }
        Subscription::batch(subs)
    }
}

/// The songs of a search page: `{ items: [...] }` or a bare list, without videos.
fn tracks(v: &Value) -> Vec<Value> {
    let items = v.get("items").unwrap_or(v).as_array().cloned().unwrap_or_default();
    items.into_iter().filter(|s| !s.get("is_video").and_then(Value::as_bool).unwrap_or(false)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> (App, futures::channel::mpsc::UnboundedReceiver<String>) {
        let (mut a, _) = App::new();
        let (tx, rx) = futures::channel::mpsc::unbounded();
        a.link = Some(Link::for_tests(tx));
        (a, rx)
    }
    fn sent(rx: &mut futures::channel::mpsc::UnboundedReceiver<String>) -> Vec<Value> {
        std::iter::from_fn(|| rx.try_recv().ok()).map(|l| serde_json::from_str(&l).unwrap()).collect()
    }

    #[test]
    fn window_size_follows_the_screen() {
        assert_eq!(window_size(Size::new(1920.0, 1080.0)), DEFAULT_SIZE);
        assert_eq!(window_size(Size::new(1000.0, 700.0)), Size::new(900.0, 620.0));
        assert_eq!(window_size(Size::new(3840.0, 2160.0)), Size::new(1600.0, 1000.0));
    }

    #[test]
    fn back_never_empties_the_stack() {
        let (mut a, _rx) = app();
        let _ = a.apply(Message::Nav(Page::Search, json!({})));
        for _ in 0..3 {
            let _ = a.apply(Message::Back);
        }
        assert_eq!(a.page(), Page::Home);
        assert_eq!(a.stack.len(), 1);
    }

    #[test]
    fn a_late_search_reply_is_ignored() {
        let (mut a, _rx) = app();
        let _ = a.apply(Message::SearchFor("one".into()));
        let _ = a.apply(Message::SearchFor("two".into()));
        let _ = a.reply(Pending::SearchAll("one".into()), Ok(json!({ "songs": [] })));
        assert!(a.search.searching && a.search.res.is_none());
        let _ = a.reply(Pending::SearchAll("two".into()), Ok(json!({ "songs": [] })));
        assert!(!a.search.searching && a.search.res.is_some());
    }

    #[test]
    fn a_song_card_plays_as_a_song_and_an_album_is_fetched_first() {
        let (mut a, mut rx) = app();
        a.play_card(json!({ "kind": "song", "id": "v", "title": "T" }));
        a.play_card(json!({ "kind": "album", "id": "MPRE", "title": "A" }));
        let s = sent(&mut rx);
        assert_eq!((s[0]["method"].as_str(), s[0]["params"]["item"]["video_id"].as_str()), (Some("play"), Some("v")));
        assert_eq!(s[1]["method"], "get_album");
        let _ = a.reply(
            Pending::PlayMedia(json!({ "kind": "album", "id": "MPRE", "title": "A" })),
            Ok(json!({ "items": [{ "video_id": "x" }], "playlistId": "OLAK" })),
        );
        let p = &sent(&mut rx)[0];
        assert_eq!(p["method"], "play_playlist");
        assert_eq!(p["params"]["sourceId"], "OLAK");
        assert!(p["params"].get("continuation").is_none());
    }

    #[test]
    fn mute_restores_the_volume() {
        let (mut a, _rx) = app();
        a.pb.volume = 60.0;
        let _ = a.apply(Message::ToggleMute);
        assert_eq!(a.pb.volume, 0.0);
        let _ = a.apply(Message::ToggleMute);
        assert_eq!(a.pb.volume, 60.0);
    }

    #[test]
    fn home_pages_append_and_stop() {
        let (mut a, mut rx) = app();
        a.load_home(String::new());
        let r = a.home.request;
        let _ = a.reply(Pending::Home(r), Ok(json!({ "chips": [{"title":"Podcasts"},{"title":"Party","params":"p"}],
            "sections": [{ "title": "A", "items": [] }], "continuation": "t" })));
        assert_eq!(a.home.chips.len(), 1);
        a.home_more();
        a.home_more();
        let more = sent(&mut rx).into_iter().filter(|m| m["method"] == "get_home_more").count();
        assert_eq!(more, 1, "one request at a time");
        let _ = a.reply(Pending::HomeMore(r), Ok(json!({ "sections": [], "continuation": "t2" })));
        assert!(a.home.continuation.is_none(), "an empty page ends the feed");
        let _ = a.reply(Pending::Home(r - 1), Ok(json!({ "sections": [] })));
        assert_eq!(a.home.sections.len(), 1, "a stale reply changes nothing");
    }
}
