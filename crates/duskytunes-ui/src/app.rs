//! The app itself: its state, its messages and what each message does. The views live in `ui/`.

use crate::daemon::{self, Link};
use crate::face::{self, Face};
use crate::news::{self, Start};
use crate::playback::{Playback, ToastKind};
use crate::soloist::{self, Soloist};
use crate::ui::card::{Card, C};
use crate::ui::downloads::{self, Downloads};
use crate::ui::kit::Look;
use crate::ui::lyrics::Lyrics;
use crate::ui::mini::{self, Mini, M};
use crate::ui::quick::{Place, Quick, Q};
use crate::ui::radio::{self, Radio};
use crate::ui::settings::{Got, Set, Settings, Update};
use crate::ui::shortcuts::{self, Pins, P};
use crate::ui::sound::{Snd, Sound};
use crate::ui::together::{Together, T};
use crate::ui::viz::{Phase, Shape, Tint, Trace, Viz};
use crate::{
    art, hypr, ids, live, personal, prefs::Prefs, recommend, room, stone, strand, theme, ui,
};
use iced::keyboard::{self, key::Named, Key};
use iced::widget::image::Handle;
use iced::widget::text_editor;
use iced::{window, Element, Point, Size, Subscription, Task};
use serde_json::{json, Value};
use std::cell::Cell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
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
}

/// A visited page keeps what it loaded, so Back is instant.
#[derive(Debug, Clone)]
pub struct Route {
    pub uid: u64,
    pub page: Page,
    pub params: Value,
    pub media: Media,
}

#[derive(Debug, Clone, Default)]
pub struct Media {
    pub data: Option<Value>,
    pub loading: bool,
    pub loading_more: bool,
    pub more_error: bool,
    pub error: String,
    pub query: String,
    pub expanded: bool,
    pub sort: String,
    pub scroll: f32,
}

pub const SORTS: [(&str, &str); 6] = [
    ("default", "Default"),
    ("newest", "Newest first"),
    ("oldest", "Oldest first"),
    ("title", "Title"),
    ("artist", "Artist"),
    ("album", "Album"),
];

#[derive(Debug, Clone)]
pub enum MenuFor {
    Track {
        song: Value,
        source: String,
        remove: Option<usize>,
    },
    Card(Value),
    Page,
    Sort,
    App,
    /// A list of choices: name, whether it is chosen now, and what choosing it does.
    Pick(Vec<(String, bool, Message)>),
}

#[derive(Debug, Clone)]
pub struct MenuItem {
    pub icon: &'static str,
    pub label: String,
    pub danger: bool,
    /// Chosen now, in a list of choices.
    pub on: bool,
    pub msg: Message,
}

#[derive(Debug, Clone)]
pub struct Menu {
    pub from: Spot,
    pub items: Vec<MenuItem>,
}

/// What a menu belongs to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub at: Point,
    /// The size of the button that opened it. Then `at` is that button's corner, and otherwise the
    /// pointer.
    pub button: Option<Size>,
}

#[derive(Debug, Clone)]
pub enum Dialog {
    NewPlaylist {
        name: String,
        songs: Vec<Value>,
    },
    DeletePlaylist {
        id: String,
    },
    Tidy,
    /// Everything the recap knows.
    Forget,
    AddTo {
        songs: Vec<Value>,
    },
    Keys,
    /// A playlist kept on this device only has a name. The description being edited is in
    /// `App::desc`.
    EditPlaylist {
        id: String,
        name: String,
        public: bool,
        device: bool,
    },
    Shortcuts,
    Card,
    News,
    /// Which channel of the Google account to use.
    Channels,
}

struct Adding {
    id: String,
    title: String,
    left: VecDeque<Value>,
    total: usize,
    added: usize,
}

struct Collecting {
    kind: &'static str,
    title: String,
    artist: String,
    thumbnail: String,
    songs: Vec<Value>,
    seen: HashSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modal {
    Sound,
    Palette,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lab {
    Spectrum,
    Oscilloscope,
    Vectorscope,
}

/// What to do with a reply from the daemon.
#[derive(Debug, Clone)]
pub enum Pending {
    Report,
    Quiet,
    Words(String),
    Stream,
    Snapshot,
    Home(u64),
    HomeMore(u64),
    SearchAll(String),
    SearchSongs(String),
    Expanded(String),
    ExpandedMore(String),
    Library,
    Personal,
    Media(u64),
    Lyrics(String),
    FilmThere(String),
    Film(String),
    FilmTimes(String),
    Stations(u64, bool),
    Tuned(String),
    Downloads,
    DownloadSettings,
    Download,
    Collected,
    Batch,
    Hello,
    PersonalSaved,
    Played(Value),
    Quick(String),
    Wave(String),
    Set(Got),
    MediaMore(u64),
    Say(&'static str),
    /// Something was taken away and can come back. The words say what.
    Took(Undo, String),
    Undone(Undo),
    Recap(String),
    Created(String, Vec<Value>),
    Added,
    Room(Option<(&'static str, Value)>),
    PinSearch(u64),
    PinLink(u64, String),
    Familiar(String),
    Meta(u64),
    Edited(u64),
    Cover(u64),
    Deleted(String),
    SoloNow,
    SoloQueue,
    OwnPlayback,
    OwnQueue,
    PlayMedia(Value),
}

/// How to take back what was just done.
#[derive(Debug, Clone, PartialEq)]
pub enum Undo {
    /// The daemon remembers what it was.
    Queue,
    Row {
        playlist: String,
        song: Value,
        at: usize,
    },
    Rate(String, bool),
}

#[derive(Debug, Clone)]
pub enum Message {
    Daemon(daemon::Event),
    ThemeChanged,
    Ctl(String),
    Opened(window::Id),
    Monitor(Option<Size>),
    Resized(window::Id, Size),
    Key(keyboard::Event),
    WantArt(String),
    ArtLoaded(String, Result<art::Art, String>),
    RoomReady(room::Spec, Handle),
    ToastGone(u64),
    Mini(M),
    MiniOpened(window::Id),
    MiniSettled(window::Id),
    MiniLeft(hypr::Left),
    CloseWindow(window::Id),
    Parked(u64),
    Grab(usize),
    Dragging(Point),
    Drop,
    NowMenu,

    Nav(Page, Value),
    Back,
    ToggleSidebar,
    TogglePanel,
    Panel(bool),
    LyricsRetry,
    LyricsHold(bool),
    LyricsSeek(f64),
    LyricsNudge(i64),
    LyricsFrom(&'static str),
    ToggleLab,
    LabMode(Lab),
    LabShape(Shape),
    LabTint(Tint),
    LabTrace(Trace),
    LabPhase(Phase),
    Call(&'static str, Value),
    SetProvider(&'static str),
    Together(T),
    Pins(P),
    Familiar(usize),
    LocalView(&'static str),
    Recap(ui::recap::R),
    EditOpen,
    EditPublic(bool),
    EditDesc(text_editor::Action),
    PickCover,
    LibraryAgain(u64),
    LibraryRetry,
    Out(u64),
    Card(C),
    Film(ui::film::F),
    Theatre(bool),
    TheatreWords,
    StatueNext(bool),
    StatueIs(&'static str),
    Wearing,
    SleepMenu,
    Sleep(Option<u64>),
    SoloTick,
    SoloPoll,
    Statue(Option<stone::Statue>),
    Rescaled(window::Id, f32),
    /// None: what belongs to the interface.
    HeroStyle(Option<Shape>),

    HushDownloads,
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
    Rate(String, bool),

    QueueQuery(String),
    HeroQuery(String),
    HeroSubmit,
    HomeChip(String),
    Mood(String),
    ForgetSearch(Option<String>),
    Scrolled(f32, f32),
    QueueScrolled(f32),
    SearchQuery(String),
    SearchSubmit,
    SearchFor(String),
    SearchMore(&'static str),
    SearchBack,

    Reload,
    MediaQuery(String),
    MediaExpand,
    PlayFrom(Option<usize>, Option<bool>),
    ToggleSaved,
    ToggleSub,
    SortBy(&'static str),
    StartRadio(&'static str, String, String),
    Enqueue {
        items: Vec<Value>,
        from: String,
        continuation: Option<String>,
        next: bool,
    },
    RemoveRow(usize),
    Unqueue(usize),
    ClearQueue,
    Undo,
    CopyLink(String),

    Set(Set),
    Sound(Snd),
    Quick(Q),
    ModalShot(Modal, Option<window::Screenshot>),
    Blurred(Handle),
    AccountMenu,
    AccountPick(&'static str),
    Channels,
    Scope(Result<live::Scope, String>),
    Stage(bool),
    Poster,
    Interface(Face),
    Shed(window::Screenshot, Box<Message>),
    ShedDone,
    Welcome(ui::welcome::W),
    News(Option<crate::news::Go>),
    FaceReady(Face),
    Hearts(f64),
    Focus(bool),
    CoverClick,
    FlashGone(u64),

    RadioInput(String),
    RadioSearch,
    RadioTop,
    RadioMore,
    RadioPlay(String, String),

    Download,
    DownloadOpen(&'static str),
    CancelDownloads(Vec<String>),
    ClearDownloads,
    ToggleCollection(String),

    OpenMenu(MenuFor),
    MenuPick(usize),
    OpenDialog(Dialog),
    DialogText(String),
    DialogSubmit,
    CloseOverlay,
    AddTo(Value),
    Noop,
}

#[derive(Default)]
pub struct Home {
    /// Made without internet.
    pub offline: bool,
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
    pub picked: Vec<Value>,
    pub why: String,
    pub again: Option<Value>,
    pub forgotten: Option<Value>,
    pub familiar: Vec<Value>,
    familiar_ids: Vec<String>,
    pub familiar_at: usize,
}

/// How long a message stays.
const TOAST: Duration = Duration::from_millis(3400);
/// Long enough to read it and still reach the button.
const TOAST_UNDO: Duration = Duration::from_millis(7000);
const MAX_UNDO: usize = 30;

/// Shown until YouTube's own list catches up, which takes a few seconds.
#[derive(Default)]
struct Edits {
    created: Vec<Value>,
    deleted: HashSet<String>,
    seq: u64,
    tries: u32,
}

#[derive(Default)]
pub struct Search {
    /// Found without internet.
    pub offline: bool,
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
    /// The last cover that was fetched before its song played.
    next_art: String,
    pub size: Size,
    pub stack: Vec<Route>,
    pub sidebar_open: bool,
    pub panel_open: bool,
    pub poster: bool,
    faces_read: u32,
    pub panel_lyrics: bool,
    pub lyrics: Lyrics,
    pub radio: Radio,
    pub downloads: Downloads,
    pub settings: Settings,
    pub daemon_version: String,
    pub stage: bool,
    pub focus: bool,
    pub theatre: bool,
    pub theatre_words: ui::theatre::Words,
    pub film: ui::film::Film,
    pub shed: Option<(crate::widgets::shed::Shot, Point)>,
    pub card: Card,
    pub strand: strand::Strand,
    wear: Wear,
    library_tries: u32,
    pub flash: &'static str,
    flash_id: u64,
    pub sound: Option<Sound>,
    pub stream: Value,
    pub quick: Quick,
    pub account: Option<Spot>,
    /// Where the menu was that has just been picked from. What it opens goes there too.
    picked: Option<Spot>,
    pub scope: Result<live::Scope, String>,
    pub backdrop: Option<Handle>,
    pub waves: HashMap<String, Vec<f32>>,
    pub queue_query: String,
    pub playlists: Vec<Value>,
    pub ratings: HashMap<String, String>,
    pub personal: Value,
    pub home: Home,
    pub search: Search,
    pub menu: Option<Menu>,
    pub gone: Option<ui::overlay::Gone>,
    gone_id: u64,
    pub way: f32,
    pub dialog: Option<Dialog>,
    pub welcome: Option<ui::welcome::Welcome>,
    pub news_due: bool,
    /// The news shown start after this release.
    pub news_from: String,
    pub queue_scroll: f32,
    pub pressed: Rc<Cell<Point>>,
    adding: Option<Adding>,
    collecting: Option<Collecting>,
    next_uid: u64,
    pub lab: Lab,
    pub viz: Viz,
    pub mini: Option<Mini>,
    pub drag: Option<Drag>,
    pub personal_saves: usize,
    last_play: String,
    hidden: u64,
    placed: bool,
    /// True once the window is really open, not just asked for.
    up: bool,
    leaving: Vec<window::Id>,
    pub together: Together,
    pub pins: Pins,
    pub soloist: Soloist,
    refused: Option<&'static str>,
    pub desc: text_editor::Content,
    pub local_view: &'static str,
    pub recap: ui::recap::Recap,
    edits: Edits,
    pub statue: Option<stone::Statue>,
    statue_busy: bool,
    monitor_scale: f32,
    pub toast: Option<(String, ToastKind)>,
    pub room: Option<Handle>,
    pub toast_id: u64,
    /// The message on screen has an Undo button.
    pub toast_undo: bool,
    undo: Vec<Undo>,
    room_spec: Option<room::Spec>,
    room_busy: bool,
    muted_from: f64,
    window: Option<window::Id>,
    link: Option<Link>,
    next_id: u64,
    pending: HashMap<u64, Pending>,
}

pub const DEFAULT_SIZE: Size = Size::new(1600.0, 886.0);

/// Colours while the window follows the cover: the original ones, the target, and when the change
/// began.
struct Wear {
    base: theme::Palette,
    from: theme::Palette,
    goal: theme::Palette,
    since: Option<std::time::Instant>,
    tint: Option<iced::Color>,
    second: Option<iced::Color>,
    /// The same for the colours that are not part of a skin.
    tones: Option<[(face::Tones, f32); 2]>,
}

impl Wear {
    fn dressed(&self) -> theme::Palette {
        self.tint.map_or(self.base, |c| self.base.worn(c))
    }
    /// Where the other colours go, as `t` would have them.
    fn toned(&self, t: &theme::Theme) -> (face::Tones, f32) {
        let t = theme::Theme { p: self.goal, tones: None, ..t.clone() };
        match self.tint {
            Some(_) => (face::Tones::of_cover(&t, self.goal.sun, self.second), 1.0),
            None => (face::Tones::usual(&t, t.accent("youtube", None, false)), 0.0),
        }
    }
    /// The colours at `k` of the way.
    fn dye(&self, t: &mut theme::Theme, k: f32) {
        t.p = if k >= 1.0 { self.goal } else { self.from.toward(&self.goal, k) };
        t.tones = match self.tones {
            Some([_, (_, 0.0)]) if k >= 1.0 => None,
            Some([(a, i), (b, j)]) => Some((a.toward(&b, k), i + (j - i) * k)),
            None => None,
        };
    }
}

const CHANGE: Duration = Duration::from_millis(900);

static LEFT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn leave_app() -> Task<Message> {
    LEFT.store(true, std::sync::atomic::Ordering::Relaxed);
    iced::exit()
}
pub fn left() -> bool {
    LEFT.load(std::sync::atomic::Ordering::Relaxed)
}

const SEARCHES: usize = 12;

fn kept_searches(prefs: &Prefs) -> Vec<String> {
    let kept = prefs.get("searches").and_then(Value::as_array);
    kept.into_iter()
        .flatten()
        .filter_map(|q| Some(q.as_str()?.trim().to_string()))
        .filter(|q| !q.is_empty())
        .take(SEARCHES)
        .collect()
}

#[derive(Debug, Clone)]
pub struct Drag {
    pub from: usize,
    pub to: usize,
    pub at: Point,
    start: Point,
    scroll: f32,
}

pub const QUEUE_ROW: f32 = 60.0;

fn window_of(id: &str, size: Size, min: Size) -> window::Settings {
    window::Settings {
        size,
        decorations: false,
        min_size: Some(min),
        exit_on_close_request: false,
        platform_specific: window::settings::PlatformSpecific {
            application_id: id.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}
fn main_window(size: Size) -> window::Settings {
    window_of("duskytunes", size, Size::new(600.0, 480.0))
}

pub fn window_size(screen: Size) -> Size {
    Size::new(
        (screen.width * 0.86).round().clamp(900.0, 1600.0),
        (screen.height * 0.82).round().clamp(620.0, 1000.0),
    )
}

pub fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or_default()
}
/// The name of a song, in quotes and not too long for a short message.
fn quoted(song: &Value) -> String {
    let name = text(song, "title");
    if name.is_empty() {
        return "the song".into();
    }
    let short: String = name.chars().take(38).collect();
    let dots = if short.len() < name.len() { "\u{2026}" } else { "" };
    format!("\u{201c}{}{dots}\u{201d}", short.trim_end())
}

fn list(v: &Value, k: &str) -> Vec<Value> {
    v.get(k).and_then(Value::as_array).cloned().unwrap_or_default()
}

fn token(v: &Value) -> Option<String> {
    v.get("continuation").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string)
}

impl Edits {
    fn over(&mut self, list: Vec<Value>) -> Vec<Value> {
        let seen: HashSet<&str> = list.iter().map(|p| text(p, "id")).collect();
        self.created.retain(|c| !seen.contains(text(c, "id")));
        self.deleted.retain(|d| seen.contains(d.as_str()));
        self.created
            .iter()
            .cloned()
            .chain(list.iter().filter(|p| !self.deleted.contains(text(p, "id"))).cloned())
            .collect()
    }
}

impl App {
    pub fn new() -> (App, Task<Message>) {
        let mut prefs = Prefs::load();
        crate::keys::wear(&prefs.keys());
        // Before anything writes the settings file.
        let start = match cfg!(test) {
            true => Start::Nothing,
            false => news::start(&prefs, news::used_before()),
        };
        if start == Start::Welcome {
            prefs.set("welcomed", false);
            prefs.save();
        }
        let history = kept_searches(&prefs);
        let t = theme::resolve(&prefs.skin(), &prefs.theme_mode());
        let wear = prefs.wear(&t);
        let t = face::now().dress(t, wear);
        theme::set_ground(!t.paper_dark());
        let accent = t.accent("youtube", None, false);
        let (id, open) = window::open(main_window(DEFAULT_SIZE));
        let pick = |k: &str| prefs.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let sung = ui::theatre::Words::parse(prefs.get("theatreWords"));
        let viz = Viz {
            shape: Shape::parse(&pick("vizStyle")),
            tint: Tint::parse(&pick("vizColour")),
            trace: Trace::parse(&pick("scopeStyle")),
            phase: Phase::parse(&pick("vectorStyle")),
            hero: Some(pick("homeStyle")).filter(|s| !s.is_empty()).map(|s| Shape::parse(&s)),
            face: Some(pick("faceStyle")).filter(|s| !s.is_empty()).map(|s| Shape::parse(&s)),
            focus: prefs.get("vizFocus").and_then(Value::as_bool).unwrap_or(false),
        };
        let app = App {
            look: Look { t: t.clone(), accent },
            prefs,
            pb: Playback::default(),
            art: art::Cache::default(),
            next_art: String::new(),
            size: DEFAULT_SIZE,
            stack: vec![Route {
                uid: 0,
                page: Page::Home,
                params: json!({}),
                media: Media::default(),
            }],
            sidebar_open: false,
            panel_open: face::now() == Face::Lithic,
            poster: false,
            faces_read: 1 << face::now() as u32,
            panel_lyrics: false,
            lyrics: Lyrics::default(),
            radio: Radio::default(),
            downloads: Downloads::default(),
            settings: Settings::default(),
            daemon_version: String::new(),
            stage: false,
            focus: false,
            theatre: false,
            theatre_words: sung,
            film: ui::film::Film::default(),
            shed: None,
            card: Card::default(),
            strand: strand::Strand::default(),
            wear: Wear {
                base: t.p,
                goal: t.p,
                from: t.p,
                since: None,
                tint: None,
                second: None,
                tones: None,
            },
            library_tries: 0,
            flash: "",
            flash_id: 0,
            sound: None,
            stream: Value::Null,
            quick: Quick::default(),
            account: None,
            picked: None,
            scope: Ok(live::Scope::default()),
            backdrop: None,
            waves: HashMap::new(),
            queue_query: String::new(),
            playlists: Vec::new(),
            ratings: HashMap::new(),
            personal: Value::Null,
            home: Home { loading: true, ..Home::default() },
            search: Search { history, ..Search::default() },
            menu: None,
            gone: None,
            gone_id: 0,
            way: 1.0,
            dialog: None,
            welcome: match start {
                Start::Welcome => Some(Default::default()),
                Start::Tour => Some(ui::welcome::Welcome::again()),
                _ => None,
            },
            news_due: start == Start::News,
            news_from: String::new(),
            queue_scroll: 0.0,
            pressed: Rc::default(),
            adding: None,
            collecting: None,
            next_uid: 0,
            lab: Lab::Spectrum,
            viz,
            mini: None,
            drag: None,
            personal_saves: 0,
            last_play: String::new(),
            hidden: 0,
            placed: false,
            up: false,
            leaving: Vec::new(),
            together: Together::default(),
            pins: Pins::default(),
            soloist: Soloist::default(),
            refused: None,
            desc: text_editor::Content::new(),
            local_view: "songs",
            recap: Default::default(),
            edits: Edits::default(),
            statue: None,
            statue_busy: false,
            monitor_scale: 1.0,
            toast: None,
            room: None,
            toast_id: 0,
            toast_undo: false,
            undo: Vec::new(),
            room_spec: None,
            room_busy: false,
            muted_from: 0.0,
            window: Some(id),
            link: None,
            next_id: 0,
            pending: HashMap::new(),
        };
        (app, Task::batch([open.map(Message::Opened), Task::future(crate::tidy()).discard()]))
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
    /// Changes when the page gets something new to show.
    pub fn page_ready(&self) -> (bool, &str) {
        match self.page() {
            Page::Home => (!self.home.sections.is_empty(), &self.home.selected),
            _ => (self.route().media.data.is_some(), ""),
        }
    }
    pub fn panel_shown(&self) -> bool {
        self.panel_open && self.size.width >= 1100.0 && !self.stage
    }
    pub fn playing(&self) -> bool {
        self.pb.now.is_some() && !self.pb.paused
    }

    fn sync_wave(&mut self) {
        let id = self.pb.now.as_ref().map(|n| text(n, "videoId")).unwrap_or_default();
        if !id.starts_with("sc:")
            || self.window.is_none()
            || self.link.is_none()
            || self.waves.contains_key(id)
        {
            return;
        }
        let id = id.to_string();
        self.waves.insert(id.clone(), Vec::new());
        self.request("get_waveform", json!({ "id": id }), Pending::Wave(id));
    }

    pub fn connected(&self) -> bool {
        self.link.is_some()
    }

    pub fn request(&mut self, method: &str, params: Value, then: Pending) {
        if self.soloist.on {
            match soloist::route(&mut self.pb, method, &params) {
                Some(Ok(p)) => return self.send("soloist_control", p, then),
                Some(Err(e)) => {
                    self.refused = Some(e);
                    return;
                }
                None => {}
            }
        }
        if let Some(why) = self.too_far(method, &params) {
            self.refused = Some(why);
            return;
        }
        self.send(method, params, then);
    }
    fn send(&mut self, method: &str, params: Value, then: Pending) {
        self.next_id += 1;
        let sent = self.link.as_ref().is_some_and(|l| l.send(self.next_id, method, params));
        if sent {
            self.pending.insert(self.next_id, then);
        }
    }

    pub fn say(&mut self, msg: impl Into<String>, kind: ToastKind) -> Task<Message> {
        self.toast = Some((msg.into(), kind));
        self.toast_id += 1;
        self.toast_undo = false;
        self.toast_leaves()
    }
    pub fn toast_time(&self) -> Duration {
        if self.toast_undo {
            TOAST_UNDO
        } else {
            TOAST
        }
    }
    fn toast_leaves(&self) -> Task<Message> {
        let (id, time) = (self.toast_id, self.toast_time());
        Task::perform(async move { tokio::time::sleep(time).await }, move |_| {
            Message::ToastGone(id)
        })
    }

    fn can_undo(&mut self, what: Undo) {
        if self.undo.len() == MAX_UNDO {
            self.undo.remove(0);
        }
        self.undo.push(what);
    }
    fn undo_last(&mut self) -> Task<Message> {
        let Some(last) = self.undo.pop() else {
            return self.say("Nothing to undo", ToastKind::Info);
        };
        match &last {
            Undo::Queue => self.request("undo_queue", json!({}), Pending::Undone(last)),
            Undo::Row { playlist, song, at } => {
                let p = if ids::on_device(playlist) {
                    json!({ "playlistId": playlist, "item": song, "at": at })
                } else {
                    json!({ "playlistId": playlist, "videoId": text(song, "video_id") })
                };
                let how = if ids::on_device(playlist) {
                    "add_to_local_playlist"
                } else {
                    "add_to_playlist"
                };
                self.request(how, p, Pending::Undone(last));
            }
            Undo::Rate(id, liked) => {
                let (id, liked) = (id.clone(), *liked);
                let words = if liked { "Liked again" } else { "The heart is off again" };
                let task = self.apply(Message::Rate(id, liked));
                // Taking it back is not something to take back.
                self.undo.pop();
                return Task::batch([task, self.say(words, ToastKind::Success)]);
            }
        }
        Task::none()
    }

    pub fn update(&mut self, msg: Message) -> Task<Message> {
        let before = self.route().uid;
        let scale = self.window.map_or(1.0, |w| self.scale(w));
        let pages = self.stack.len();
        let open = (self.menu.clone(), self.account, self.dialog.clone());
        let mut task = match self.window.filter(|_| self.changes_look(&msg)) {
            Some(w) => window::screenshot(w).map(move |s| Message::Shed(s, Box::new(msg.clone()))),
            None => self.apply(msg),
        };
        if let Some(t) = self.see_out(open) {
            task = Task::batch([task, t]);
        }
        if self.route().uid != before {
            self.way = if self.stack.len() < pages { -1.0 } else { 1.0 };
        }
        let now = self.window.map_or(scale, |w| self.scale(w));
        if now != scale {
            self.size = Size::new(self.size.width * scale / now, self.size.height * scale / now);
        }
        crate::widgets::fade::set_still(
            self.setting("low_resource_mode") == "true" || !self.prefs.animations(),
        );
        if self.route().uid != before {
            let y = self.route().media.scroll;
            task = Task::batch([
                task,
                iced::widget::operation::scroll_to(
                    "page",
                    iced::widget::scrollable::AbsoluteOffset { x: 0.0, y },
                ),
            ]);
        }
        if self.pb.now.is_none() {
            (self.stage, self.focus) = (false, false);
            if self.theatre {
                task = Task::batch([task, self.theatre(false)]);
            }
        }
        let words = self.theatre && ui::theatre::words(self) == ui::theatre::Words::Moving;
        iced_wgpu::reserve(if words { ui::kinetic::PAGES } else { 1 });
        self.sync_wear();
        self.sync_strand();
        self.sync_wave();
        self.look.accent = self.accent();
        self.sync_lyrics();
        self.sync_soloist();
        if let Some(e) = self.refused.take() {
            task = Task::batch([task, self.say(e, ToastKind::Error)]);
        }
        let card = self.card_follow();
        Task::batch([task, card, self.want_now_art(), self.refresh_room(), self.refresh_statue()])
    }

    fn changes_look(&self, m: &Message) -> bool {
        let new = match m {
            Message::FaceReady(f) => *f != face::now(),
            Message::Set(Set::Pref(k, v)) => {
                let looks =
                    ["skin", "themeMode", "interfaceTone", "interfaceColours", "lithicColours"];
                looks.contains(k) && self.prefs.get(k) != Some(v)
            }
            _ => false,
        };
        new && self.up && self.shed.is_none() && !crate::widgets::fade::still()
    }

    fn see_out(
        &mut self,
        was: (Option<Menu>, Option<Spot>, Option<Dialog>),
    ) -> Option<Task<Message>> {
        use ui::overlay::Gone;
        if self.menu.is_some() || self.account.is_some() || self.dialog.is_some() {
            self.gone = None;
            return None;
        }
        let gone = match was {
            (Some(m), ..) => Gone::Menu(m),
            (_, Some(a), _) => Gone::Account(a),
            (_, _, Some(d)) => Gone::Dialog(d),
            _ => return None,
        };
        if crate::widgets::fade::still() {
            return None;
        }
        self.gone = Some(gone);
        self.gone_id += 1;
        let id = self.gone_id;
        let wait = async { tokio::time::sleep(crate::widgets::pop::CLOSE).await };
        Some(Task::perform(wait, move |()| Message::Out(id)))
    }

    /// The button that was just pressed, or the pointer.
    pub fn spot(&self) -> Spot {
        self.picked.unwrap_or_else(|| {
            let at = self.pressed.get();
            match crate::widgets::anchor::last() {
                Some((by, size)) => Spot { at: at - by, button: Some(size) },
                None => Spot { at, button: None },
            }
        })
    }

    pub fn recolouring(&self) -> bool {
        self.wear.since.is_some()
    }

    pub fn sync_wear(&mut self) {
        let on = self.prefs.get("albumColors").and_then(Value::as_bool).unwrap_or(false);
        (self.wear.tint, self.wear.second) = match self.now_art() {
            _ if !on || self.pb.now.is_none() => (None, None),
            Some(a) => (a.accent, a.second),
            None => (self.wear.tint, self.wear.second),
        };
        let goal = self.wear.dressed();
        if goal != self.wear.goal {
            let since = (!crate::widgets::fade::still()).then(std::time::Instant::now);
            self.wear = Wear { from: self.look.t.p, goal, since, ..self.wear };
            let to = self.wear.toned(&self.look.t);
            let usual = || (face::Tones::usual(&self.look.t, self.look.accent), 0.0);
            self.wear.tones = Some([self.look.t.tones.unwrap_or_else(usual), to]);
        }
        let along = self
            .wear
            .since
            .map_or(1.0, |t| (t.elapsed().as_secs_f32() / CHANGE.as_secs_f32()).min(1.0));
        if along >= 1.0 {
            self.wear.since = None;
        }
        let eased = along * along * (3.0 - 2.0 * along);
        self.wear.dye(&mut self.look.t, eased);
    }

    fn sync_strand(&mut self) {
        let id = self.pb.now.as_ref().map(|n| text(n, "videoId")).unwrap_or_default();
        ui::viz::ruins_of(id);
        self.strand.open(id);
        let none = Arc::default();
        let song = if self.lyrics.id == id { &self.lyrics.song } else { &none };
        let samples = self.waves.get(id).map(Vec::as_slice).unwrap_or_default();
        self.strand.draw(song, self.pb.duration, samples);
    }

    fn theatre(&mut self, on: bool) -> Task<Message> {
        self.theatre = on && self.pb.now.is_some();
        self.lyrics.held = false;
        let mode = if self.theatre { window::Mode::Fullscreen } else { window::Mode::Windowed };
        self.window.map_or(Task::none(), |id| window::set_mode(id, mode))
    }

    pub fn statue_choice(&self) -> &str {
        self.prefs.get("statue").and_then(Value::as_str).unwrap_or_default()
    }
    pub fn statue_now(&self) -> usize {
        let id = self.pb.now.as_ref().map(|n| text(n, "videoId")).unwrap_or_default();
        stone::figure(self.statue_choice(), id, !self.look.t.paper_dark())
    }

    fn refresh_statue(&mut self) -> Task<Message> {
        // Wait for the final colours, not every step on the way there.
        let still = !self.statue_busy && self.up && self.wear.since.is_none();
        let Some(id) = self.window.filter(|_| still) else { return Task::none() };
        if face::now() != Face::Lithic {
            // Only Lithic shows statues. Skip them elsewhere, they take megabytes.
            self.statue = None;
            return Task::none();
        }
        let t = &self.look.t;
        let light = !t.paper_dark();
        let tall = if self.theatre {
            ui::theatre::statue_height(self)
        } else {
            ui::home::statue_height(self)
        };
        let tall = tall * self.scale(id) * self.monitor_scale;
        let spec = stone::Spec {
            who: self.statue_now(),
            light,
            ink: if light { t.p.ink } else { theme::mix(t.p.ink, iced::Color::WHITE, 0.15) },
            body: if light { theme::mix(t.p.paper, iced::Color::WHITE, 0.35) } else { t.scrim() },
            height: tall.round() as u32,
        };
        if self.statue.as_ref().is_some_and(|s| s.spec == spec) {
            return Task::none();
        }
        self.statue_busy = true;
        Task::perform(stone::carve(spec), Message::Statue)
    }

    pub fn hero_shape(&self) -> Shape {
        let own = if self.look.paper_dark() { Shape::Helios } else { Shape::Colonnade };
        self.viz.hero.unwrap_or(own)
    }

    /// The next one, or the one before. Between the last and the first is the interface's own.
    pub fn hero_step(&self, back: bool) -> Option<Shape> {
        if face::now() == Face::Lithic {
            return Some(self.hero_shape().step(back));
        }
        Shape::cycle(self.viz.hero, back)
    }

    pub fn hero_live(&self) -> bool {
        let page = if self.stage {
            face::now() != Face::Lithic
        } else {
            self.page() == Page::Home && self.route().media.scroll < ui::home::hero_height(self)
        };
        page && !self.focus && !self.theatre && self.playing()
    }

    /// Pictures are decoded at real screen pixels, otherwise they look blurry on scaled displays.
    pub fn density(&self) -> f32 {
        let ui = self.window.map_or(1.0, |w| self.scale(w));
        (self.monitor_scale * ui).clamp(1.0, 3.0)
    }

    fn want_now_art(&mut self) -> Task<Message> {
        let Some(now) = &self.pb.now else { return Task::none() };
        let mut url = art::thumb(text(now, "thumbnail"), 96.0);
        if !self.art.begin(&url) {
            // Once this song has all it needs, fetch the large cover of the next one.
            let px = art::LARGE.load(std::sync::atomic::Ordering::Relaxed).min(800) as f32;
            let here = art::thumb(text(now, "thumbnail"), px);
            let next = self.pb.queue_items.get(self.pb.current_index + 1);
            let Some(next) = next.filter(|_| px > 0.0 && self.art.get(&here).is_some()) else {
                return Task::none();
            };
            url = art::thumb(text(next, "thumbnail"), px);
            if url == self.next_art || !self.art.begin(&url) {
                return Task::none();
            }
            self.next_art.clone_from(&url);
        }
        Task::perform(art::load(url), |(u, r)| Message::ArtLoaded(u, r))
    }

    fn now_art(&self) -> Option<&art::Art> {
        let now = self.pb.now.as_ref()?;
        self.art.get(&art::thumb(text(now, "thumbnail"), 96.0))
    }

    fn accent(&self) -> iced::Color {
        let art = self.now_art().and_then(|a| a.accent);
        self.look.t.accent(&self.pb.provider, art, self.pb.now.is_some())
    }

    /// Whether a view is open that stands in the light of the cover.
    fn has_room(&self) -> bool {
        match face::now() {
            _ if self.focus => true,
            Face::Lithic => self.stage,
            Face::Cinema => self.theatre,
            _ => false,
        }
    }
    fn refresh_room(&mut self) -> Task<Message> {
        if !self.has_room() {
            (self.room, self.room_spec) = (None, None);
            return Task::none();
        }
        if self.room_busy || self.wear.since.is_some() {
            return Task::none();
        }
        let t = &self.look.t;
        let dark = t.paper_dark();
        let (strength, focus, veil, glow_strength) = if face::now() == Face::Cinema {
            (if dark { 0.5 } else { 0.32 }, (0.5, 0.42), 0.0, 0.0)
        } else if self.focus {
            (0.3, (0.28, 0.36), if dark { 0.28 } else { 0.5 }, 0.0)
        } else {
            (0.24, (0.72, 0.18), 0.0, 0.0)
        };
        let spec = room::Spec {
            w: self.size.width as u32,
            h: self.size.height as u32,
            paper: t.p.paper,
            glow: t.room_color(self.look.accent, &self.pb.provider),
            cover_strength: strength * t.wash,
            focus,
            veil,
            glow_strength,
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

    pub fn apply(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Noop => {}
            Message::Daemon(ev) => return self.daemon_event(ev),
            Message::ThemeChanged => self.retheme(),
            Message::Set(m) => return self.set(m),
            Message::Sound(m) => return self.sound(m),
            Message::Quick(m) => return self.quick(m),
            Message::ModalShot(which, shot) => {
                let mut focus = Task::none();
                if !self.modal_open(which) {
                    match which {
                        Modal::Sound => self.show_sound(),
                        Modal::Palette => {
                            self.quick_close();
                            self.quick.place = Some(Place::Palette);
                            focus = iced::widget::operation::focus("palette-search");
                        }
                    }
                    self.backdrop = None;
                }
                let Some(s) = shot.filter(|_| self.backdrop.is_none()) else { return focus };
                let work = async {
                    tokio::task::spawn_blocking(move || ui::overlay::soften(s)).await.ok().flatten()
                };
                return Task::batch([
                    focus,
                    Task::perform(work, |h| h.map_or(Message::Noop, Message::Blurred)),
                ]);
            }
            Message::Blurred(h) => {
                let open = self.modal_open(Modal::Sound) || self.modal_open(Modal::Palette);
                self.backdrop = open.then_some(h);
            }
            Message::AccountMenu => {
                self.account = if self.account.is_some() { None } else { Some(self.spot()) };
            }
            Message::AccountPick(method) => {
                if method != "tidal_sign_in" {
                    self.account = None;
                }
                self.request(method, json!({}), Pending::Report);
            }
            Message::Channels => self.ask_channel(),
            Message::Scope(s) => self.scope = s,
            Message::Stage(on) => {
                self.stage = on && self.pb.now.is_some();
                self.poster = false;
                self.lyrics.held = false;
            }
            Message::Poster => {
                self.stage = self.pb.now.is_some();
                self.poster = self.stage
                    && matches!(
                        face::now(),
                        Face::Comic
                            | Face::Ink
                            | Face::Metro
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
                            | Face::Gallery
                            | Face::Pool
                            | Face::Departures
                            | Face::Piano
                            | Face::Summit
                    );
                self.lyrics.held = false;
            }
            Message::Interface(f) => return self.change_face(f),
            Message::FaceReady(f) => self.wear_face(f),
            Message::Hearts(v) => {
                self.set_volume(v);
                self.save_volume();
            }
            Message::Focus(on) => {
                self.focus = on && self.pb.now.is_some();
                self.lyrics.held = false;
            }
            Message::CoverClick => {
                self.flash = if self.pb.paused { "play" } else { "pause" };
                self.flash_id += 1;
                let id = self.flash_id;
                self.request("toggle_pause", json!({}), Pending::Report);
                let wait = async { tokio::time::sleep(Duration::from_millis(240)).await };
                return Task::perform(wait, move |_| Message::FlashGone(id));
            }
            Message::FlashGone(id) => {
                if id == self.flash_id {
                    self.flash = "";
                }
            }
            Message::Ctl(line) => return self.ctl(&line),
            Message::Opened(id) if self.window != Some(id) => return window::close(id),
            Message::Opened(id) => {
                self.up = true;
                let left = self.leave();
                // Only the first time. Later it opens at the size it was left.
                let again = iced::widget::operation::scroll_to(
                    "page",
                    iced::widget::scrollable::AbsoluteOffset {
                        x: 0.0,
                        y: self.route().media.scroll,
                    },
                );
                if std::mem::replace(&mut self.placed, true) {
                    return Task::batch([again, left]);
                }
                let scale = window::scale_factor(id).map(move |s| Message::Rescaled(id, s));
                let news = self.tell_news();
                let size = window::monitor_size(id).map(Message::Monitor);
                return Task::batch([size, scale, left, news]);
            }
            Message::Monitor(Some(screen)) => {
                let want = window_size(screen);
                if let Some(id) = self.window.filter(|_| want != DEFAULT_SIZE) {
                    return window::resize(id, want);
                }
            }
            Message::Monitor(None) => {}
            Message::Resized(id, s) => match &mut self.mini {
                Some(m) if m.id == id => m.size = s,
                _ if self.window == Some(id) => {
                    self.size = s;
                    return self.show_section();
                }
                _ => {}
            },
            Message::Mini(m) => return self.mini(m),
            Message::MiniOpened(id) if !self.is_mini(id) => return window::close(id),
            Message::MiniOpened(id) => {
                let left = self.leave();
                if let Some(m) = &self.mini {
                    let (right, bottom) = (self.prefs.mini_right(), self.prefs.mini_bottom());
                    let settle = Task::perform(hypr::settle(right, bottom, m.size), move |_| {
                        Message::MiniSettled(id)
                    });
                    return Task::batch([settle, left]);
                }
            }
            // Opens with a fixed size so tiling window managers float it, then becomes resizable.
            Message::MiniSettled(id) if self.is_mini(id) => {
                if let Some(m) = &mut self.mini {
                    m.settled = true;
                }
                return Task::batch([
                    window::set_resizable(id, true),
                    window::set_max_size(id, None),
                    window::set_min_size(id, Some(mini::MIN)),
                ]);
            }
            Message::MiniSettled(_) => {}
            Message::MiniLeft(at) => {
                let settled = self.mini.as_ref().is_some_and(|m| m.settled);
                if let (true, hypr::Left::At(right, bottom)) = (settled, at) {
                    self.prefs.set("miniRight", right);
                    self.prefs.set("miniBottom", bottom);
                    self.prefs.save();
                }
                // Read the position before closing, it is gone afterwards.
                if let Some(m) = self.mini.take() {
                    if settled && at != hypr::Left::Tiled && mini::sane(m.size) {
                        let (kw, kh) = mini::keys();
                        self.prefs.set(kw, m.size.width);
                        self.prefs.set(kh, m.size.height);
                        self.prefs.save();
                    }
                    let hide = if self.window.is_none() { self.park() } else { Task::none() };
                    if self.window.is_some() && !self.up {
                        self.leaving.push(m.id);
                        return hide;
                    }
                    return Task::batch([window::close(m.id), hide]);
                }
            }
            Message::CloseWindow(id) => {
                if self.is_mini(id) {
                    return Task::perform(hypr::mini_corner(), Message::MiniLeft);
                }
                if self.window != Some(id) {
                    return window::close(id);
                }
                self.window = None;
                self.theatre = false;
                self.strand.save();
                self.prefs.save();
                if text(&self.pb.settings, "close_to_tray") == "false" && self.playing() {
                    self.request("toggle_pause", json!({}), Pending::Quiet);
                }
                return Task::batch([window::close(id), self.park()]);
            }
            Message::Parked(n) => {
                let hidden = self.window.is_none() && self.mini.is_none();
                if hidden && n == self.hidden {
                    return if self.playing() { self.park() } else { leave_app() };
                }
            }
            Message::Grab(i) => {
                let at = self.pressed.get();
                self.drag = Some(Drag { from: i, to: i, at, start: at, scroll: self.queue_scroll });
            }
            Message::Dragging(p) => return self.dragging(p),
            Message::Drop => {
                if let Some(d) = self.drag.take().filter(|d| d.from != d.to) {
                    let p = json!({ "from": d.from, "to": d.to });
                    let took = Pending::Took(Undo::Queue, String::new());
                    self.request("move_in_queue", p, took);
                }
            }
            Message::NowMenu => {
                let song = self.pb.queue_items.get(self.pb.current_index).cloned();
                if let Some(song) = song.filter(|_| self.pb.now.is_some()) {
                    return self.apply(Message::OpenMenu(MenuFor::Track {
                        song,
                        source: String::new(),
                        remove: None,
                    }));
                }
            }
            Message::Key(ev) => {
                crate::widgets::anchor::forget();
                return self.key(ev);
            }
            Message::WantArt(url) => {
                if self.art.begin(&url) {
                    return Task::perform(art::load(url), |(u, r)| Message::ArtLoaded(u, r));
                }
            }
            Message::ArtLoaded(url, art) => {
                if let Some(a) = self.now_art() {
                    a.seen.touch();
                }
                let wait = art.as_ref().err().and_then(|why| self.art.again(&url, why));
                if let Some(wait) = wait {
                    return Task::perform(
                        async move {
                            tokio::time::sleep(wait).await;
                            art::load(url).await
                        },
                        |(u, r)| Message::ArtLoaded(u, r),
                    );
                }
                self.art.insert(url, art);
            }
            Message::RoomReady(spec, handle) => {
                self.room_busy = false;
                if self.has_room() {
                    self.room_spec = Some(spec);
                    self.room = Some(handle);
                }
            }
            Message::ToastGone(id) => {
                if id == self.toast_id {
                    self.toast = None;
                }
            }

            Message::Nav(page, params) => {
                self.navigate(page, params);
                let place = self.show_section();
                if self.theatre {
                    return Task::batch([place, self.theatre(false)]);
                }
                return place;
            }
            Message::Back => {
                self.stage = false;
                self.focus = false;
                if self.stack.len() > 1 {
                    self.stack.pop();
                    if !self.route().media.error.is_empty() {
                        self.load_page();
                    }
                }
            }
            Message::ToggleSidebar => self.sidebar_open = !self.sidebar_open,
            Message::TogglePanel => self.panel_open = !self.panel_open,
            Message::Panel(on_lyrics) => {
                let showing = self.panel_shown() && self.panel_lyrics == on_lyrics;
                self.panel_open = !showing;
                self.panel_lyrics = on_lyrics;
                self.lyrics.held = false;
            }
            Message::LyricsRetry => self.lyrics.id.clear(),
            Message::LyricsHold(on) => self.lyrics.held = on,
            Message::LyricsSeek(ms) => {
                self.lyrics.held = false;
                // Lines move into place a little early, so start there and hear the first word.
                let ms = ms - 120.0 + self.lyrics.offset_ms as f64;
                self.pb.seek_drag = Some((ms / 1000.0).max(0.0));
                return self.apply(Message::SeekDone);
            }
            Message::LyricsNudge(d) => {
                let ms =
                    if d == 0 { 0 } else { (self.lyrics.offset_ms + d).clamp(-30_000, 30_000) };
                self.lyrics.offset_ms = ms;
                let id = self.lyrics.id.clone();
                self.prefs.keep_offset(&id, ms);
                self.prefs.save();
            }
            Message::LyricsFrom(source) => {
                self.lyrics.loading = true;
                self.lyrics.asked = source;
                self.ask_lyrics(Some(source));
            }
            Message::ToggleLab => {
                let on = !self.prefs.audiophile_mode();
                self.prefs.set("audiophileMode", on);
                self.prefs.save();
            }
            Message::LabMode(m) => self.lab = m,
            Message::LabShape(s) => {
                self.viz.shape = s;
                self.save_viz();
            }
            Message::LabTint(t) => {
                self.viz.tint = t;
                self.save_viz();
            }
            Message::LabTrace(t) => {
                self.viz.trace = t;
                self.save_viz();
            }
            Message::LabPhase(p) => {
                self.viz.phase = p;
                self.save_viz();
            }
            Message::Call(method, params) => {
                // With nothing loaded, play goes on with the last song.
                if method == "toggle_pause" && self.pb.now.is_none() {
                    if let last @ Message::PlayCard(_) = ui::faces::top_song(self).play {
                        return self.apply(last);
                    }
                }
                self.request(method, params, Pending::Report)
            }
            Message::SetProvider(p) => {
                self.request("set_provider", json!({ "provider": p }), Pending::Report);
            }
            Message::Together(m) => return self.together(m),
            Message::Pins(m) => return self.pins(m),
            Message::Familiar(i) => self.home.familiar_at = i,
            Message::LocalView(k) => self.local_view = k,
            Message::Recap(r) => return self.recap(r),
            Message::EditOpen => {
                let id = text(&self.route().params, "id").to_string();
                let Some(d) = self.open_data() else { return Task::none() };
                let (name, public) = (text(d, "title").to_string(), text(d, "privacy") == "PUBLIC");
                let desc = text_editor::Content::with_text(text(d, "description"));
                self.desc = desc;
                let device = ids::on_device(&id);
                return self.apply(Message::OpenDialog(Dialog::EditPlaylist {
                    id,
                    name,
                    public,
                    device,
                }));
            }
            Message::EditPublic(on) => {
                if let Some(Dialog::EditPlaylist { public, .. }) = &mut self.dialog {
                    *public = on;
                }
            }
            Message::EditDesc(a) => self.desc.perform(a),
            Message::PickCover => {
                let (id, uid) = (text(&self.route().params, "id").to_string(), self.route().uid);
                self.request(
                    "set_playlist_cover",
                    json!({ "playlistId": id, "pick": true }),
                    Pending::Cover(uid),
                );
            }
            Message::LibraryAgain(n) if n == self.edits.seq => {
                self.request("get_library", json!({}), Pending::Library);
                self.edits.tries += 1;
                if self.edits.tries < 6 {
                    return self.library_later();
                }
            }
            Message::LibraryAgain(_) => {}
            Message::SoloTick => {
                self.pb.position =
                    crate::playback::clamp_position(self.pb.duration, self.pb.position + 0.25)
            }
            Message::SoloPoll => self.ask_soloist(),
            Message::Statue(s) => {
                self.statue_busy = false;
                self.statue = s.or(self.statue.take());
            }
            Message::Rescaled(id, by) if self.window == Some(id) => self.monitor_scale = by,
            Message::Rescaled(..) => {}
            Message::LibraryRetry => self.load_library(),
            Message::Out(id) => {
                if id == self.gone_id {
                    self.gone = None;
                }
            }
            Message::Card(c) => return self.card(c),
            Message::Shed(shot, change) => {
                self.shed = Some((crate::widgets::shed::Shot::new(shot), self.pressed.get()));
                return self.apply(*change);
            }
            Message::ShedDone => self.shed = None,
            Message::Welcome(w) => return self.welcome(w),
            Message::News(go) => return self.news(go),
            Message::Film(m) => return self.film(m),
            Message::Theatre(on) => return self.theatre(on),
            Message::TheatreWords => {
                self.theatre_words = ui::theatre::words(self).next(self);
                self.prefs.set("theatreWords", self.theatre_words.key());
                self.prefs.save();
            }
            Message::StatueNext(back) => {
                let next = stone::next(self.statue_choice(), back);
                let _ = self.apply(Message::StatueIs(next));
                return self.say(format!("Statue: {}", stone::name(next)), ToastKind::Info);
            }
            Message::StatueIs(k) => {
                self.prefs.set("statue", k);
                self.prefs.save();
            }
            Message::Wearing => {}
            Message::SleepMenu => {
                self.menu = Some(Menu { from: self.spot(), items: self.sleep_items() });
            }
            Message::Sleep(minutes) => {
                self.request("set_sleep_timer", json!({ "minutes": minutes }), Pending::Report);
                let what = match minutes {
                    Some(m) => format!("The music fades out in {m} minutes"),
                    None => "Sleep timer off".into(),
                };
                return self.say(what, ToastKind::Info);
            }
            Message::HeroStyle(s) => {
                self.viz.hero = s;
                self.save_viz();
            }

            Message::HushDownloads => self.downloads.hushed = true,
            Message::OpenCard(item) => match Page::parse(text(&item, "kind")) {
                Some(page) => {
                    if self.is_pick(text(&item, "id")) {
                        self.with_personal(|p, now| {
                            personal::touch_pick(p, text(&item, "id"), now)
                        });
                    }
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
                    // The sound needs a moment to come back, and the words wait for it.
                    (self.lyrics.heard, self.lyrics.told) = (None, p);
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
                crate::widgets::heart::pressed(&id);
                self.can_undo(Undo::Rate(id.clone(), !like));
                self.ratings.insert(id.clone(), next.into());
                self.request("rate", json!({ "videoId": id, "rating": next }), Pending::Report);
            }

            Message::QueueQuery(q) => self.queue_query = q,
            Message::HeroQuery(q) => {
                self.home.query = q;
                if self.page() == Page::Home {
                    return self.quick_typed(Place::Home);
                }
            }
            Message::HeroSubmit => {
                let q = std::mem::take(&mut self.home.query);
                return self.apply(Message::SearchFor(q));
            }
            Message::HomeChip(params) => {
                let params = if self.home.selected == params { String::new() } else { params };
                self.load_home(params);
            }
            Message::QueueScrolled(y) => self.queue_scroll = y,
            Message::Scrolled(y, left) => {
                self.route_mut().media.scroll = y;
                match self.page() {
                    Page::Home if left < 400.0 => self.home_more(),
                    Page::Search if left < 400.0 => self.expanded_more(),
                    Page::Playlist | Page::Library if left < 600.0 => self.media_more(),
                    _ => {}
                }
            }
            Message::SearchQuery(q) => {
                self.search.query = q;
                return self.quick_typed(Place::Search);
            }
            Message::SearchSubmit => self.run_search(),
            Message::SearchFor(q) => {
                if !q.trim().is_empty() {
                    self.navigate(Page::Search, json!({ "q": q.trim() }));
                }
            }
            Message::ForgetSearch(q) => {
                match q {
                    Some(q) => self.search.history.retain(|h| *h != q),
                    None => self.search.history.clear(),
                }
                self.keep_searches();
            }
            Message::Mood(params) => {
                self.navigate(Page::Home, Value::Null);
                if self.home.selected != params {
                    self.load_home(params);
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
            Message::Reload => self.load_page(),
            Message::MediaQuery(q) => self.route_mut().media.query = q,
            Message::MediaExpand => {
                let m = &mut self.route_mut().media;
                m.expanded = !m.expanded;
            }
            Message::PlayFrom(start, shuffle) => self.play_open(start, shuffle),
            Message::ToggleSaved => {
                let Some(d) = self.route_mut().media.data.as_mut() else { return Task::none() };
                let id = text(d, "playlistId").to_string();
                let saved = !d.get("inLibrary").and_then(Value::as_bool).unwrap_or(false);
                if id.is_empty() || !self.signed_in() {
                    return self.say("Sign in to save albums to your library", ToastKind::Info);
                }
                crate::widgets::heart::pressed(crate::ui::kit::SAVED);
                self.set_open("inLibrary", json!(saved));
                let done = if saved { "Saved to library" } else { "Removed from library" };
                self.request(
                    "set_album_saved",
                    json!({ "playlistId": id, "saved": saved }),
                    Pending::Say(done),
                );
            }
            Message::ToggleSub => {
                if !self.signed_in() {
                    return self.say("Sign in to subscribe", ToastKind::Info);
                }
                let Some(d) = &self.route().media.data else { return Task::none() };
                let id = text(d, "channelId").to_string();
                let on = !d.get("subscribed").and_then(Value::as_bool).unwrap_or(false);
                self.set_open("subscribed", json!(on));
                let done = if on { "Subscribed" } else { "Unsubscribed" };
                self.request(
                    "subscribe",
                    json!({ "channelId": id, "subscribed": on }),
                    Pending::Say(done),
                );
            }
            Message::SortBy(key) => {
                let id = text(&self.route().params, "id").to_string();
                let editable = self
                    .open_data()
                    .and_then(|d| d.get("sortMenu"))
                    .and_then(|m| m.get("editable"));
                if editable.and_then(Value::as_bool).unwrap_or(false) {
                    self.request(
                        "set_playlist_sort",
                        json!({ "playlistId": id, "sort": key }),
                        Pending::Quiet,
                    );
                }
                let r = self.route_mut();
                r.media.sort = key.into();
                let uid = r.uid;
                self.request(
                    "get_playlist",
                    json!({ "id": id, "sort": key, "desc": false }),
                    Pending::Media(uid),
                );
            }
            Message::StartRadio(kind, id, name) => {
                self.request(
                    "start_radio",
                    json!({ "kind": kind, "id": id, "name": name }),
                    Pending::Report,
                );
                return self.say("Starting radio\u{2026}", ToastKind::Info);
            }
            Message::Enqueue { items, from, continuation, next } => {
                let (method, done) = if next {
                    ("play_next", "Playing next")
                } else {
                    ("add_to_queue", "Added to queue")
                };
                let from = if from.is_empty() { Value::Null } else { json!(from) };
                let p = json!({ "items": items, "from": from, "continuation": continuation });
                self.request(method, p, Pending::Say(done));
            }
            Message::RemoveRow(i) => {
                let id = text(&self.route().params, "id").to_string();
                let Some(items) = self.open_items_mut().filter(|v| i < v.len()) else {
                    return Task::none();
                };
                let song = items.remove(i);
                let p = json!({ "playlistId": id, "videoId": text(&song, "video_id"),
                    "setVideoId": text(&song, "set_video_id") });
                let words = format!("Took {} out of the playlist", quoted(&song));
                let took = Undo::Row { playlist: id, song, at: i };
                self.request("remove_from_playlist", p, Pending::Took(took, words));
            }
            Message::Unqueue(i) => {
                let song = self.pb.queue_items.get(i).cloned().unwrap_or_default();
                let words = format!("Took {} out of the queue", quoted(&song));
                let p = json!({ "index": i });
                self.request("remove_from_queue", p, Pending::Took(Undo::Queue, words));
            }
            Message::ClearQueue => {
                let took = Pending::Took(Undo::Queue, "Queue cleared".into());
                self.request("clear_queued", json!({}), took);
            }
            Message::Undo => return self.undo_last(),
            Message::CopyLink(url) => {
                return Task::batch([
                    iced::clipboard::write(url),
                    self.say("Link copied", ToastKind::Success),
                ])
            }

            Message::RadioInput(s) => self.radio.input = s,
            Message::RadioSearch => {
                self.radio.query =
                    self.radio.input.split_whitespace().collect::<Vec<_>>().join(" ");
                self.load_stations(false);
            }
            Message::RadioTop => {
                self.radio.input.clear();
                self.radio.query.clear();
                self.load_stations(false);
            }
            Message::RadioMore => self.load_stations(true),
            Message::RadioPlay(id, name) => {
                self.radio.tuning = id.clone();
                self.request(
                    "play_radio_station",
                    json!({ "stationUuid": id }),
                    Pending::Tuned(name),
                );
            }

            Message::Download => {
                let Some(now) = self.pb.now.clone() else { return Task::none() };
                let id = text(&now, "videoId");
                if let Some(job) = self.downloads.job_for(id) {
                    // Finished and running downloads are already listed, so only the rest are
                    // retried.
                    if matches!(text(job, "status"), "completed" | "downloading" | "queued") {
                        self.navigate(Page::Downloads, json!({}));
                    } else {
                        let p = json!({ "id": text(job, "id") });
                        self.request("retry_download", p, Pending::Report);
                    }
                    return Task::none();
                }
                let (can, why) = downloads::reason(id);
                if !can {
                    return self.say(why, ToastKind::Info);
                }
                let p = json!({ "videoId": id, "title": text(&now, "title"), "artists": text(&now, "artists"),
                    "thumbnail": text(&now, "thumbnail"), "album": now.get("album") });
                self.request("enqueue_download", p, Pending::Download);
            }
            Message::DownloadOpen(kind) => {
                if self.collecting.is_some() {
                    return Task::none();
                }
                let Some(d) = self.open_data().cloned() else { return Task::none() };
                self.collecting = Some(Collecting {
                    kind,
                    title: text(&d, "title").into(),
                    artist: text(&d, "artist").into(),
                    thumbnail: text(&d, "thumbnail").into(),
                    songs: Vec::new(),
                    seen: HashSet::new(),
                });
                let say = self.say(format!("Preparing {kind} downloads\u{2026}"), ToastKind::Info);
                return Task::batch([say, self.collect(&d)]);
            }
            Message::CancelDownloads(ids) => {
                for id in ids {
                    self.request("cancel_download", json!({ "id": id }), Pending::Report);
                }
            }
            Message::ClearDownloads => {
                self.request(
                    "clear_download_history",
                    json!({}),
                    Pending::Say("Download history cleared"),
                );
            }
            Message::ToggleCollection(name) => {
                if !self.downloads.open.remove(&name) {
                    self.downloads.open.insert(name);
                }
            }

            Message::OpenMenu(about) => {
                let items = self.menu_items(about);
                self.menu = (!items.is_empty()).then(|| Menu { from: self.spot(), items });
            }
            Message::MenuPick(i) => {
                if let Some(m) = self.menu.take() {
                    self.picked = Some(m.from);
                    let task = m.items.into_iter().nth(i).map(|it| self.apply(it.msg));
                    self.picked = None;
                    return task.unwrap_or_else(Task::none);
                }
            }
            Message::OpenDialog(d) => {
                let types = matches!(
                    d,
                    Dialog::NewPlaylist { .. } | Dialog::EditPlaylist { .. } | Dialog::Shortcuts
                );
                self.dialog = Some(d);
                if types {
                    return iced::widget::operation::focus("dialog");
                }
            }
            Message::DialogText(t) => {
                if let Some(Dialog::NewPlaylist { name, .. } | Dialog::EditPlaylist { name, .. }) =
                    &mut self.dialog
                {
                    *name = t;
                }
            }
            Message::DialogSubmit => match self.dialog.take() {
                Some(Dialog::NewPlaylist { name, songs }) if !name.trim().is_empty() => {
                    let title = name.trim().to_string();
                    self.request(
                        "create_playlist",
                        json!({ "title": title }),
                        Pending::Created(title, songs),
                    );
                }
                Some(Dialog::DeletePlaylist { id }) => {
                    self.request(
                        "delete_playlist",
                        json!({ "playlistId": id }),
                        Pending::Deleted(id),
                    );
                    return self.apply(Message::Back);
                }
                Some(Dialog::Tidy) => return self.set(Set::Tidy),
                Some(Dialog::Forget) => {
                    self.recap = Default::default();
                    self.request("forget_listens", json!({}), Pending::Say("All forgotten"));
                }
                Some(Dialog::EditPlaylist { id, name, public, device })
                    if !name.trim().is_empty() =>
                {
                    let mut p = json!({ "playlistId": id, "name": name.trim(), "description": null, "public": null });
                    if !device {
                        p["description"] = json!(self.desc.text().trim_end());
                        p["public"] = json!(public);
                    }
                    self.request("edit_playlist_details", p, Pending::Edited(self.route().uid));
                }
                other => self.dialog = other,
            },
            Message::CloseOverlay => {
                self.together.open = false;
                self.account = None;
                self.menu = None;
                self.dialog = None;
            }
            Message::AddTo(playlist) => {
                if let Some(Dialog::AddTo { songs }) = self.dialog.take() {
                    self.start_adding(
                        text(&playlist, "id").into(),
                        text(&playlist, "title").into(),
                        songs,
                    );
                }
            }
        }
        Task::none()
    }

    pub fn modal_open(&self, m: Modal) -> bool {
        match m {
            Modal::Sound => self.sound.is_some(),
            Modal::Palette => self.quick.place == Some(Place::Palette),
        }
    }
    /// Take the picture first, so the dialog is not in it.
    pub fn open_modal(&mut self, m: Modal) -> Task<Message> {
        if self.modal_open(m) {
            return Task::none();
        }
        let late = async { tokio::time::sleep(Duration::from_millis(140)).await };
        let late = Task::perform(late, move |_| Message::ModalShot(m, None));
        match self.window {
            Some(id) => Task::batch([
                window::screenshot(id).map(move |s| Message::ModalShot(m, Some(s))),
                late,
            ]),
            None => late,
        }
    }

    pub fn is_mini(&self, id: window::Id) -> bool {
        self.mini.as_ref().is_some_and(|m| m.id == id)
    }
    pub fn window_coming(&self) -> bool {
        self.window.is_some() && self.mini.is_some()
    }
    pub fn present(&mut self) -> Task<Message> {
        let (id, open) = window::open(main_window(self.size));
        self.leaving.extend(self.window.replace(id));
        self.up = false;
        let small = if self.mini.is_some() {
            Task::perform(hypr::mini_corner(), Message::MiniLeft)
        } else {
            Task::none()
        };
        self.lyrics.held = false;
        Task::batch([open.map(Message::Opened), small])
    }
    /// Closing a window that is still opening does nothing, so those are closed once they report
    /// in. One window always has to stay, or the renderer is torn down and rebuilt.
    fn leave(&mut self) -> Task<Message> {
        Task::batch(self.leaving.drain(..).map(window::close))
    }
    pub fn shrink(&mut self) -> Task<Message> {
        let num =
            |k: &str, d: f32| self.prefs.get(k).and_then(Value::as_f64).map_or(d, |v| v as f32);
        let usual = mini::usual();
        let (kw, kh) = mini::keys();
        let size = Size::new(num(kw, usual.width), num(kh, usual.height));
        let size = Some(size).filter(|s| mini::sane(*s)).unwrap_or(usual);
        let look = window_of(hypr::MINI, size, size);
        let (id, open) = window::open(window::Settings {
            max_size: Some(size),
            resizable: false,
            transparent: true,
            level: window::Level::AlwaysOnTop,
            ..look
        });
        self.mini = Some(Mini::new(id, size));
        self.quick_close();
        (self.menu, self.dialog, self.account, self.sound, self.drag) =
            (None, None, None, None, None);
        (self.focus, self.stage) = (false, false);
        self.lyrics.held = false;
        self.leaving.extend(self.window.take());
        Task::future(hypr::prepare()).discard().chain(open.map(Message::MiniOpened))
    }
    /// With no window open, keep running while music plays and quit a minute after it stops.
    fn park(&mut self) -> Task<Message> {
        self.hidden += 1;
        let n = self.hidden;
        let rest = Duration::from_secs(if self.pb.now.is_some() { 60 } else { 1 });
        Task::perform(async move { tokio::time::sleep(rest).await }, move |_| Message::Parked(n))
    }
    pub fn save_viz(&mut self) {
        let v = &self.viz;
        for (k, s) in [
            ("vizStyle", v.shape.key()),
            ("homeStyle", v.hero.map_or("", Shape::key)),
            ("faceStyle", v.face.map_or("", Shape::key)),
            ("vizColour", v.tint.key()),
            ("scopeStyle", v.trace.key()),
            ("vectorStyle", v.phase.key()),
        ] {
            self.prefs.set(k, s);
        }
        self.prefs.set("vizFocus", self.viz.focus);
        self.prefs.save();
    }
    fn dragging(&mut self, p: Point) -> Task<Message> {
        let first = self.pb.current_index + usize::from(self.pb.now.is_some());
        let last = self.pb.queue_items.len().saturating_sub(1);
        let (scroll, height) = (self.queue_scroll, self.size.height);
        let Some(d) = &mut self.drag else { return Task::none() };
        d.at = p;
        let rows = ((p.y - d.start.y + scroll - d.scroll) / QUEUE_ROW).round() as i64;
        d.to = (d.from as i64 + rows).clamp(first as i64, last.max(first) as i64) as usize;
        let by = if p.y < 250.0 {
            -10.0
        } else if p.y > height - theme::size::PLAYER_BAR_H - 80.0 {
            10.0
        } else {
            return Task::none();
        };
        iced::widget::operation::scroll_by(
            "queue",
            iced::widget::scrollable::AbsoluteOffset { x: 0.0, y: by },
        )
    }
    /// The daemon can announce the same track twice (new details, a reconnect). That is not a
    /// second play.
    fn note_play(&mut self, n: &Value) {
        let id = text(n, "videoId");
        if id.is_empty() || ids::is_radio(id) {
            self.last_play.clear();
        } else if id != self.last_play
            && self.with_personal(|p, now| personal::note_play(p, n, now)).is_some()
        {
            self.last_play = id.into();
        }
    }

    pub fn sleep_left(&self) -> Option<u64> {
        let left = self.pb.sleep_until? - crate::clock::now_ms();
        (left > 0.0).then(|| (left / 60_000.0).ceil() as u64)
    }
    fn sleep_items(&self) -> Vec<MenuItem> {
        let item =
            |icon, label: String, msg| MenuItem { icon, label, danger: false, on: false, msg };
        let mut all: Vec<MenuItem> = [15, 30, 45, 60, 90]
            .into_iter()
            .map(|m| item("moon", format!("In {m} minutes"), Message::Sleep(Some(m))))
            .collect();
        let after = self.pb.stop_after_current;
        all.push(item(
            "music",
            if after { "Don't stop after this song" } else { "After this song" }.into(),
            Message::Call("set_stop_after_current", json!({ "enabled": !after })),
        ));
        if let Some(m) = self.sleep_left() {
            all.push(item("close", format!("Turn off ({m} min left)"), Message::Sleep(None)));
        }
        all
    }

    /// The font has to load before the interface changes, or text shows in the wrong one.
    fn change_face(&mut self, f: Face) -> Task<Message> {
        self.prefs.set("interface", f.key());
        self.prefs.save();
        let bit = 1 << f as u32;
        if self.faces_read & bit == 0 {
            face::read_fonts(f.fonts());
        }
        self.faces_read |= bit;
        let mini = self.mini.is_some().then(|| Task::future(crate::hypr::round_for(f)).discard());
        let ready = Task::done(Message::FaceReady(f));
        Task::batch([ready, mini.unwrap_or_else(Task::none)])
    }
    fn wear_face(&mut self, f: Face) {
        face::put_on(f);
        self.panel_open = f == Face::Lithic;
        self.poster = false;
        (self.room, self.room_spec) = (None, None);
        self.retheme();
    }
    pub fn retheme(&mut self) {
        let t = theme::resolve(&self.prefs.skin(), &self.prefs.theme_mode());
        let wear = self.prefs.wear(&t);
        let seen = self.look.t.p;
        let toned = self.look.t.tones;
        self.look.t = face::now().dress(t, wear);
        // This also runs after our own settings change, so use the final look directly to avoid a
        // flash.
        let was = self.wear.goal;
        let mut wear = Wear { base: self.look.t.p, since: None, ..self.wear };
        wear.goal = wear.dressed();
        wear.from = wear.goal;
        if wear.goal != was && self.up && self.shed.is_none() && !crate::widgets::fade::still() {
            (wear.from, wear.since) = (seen, Some(std::time::Instant::now()));
        }
        let to = wear.toned(&self.look.t);
        wear.tones = Some([if wear.since.is_some() { toned.unwrap_or(to) } else { to }, to]);
        wear.dye(&mut self.look.t, if wear.since.is_some() { 0.0 } else { 1.0 });
        self.wear = wear;
        theme::set_ground(!self.look.t.paper_dark());
        if self.page() == Page::Settings {
            self.scan_skins();
        }
    }

    fn set_volume(&mut self, v: f64) {
        self.pb.volume = v.clamp(0.0, 100.0).round();
        // The daemon only accepts whole numbers here and refuses `50.0`.
        self.request("set_volume", json!({ "volume": self.pb.volume as i64 }), Pending::Quiet);
    }
    fn save_volume(&mut self) {
        let value = format!("{}", self.pb.volume as i64);
        self.request("set_setting", json!({ "key": "volume", "value": value }), Pending::Quiet);
    }

    fn navigate(&mut self, page: Page, params: Value) {
        let q = text(&params, "q").to_string();
        // Close Now Playing and Focus Mode, or the new page would open behind them.
        self.stage = false;
        self.focus = false;
        self.quick_close();
        self.home.query.clear();
        self.next_uid += 1;
        let route = Route { uid: self.next_uid, page, params, media: Media::default() };
        // Switching tabs is not a new page, so Back leaves the Library.
        if page == Page::Library && self.page() == Page::Library {
            self.stack.pop();
        }
        self.stack.push(route);
        if self.stack.len() > 50 {
            self.stack.remove(1);
        }
        if page == Page::Home && !self.home.sections.is_empty() && self.home.error.is_empty() {
            self.ask_home(self.home.selected.clone());
        } else {
            self.load_page();
        }
        if page == Page::Search && !q.is_empty() && q != self.search.searched {
            self.search.query = q;
            self.run_search();
        }
    }

    pub fn route_mut(&mut self) -> &mut Route {
        self.stack.last_mut().expect("the stack always holds a page")
    }
    pub fn signed_in(&self) -> bool {
        self.pb.auth.get("signedIn").and_then(Value::as_bool).unwrap_or(false)
    }
    fn open_data(&self) -> Option<&Value> {
        self.route().media.data.as_ref()
    }
    fn open_items_mut(&mut self) -> Option<&mut Vec<Value>> {
        self.route_mut().media.data.as_mut()?.get_mut("items")?.as_array_mut()
    }
    fn set_open(&mut self, key: &str, v: Value) {
        if let Some(o) = self.route_mut().media.data.as_mut().and_then(Value::as_object_mut) {
            o.insert(key.into(), v);
        }
    }
    pub fn library_tab(&self) -> &str {
        match text(&self.route().params, "tab") {
            "" => "playlists",
            t => t,
        }
    }
    pub fn library_songs(&self) -> (&'static str, &'static str) {
        if self.signed_in() {
            ("FEmusic_liked_videos", "Your songs")
        } else {
            ("DUSKYTUNES_LOCAL_PLAYLIST:liked", "Liked Songs")
        }
    }
    pub fn owns_playlist(&self) -> bool {
        self.page() == Page::Playlist
            && text(&self.route().params, "id") != "VLLM"
            && self
                .open_data()
                .and_then(|d| d.get("owned"))
                .and_then(Value::as_bool)
                .unwrap_or(false)
    }

    fn load_page(&mut self) {
        match self.page() {
            Page::Home => return self.load_home(self.home.selected.clone()),
            Page::Search if !self.search.searched.is_empty() => {
                self.search.query = self.search.searched.clone();
                return self.run_search();
            }
            Page::Settings => return self.open_settings(),
            Page::Radio if self.radio.stations.is_empty() => return self.load_stations(false),
            Page::Downloads => {
                self.request("get_downloads", json!({}), Pending::Downloads);
                return self.request("get_download_settings", json!({}), Pending::DownloadSettings);
            }
            _ => {}
        }
        let row = text(&self.route().params, "row").to_string();
        if self.page() == Page::List && !row.is_empty() {
            let all = self.whole_row(&row);
            let r = self.route_mut();
            r.media = Media { data: Some(all), scroll: r.media.scroll, ..Media::default() };
            return;
        }
        let id = json!(text(&self.route().params, "id"));
        let (method, params) = match self.page() {
            Page::Playlist => ("get_playlist", json!({ "id": id })),
            Page::Album => ("get_album", json!({ "id": id })),
            Page::Artist => ("get_artist", json!({ "id": id })),
            Page::List => (
                "get_browse_grid",
                json!({ "id": id, "params": self.route().params.get("params") }),
            ),
            Page::Library => match self.library_tab() {
                "songs" => ("get_playlist", json!({ "id": self.library_songs().0 })),
                "albums" => ("get_library_albums", json!({})),
                "artists" => ("get_library_artists", json!({})),
                "local" => ("get_local_library", json!({})),
                "recap" => return self.load_recap(),
                _ => return,
            },
            _ => return,
        };
        let r = self.route_mut();
        r.media = Media { loading: true, scroll: r.media.scroll, ..Media::default() };
        let uid = r.uid;
        self.request(method, params, Pending::Media(uid));
    }

    /// All of a row of the home page. Songs come as a list that can be played.
    fn whole_row(&self, row: &str) -> Value {
        let h = &self.home;
        let items = match row {
            "@recent" => ui::home::recents_of(&self.personal, Some(&self.pb.provider), usize::MAX),
            "@picked" => h.picked.clone(),
            "@artists" => ui::faces::known_artists(self),
            _ => {
                let mut all = h.again.iter().chain(&h.forgotten).chain(&h.sections);
                all.find(|s| text(s, "title") == row).map(|s| list(s, "items")).unwrap_or_default()
            }
        };
        if items.is_empty() || items.iter().any(|i| text(i, "kind") != "song") {
            return Value::Array(items);
        }
        let songs: Vec<Value> = items.iter().map(ids::as_song).collect();
        json!({ "items": songs, "title": text(&self.route().params, "title") })
    }

    fn load_stations(&mut self, more: bool) {
        let r = &mut self.radio;
        if more && (r.loading_more || !r.has_more) {
            return;
        }
        if more {
            r.loading_more = true;
        } else {
            r.request += 1;
            r.loading = true;
            r.loading_more = false;
            r.error.clear();
        }
        let offset = if more { r.stations.len() } else { 0 };
        let p = json!({ "query": r.query, "offset": offset, "limit": radio::PAGE });
        let req = r.request;
        self.request("radio_stations", p, Pending::Stations(req, more));
    }

    fn collect(&mut self, page: &Value) -> Task<Message> {
        let Some(c) = &mut self.collecting else { return Task::none() };
        c.songs.extend(list(page, "items"));
        if let Some(t) = token(page) {
            if !c.seen.insert(t.clone()) {
                self.collecting = None;
                return self.say("Pagination repeated; no downloads were added.", ToastKind::Error);
            }
            self.request("get_playlist_more", json!({ "token": t }), Pending::Collected);
            return Task::none();
        }
        let or = |a: &str, b: &str| if a.is_empty() { b.to_string() } else { a.to_string() };
        let entries: Vec<Value> = c
            .songs
            .iter()
            .map(|s| {
                json!({ "videoId": text(s, "video_id"), "title": text(s, "title"),
                    "artists": or(text(s, "artists"), &c.artist), "thumbnail": or(text(s, "thumbnail"), &c.thumbnail),
                    "collection": c.title, "collectionKind": c.kind, "album": s.get("album") })
            })
            .collect();
        self.request("enqueue_collection", json!({ "entries": entries }), Pending::Batch);
        Task::none()
    }

    pub fn lyrics_shown(&self) -> bool {
        let small = self.mini.as_ref().map(|m| m.view == mini::View::Lyrics);
        small.unwrap_or(
            self.stage
                || self.focus
                || self.theatre
                || self.dialog.is_some()
                || (self.panel_shown() && self.panel_lyrics),
        )
    }
    fn lyrics_wanted(&self) -> bool {
        // Some interfaces show a few words on the home page too.
        self.lyrics_shown() || self.mini.is_some() || self.window.is_some()
    }
    /// The position now: the last one from the daemon plus the time since, minus the lyrics offset.
    pub fn lyric_pos_ms(&self) -> f64 {
        (self.pb.shown_position() + self.since_heard()) * 1000.0 - self.lyrics.offset_ms as f64
    }
    fn since_heard(&self) -> f64 {
        let on = self.lyrics.heard.filter(|_| self.playing() && self.pb.seek_drag.is_none());
        on.map_or(0.0, |t| t.elapsed().as_secs_f64().min(2.0)) * self.pb.speed()
    }
    fn request_lyrics(&mut self) {
        self.ask_lyrics(None);
    }
    fn ask_lyrics(&mut self, source: Option<&str>) {
        let Some(now) = &self.pb.now else { return };
        let id = self.lyrics.id.clone();
        if id.is_empty() || !self.lyrics_wanted() {
            self.lyrics.id.clear();
            return;
        }
        let album = self
            .pb
            .queue_items
            .get(self.pb.current_index)
            .map(|i| text(i, "album"))
            .filter(|a| !a.is_empty());
        let mut p = json!({ "videoId": id, "title": text(now, "title"), "artists": text(now, "artists"),
            "album": album, "source": source, "duration": crate::playback::duration_to_seconds(text(now, "duration"))
                .or((self.pb.duration > 1.0).then_some(self.pb.duration)) });
        if let Some(o) = p.as_object_mut() {
            o.retain(|_, v| !v.is_null());
        }
        self.request("get_lyrics", p, Pending::Lyrics(id));
    }
    fn sync_lyrics(&mut self) {
        if !self.lyrics_wanted() || self.link.is_none() {
            return;
        }
        let id = self.pb.now.as_ref().map(|n| text(n, "videoId").to_string()).unwrap_or_default();
        if id == self.lyrics.id {
            self.lyrics.guess(self.pb.duration);
        } else {
            self.lyrics = Lyrics {
                loading: !id.is_empty(),
                offset_ms: self.prefs.offset(&id),
                id,
                heard: self.lyrics.heard,
                told: self.lyrics.told,
                ..Lyrics::default()
            };
            self.request_lyrics();
        }
    }

    fn media_more(&mut self) {
        let r = self.route_mut();
        let m = &mut r.media;
        if m.loading || m.loading_more || m.more_error {
            return;
        }
        if let Some(t) = m.data.as_ref().and_then(token) {
            m.loading_more = true;
            let uid = r.uid;
            self.request("get_playlist_more", json!({ "token": t }), Pending::MediaMore(uid));
        }
    }

    fn expanded_more(&mut self) {
        if self.search.expanded_loading {
            return;
        }
        if let Some(t) = self.search.continuation.take() {
            self.search.expanded_loading = true;
            let then = Pending::ExpandedMore(self.search.expanded.into());
            self.request("search_page_more", json!({ "token": t }), then);
        }
    }

    fn play_open(&mut self, start: Option<usize>, shuffle: Option<bool>) {
        let Some(d) = self.open_data() else { return };
        let id = text(&self.route().params, "id").to_string();
        let (items, name, source) = match self.page() {
            Page::Artist => {
                let songs = list(d, "topSongs");
                (if songs.is_empty() { list(d, "tracks") } else { songs }, text(d, "name"), None)
            }
            Page::Album => {
                (list(d, "items"), text(d, "title"), Some(text(d, "playlistId").to_string()))
            }
            Page::Library if self.library_tab() == "local" => {
                (list(d, "items"), "Local music", None)
            }
            Page::Library => (list(d, "items"), self.library_songs().1, None),
            _ => (
                list(d, "items"),
                text(d, "title"),
                Some(id.clone()).filter(|i| !ids::is_smart_playlist(i)),
            ),
        };
        if items.is_empty() {
            return;
        }
        let mut items = items;
        if start.is_none() {
            items.retain(|i| self.pb.within_reach(i));
        }
        let kind = match self.page() {
            Page::Album => "album",
            Page::Playlist => "playlist",
            _ => "",
        };
        let then = if kind.is_empty() {
            Pending::Report
        } else {
            Pending::Played(
                json!({ "kind": kind, "id": id, "title": name, "subtitle": text(d, "subtitle"),
                "thumbnail": if text(d, "cover").is_empty() { text(d, "thumbnail") } else { text(d, "cover") } }),
            )
        };
        let mut p = json!({ "items": items, "start": start, "sourceName": name, "continuation": token(d),
            "sourceId": source.filter(|s| !s.is_empty()), "shuffle": shuffle });
        if let Some(o) = p.as_object_mut() {
            o.retain(|_, v| !v.is_null());
        }
        self.request("play_playlist", p, then);
    }

    fn menu_items(&self, about: MenuFor) -> Vec<MenuItem> {
        let mut out = Vec::new();
        let mut add = |icon, label: &str, msg| {
            out.push(MenuItem { icon, label: label.into(), danger: false, on: false, msg })
        };
        let queue = |items: Vec<Value>, from: &str, continuation, next| Message::Enqueue {
            items,
            from: from.into(),
            continuation,
            next,
        };
        match about {
            MenuFor::Pick(all) => {
                let item = |(label, on, msg)| MenuItem { icon: "", label, danger: false, on, msg };
                return all.into_iter().map(item).collect();
            }
            MenuFor::Card(it) if text(&it, "kind") == "song" => {
                return self.menu_items(MenuFor::Track {
                    song: ids::as_song(&it),
                    source: String::new(),
                    remove: None,
                });
            }
            MenuFor::Card(it) => {
                if text(&it, "kind") != "artist" {
                    add("play", "Play", Message::PlayCard(it.clone()));
                }
                let pinned = self.is_pick(text(&it, "id"));
                add("arrow-right", "Open", Message::OpenCard(it.clone()));
                add(
                    "pin",
                    if pinned { "Remove from shortcuts" } else { "Add to shortcuts" },
                    Message::Pins(P::Toggle(it)),
                );
            }
            MenuFor::Track { song, source, remove } => {
                let id = text(&song, "video_id").to_string();
                let catalogue = !ids::is_local(&id) && !ids::is_radio(&id);
                let playing = self.pb.now.as_ref().is_some_and(|n| text(n, "videoId") == id);
                if !playing {
                    add("arrow-up", "Play next", queue(vec![song.clone()], &source, None, true));
                    add("queue", "Add to queue", queue(vec![song.clone()], &source, None, false));
                }
                if playing && self.film.there() {
                    use ui::film::F;
                    let on = self.film.showing();
                    let (glyph, name) =
                        if on { ("cd", "Show the cover") } else { ("film", "Show the video") };
                    add(glyph, name, Message::Film(F::Show(!on)));
                    if on {
                        add("arrow-left", "Video 0.5 s earlier", Message::Film(F::Nudge(-0.5)));
                        add("arrow-right", "Video 0.5 s later", Message::Film(F::Nudge(0.5)));
                    }
                }
                if catalogue {
                    add(
                        "radio",
                        "Start radio",
                        Message::StartRadio("song", id.clone(), text(&song, "title").into()),
                    );
                    let known =
                        if playing { self.pb.rating.as_str() } else { text(&song, "rating") };
                    let liked = self.ratings.get(&id).map_or(known, String::as_str) == "like";
                    let name =
                        if liked { "Remove from Liked Songs" } else { "Save to Liked Songs" };
                    add("heart", name, Message::Rate(id.clone(), !liked));
                }
                let artist = text(&song, "artist_id");
                if !artist.is_empty() {
                    add(
                        "artists",
                        "Go to artist",
                        Message::Nav(Page::Artist, json!({ "id": artist })),
                    );
                }
                let album = text(&song, "album_id");
                if catalogue && !album.is_empty() {
                    let p = json!({ "id": album, "title": text(&song, "album") });
                    add("cd", "Go to album", Message::Nav(Page::Album, p));
                }
                if playing && !self.card_lines().is_empty() {
                    add("card", "Make a lyric card", Message::Card(C::Open));
                }
                if catalogue {
                    add(
                        "add",
                        "Add to playlist",
                        Message::OpenDialog(Dialog::AddTo { songs: vec![song.clone()] }),
                    );
                }
                if ids::provider_of(&id) == "youtube" {
                    add(
                        "link",
                        "Share",
                        Message::CopyLink(format!("https://music.youtube.com/watch?v={id}")),
                    );
                }
                if let Some(i) = remove.filter(|_| !text(&song, "set_video_id").is_empty()) {
                    out.push(MenuItem {
                        icon: "close",
                        label: "Remove from playlist".into(),
                        danger: true,
                        on: false,
                        msg: Message::RemoveRow(i),
                    });
                }
            }
            MenuFor::App => {
                let on = |k: &str| self.setting(k) == "true";
                if ui::faces::tight(self) {
                    add("minimize", "Mini player", Message::Mini(ui::mini::M::Toggle));
                    add("account", "Account", Message::AccountMenu);
                }
                add("download", "Saved songs", Message::Nav(Page::Downloads, json!({})));
                add("sound", "Sound", Message::Sound(Snd::Open));
                add("moon", "Sleep timer", Message::SleepMenu);
                add("group", "Listen together", Message::Together(T::Open));
                add("dashboard", "Audio lab", Message::ToggleLab);
                let rpc = json!({ "key": "discord_rpc", "value": if on("discord_rpc") { "false" } else { "true" } });
                add(
                    "discord",
                    if on("discord_rpc") { "Hide from Discord" } else { "Show on Discord" },
                    Message::Call("set_setting", rpc),
                );
                if self.pb.now.is_some() {
                    add("expand", "Focus", Message::Focus(true));
                    add("theatre", "Theatre mode", Message::Theatre(true));
                }
                for (id, glyph, name) in [
                    ("youtube", "youtube-music", "YouTube Music"),
                    ("spotify", "spotify", "Spotify"),
                    ("soundcloud", "soundcloud", "SoundCloud"),
                    ("tidal", "tidal", "Tidal"),
                ] {
                    out.push(MenuItem {
                        icon: glyph,
                        label: name.into(),
                        danger: false,
                        on: self.pb.provider == id,
                        msg: Message::SetProvider(id),
                    });
                }
                let mut add = |icon, label: &str, msg| {
                    out.push(MenuItem { icon, label: label.into(), danger: false, on: false, msg })
                };
                add("settings", "Settings", Message::Nav(Page::Settings, json!({})));
            }
            MenuFor::Sort => {
                let now = self.route().media.sort.clone();
                for (key, name) in SORTS {
                    out.push(MenuItem {
                        icon: "sort",
                        label: name.into(),
                        danger: false,
                        on: now == key,
                        msg: Message::SortBy(key),
                    });
                }
            }
            MenuFor::Page => {
                let Some(d) = self.open_data() else { return out };
                let id = text(&self.route().params, "id").to_string();
                let title = text(d, "title").to_string();
                let youtube = ids::provider_of(&id) == "youtube" && !id.starts_with("DUSKYTUNES_");
                let items = list(d, "items");
                if !items.is_empty() {
                    add("arrow-up", "Play next", queue(items.clone(), &title, token(d), true));
                    add("queue", "Add to queue", queue(items.clone(), &title, token(d), false));
                }
                let label = match self.page() {
                    Page::Playlist => "playlist",
                    Page::Album => "album",
                    _ => "",
                };
                if !label.is_empty()
                    && !items.is_empty()
                    && !ids::is_local(&id)
                    && !id.starts_with(ids::LOCAL_PLAYLIST)
                {
                    let word = if self.collecting.is_some() { "Adding" } else { "Download" };
                    let dots = if self.collecting.is_some() { "\u{2026}" } else { "" };
                    add("download", &format!("{word} {label}{dots}"), Message::DownloadOpen(label));
                }
                if matches!(self.page(), Page::Playlist | Page::Album | Page::Artist) {
                    let kind = if self.page() == Page::Artist { "artist" } else { label };
                    let mut card = shortcuts::as_card(&id, d);
                    card["kind"] = json!(kind);
                    if kind == "artist" {
                        card["title"] = json!(text(d, "name"));
                    }
                    let name = if self.is_pick(&id) {
                        "Remove from shortcuts"
                    } else {
                        "Add to shortcuts"
                    };
                    add("pin", name, Message::Pins(P::Toggle(card)));
                }
                match self.page() {
                    Page::Playlist => {
                        if !id.starts_with("DUSKYTUNES_") {
                            add(
                                "radio",
                                "Start radio",
                                Message::StartRadio("playlist", id.clone(), title),
                            );
                        }
                        if youtube {
                            let raw = id.strip_prefix("VL").unwrap_or(&id);
                            let url = format!("https://music.youtube.com/playlist?list={raw}");
                            add("link", "Share", Message::CopyLink(url));
                        }
                        if self.owns_playlist() {
                            add("edit", "Edit details", Message::EditOpen);
                            if !id.starts_with(ids::LOCAL_PLAYLIST) {
                                add("music", "Change cover", Message::PickCover);
                            }
                            out.push(MenuItem {
                                icon: "close",
                                label: "Delete playlist".into(),
                                danger: true,
                                on: false,
                                msg: Message::OpenDialog(Dialog::DeletePlaylist { id }),
                            });
                        }
                    }
                    Page::Album => {
                        let pid = text(d, "playlistId").to_string();
                        if !pid.is_empty() {
                            add(
                                "radio",
                                "Start radio",
                                Message::StartRadio("playlist", pid, title),
                            );
                        }
                        let artist = text(d, "artistId");
                        if !artist.is_empty() {
                            add(
                                "artists",
                                "Go to artist",
                                Message::Nav(Page::Artist, json!({ "id": artist })),
                            );
                        }
                        if !ids::is_local(&id) {
                            add(
                                "add",
                                "Save to playlist",
                                Message::OpenDialog(Dialog::AddTo { songs: items }),
                            );
                        }
                        if youtube {
                            add(
                                "link",
                                "Share",
                                Message::CopyLink(format!("https://music.youtube.com/browse/{id}")),
                            );
                        }
                    }
                    Page::Artist => {
                        let name = text(d, "name").to_string();
                        add(
                            "radio",
                            "Start radio",
                            Message::StartRadio("artist", id.clone(), name),
                        );
                        if youtube {
                            add(
                                "link",
                                "Share",
                                Message::CopyLink(format!(
                                    "https://music.youtube.com/channel/{id}"
                                )),
                            );
                        }
                    }
                    _ => {}
                }
            }
        }
        out
    }

    fn arrange_home(&mut self, first: bool) {
        let h = &mut self.home;
        if first {
            (h.again, h.forgotten) = (None, None);
            self.pick_for_you();
        }
        let h = &mut self.home;
        let songs = |s: &Value| list(s, "items").iter().any(|i| text(i, "kind") == "song");
        h.sections.retain(|s| {
            let t = text(s, "title").to_lowercase();
            let slot = if t.contains("forgotten") && songs(s) {
                &mut h.forgotten
            } else if t.contains("listen again") && songs(s) {
                &mut h.again
            } else {
                return true;
            };
            let free = slot.is_none();
            if free {
                *slot = Some(s.clone());
            }
            !free
        });
    }
    fn pick_for_you(&mut self) {
        let h = &mut self.home;
        let all: Vec<Value> =
            h.again.iter().chain(&h.forgotten).chain(&h.sections).cloned().collect();
        (h.picked, h.why) =
            recommend::build(&all, &self.personal, &self.pb.provider, crate::clock::now_ms());
    }
    fn find_familiar(&mut self) {
        let ids = personal::top_artists(&self.personal, 6);
        if ids.len() < 3 || !self.home.familiar_ids.is_empty() {
            return;
        }
        self.home.familiar_ids = ids.clone();
        for id in ids {
            self.request("get_artist", json!({ "id": id }), Pending::Familiar(id));
        }
    }
    /// 110 % is the size everything was designed at. The mini player has its own size.
    pub fn scale(&self, id: window::Id) -> f32 {
        let n: f32 = self.setting("ui_scale").parse().unwrap_or(110.0);
        if self.is_mini(id) {
            1.0
        } else {
            (n / 110.0).clamp(0.6, 2.0)
        }
    }
    fn load_meta(&mut self) {
        let (id, uid) = (text(&self.route().params, "id").to_string(), self.route().uid);
        self.request("get_playlist", json!({ "id": id }), Pending::Meta(uid));
    }
    /// YouTube lists a new playlist a few seconds late. Show it now and keep asking.
    fn library_soon(&mut self) -> Task<Message> {
        self.edits.seq += 1;
        self.edits.tries = 0;
        self.request("get_library", json!({}), Pending::Library);
        self.library_later()
    }
    fn library_later(&self) -> Task<Message> {
        let n = self.edits.seq;
        if self.edits.created.is_empty() && self.edits.deleted.is_empty() {
            return Task::none();
        }
        Task::perform(async { tokio::time::sleep(Duration::from_secs(3)).await }, move |_| {
            Message::LibraryAgain(n)
        })
    }
    fn ask_soloist(&mut self) {
        if self.soloist.on && !self.soloist.loading {
            self.soloist.loading = true;
            self.send("soloist_now", json!({}), Pending::SoloNow);
            self.send("soloist_queue", json!({ "limit": 20 }), Pending::SoloQueue);
        }
    }
    /// Pause the player we are leaving, so two never play at once.
    fn sync_soloist(&mut self) {
        let on = self.pb.provider == "spotify" && self.prefs.soloist_bridge();
        if on == self.soloist.on || self.link.is_none() {
            return;
        }
        let sounding = self.pb.now.is_some() && !self.pb.paused;
        self.soloist = Soloist { on, ..Soloist::default() };
        if on {
            if sounding {
                self.send("toggle_pause", json!({}), Pending::Quiet);
            }
            self.pb.now = None;
            self.pb.set_queue(&json!({}));
            self.ask_soloist();
        } else {
            if sounding {
                self.send(
                    "soloist_control",
                    json!({ "action": "pause", "args": {} }),
                    Pending::Quiet,
                );
            }
            self.send("get_playback", json!({}), Pending::OwnPlayback);
            self.send("get_queue", json!({}), Pending::OwnQueue);
        }
    }

    fn start_adding(&mut self, id: String, title: String, songs: Vec<Value>) {
        if !songs.is_empty() {
            self.adding =
                Some(Adding { id, title, total: songs.len(), left: songs.into(), added: 0 });
            self.add_next();
        }
    }
    fn add_next(&mut self) {
        let Some(a) = &mut self.adding else { return };
        let Some(song) = a.left.pop_front() else { return };
        let id = a.id.clone();
        if id.starts_with(ids::LOCAL_PLAYLIST) {
            self.request(
                "add_to_local_playlist",
                json!({ "playlistId": id, "item": song }),
                Pending::Added,
            );
        } else {
            let p = json!({ "playlistId": id, "videoId": text(&song, "video_id") });
            self.request("add_to_playlist", p, Pending::Added);
        }
    }

    fn play_card(&mut self, item: Value) {
        let id = text(&item, "id").to_string();
        match text(&item, "kind") {
            "album" => self.request("get_album", json!({ "id": id }), Pending::PlayMedia(item)),
            "playlist" => {
                self.request("get_playlist", json!({ "id": id }), Pending::PlayMedia(item))
            }
            "artist" => {
                self.navigate(Page::Artist, json!({ "id": id, "title": text(&item, "title") }))
            }
            "song" => self.request("play", json!({ "item": ids::as_song(&item) }), Pending::Report),
            _ => self.request("play", json!({ "item": item }), Pending::Report),
        }
    }

    fn load_home(&mut self, selected: String) {
        self.home.sections.clear();
        self.ask_home(selected);
    }
    /// What is on the page stays until the answer is there.
    fn ask_home(&mut self, selected: String) {
        let h = &mut self.home;
        h.request += 1;
        h.continuation = None;
        h.loading = true;
        h.loading_more = false;
        h.more_error = false;
        h.error.clear();
        h.selected = selected.clone();
        let (req, params) =
            (h.request, if selected.is_empty() { Value::Null } else { json!(selected) });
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

    fn keep_searches(&mut self) {
        self.prefs.set("searches", json!(self.search.history));
        self.prefs.save();
    }

    fn run_search(&mut self) {
        let q = self.search.query.split_whitespace().collect::<Vec<_>>().join(" ");
        if q.is_empty() {
            return;
        }
        let s = &mut self.search;
        s.history.retain(|h| !h.eq_ignore_ascii_case(&q));
        s.history.insert(0, q.clone());
        s.history.truncate(SEARCHES);
        s.searched = q.clone();
        s.expanded = "";
        s.searching = true;
        s.error.clear();
        s.songs.clear();
        self.keep_searches();
        self.request("search_all", json!({ "query": q }), Pending::SearchAll(q.clone()));
        self.request("search_page", json!({ "query": q }), Pending::SearchSongs(q));
    }

    fn daemon_event(&mut self, ev: daemon::Event) -> Task<Message> {
        let mut later = Task::none();
        match ev {
            daemon::Event::Connected(link) => {
                self.link = Some(link);
                self.personal_saves = 0;
                self.pending.clear();
                self.collecting = None;
                self.radio.tuning.clear();
                later = self.lost_covers();
                self.waves.retain(|_, w| !w.is_empty());
                self.request("hello", json!({}), Pending::Hello);
                self.request("subscribe", json!({ "events": ["*"] }), Pending::Snapshot);
                self.library_tries = 0;
                self.load_library();
                self.request("get_personal", json!({}), Pending::Personal);
                if std::env::var_os(crate::REOPENED).is_some() {
                    std::env::remove_var(crate::REOPENED);
                    let what = "The window lost its connection to the display and was opened again";
                    let p = json!({ "message": what, "target": "window" });
                    self.request("log_client_error", p, Pending::Quiet);
                }
            }
            daemon::Event::Disconnected => {
                self.link = None;
                self.pending.clear();
            }
            daemon::Event::Push(name, mut data) => {
                match name.as_str() {
                    "show" => {
                        return self.present();
                    }
                    "position" | "playback-state" => {
                        let playing = self.lyrics.heard.is_some() && self.playing();
                        let own = playing.then(|| self.pb.position + self.since_heard());
                        // Pausing and resuming say nothing about the position, so keep our own.
                        if name == "playback-state" {
                            self.pb.position += self.since_heard();
                        }
                        self.lyrics.heard = Some(std::time::Instant::now());
                        if name == "position" {
                            let at = data.get("position").and_then(Value::as_f64).unwrap_or(0.0);
                            // After a jump the same place is told until there is sound again.
                            if !(0.001..3.0).contains(&(at - self.lyrics.told)) {
                                self.lyrics.heard = None;
                            }
                            self.lyrics.told = at;
                            if own.is_some() {
                                data = json!({ "position": steady(own.unwrap_or(at), at) });
                            }
                            self.strand.hear(at, self.pb.duration, ui::viz::loudness());
                        }
                    }
                    "lyrics-changed" => self.request_lyrics(),
                    "online" => return self.net_changed(data == json!(false)),
                    "saved-changed" => {
                        self.pb.set_saved(&data);
                        if self.page() == Page::Playlist
                            && text(&self.route().params, "id") == ids::SAVED
                        {
                            self.load_meta();
                        }
                    }
                    "downloads-changed" => {
                        self.downloads.apply(&data);
                        if let Some((what, good)) = self.downloads.finished() {
                            let kind = if good { ToastKind::Success } else { ToastKind::Error };
                            return self.say(what, kind);
                        }
                    }
                    "library-changed" => {
                        self.request("get_library", json!({}), Pending::Library);
                        if self.page() == Page::Playlist
                            && !text(&data, "id").is_empty()
                            && text(&self.route().params, "id") == text(&data, "id")
                        {
                            self.load_meta();
                        }
                    }
                    "soloist-event" if self.soloist.on => {
                        if soloist::event(&mut self.pb, &data) {
                            self.ask_soloist();
                        }
                        return Task::none();
                    }
                    n if self.soloist.on && soloist::OURS.contains(&n) => return Task::none(),
                    // Our own saves come back as events too. Only react to changes made elsewhere.
                    "personal-changed" if self.personal_saves == 0 => {
                        self.request("get_personal", json!({}), Pending::Personal)
                    }
                    "account-selection-required" => self.ask_channel(),
                    "part-skipped" => {
                        return self.say("Skipped a part without music", ToastKind::Info);
                    }
                    "now-playing" => {
                        self.note_play(&data);
                        self.stream = Value::Null;
                        if self.stream_shown() {
                            let wait =
                                async { tokio::time::sleep(Duration::from_millis(1800)).await };
                            later =
                                Task::perform(wait, |_| Message::Sound(ui::sound::Snd::Playing));
                        }
                    }
                    _ => {}
                }
                let before = self.pb.provider.clone();
                let on = |v: &Value| v.get("signedIn").and_then(Value::as_bool).unwrap_or(false);
                let were = (on(&self.pb.auth), on(&self.pb.spotify));
                let account = self.account_now();
                let effect = self.pb.apply_event(&name, &data);
                if matches!(name.as_str(), "position" | "playback-state" | "now-playing") {
                    later = Task::batch([later, self.film_follow()]);
                }
                if self.account_now() != account {
                    self.account_changed(self.pb.provider == before);
                }
                for (was, is, spotify) in
                    [(were.0, on(&self.pb.auth), false), (were.1, on(&self.pb.spotify), true)]
                {
                    if was && !is {
                        self.with_personal(|p, _| personal::forget(p, spotify));
                    }
                }
                if self.pb.provider != before {
                    self.home.chips.clear();
                    self.load_home(String::new());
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
                    // Not every error needs a message on screen, but all of them are logged.
                    if let Err(e) = &res {
                        eprintln!("the daemon refused {p:?}: {e}");
                    }
                    return self.reply(p, res);
                }
            }
        }
        later
    }

    /// Pages that are open already stay. Only what could not be shown is asked for again.
    fn net_changed(&mut self, offline: bool) -> Task<Message> {
        if self.pb.offline == offline {
            return Task::none();
        }
        self.pb.offline = offline;
        let h = &self.home;
        if h.loading || !h.error.is_empty() || h.sections.is_empty() || (h.offline && !offline) {
            self.load_home(self.home.selected.clone());
        }
        let m = &self.route().media;
        if m.loading || !m.error.is_empty() {
            self.load_page();
        }
        let s = &self.search;
        let again = s.searching || !s.error.is_empty() || (s.offline && !offline);
        if again && !s.searched.is_empty() {
            self.search.query = s.searched.clone();
            self.run_search();
        }
        if offline {
            return Task::none();
        }
        let covers = self.lost_covers();
        self.load_library();
        if self.lyrics.data.is_none() {
            self.lyrics.id.clear();
        }
        Task::batch([covers, self.say("Back online", ToastKind::Success)])
    }
    fn lost_covers(&mut self) -> Task<Message> {
        let load = |u| Task::perform(art::load(u), |(u, r)| Message::ArtLoaded(u, r));
        Task::batch(self.art.retry_failed().into_iter().map(load))
    }

    /// Why this cannot be played now.
    fn too_far(&self, method: &str, p: &Value) -> Option<&'static str> {
        let song = match method {
            _ if !self.pb.offline => return None,
            "play" => p.get("item"),
            "play_index" => p["index"].as_u64().and_then(|i| self.pb.queue_items.get(i as usize)),
            "play_playlist" => match p["start"].as_u64() {
                Some(i) => p["items"].get(i as usize),
                None => {
                    let some = p["items"].as_array().is_some_and(|all| !all.is_empty());
                    return (!some).then_some("You are offline, and none of these songs are saved");
                }
            },
            _ => None,
        };
        let far = song.is_some_and(|s| !self.pb.within_reach(s));
        far.then_some("You are offline, and this song is not saved")
    }

    fn account_now(&self) -> (String, [Value; 4]) {
        let pb = &self.pb;
        let who = |v: &Value| {
            let get = |k: &str| v.get(k).cloned().unwrap_or(Value::Null);
            json!([get("signedIn"), get("name"), get("handle"), get("channelId"), get("id")])
        };
        (pb.provider.clone(), [&pb.auth, &pb.spotify, &pb.soundcloud, &pb.tidal].map(who))
    }
    fn account_changed(&mut self, home: bool) {
        self.library_tries = 0;
        self.load_library();
        if home {
            self.load_home(String::new());
        }
        if matches!(self.page(), Page::Library | Page::Playlist) {
            self.load_page();
        }
    }
    fn load_library(&mut self) {
        self.request("get_library", json!({}), Pending::Library);
    }

    fn reply(&mut self, p: Pending, res: Result<Value, String>) -> Task<Message> {
        match (p, res) {
            (Pending::Quick(q), res) => self.quick_reply(q, res),
            (Pending::Words(q), res) => self.quick_words(q, res),
            (Pending::Wave(id), res) => {
                let v = res.unwrap_or_default();
                let list = v.get("samples").unwrap_or(&v).as_array().cloned().unwrap_or_default();
                self.waves
                    .insert(id, list.iter().filter_map(Value::as_f64).map(|x| x as f32).collect());
            }
            (Pending::Set(got), res) => return self.settings_reply(got, res),
            (Pending::Hello, res) => {
                self.daemon_version =
                    res.ok().map(|v| text(&v, "daemon").to_string()).unwrap_or_default();
            }
            (Pending::Stream, res) => self.stream = res.unwrap_or_default(),
            (Pending::FilmThere(id), res) => return self.film_there(id, res),
            (Pending::Film(id), res) => return self.film_reply(id, res),
            (Pending::FilmTimes(id), res) => return self.film_times(id, res),
            (Pending::Quiet, _) | (Pending::Report, Ok(_)) => {}
            (Pending::Report | Pending::Played(_), Err(e)) => return self.say(e, ToastKind::Error),
            (Pending::Snapshot, Ok(v)) => {
                self.pb.load_snapshot(&v, self.soloist.on);
                if let Some(d) = v.get("downloads") {
                    self.downloads.apply(d);
                }
                self.load_home(self.home.selected.clone());
                if self.pb.auth.get("selectionRequired") == Some(&json!(true)) {
                    self.ask_channel();
                }
            }
            (Pending::Snapshot, Err(e)) => return self.say(e, ToastKind::Error),
            (Pending::Home(req), res) if req == self.home.request => {
                self.home.loading = false;
                self.home.offline = self.pb.offline;
                match res {
                    Ok(v) => {
                        let chips = list(&v, "chips");
                        if !chips.is_empty() {
                            self.home.chips = chips
                                .into_iter()
                                .filter(|c| text(c, "title") != "Podcasts")
                                .collect();
                        }
                        self.home.sections = list(&v, "sections");
                        self.home.continuation = token(&v);
                        self.arrange_home(true);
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
                        self.arrange_home(false);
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
                    self.search.offline = self.pb.offline;
                    match res {
                        Ok(v) => self.search.res = Some(v),
                        Err(e) => {
                            self.search.res = None;
                            self.search.error = e;
                        }
                    }
                }
            }
            (Pending::SearchSongs(q), Ok(v)) if q == self.search.searched => {
                self.search.songs = tracks(&v)
            }
            (Pending::SearchSongs(_), _) => {}
            (Pending::Expanded(key), res) => {
                if key == self.search.expanded {
                    self.search.expanded_loading = false;
                    if let Ok(v) = res {
                        self.search.continuation = token(&v);
                        self.search.items = if key == "songs" {
                            tracks(&v)
                        } else {
                            v.as_array().cloned().unwrap_or_default()
                        };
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
            // The network may not be up yet, or the sign-in may still be loading.
            (Pending::Library, Err(_)) if self.library_tries < 6 => {
                self.library_tries += 1;
                let wait = Duration::from_secs(1 << self.library_tries.min(5));
                return Task::perform(async move { tokio::time::sleep(wait).await }, |()| {
                    Message::LibraryRetry
                });
            }
            (Pending::Library, Ok(v)) => {
                self.library_tries = 0;
                let all = v.as_array().map(Vec::as_slice).unwrap_or_default();
                self.playlists = self
                    .edits
                    .over(all.iter().filter(|i| text(i, "kind") == "playlist").cloned().collect());
            }
            (Pending::Personal, Ok(v)) => {
                self.personal = personal::hydrate(v.get("personal").unwrap_or(&Value::Null));
                self.pick_for_you();
                self.find_familiar();
            }
            (Pending::Room(None), res) => {
                self.together.busy = false;
                if let Err(e) = res {
                    return self.say(e, ToastKind::Error);
                }
            }
            (Pending::Room(Some((method, params))), res) => match res {
                Ok(_) => self.request(method, params, Pending::Room(None)),
                Err(e) => {
                    self.together.busy = false;
                    return self.say(e, ToastKind::Error);
                }
            },
            (Pending::PinSearch(n), res) => {
                self.pins_found(n, res.map(|v| shortcuts::pinnable(&v)))
            }
            (Pending::PinLink(n, id), res) => {
                self.pins_found(n, res.map(|v| vec![shortcuts::as_card(&id, &v)]))
            }
            (Pending::Familiar(id), res) => {
                if let Ok(mut a) = res {
                    a["channelId"] = json!(id);
                    let ids = &self.home.familiar_ids;
                    if ids.contains(&id) {
                        self.home.familiar.push(a);
                        self.home
                            .familiar
                            .sort_by_key(|a| ids.iter().position(|i| i == text(a, "channelId")));
                    }
                }
            }
            (Pending::Edited(uid), Ok(_)) => {
                if uid == self.route().uid {
                    self.load_meta();
                }
                self.request("get_library", json!({}), Pending::Library);
                return self.say("Playlist saved", ToastKind::Success);
            }
            (Pending::Cover(uid), Ok(v)) => {
                if !v.is_null() && v != json!(false) && uid == self.route().uid {
                    self.load_meta();
                }
            }
            (Pending::Edited(_) | Pending::Cover(_), Err(e)) => {
                return self.say(e, ToastKind::Error)
            }
            (Pending::Meta(uid), res) => {
                let open = self
                    .stack
                    .iter_mut()
                    .find(|r| r.uid == uid)
                    .and_then(|r| r.media.data.as_mut());
                if let (Some(d), Ok(v)) = (open, res) {
                    for k in ["title", "subtitle", "description", "privacy", "thumbnail", "cover"] {
                        d[k] = v.get(k).cloned().unwrap_or(Value::Null);
                    }
                }
            }
            (Pending::Deleted(id), Ok(_)) => {
                self.edits.created.retain(|c| text(c, "id") != id);
                self.playlists.retain(|p| text(p, "id") != id);
                self.edits.deleted.insert(id);
                return Task::batch([
                    self.library_soon(),
                    self.say("Playlist deleted", ToastKind::Success),
                ]);
            }
            (Pending::Deleted(_), Err(e)) => return self.say(e, ToastKind::Error),
            (Pending::SoloNow, res) => {
                self.soloist.loading = false;
                if !self.soloist.on {
                    return Task::none();
                }
                match res {
                    Ok(v) => {
                        self.soloist.error.clear();
                        soloist::track(&mut self.pb, v.get("now").unwrap_or(&Value::Null));
                        if let Some(o) = v.pointer("/source/options") {
                            soloist::options(&mut self.pb, o);
                        }
                    }
                    Err(e) if e != self.soloist.error => {
                        self.soloist.error = e.clone();
                        return self.say(e, ToastKind::Error);
                    }
                    Err(_) => {}
                }
            }
            (Pending::SoloQueue, res) => {
                if let (true, Ok(v)) = (self.soloist.on, res) {
                    soloist::queue(&mut self.pb, &v);
                }
            }
            (Pending::OwnPlayback, res) => {
                if let (false, Ok(v)) = (self.soloist.on, res) {
                    self.pb.now = None;
                    self.pb.load_snapshot(&json!({ "playback": v }), false);
                }
            }
            (Pending::OwnQueue, res) => {
                if let (false, Ok(v)) = (self.soloist.on, res) {
                    self.pb.set_queue(&v);
                }
            }
            (Pending::PersonalSaved, _) => {
                self.personal_saves = self.personal_saves.saturating_sub(1)
            }
            (Pending::Played(item), Ok(_)) => self.played(item),
            (Pending::Library | Pending::Personal, Err(_)) => {}
            (Pending::Say(done), Ok(_)) => return self.say(done, ToastKind::Success),
            // The queue answers false when there was nothing to take away.
            (Pending::Took(..), Ok(Value::Bool(false))) => {}
            (Pending::Took(what, words), Ok(_)) => {
                self.can_undo(what);
                if !words.is_empty() {
                    self.toast = Some((words, ToastKind::Info));
                    self.toast_id += 1;
                    self.toast_undo = true;
                    return self.toast_leaves();
                }
            }
            (Pending::Took(what, _), Err(e)) => {
                if matches!(what, Undo::Row { .. }) {
                    self.load_page();
                }
                return self.say(e, ToastKind::Error);
            }
            // That queue is gone, so go on with what was done before it.
            (Pending::Undone(Undo::Queue), Ok(Value::Bool(false))) => return self.undo_last(),
            (Pending::Undone(what), Ok(_)) => {
                let words = match &what {
                    Undo::Row { playlist, song, .. } => {
                        if text(&self.route().params, "id") == playlist {
                            self.load_page();
                        }
                        let end = if ids::on_device(playlist) { "" } else { ", at the end" };
                        format!("{} is back in the playlist{end}", quoted(song))
                    }
                    _ => "The queue is back as it was".into(),
                };
                return self.say(words, ToastKind::Success);
            }
            (Pending::Recap(period), res) => self.recap_came(period, res),
            (Pending::Undone(what), Err(e)) => {
                self.can_undo(what);
                return self.say(e, ToastKind::Error);
            }
            (Pending::Say(_), Err(e)) => {
                // Reload, because the page may show a change that failed.
                self.load_page();
                return self.say(e, ToastKind::Error);
            }
            (Pending::Media(uid), res) => {
                let Some(r) = self.stack.iter_mut().find(|r| r.uid == uid) else {
                    return Task::none();
                };
                r.media.loading = false;
                match res {
                    Ok(v) => {
                        let sort =
                            v.get("sortMenu").map(|m| text(m, "selected")).unwrap_or_default();
                        if !sort.is_empty() {
                            r.media.sort = sort.into();
                        } else if r.media.sort.is_empty() {
                            r.media.sort = "default".into();
                        }
                        let device = r.page == Page::Library && text(&r.params, "tab") == "local";
                        r.media.data = Some(if device { ui::library::as_collection(v) } else { v });
                    }
                    Err(e) => r.media.error = e,
                }
            }
            (Pending::Lyrics(id), res) => {
                if id == self.lyrics.id {
                    self.lyrics.loading = false;
                    self.lyrics.set(res.ok().filter(|v| !v.is_null()), self.pb.duration);
                }
            }
            (Pending::Stations(req, more), res) => {
                let r = &mut self.radio;
                if req != r.request {
                    return Task::none();
                }
                r.loading = false;
                r.loading_more = false;
                match res {
                    Ok(v) => {
                        let rows = v.as_array().cloned().unwrap_or_default();
                        r.has_more = rows.len() == radio::PAGE;
                        if !more {
                            r.stations.clear();
                        }
                        let seen: HashSet<String> =
                            r.stations.iter().map(|s| text(s, "stationUuid").into()).collect();
                        r.stations.extend(
                            rows.into_iter().filter(|s| !seen.contains(text(s, "stationUuid"))),
                        );
                    }
                    Err(e) if more => return self.say(e, ToastKind::Error),
                    Err(e) => {
                        r.stations.clear();
                        r.error = e;
                    }
                }
            }
            (Pending::Tuned(name), res) => {
                self.radio.tuning.clear();
                return match res {
                    Ok(_) => self.say(format!("Playing {name}"), ToastKind::Success),
                    Err(e) => self.say(e, ToastKind::Error),
                };
            }
            (Pending::Downloads, Ok(v)) => self.downloads.apply(&v),
            (Pending::Downloads, Err(e)) => self.downloads.error = e,
            (Pending::DownloadSettings, res) => {
                self.downloads.settings = res.unwrap_or(Value::Null)
            }
            (Pending::Download, Ok(job)) => {
                let done = text(&job, "status") == "completed";
                return self.say(
                    if done { "Already downloaded" } else { "Added to downloads" },
                    ToastKind::Success,
                );
            }
            (Pending::Download, Err(e)) => return self.say(e, ToastKind::Error),
            (Pending::Collected, Ok(v)) => return self.collect(&v),
            (Pending::Batch, Ok(v)) => {
                self.collecting = None;
                let (msg, some) = downloads::batch_summary(&v);
                return self.say(msg, if some { ToastKind::Success } else { ToastKind::Info });
            }
            (Pending::Collected | Pending::Batch, Err(e)) => {
                self.collecting = None;
                return self.say(e, ToastKind::Error);
            }
            (Pending::MediaMore(uid), res) => {
                let Some(r) = self.stack.iter_mut().find(|r| r.uid == uid) else {
                    return Task::none();
                };
                r.media.loading_more = false;
                match (res, &mut r.media.data) {
                    (Ok(v), Some(d)) => {
                        let more = list(&v, "items");
                        d["continuation"] =
                            if more.is_empty() { Value::Null } else { json!(token(&v)) };
                        if let Some(items) = d.get_mut("items").and_then(Value::as_array_mut) {
                            items.extend(more);
                        }
                    }
                    _ => r.media.more_error = true,
                }
            }
            (Pending::Created(title, songs), Ok(id)) => {
                let id = id.as_str().unwrap_or_default().to_string();
                let card = json!({ "kind": "playlist", "id": ids::playlist_browse_id(&id), "title": title });
                self.edits.deleted.remove(text(&card, "id"));
                self.edits.created.insert(0, card);
                let later = self.library_soon();
                if songs.is_empty() {
                    return Task::batch([
                        later,
                        self.say(format!("Created {title}"), ToastKind::Success),
                    ]);
                }
                self.start_adding(id, title, songs);
                return later;
            }
            (Pending::Created(..), Err(e)) => return self.say(e, ToastKind::Error),
            (Pending::Added, Err(e)) => {
                self.adding = None;
                return self.say(e, ToastKind::Error);
            }
            (Pending::Added, Ok(v)) => {
                let Some(a) = &mut self.adding else { return Task::none() };
                a.added += v.as_bool().unwrap_or(true) as usize;
                if !a.left.is_empty() {
                    self.add_next();
                    return Task::none();
                }
                let (added, dupes, title) = (a.added, a.total - a.added, a.title.clone());
                self.adding = None;
                let (msg, kind) = match (added, dupes) {
                    (0, 1) => (format!("Already in {title}"), ToastKind::Info),
                    (0, n) => (format!("All {n} are already in {title}"), ToastKind::Info),
                    (1, 0) => (format!("Added to {title}"), ToastKind::Success),
                    (n, 0) => (format!("Added {n} songs to {title}"), ToastKind::Success),
                    (n, d) => {
                        (format!("Added {n} to {title} ({d} already there)"), ToastKind::Success)
                    }
                };
                return self.say(msg, kind);
            }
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
                self.request("play_playlist", p, Pending::Played(item));
            }
            (Pending::PlayMedia(_), Err(_)) => {
                return self.say("Could not play \u{2014} try opening it", ToastKind::Error)
            }
        }
        Task::none()
    }

    fn key(&mut self, ev: keyboard::Event) -> Task<Message> {
        let keyboard::Event::KeyPressed { key, repeat, .. } = &ev else {
            return Task::none();
        };
        if self.welcome.is_some() {
            return match key.as_ref() {
                _ if self.dialog.is_none() => self.welcome_key(&ev),
                Key::Named(Named::Escape) => self.apply(Message::CloseOverlay),
                _ => Task::none(),
            };
        }
        let there = self.page() == Page::Settings && self.dialog.is_none() && !self.quick_open();
        if !there {
            self.settings.hearing = None;
        }
        if let Some(task) = self.choose_key(&ev) {
            return task;
        }
        match key.as_ref() {
            Key::Named(Named::ArrowDown) if self.quick_open() => self.quick(Q::Step(1)),
            Key::Named(Named::ArrowUp) if self.quick_open() => self.quick(Q::Step(-1)),
            Key::Named(Named::Escape) if self.quick_open() => self.quick(Q::Close),
            Key::Named(Named::Escape)
                if self.menu.is_some() || self.dialog.is_some() || self.account.is_some() =>
            {
                self.apply(Message::CloseOverlay)
            }
            Key::Named(Named::Escape) if self.together.open => self.together(T::Close),
            Key::Named(Named::Escape) if self.sound.is_some() => {
                self.apply(Message::Sound(Snd::Close))
            }
            Key::Named(Named::Escape) if self.theatre => self.apply(Message::Theatre(false)),
            Key::Named(Named::Escape) if self.focus => self.apply(Message::Focus(false)),
            Key::Named(Named::Escape) if self.stage => self.apply(Message::Stage(false)),
            Key::Named(Named::Escape) if !self.search.expanded.is_empty() => {
                self.search.expanded = "";
                Task::none()
            }
            Key::Named(Named::Escape) => Task::none(),
            _ => match crate::keys::find(&ev) {
                Some(act) => self.shortcut(act, *repeat),
                None => Task::none(),
            },
        }
    }

    /// Runs one command from `$DUSKYTUNES_CTL` (used for screenshots and tests).
    fn ctl(&mut self, line: &str) -> Task<Message> {
        let (cmd, arg) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
        match cmd {
            "nav" => {
                let (page, params) = arg.split_once(' ').unwrap_or((arg, "{}"));
                if let Some(p) = Page::parse(page) {
                    let params = serde_json::from_str(params).unwrap_or(json!({}));
                    return self.apply(Message::Nav(p, params));
                }
            }
            "sidebar" => self.sidebar_open = arg == "on",
            "offline" => return self.net_changed(arg == "on"),
            "panel" => self.panel_open = arg == "on",
            "np" => {
                self.panel_open = true;
                self.panel_lyrics = arg == "lyrics";
            }
            "more" => {
                if let Some(k) =
                    ["songs", "albums", "artists", "playlists"].into_iter().find(|k| *k == arg)
                {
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
            "menu" if arg == "app" => {
                self.pressed.set(Point::new(self.size.width - 90.0, 48.0));
                return self.apply(Message::OpenMenu(MenuFor::App));
            }
            "menu" => {
                self.pressed.set(Point::new(700.0, 400.0));
                return self.apply(Message::OpenMenu(MenuFor::Page));
            }
            "addto" => {
                let songs = self.pb.queue_items.first().cloned().into_iter().collect();
                return self.apply(Message::OpenDialog(Dialog::AddTo { songs }));
            }
            "stage" => return self.apply(Message::Stage(arg == "on")),
            "focus" => return self.apply(Message::Focus(arg == "on")),
            "theatre" => return self.apply(Message::Theatre(arg == "on")),
            "words" => self.theatre_words = ui::theatre::Words::parse(Some(&json!(arg))),
            "video" => return self.film(ui::film::F::Show(arg == "on")),
            "statue" => {
                self.prefs.set("statue", arg);
            }
            "colors" => self.prefs.set("albumColors", arg == "on"),
            "audiophile" => self.prefs.set("audiophileMode", arg == "on"),
            "card" => {
                return match arg.parse() {
                    Ok(i) => self.card(C::Line(i)),
                    _ => self.card(C::Open),
                }
            }
            "sound" => {
                return match arg {
                    "off" => self.apply(Message::Sound(Snd::Close)),
                    "eq" => self.apply(Message::Sound(Snd::Effects(false))),
                    "effects" => self.apply(Message::Sound(Snd::Effects(true))),
                    "full" => self.apply(Message::Sound(Snd::Full(true))),
                    "simple" => self.apply(Message::Sound(Snd::Full(false))),
                    _ => self.apply(Message::Sound(Snd::Open)),
                }
            }
            "gain" => {
                let (i, v) = arg.split_once(' ').unwrap_or(("0", "0"));
                let i = i.parse::<usize>().unwrap_or(0).min(19);
                return self.apply(Message::Sound(Snd::Gain(i, v.parse().unwrap_or(0.0))));
            }
            "palette" => return self.quick(Q::Palette),
            "recap" => {
                let r = if arg == "share" {
                    ui::recap::R::Share
                } else {
                    ui::recap::R::Period(arg.into())
                };
                return self.apply(Message::Recap(r));
            }
            "type" => {
                return match self.quick.place {
                    Some(Place::Palette) => self.quick(Q::Type(arg.into())),
                    _ if self.page() == Page::Home => self.apply(Message::HeroQuery(arg.into())),
                    _ => self.apply(Message::SearchQuery(arg.into())),
                }
            }
            "step" => return self.quick(Q::Step(arg.parse().unwrap_or(1))),
            "enter" => return self.quick(Q::Enter),
            "account" => {
                self.pressed.set(Point::new(1330.0, 22.0));
                return self.apply(Message::AccountMenu);
            }
            "lab" => {
                self.lab = match arg {
                    "scope" => Lab::Oscilloscope,
                    "vector" => Lab::Vectorscope,
                    _ => Lab::Spectrum,
                }
            }
            "art" => println!("{}", self.art.report()),
            "mini" => {
                return match arg {
                    "lyrics" => self.mini(M::Tab(mini::View::Lyrics)),
                    "queue" => self.mini(M::Tab(mini::View::Queue)),
                    "now" => self.mini(M::Tab(mini::View::Now)),
                    size if size.contains('x') => {
                        let n: Vec<f32> = size.split('x').filter_map(|n| n.parse().ok()).collect();
                        match (&self.mini, &n[..]) {
                            (Some(m), [w, h]) => window::resize(m.id, Size::new(*w, *h)),
                            _ => Task::none(),
                        }
                    }
                    _ => self.mini(M::Toggle),
                }
            }
            "viz" => {
                self.viz.shape = Shape::parse(arg);
                self.viz.hero = Some(self.viz.shape);
                self.viz.focus = true;
            }
            "tint" => self.viz.tint = Tint::parse(arg),
            "style" => return self.next_style(false),
            "keys" => return self.apply(Message::OpenDialog(Dialog::Keys)),
            "together" => {
                return self.together(if arg.is_empty() { T::Open } else { T::Host(arg == "host") })
            }
            "lt" => self.pb.lt = serde_json::from_str(arg).unwrap_or_default(),
            "pins" => return self.pins(P::Open),
            "pin" => return self.pins(P::Type(arg.into())),
            "edit" => return self.apply(Message::EditOpen),
            "menu-page" => return self.apply(Message::OpenMenu(MenuFor::Page)),
            "local" => {
                self.local_view = ["songs", "albums", "artists"]
                    .into_iter()
                    .find(|k| *k == arg)
                    .unwrap_or("songs")
            }
            "welcome" => {
                use crate::ui::welcome::W;
                return self.welcome(arg.parse().map_or(W::Open, W::To));
            }
            "news" => return self.news(None),
            "close" if self.quick_open() => return self.quick(Q::Close),
            "close" => return self.apply(Message::CloseOverlay),
            "interface" => return self.apply(Message::Interface(Face::parse(arg))),
            "colours" => {
                self.prefs.set(self.prefs.colours_key(), arg);
                self.retheme();
            }
            "tone" => {
                return self.update(Message::Set(Set::Pref("interfaceTone", json!(arg))));
            }
            "poster" => return self.apply(Message::Poster),
            "theme" => {
                return self.update(Message::Set(Set::Pref("skin", json!(arg))));
            }
            _ => {}
        }
        Task::none()
    }

    pub fn view(&self, id: window::Id) -> Element<'_, Message> {
        if let Some(m) = self.mini.as_ref().filter(|m| m.id == id) {
            return ui::mini::view(self, m);
        }
        let leaving = self.window != Some(id);
        if leaving && !self.leaving.contains(&id) {
            return iced::widget::space().into();
        }
        let from = if leaving { (0.94, 0.94) } else { (0.5, 0.5) };
        crate::widgets::pop(ui::frame::view(self))
            .from(from.0, from.1)
            .small(if leaving { 0.8 } else { 0.965 })
            .veil(self.look.p.paper, 0.0)
            .over(Duration::from_millis(280))
            .closing(leaving)
            .into()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            daemon::connection().map(Message::Daemon),
            live::theme_changes().map(|_| Message::ThemeChanged),
            live::ctl().map(Message::Ctl),
            window::close_requests().map(Message::CloseWindow),
            window::resize_events().map(|(id, s)| Message::Resized(id, s)),
            iced::event::listen_with(|ev, _, id| match ev {
                iced::Event::Window(window::Event::Rescaled(s)) => Some(Message::Rescaled(id, s)),
                _ => None,
            }),
            // A text field swallows Escape, so listen for it separately.
            iced::event::listen_with(|ev, status, _| match ev {
                iced::Event::Keyboard(ev) => {
                    let ours = matches!(&ev, keyboard::Event::KeyPressed { key, .. }
                        if *key == Key::Named(Named::Escape));
                    (ours || status == iced::event::Status::Ignored).then_some(Message::Key(ev))
                }
                _ => None,
            }),
        ];
        // The analyser only runs while a visualizer is visible and music plays.
        let covered = self.welcome.is_some()
            || self.focus
            || self.theatre
            || self.sound.is_some()
            || self.modal_open(Modal::Palette);
        let open = self.window.is_some();
        let lab_seen = self.lab_on() && !covered && open;
        let lab = lab_seen && self.lab == Lab::Spectrum;
        if lab_seen && self.lab != Lab::Spectrum && self.playing() {
            subs.push(live::scope().map(Message::Scope));
        }
        let wave = open
            && (self.theatre
                || (self.stage && !self.focus && !covered)
                || (self.focus && self.viz.focus));
        if self.wear.since.is_some() {
            subs.push(iced::time::every(ui::viz::PACE).map(|_| Message::Wearing));
        }
        if self.pb.sleep_until.is_some() && open {
            subs.push(iced::time::every(Duration::from_secs(20)).map(|_| Message::Noop));
        }
        if self.drag.is_some() {
            subs.push(iced::event::listen_with(|ev, _, _| match ev {
                iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                    Some(Message::Dragging(position))
                }
                iced::Event::Mouse(iced::mouse::Event::ButtonReleased(
                    iced::mouse::Button::Left,
                )) => Some(Message::Drop),
                _ => None,
            }));
        }
        // The bar has a pattern on every page that moves with the music, except in Lithic.
        let hero = open && !covered && (self.hero_live() || face::now() != Face::Lithic);
        let equal = open && self.sound.is_some();
        let small = self.mini.is_some() && matches!(face::now(), Face::Arcade | Face::Ink);
        if (small || lab || wave || hero || equal) && self.playing() {
            subs.push(live::spectrum().map(|()| Message::Noop));
        }
        if self.soloist.on && self.link.is_some() {
            subs.push(iced::time::every(Duration::from_secs(8)).map(|_| Message::SoloPoll));
            if self.playing() {
                subs.push(iced::time::every(Duration::from_millis(250)).map(|_| Message::SoloTick));
            }
        }
        if self.settings.update == Update::Installing {
            subs.push(
                iced::time::every(Duration::from_secs(2)).map(|_| Message::Set(Set::InstallTick)),
            );
        }
        Subscription::batch(subs)
    }
}

pub fn matching(items: &[Value], q: &str) -> Vec<usize> {
    let q = q.trim().to_lowercase();
    let hit = |t: &Value| {
        ["title", "artists", "album"].iter().any(|k| text(t, k).to_lowercase().contains(&q))
    };
    (0..items.len()).filter(|i| q.is_empty() || hit(&items[*i])).collect()
}

fn tracks(v: &Value) -> Vec<Value> {
    let items = v.get("items").unwrap_or(v).as_array().cloned().unwrap_or_default();
    items
        .into_iter()
        .filter(|s| !s.get("is_video").and_then(Value::as_bool).unwrap_or(false))
        .collect()
}

/// Where the song is, from our own clock and what the daemon says. A message can be held up on its
/// way, so it may be a little too low, but never too high. Without this the words would tremble.
fn steady(own: f64, told: f64) -> f64 {
    let late = own - told;
    if (0.0..0.08).contains(&late) {
        told + late * 0.9
    } else {
        told
    }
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
        std::iter::from_fn(|| rx.try_recv().ok())
            .map(|l| serde_json::from_str(&l).unwrap())
            .collect()
    }

    #[test]
    fn window_size_follows_the_screen() {
        assert_eq!(window_size(Size::new(1920.0, 1080.0)), DEFAULT_SIZE);
        assert_eq!(window_size(Size::new(1000.0, 700.0)), Size::new(900.0, 620.0));
        assert_eq!(window_size(Size::new(3840.0, 2160.0)), Size::new(1600.0, 1000.0));
    }

    #[test]
    fn a_window_makes_way_only_once_the_next_is_there() {
        let (mut a, _rx) = app();
        let first = a.window.unwrap();
        let _ = a.apply(Message::Opened(first));
        let _ = a.shrink();
        assert!(a.window.is_none() && a.leaving == [first]);
        let small = a.mini.as_ref().unwrap().id;
        let _ = a.present();
        let _ = a.apply(Message::MiniLeft(hypr::Left::Unknown));
        assert_eq!(a.leaving, [first, small]);
        let _ = a.apply(Message::MiniOpened(small));
        assert_eq!(a.leaving, [first, small], "it came too late and does not clear the others");
        let _ = a.apply(Message::Opened(a.window.unwrap()));
        assert!(a.leaving.is_empty() && a.up);
    }

    #[test]
    fn now_playing_yields_to_pages_and_escape_walks_back() {
        let (mut a, mut rx) = app();
        let _ = a.apply(Message::Stage(true));
        assert!(!a.stage, "nothing plays, nothing opens");
        a.pb.now = Some(json!({ "videoId": "sc:7", "title": "t" }));
        a.panel_open = true;
        let _ = a.update(Message::Stage(true));
        assert!(a.stage && a.lyrics_shown() && !a.panel_shown());
        let _ = a.update(Message::Noop);
        let waves: Vec<_> =
            sent(&mut rx).into_iter().filter(|m| m["method"] == "get_waveform").collect();
        assert_eq!(
            (waves.len(), waves[0]["params"]["id"].as_str()),
            (1, Some("sc:7")),
            "asked once"
        );
        let _ = a.apply(Message::Focus(true));
        let _ = a.apply(Message::ModalShot(Modal::Sound, None));
        let esc = || {
            Message::Key(keyboard::Event::KeyPressed {
                key: Key::Named(Named::Escape),
                modified_key: Key::Named(Named::Escape),
                physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Escape),
                location: keyboard::Location::Standard,
                modifiers: keyboard::Modifiers::empty(),
                text: None,
                repeat: false,
            })
        };
        for want in [(false, true, true), (false, false, true), (false, false, false)] {
            let _ = a.apply(esc());
            assert_eq!((a.sound.is_some(), a.focus, a.stage), want);
        }
        let _ = a.apply(Message::Stage(true));
        let _ = a.apply(Message::Focus(true));
        let _ = a.apply(Message::Theatre(true));
        assert!(a.stage && a.focus && a.theatre);
        let _ = a.apply(Message::Nav(Page::Radio, json!({})));
        assert!(!a.stage && !a.focus && !a.theatre, "the page would open behind them");
    }

    #[test]
    fn a_late_message_does_not_pull_the_words_back() {
        assert!((steady(10.0, 9.97) - 9.997).abs() < 1e-9, "held up on its way");
        assert_eq!(steady(10.0, 10.02), 10.02, "ours was late");
        assert_eq!(steady(10.0, 4.0), 4.0, "somebody jumped");
        let mut own = 10.0;
        for _ in 0..40 {
            own = steady(own, 9.95);
        }
        assert!(own < 9.952, "and a clock that runs ahead is caught: {own}");
    }

    #[test]
    fn a_dragged_sound_is_heard_now_and_then_and_at_its_end() {
        let (mut a, mut rx) = app();
        let _ = a.apply(Message::ModalShot(Modal::Sound, None));
        let fx = |rx: &mut _| -> Vec<Value> {
            sent(rx).into_iter().filter(|m| m["method"] == "set_audio_fx").collect()
        };
        let _ = a.apply(Message::Sound(Snd::Gain(3, 6.04)));
        let _ = a.apply(Message::Sound(Snd::Trick(2)));
        let _ = a.apply(Message::Sound(Snd::Apply(1)));
        assert!(fx(&mut rx).is_empty(), "too soon after the last, and not the latest");
        let _ = a.apply(Message::Sound(Snd::Apply(2)));
        let _ = a.apply(Message::Sound(Snd::Apply(2)));
        let out = fx(&mut rx);
        assert_eq!(out.len(), 1, "the same is not sent again");
        assert_eq!(
            (&out[0]["params"]["semitones"], &out[0]["params"]["eq"]["bands"][3]["gain"]),
            (&json!(2), &json!(6.0))
        );
        assert_eq!(a.pb.audio_fx["speed"], 1.25);
        std::thread::sleep(Duration::from_millis(80));
        let _ = a.apply(Message::Sound(Snd::Gain(3, 5.0)));
        let _ = a.apply(Message::Sound(Snd::Gain(3, 4.0)));
        assert_eq!(fx(&mut rx).len(), 1);
        let _ = a.apply(Message::Sound(Snd::Close));
        assert_eq!(fx(&mut rx)[0]["params"]["eq"]["bands"][3]["gain"], json!(4.0));
        assert_eq!(a.sound_name().as_deref(), Some("Custom"));
        let _ = a.apply(Message::Sound(Snd::Preset(1)));
        assert!(a.sound.is_none() && a.sound_name().as_deref() == Some("Bass"));
        assert_eq!(fx(&mut rx).len(), 1);
    }

    #[test]
    fn the_palette_searches_once_you_pause_and_plays_what_you_pick() {
        let (mut a, mut rx) = app();
        let _ = a.apply(Message::ModalShot(Modal::Palette, None));
        for q in ["f", "fl", "flu "] {
            let _ = a.apply(Message::Quick(Q::Type(q.into())));
        }
        for seq in 0..6 {
            let _ = a.apply(Message::Quick(Q::Look(seq)));
        }
        let out = sent(&mut rx);
        let asked: Vec<_> =
            out.iter().map(|m| (text(m, "method"), text(&m["params"], "query"))).collect();
        assert_eq!(asked, [("search_suggestions", "flu"), ("search_all", "flu")]);
        let _ = a.reply(Pending::Words("fl".into()), Ok(json!(["flash"])));
        assert!(a.quick.words.is_empty(), "too late");
        let _ = a.reply(Pending::Words("flu".into()), Ok(json!(["Flu", "flume"])));
        assert_eq!(a.quick.words, ["flume"]);
        let res = |id: &str| {
            Ok(
                json!({ "songs": [{ "kind": "song", "id": id, "title": id }], "albums": [{ "kind": "album", "id": "al" }] }),
            )
        };
        let _ = a.reply(Pending::Quick("fl".into()), res("old"));
        let _ = a.reply(Pending::Quick("flu".into()), res("new"));
        let _ = a.apply(Message::Quick(Q::Step(-1)));
        let _ = a.apply(Message::Quick(Q::Step(1)));
        let _ = a.apply(Message::Quick(Q::Enter));
        let out = sent(&mut rx);
        assert_eq!(
            (&out[0]["method"], &out[0]["params"]["item"]["video_id"]),
            (&json!("play"), &json!("new"))
        );
        assert!(!a.quick_open());
    }

    #[test]
    fn enter_before_any_suggestion_searches() {
        let (mut a, _rx) = app();
        let _ = a.apply(Message::HeroQuery("flume".into()));
        let _ = a.apply(Message::Quick(Q::Enter));
        assert_eq!(
            (a.page(), a.search.searched.as_str(), a.quick_open()),
            (Page::Search, "flume", false)
        );
    }

    fn press(a: &mut App, key: Key, mods: keyboard::Modifiers) {
        let _ = a.key(keyboard::Event::KeyPressed {
            modified_key: key.clone(),
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            text: None,
            repeat: false,
            key,
            modifiers: mods,
        });
    }

    #[test]
    fn keys_drive_the_player_but_not_behind_a_dialog() {
        let (mut a, mut rx) = app();
        a.pb.now = Some(json!({ "videoId": "x" }));
        (a.pb.duration, a.pb.position) = (200.0, 50.0);
        let none = keyboard::Modifiers::empty();
        let c = |s: &str| Key::Character(s.into());
        press(&mut a, Key::Named(Named::Space), none);
        press(&mut a, Key::Named(Named::ArrowRight), none);
        press(&mut a, Key::Named(Named::ArrowLeft), keyboard::Modifiers::SHIFT);
        press(&mut a, c("5"), none);
        press(&mut a, c("n"), none);
        let out = sent(&mut rx);
        let said: Vec<_> = out
            .iter()
            .filter(|m| m["method"] != "get_lyrics")
            .map(|m| (m["method"].as_str().unwrap(), m["params"]["position"].as_f64()))
            .collect();
        assert_eq!(
            said,
            [
                ("toggle_pause", None),
                ("seek", Some(55.0)),
                ("seek", Some(40.0)),
                ("seek", Some(100.0)),
                ("next_track", None)
            ]
        );
        press(&mut a, c("?"), keyboard::Modifiers::SHIFT);
        assert!(matches!(a.dialog, Some(Dialog::Keys)));
        press(&mut a, Key::Named(Named::Space), none);
        assert!(sent(&mut rx).is_empty());
        press(&mut a, Key::Named(Named::Escape), none);
        press(&mut a, c("4"), keyboard::Modifiers::CTRL);
        assert!(a.dialog.is_none() && a.page() == Page::Radio);
    }

    #[test]
    fn a_play_is_remembered_once_and_never_before_the_store_is_read() {
        let (mut a, mut rx) = app();
        let ev = |id: &str| {
            daemon::Event::Push(
                "now-playing".into(),
                json!({ "videoId": id, "title": id, "artists": "A" }),
            )
        };
        let _ = a.daemon_event(ev("x"));
        assert!(!sent(&mut rx).iter().any(|m| m["method"] == "set_personal"));
        let _ = a.reply(Pending::Personal, Ok(json!({ "personal": null })));
        for id in ["x", "x", "y", "DUSKYTUNES_RADIO:1"] {
            let _ = a.daemon_event(ev(id));
        }
        let saves = sent(&mut rx).into_iter().filter(|m| m["method"] == "set_personal").count();
        assert_eq!((saves, a.personal["artists"]["A"]["count"].as_u64()), (2, Some(2)));
        let _ = a.daemon_event(daemon::Event::Push("personal-changed".into(), Value::Null));
        assert!(sent(&mut rx).is_empty(), "our own save coming back");
        let _ = a.reply(Pending::PersonalSaved, Ok(Value::Null));
        let _ = a.reply(Pending::PersonalSaved, Ok(Value::Null));
        let _ = a.daemon_event(daemon::Event::Push("personal-changed".into(), Value::Null));
        assert_eq!(sent(&mut rx).len(), 1, "somebody else's change");
    }

    #[test]
    fn a_dragged_row_stays_among_the_upcoming() {
        let (mut a, mut rx) = app();
        a.pb.now = Some(json!({ "videoId": "x" }));
        a.pb.queue_items = (0..6).map(|i| json!({ "video_id": i.to_string() })).collect();
        a.pb.current_index = 1;
        a.pressed.set(Point::new(1500.0, 400.0));
        let _ = a.apply(Message::Grab(3));
        let _ = a.apply(Message::Dragging(Point::new(1500.0, 400.0 + 2.2 * QUEUE_ROW)));
        let _ = a.apply(Message::Drop);
        assert_eq!(sent(&mut rx)[0]["params"], json!({ "from": 3, "to": 5 }));
        let _ = a.apply(Message::Grab(3));
        let _ = a.apply(Message::Dragging(Point::new(1500.0, 0.0)));
        assert_eq!(a.drag.as_ref().unwrap().to, 2, "never before the playing track");
        let _ = a.apply(Message::Dragging(Point::new(1500.0, 401.0)));
        let _ = a.apply(Message::Drop);
        assert!(sent(&mut rx).is_empty() && a.drag.is_none(), "put back where it was");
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
        assert_eq!(
            (s[0]["method"].as_str(), s[0]["params"]["item"]["video_id"].as_str()),
            (Some("play"), Some("v"))
        );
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
    fn every_interface_loads_its_fonts_once() {
        let (mut a, _rx) = app();
        a.faces_read = 0;
        for (i, f) in Face::ALL.into_iter().enumerate() {
            let _ = a.change_face(f);
            assert_eq!(a.faces_read.count_ones() as usize, i + 1, "{f:?}");
        }
    }

    #[test]
    fn home_pages_append_and_stop() {
        let (mut a, mut rx) = app();
        a.load_home(String::new());
        let r = a.home.request;
        let _ = a.reply(
            Pending::Home(r),
            Ok(json!({ "chips": [{"title":"Podcasts"},{"title":"Party","params":"p"}],
            "sections": [{ "title": "A", "items": [] }], "continuation": "t" })),
        );
        assert_eq!(a.home.chips.len(), 1);
        a.home_more();
        a.home_more();
        let more = sent(&mut rx).into_iter().filter(|m| m["method"] == "get_home_more").count();
        assert_eq!(more, 1, "one request at a time");
        let _ = a.reply(Pending::HomeMore(r), Ok(json!({ "sections": [], "continuation": "t2" })));
        assert!(a.home.continuation.is_none(), "an empty page ends the feed");
        let _ = a.reply(Pending::Home(r - 1), Ok(json!({ "sections": [] })));
        assert_eq!(a.home.sections.len(), 1, "a stale reply changes nothing");
        let ready = |a: &App| a.page_ready().0;
        a.navigate(Page::Library, json!({}));
        a.navigate(Page::Home, json!({}));
        assert!(a.home.loading && ready(&a), "the page stays while it is asked for again");
        let r = a.home.request;
        let new = json!({ "sections": [{ "title": "B" }, { "title": "C" }] });
        let _ = a.reply(Pending::Home(r), Ok(new));
        assert!(a.home.sections.len() == 2 && ready(&a));
    }

    #[test]
    fn back_returns_to_a_page_as_it_was() {
        let (mut a, _rx) = app();
        a.navigate(Page::Playlist, json!({ "id": "VLx" }));
        let uid = a.route().uid;
        let items: Vec<_> = (0..3)
            .map(|i| json!({ "video_id": i.to_string(), "title": format!("Song {i}") }))
            .collect();
        let _ = a.reply(
            Pending::Media(uid),
            Ok(json!({ "title": "P", "items": items, "continuation": "t" })),
        );
        let _ = a.apply(Message::Scrolled(420.0, 9999.0));
        a.navigate(Page::Album, json!({ "id": "MPRE" }));
        // This page belongs to the playlist, even if an album is open by now.
        let _ = a.reply(Pending::MediaMore(uid), Ok(json!({ "items": [{ "video_id": "9" }] })));
        let _ = a.apply(Message::Back);
        assert_eq!((a.route().uid, a.route().media.scroll), (uid, 420.0));
        assert_eq!(list(a.open_data().unwrap(), "items").len(), 4);
    }

    #[test]
    fn a_filtered_row_plays_its_place_in_the_whole_playlist() {
        let (mut a, mut rx) = app();
        a.navigate(Page::Playlist, json!({ "id": "VLx" }));
        let items = json!([{ "title": "One" }, { "title": "Two" }, { "title": "Twofold" }]);
        let uid = a.route().uid;
        let _ = a.reply(Pending::Media(uid), Ok(json!({ "title": "P", "items": items })));
        let shown = matching(items.as_array().unwrap(), "twof");
        assert_eq!(shown, [2]);
        let _ = sent(&mut rx);
        let _ = a.apply(Message::PlayFrom(Some(shown[0]), None));
        let p = &sent(&mut rx)[0]["params"];
        assert_eq!((p["start"].as_u64(), p["sourceId"].as_str()), (Some(2), Some("VLx")));
        assert!(p.get("shuffle").is_none(), "a row keeps the shuffle setting");
    }

    #[test]
    fn adding_songs_counts_what_was_already_there() {
        let (mut a, mut rx) = app();
        a.start_adding(
            "PL".into(),
            "Mix".into(),
            vec![json!({ "video_id": "a" }), json!({ "video_id": "b" })],
        );
        assert_eq!(sent(&mut rx).len(), 1, "one at a time");
        let _ = a.reply(Pending::Added, Ok(json!(true)));
        assert_eq!(sent(&mut rx)[0]["params"]["videoId"], "b");
        let _ = a.reply(Pending::Added, Ok(json!(false)));
        assert_eq!(a.toast.as_ref().unwrap().0, "Added 1 to Mix (1 already there)");
    }

    #[test]
    fn what_was_taken_away_comes_back() {
        let (mut a, mut rx) = app();
        let done = |a: &mut App, rx: &mut _, v: Value| {
            let id = sent(rx).last().unwrap()["id"].as_u64().unwrap();
            let _ = a.daemon_event(daemon::Event::Reply(id, Ok(v)));
        };
        let _ = a.apply(Message::Undo);
        assert_eq!(a.toast.as_ref().unwrap().0, "Nothing to undo");
        assert!(sent(&mut rx).is_empty());

        // A row of a playlist on this computer goes back where it was.
        let id = format!("{}mix", ids::LOCAL_PLAYLIST);
        a.navigate(Page::Playlist, json!({ "id": id }));
        let song = |n: &str| json!({ "video_id": n, "title": n, "set_video_id": n });
        a.route_mut().media.data = Some(json!({ "items": [song("a"), song("b"), song("c")] }));
        let _ = sent(&mut rx);
        let _ = a.apply(Message::RemoveRow(1));
        done(&mut a, &mut rx, Value::Null);
        assert_eq!(a.toast.as_ref().unwrap().0, "Took \u{201c}b\u{201d} out of the playlist");
        assert!(a.toast_undo && a.toast_time() > TOAST);

        // The queue is asked first, because that was the last change. It is another queue by now.
        a.pb.queue_items = vec![song("x"), song("y")];
        let _ = a.apply(Message::Unqueue(1));
        done(&mut a, &mut rx, json!(true));
        let _ = a.apply(Message::Undo);
        done(&mut a, &mut rx, json!(false));
        let back = sent(&mut rx).pop().unwrap();
        assert_eq!(back["method"], "add_to_local_playlist");
        assert_eq!(
            (&back["params"]["at"], &back["params"]["item"]["title"]),
            (&json!(1), &json!("b"))
        );
        let _ = a.daemon_event(daemon::Event::Reply(back["id"].as_u64().unwrap(), Ok(json!(true))));
        assert!(a.undo.is_empty() && !a.toast_undo);

        // Nothing was taken away, so there is nothing to bring back.
        let _ = a.apply(Message::ClearQueue);
        done(&mut a, &mut rx, json!(false));
        assert!(a.undo.is_empty());

        let _ = a.apply(Message::Rate("x".into(), true));
        let _ = a.apply(Message::Undo);
        assert_eq!(a.ratings["x"], "indifferent");
        assert!(a.undo.is_empty());
    }

    #[test]
    fn a_playlist_downloads_every_page_once() {
        let (mut a, mut rx) = app();
        a.navigate(Page::Playlist, json!({ "id": "VLx" }));
        let uid = a.route().uid;
        let first = json!({ "title": "P", "thumbnail": "t", "items": [{ "video_id": "a" }], "continuation": "2" });
        let _ = a.reply(Pending::Media(uid), Ok(first));
        let _ = sent(&mut rx);
        let _ = a.apply(Message::DownloadOpen("playlist"));
        let _ = a.apply(Message::DownloadOpen("playlist"));
        assert_eq!(sent(&mut rx).len(), 1, "a second click while reading does nothing");
        let _ = a.reply(
            Pending::Collected,
            Ok(json!({ "items": [{ "video_id": "b", "thumbnail": "own" }] })),
        );
        let e = sent(&mut rx).remove(0)["params"]["entries"].clone();
        assert_eq!(
            (e[0]["thumbnail"].as_str(), e[1]["thumbnail"].as_str()),
            (Some("t"), Some("own"))
        );
        assert_eq!((e[1]["videoId"].as_str(), e[1]["collection"].as_str()), (Some("b"), Some("P")));
        // Stop if a list loops back on itself, instead of reading forever.
        let _ = a.reply(Pending::Batch, Ok(json!({ "added": 2 })));
        let _ = a.apply(Message::DownloadOpen("playlist"));
        let _ = a.reply(Pending::Collected, Ok(json!({ "items": [], "continuation": "2" })));
        assert!(a.collecting.is_none());
    }

    #[test]
    fn stations_page_without_repeats_and_ignore_old_searches() {
        let (mut a, _rx) = app();
        a.navigate(Page::Radio, json!({}));
        let old = a.radio.request;
        let page = |from: usize, n: usize| -> Value {
            (from..from + n).map(|i| json!({ "stationUuid": i.to_string() })).collect()
        };
        let _ = a.apply(Message::RadioSearch);
        let _ = a.reply(Pending::Stations(old, false), Ok(page(0, 5)));
        assert!(a.radio.loading && a.radio.stations.is_empty());
        let now = a.radio.request;
        let _ = a.reply(Pending::Stations(now, false), Ok(page(0, radio::PAGE)));
        assert!(a.radio.has_more);
        let _ = a.apply(Message::RadioMore);
        let _ = a.reply(Pending::Stations(now, true), Ok(page(radio::PAGE - 1, 3)));
        assert_eq!((a.radio.stations.len(), a.radio.has_more), (radio::PAGE + 2, false));
    }

    #[test]
    fn home_sets_aside_songs_to_hear_again() {
        let (mut a, _rx) = app();
        let r = a.home.request;
        let shelf = |t: &str, k: &str| json!({ "title": t, "items": [{ "kind": k, "id": format!("{t}1"), "title": t, "thumbnail": "x" }] });
        let v = json!({ "chips": [], "sections": [shelf("Listen again", "song"), shelf("Forgotten favourites", "song"), shelf("Mixes", "playlist"), shelf("Listen again", "album")] });
        let _ = a.reply(Pending::Home(r), Ok(v));
        assert_eq!(
            (
                a.home.sections.len(),
                a.home.again.is_some(),
                a.home.forgotten.is_some(),
                a.home.picked.len()
            ),
            (2, true, true, 3)
        );
    }

    #[test]
    fn searches_are_remembered_and_can_be_forgotten() {
        let (mut a, _rx) = app();
        a.search.history.clear();
        for q in ["one", "two", "ONE"] {
            let _ = a.apply(Message::SearchFor(q.into()));
        }
        assert_eq!(a.search.history, ["ONE", "two"]);
        assert_eq!(kept_searches(&a.prefs), ["ONE", "two"]);
        let _ = a.apply(Message::ForgetSearch(Some("two".into())));
        assert_eq!(kept_searches(&a.prefs), ["ONE"]);
        let _ = a.apply(Message::ForgetSearch(None));
        assert!(a.search.history.is_empty() && kept_searches(&a.prefs).is_empty());
    }

    #[test]
    fn saving_settings_keeps_the_covers_colours_on() {
        let (mut a, _rx) = app();
        a.prefs.set("albumColors", true);
        a.pb.now = Some(json!({ "videoId": "v", "thumbnail": "" }));
        a.wear.tint = Some(iced::Color::from_rgb(0.1, 0.4, 0.9));
        a.retheme();
        let worn = a.look.t.p.paper;
        assert_ne!(worn, a.wear.base.paper);
        a.sync_wear();
        assert_eq!((a.look.t.p.paper, a.wear.since), (worn, None));
        a.prefs.set("albumColors", false);
        a.sync_wear();
        assert_eq!(a.wear.goal.paper, a.wear.base.paper);
    }

    #[test]
    fn a_skin_that_is_picked_can_be_seen() {
        let (mut a, _rx) = app();
        a.prefs.set("albumColors", true);
        a.pb.now = Some(json!({ "videoId": "v", "thumbnail": "" }));
        a.wear.tint = Some(iced::Color::from_rgb(0.9, 0.4, 0.1));
        a.retheme();
        assert_ne!(a.wear.goal, a.wear.base);
        let _ = a.update(Message::Set(Set::Pref("skin", json!("ember"))));
        assert_eq!(a.wear.goal, a.wear.base, "nothing lies over it");
        assert_eq!(a.prefs.get("albumColors"), Some(&json!(false)));
    }

    #[test]
    fn familiar_artists_come_in_order_of_plays() {
        let (mut a, mut rx) = app();
        let artists = json!({ "UC1": { "count": 1 }, "UC2": { "count": 9 }, "UC3": { "count": 5 }, "Name": { "count": 50 } });
        let _ = a.reply(Pending::Personal, Ok(json!({ "personal": { "artists": artists } })));
        assert_eq!(
            sent(&mut rx)
                .iter()
                .map(|m| m["params"]["id"].as_str().unwrap().to_string())
                .collect::<Vec<_>>(),
            ["UC2", "UC3", "UC1"]
        );
        for id in ["UC1", "UC2"] {
            let _ = a.reply(Pending::Familiar(id.into()), Ok(json!({ "name": id })));
        }
        assert_eq!(
            a.home.familiar.iter().map(|f| text(f, "name")).collect::<Vec<_>>(),
            ["UC2", "UC1"]
        );
    }

    #[test]
    fn a_new_playlist_shows_before_youtube_lists_it() {
        let (mut a, _rx) = app();
        let _ = a.reply(Pending::Created("Mix".into(), vec![]), Ok(json!("PLnew")));
        let old = json!([{ "kind": "playlist", "id": "VLold", "title": "Old" }]);
        let _ = a.reply(Pending::Library, Ok(old.clone()));
        assert_eq!(
            a.playlists.iter().map(|p| text(p, "id")).collect::<Vec<_>>(),
            ["VLPLnew", "VLold"]
        );
        let _ = a.reply(Pending::Deleted("VLold".into()), Ok(Value::Null));
        let _ = a.reply(Pending::Library, Ok(old));
        assert_eq!(a.playlists.len(), 1, "a deleted one stays away while the list is stale");
        let _ = a.reply(
            Pending::Library,
            Ok(json!([{ "kind": "playlist", "id": "VLPLnew", "title": "Mix" }])),
        );
        assert!(a.playlists.len() == 1 && a.edits.created.is_empty() && a.edits.deleted.is_empty());
    }

    #[test]
    fn signing_out_drops_that_accounts_recents() {
        let (mut a, _rx) = app();
        a.personal = personal::hydrate(
            &json!({ "recent": { "LM": { "id": "LM" }, "s": { "id": "s", "kind": "song" } } }),
        );
        a.pb.auth = json!({ "signedIn": true });
        let _ = a
            .daemon_event(daemon::Event::Push("auth-changed".into(), json!({ "signedIn": false })));
        assert_eq!(a.personal["recent"].as_object().unwrap().len(), 1);
    }

    #[test]
    fn play_goes_on_with_the_last_song_when_nothing_is_loaded() {
        let (mut a, mut rx) = app();
        let _ = a.apply(Message::Call("toggle_pause", json!({})));
        assert_eq!(sent(&mut rx)[0]["method"], "toggle_pause");
        a.personal = json!({ "recent": { "s": { "id": "s", "kind": "song", "title": "Last" } } });
        assert_eq!(ui::faces::small(&a).title, "Last");
        let _ = a.apply(Message::Call("toggle_pause", json!({})));
        let asked = sent(&mut rx);
        assert!(!asked.is_empty() && asked.iter().all(|m| m["method"] != "toggle_pause"));
    }

    #[test]
    fn soloist_takes_over_spotify_and_gives_back() {
        let (mut a, mut rx) = app();
        a.prefs.set("soloistBridge", true);
        a.pb.now = Some(json!({ "videoId": "yt" }));
        a.pb.paused = false;
        a.pb.provider = "spotify".into();
        a.sync_soloist();
        let methods = |rx: &mut _| {
            sent(rx).iter().map(|m| m["method"].as_str().unwrap().to_string()).collect::<Vec<_>>()
        };
        assert_eq!(methods(&mut rx), ["toggle_pause", "soloist_now", "soloist_queue"]);
        let _ = a.reply(
            Pending::SoloNow,
            Ok(json!({ "now": { "videoId": "spotify:track:a", "durationMs": 9000 } })),
        );
        let _ =
            a.daemon_event(daemon::Event::Push("now-playing".into(), json!({ "videoId": "yt" })));
        assert_eq!(
            text(a.pb.now.as_ref().unwrap(), "videoId"),
            "spotify:track:a",
            "the built-in player's news is ignored"
        );
        let _ = a.apply(Message::Call("next_track", json!({})));
        assert_eq!(sent(&mut rx)[0]["params"]["action"], "skip_next");
        let _ = a.apply(Message::Call("clear_queued", json!({})));
        assert!(a.refused.is_some() && sent(&mut rx).is_empty());
        a.pb.provider = "youtube".into();
        a.sync_soloist();
        assert_eq!(methods(&mut rx), ["soloist_control", "get_playback", "get_queue"]);
    }

    #[test]
    fn another_account_brings_its_own_playlists() {
        let (mut a, mut rx) = app();
        let methods = |rx: &mut _| -> Vec<String> {
            sent(rx).iter().map(|m| m["method"].as_str().unwrap().to_string()).collect()
        };
        let auth = |a: &mut App, v: Value| {
            let _ = a.daemon_event(daemon::Event::Push("auth-changed".into(), v));
        };
        auth(&mut a, json!({ "signedIn": true, "name": "One", "channelId": "a" }));
        let asked = methods(&mut rx);
        assert!(asked.contains(&"get_library".into()) && asked.contains(&"get_home".into()));
        auth(&mut a, json!({ "signedIn": true, "name": "One", "channelId": "a" }));
        assert!(methods(&mut rx).is_empty(), "nothing new, nothing asked");
        auth(&mut a, json!({ "signedIn": true, "name": "Two", "channelId": "b" }));
        assert!(methods(&mut rx).contains(&"get_library".into()), "the other channel");
        // Try again later, but not forever.
        for i in 0..8 {
            let _ = a.reply(Pending::Library, Err("offline".into()));
            assert_eq!(a.library_tries, (i + 1).min(6));
        }
        let _ = a.reply(Pending::Library, Ok(json!([])));
        assert_eq!(a.library_tries, 0);
    }

    #[test]
    fn an_account_with_several_channels_asks_which_one() {
        let (mut a, mut rx) = app();
        let push = |a: &mut App, name: &str, v: Value| {
            let _ = a.daemon_event(daemon::Event::Push(name.into(), v));
        };
        push(&mut a, "account-selection-required", Value::Null);
        assert!(matches!(a.dialog, Some(Dialog::Channels)));
        assert!(sent(&mut rx).iter().any(|m| m["method"] == "get_account_identities"));
        let two = json!([
            { "selectionKey": "one", "name": "Empty", "selected": false },
            { "selectionKey": "two", "name": "Music", "handle": "@music", "selected": false },
        ]);
        let _ = a.settings_reply(ui::settings::Got::Identities, Ok(two));
        let _ = a.set(Set::UseAccount("two".into()));
        let asked = sent(&mut rx);
        assert_eq!(asked[0]["method"], "switch_account");
        assert_eq!(asked[0]["params"]["selectionKey"], "two");
        // An error leaves the question open, so another one can be tried.
        let _ = a.settings_reply(ui::settings::Got::Switched, Err("no".into()));
        assert!(matches!(a.dialog, Some(Dialog::Channels)));
        let who = json!({ "signedIn": true, "name": "Music", "channelId": "b", "thumbnail": "u" });
        push(&mut a, "auth-changed", who);
        assert!(sent(&mut rx).iter().any(|m| m["method"] == "get_library"));
        let _ = a.settings_reply(ui::settings::Got::Switched, Ok(Value::Null));
        assert!(a.dialog.is_none());
        assert_eq!(text(&a.pb.auth, "thumbnail"), "u", "the picture of the account");
    }

    #[test]
    fn a_sign_in_that_stopped_halfway_goes_on_at_the_next_start() {
        let (mut a, mut rx) = app();
        let half = json!({ "auth": { "signedIn": true, "selectionRequired": true } });
        let _ = a.reply(Pending::Snapshot, Ok(half));
        assert!(matches!(a.dialog, Some(Dialog::Channels)));
        assert!(sent(&mut rx).iter().any(|m| m["method"] == "get_account_identities"));
        let _ = a.news(None);
        assert!(matches!(a.dialog, Some(Dialog::Channels)), "the news waits");
        let (mut a, _rx) = app();
        let _ = a.reply(Pending::Snapshot, Ok(json!({ "auth": { "signedIn": true } })));
        assert!(a.dialog.is_none());
    }

    #[test]
    fn a_failed_sign_in_says_why() {
        let (mut a, _rx) = app();
        let _ = a.daemon_event(daemon::Event::Push("login-error".into(), json!("No session")));
        assert_eq!(a.toast.as_ref().unwrap().0, "No session");
    }

    #[test]
    fn sounds_can_be_kept_brought_in_and_forgotten() {
        let (mut a, _rx) = app();
        a.prefs.set("soundProfiles", json!([]));
        let _ = a.apply(Message::ModalShot(Modal::Sound, None));
        let names = |a: &App| a.profiles().into_iter().map(|p| p.name).collect::<Vec<_>>();
        let _ = a.apply(Message::Sound(Snd::Gain(3, 5.0)));
        let _ = a.apply(Message::Sound(Snd::Name(Some("  ".into()))));
        let _ = a.apply(Message::Sound(Snd::Save));
        assert!(names(&a).is_empty(), "it needs a name");
        let _ = a.apply(Message::Sound(Snd::Name(Some("Car".into()))));
        let _ = a.apply(Message::Sound(Snd::Save));
        assert_eq!((names(&a), a.sound_name().as_deref()), (vec!["Car".to_string()], Some("Car")));
        let apo = "Filter 1: ON PK Fc 1000 Hz Gain -5 dB Q 1.0";
        let _ = a.apply(Message::Sound(Snd::Got(Some((apo.into(), "HD 600".into())))));
        assert_eq!(a.sound_name().as_deref(), Some("HD 600"));
        let _ = a.apply(Message::Sound(Snd::Got(Some(("nothing".into(), String::new())))));
        assert_eq!(names(&a), ["Car", "HD 600"]);
        let _ = a.apply(Message::Sound(Snd::Mine(0)));
        assert_eq!(a.sound_name().as_deref(), Some("Car"));
        for _ in 0..3 {
            let _ = a.apply(Message::Sound(Snd::Forget(0)));
        }
        assert!(names(&a).is_empty() && a.sound_name().as_deref() == Some("Custom"));
    }

    #[test]
    fn the_volume_is_sent_as_the_daemon_reads_it() {
        let (mut a, mut rx) = app();
        for m in [
            Message::Volume(41.7),
            Message::VolumeDone,
            Message::VolumeStep(-5.0),
            Message::ToggleMute,
            Message::ToggleMute,
        ] {
            let _ = a.update(m);
        }
        let levels: Vec<Option<i64>> = sent(&mut rx)
            .iter()
            .filter(|m| m["method"] == "set_volume")
            .map(|m| m["params"]["volume"].as_i64())
            .collect();
        assert_eq!(levels, [42, 37, 0, 37].map(Some), "whole numbers, or nothing happens");
        assert!(!a.pb.vol_drag);
    }

    #[test]
    fn a_menu_stays_in_sight_while_it_closes() {
        let (mut a, _rx) = app();
        a.menu = Some(Menu { from: Spot { at: Point::ORIGIN, button: None }, items: Vec::new() });
        let _ = a.update(Message::CloseOverlay);
        assert!(a.menu.is_none() && matches!(a.gone, Some(ui::overlay::Gone::Menu(_))));
        let _ = a.update(Message::Out(a.gone_id));
        assert!(a.gone.is_none());
    }

    #[test]
    fn the_window_wears_the_cover_and_takes_it_off_again() {
        let (mut a, _rx) = app();
        let own = a.look.t.p;
        a.pb.now = Some(json!({ "videoId": "x", "thumbnail": "file:///x.png" }));
        let art = art::Art {
            handle: Handle::from_rgba(1, 1, vec![0; 4]),
            seen: Default::default(),
            accent: Some(iced::Color::from_rgb(0.1, 0.2, 0.9)),
            second: None,
            small: Arc::new((1, 1, vec![0; 4])),
            tones: [0.0, 0.5, 1.0],
        };
        a.art.insert(art::thumb("file:///x.png", 96.0), Ok(art));
        let _ = a.update(Message::Noop);
        assert_eq!(a.look.t.p, own, "not unless it is wanted");
        a.prefs.set("albumColors", true);
        let _ = a.update(Message::Noop);
        assert!(a.wear.since.is_some());
        a.wear.since = std::time::Instant::now().checked_sub(CHANGE);
        let _ = a.update(Message::Wearing);
        assert!(a.look.t.p != own && a.wear.since.is_none());
        a.pb.now = None;
        let _ = a.update(Message::Noop);
        a.wear.since = std::time::Instant::now().checked_sub(CHANGE);
        let _ = a.update(Message::Wearing);
        assert_eq!(a.look.t.p, own);
    }

    #[test]
    fn library_tabs_do_not_pile_up_behind_back() {
        let (mut a, _rx) = app();
        for t in ["songs", "albums", "playlists"] {
            a.navigate(Page::Library, json!({ "tab": t }));
        }
        assert_eq!((a.stack.len(), a.library_tab()), (2, "playlists"));
    }

    #[test]
    fn track_menus_fit_the_track() {
        let (a, _rx) = app();
        let names = |song: Value| -> Vec<String> {
            a.menu_items(MenuFor::Track { song, source: String::new(), remove: Some(0) })
                .into_iter()
                .map(|m| m.label)
                .collect()
        };
        let yt =
            names(json!({ "video_id": "OsfAnsMY21M", "album_id": "MPRE", "set_video_id": "s" }));
        assert!(yt.contains(&"Go to album".into()) && yt.contains(&"Remove from playlist".into()));
        assert_eq!(names(json!({ "video_id": "LOCAL:/a.flac" })), ["Play next", "Add to queue"]);
    }
}
