//! Every keyboard shortcut. [`SHEET`] is the only place that says which key does what: the list on
//! screen, the hints on the buttons and the keys themselves all read it. [`Own`] holds what the
//! user changed about it.

use crate::app::{App, Dialog, Message, Page, Pending};
use crate::face::{self, Face};
use crate::playback::ToastKind;
use crate::ui::{kit::sentence, quick::Q, settings::Set, sound::Snd};
use iced::keyboard::{key::Named, key::Physical, Event, Key, Modifiers};
use iced::Task;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

/// What a key does. `true` goes backwards.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Act {
    Play,
    Next,
    Previous,
    Seek(f64),
    Tenth(u8),
    Louder(f64),
    Mute,
    Shuffle,
    Repeat,
    Like,
    NowPlaying,
    Focus,
    Whole,
    Mini,
    Queue,
    Lyrics,
    Card,
    Words(i64),
    Video,
    Switch,
    Sound,
    Lab,
    Sidebar,
    Interface(bool),
    Colours(bool),
    Tone,
    Style(bool),
    Tint,
    Statue(bool),
    Search,
    Go(Page),
    Back,
    Reload,
    Undo,
    Keys,
    Close,
}

impl Act {
    /// Goes on while the key is held.
    fn repeats(self) -> bool {
        matches!(self, Act::Seek(_) | Act::Louder(_) | Act::Words(_))
    }
    /// Also there in the mini player.
    fn small(self) -> bool {
        use Act::*;
        matches!(
            self,
            Play | Next
                | Previous
                | Seek(_)
                | Tenth(_)
                | Louder(_)
                | Mute
                | Shuffle
                | Repeat
                | Like
                | Mini
        )
    }
}

pub struct Row {
    pub what: &'static str,
    /// Shown instead of all the keys, for the ones that belong together.
    short: &'static str,
    keys: &'static [(&'static str, Act)],
}
pub const NO_KEY: &str = "\u{2013}";

impl Row {
    /// Two spaces part keys that do different things, one space keys that are pressed together.
    pub fn shown(&self) -> String {
        let own = own();
        if !self.short.is_empty() && !self.keys.iter().any(|k| own.changed(k.0)) {
            return self.short.into();
        }
        if self.keys.iter().all(|k| own.key(k.0).is_empty()) {
            return String::new();
        }
        // With "next, previous" the place of a missing key says which of them has none.
        let same = self.keys.iter().all(|k| k.1 == self.keys[0].1);
        let keys = self.keys.iter().map(|k| own.key(k.0)).filter(|k| !same || !k.is_empty());
        let keys = keys.map(|k| if k.is_empty() { NO_KEY } else { k });
        keys.collect::<Vec<_>>().join("  ")
    }
    pub fn listed(&self) -> bool {
        !matches!(self.keys[0].1, Act::Statue(_)) || face::now() == Face::Lithic
    }
    /// The usual keys, which also name the places where the user's own go. Empty where they
    /// cannot be changed.
    pub fn places(&self) -> impl Iterator<Item = &'static str> {
        self.keys.iter().filter(|k| !fixed(k.1)).map(|k| k.0)
    }
}

/// Esc always gets one out of everything, and the digits belong together.
fn fixed(act: Act) -> bool {
    matches!(act, Act::Close | Act::Tenth(_))
}

/// Keys the user chose, by the usual key for the same thing. An empty one is switched off.
#[derive(Default)]
pub struct Own(BTreeMap<&'static str, String>);

static OWN: RwLock<Own> = RwLock::new(Own(BTreeMap::new()));
fn own() -> RwLockReadGuard<'static, Own> {
    OWN.read().unwrap_or_else(PoisonError::into_inner)
}
fn own_mut() -> RwLockWriteGuard<'static, Own> {
    OWN.write().unwrap_or_else(PoisonError::into_inner)
}

impl Own {
    /// Takes over what was saved. What makes no sense any more is left out.
    fn from(saved: &Value) -> Self {
        let mut own = Self::default();
        for (place, key) in saved.as_object().into_iter().flatten() {
            let (Some(place), Some(key)) = (place_of(place), key.as_str()) else { continue };
            if key.is_empty() {
                own.0.insert(place, String::new());
            } else {
                let _ = own.give(place, key);
            }
        }
        own
    }
    fn saved(&self) -> Value {
        Value::Object(self.0.iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<Map<_, _>>())
    }
    fn changed(&self, place: &str) -> bool {
        self.0.contains_key(place)
    }
    fn key(&self, place: &'static str) -> &str {
        self.0.get(place).map_or(place, String::as_str)
    }
    fn find(&self, key: &str) -> Option<(&'static str, Act)> {
        usual().find(|k| self.key(k.0) == key).copied()
    }
    /// Gives `key` to a place. If something else had it, that has none now and is returned.
    fn give(&mut self, place: &'static str, key: &str) -> Result<Option<Act>, &'static str> {
        if let Some(why) = taken(key).filter(|_| key != place) {
            return Err(why);
        }
        let before = self.find(key).filter(|b| b.0 != place);
        if before.is_some_and(|b| fixed(b.1)) {
            return Err("That key always does the same thing");
        }
        if let Some((other, _)) = before {
            self.0.insert(other, String::new());
        }
        if key == place {
            self.0.remove(place);
        } else {
            self.0.insert(place, key.into());
        }
        Ok(before.map(|b| b.1))
    }
}

/// Text fields need these. Undo is on one of them, and only works outside of a field.
fn taken(key: &str) -> Option<&'static str> {
    let rest = key.strip_prefix("Ctrl ")?;
    let rest = rest.strip_prefix("Shift ").unwrap_or(rest);
    let used = ["A", "C", "V", "X", "Z", "\u{2190}", "\u{2192}", "Home", "End", "Delete"];
    used.contains(&rest).then_some("That key is needed for writing text")
}
fn place_of(key: &str) -> Option<&'static str> {
    usual().find(|k| k.0 == key && !fixed(k.1)).map(|k| k.0)
}

/// Reads the user's own keys at the start.
pub fn wear(saved: &Value) {
    *own_mut() = Own::from(saved);
}
pub fn now(place: &'static str) -> String {
    own().key(place).to_string()
}
pub fn changed(place: &str) -> bool {
    own().changed(place)
}
pub fn any_changed() -> bool {
    !own().0.is_empty()
}
/// What does this, in the words of the list.
fn name_of(act: Act) -> &'static str {
    let rows = SHEET.iter().flat_map(|g| g.1);
    rows.into_iter().find(|r| r.keys.iter().any(|k| k.1 == act)).map_or("", |r| r.what)
}

const fn row(what: &'static str, keys: &'static [(&'static str, Act)]) -> Row {
    Row { what, short: "", keys }
}
const fn many(
    what: &'static str,
    short: &'static str,
    keys: &'static [(&'static str, Act)],
) -> Row {
    Row { what, short, keys }
}

pub const SHEET: &[(&str, &[Row])] = &[
    (
        "Playback",
        &[
            row("Play or pause", &[("Space", Act::Play), ("K", Act::Play)]),
            row("Next, previous song", &[("N", Act::Next), ("P", Act::Previous)]),
            row(
                "Back or forward 5 seconds",
                &[("\u{2190}", Act::Seek(-5.0)), ("\u{2192}", Act::Seek(5.0))],
            ),
            many(
                "Back or forward 15 seconds",
                "Shift \u{2190} \u{2192}",
                &[("Shift \u{2190}", Act::Seek(-15.0)), ("Shift \u{2192}", Act::Seek(15.0))],
            ),
            many(
                "Jump to 0 % \u{2013} 90 %",
                "0 \u{2013} 9",
                &[
                    ("0", Act::Tenth(0)),
                    ("1", Act::Tenth(1)),
                    ("2", Act::Tenth(2)),
                    ("3", Act::Tenth(3)),
                    ("4", Act::Tenth(4)),
                    ("5", Act::Tenth(5)),
                    ("6", Act::Tenth(6)),
                    ("7", Act::Tenth(7)),
                    ("8", Act::Tenth(8)),
                    ("9", Act::Tenth(9)),
                ],
            ),
            row(
                "Louder, quieter",
                &[("\u{2191}", Act::Louder(5.0)), ("\u{2193}", Act::Louder(-5.0))],
            ),
            row("Mute", &[("M", Act::Mute)]),
            row("Shuffle", &[("S", Act::Shuffle)]),
            row("Repeat", &[("R", Act::Repeat)]),
            row("Heart: like the song", &[("H", Act::Like)]),
        ],
    ),
    (
        "Open and close",
        &[
            row("Now Playing", &[("Enter", Act::NowPlaying)]),
            row("Focus mode", &[("F", Act::Focus)]),
            row("Mini player", &[("I", Act::Mini)]),
            row("Queue", &[("Q", Act::Queue)]),
            row("Lyrics", &[("L", Act::Lyrics)]),
            row("Lyric card", &[("Shift L", Act::Card)]),
            row("Lyrics earlier, later", &[("[", Act::Words(-100)), ("]", Act::Words(100))]),
            row("Watch the video", &[("W", Act::Video)]),
            row("Cover and video switch", &[("Shift W", Act::Switch)]),
            row("Equalizer and sound", &[("E", Act::Sound)]),
            row("Audio lab", &[("A", Act::Lab)]),
            row("Sidebar", &[("B", Act::Sidebar)]),
        ],
    ),
    (
        "Look",
        &[
            row(
                "Next interface, previous",
                &[("U", Act::Interface(false)), ("Shift U", Act::Interface(true))],
            ),
            row(
                "Next colours, previous",
                &[("C", Act::Colours(false)), ("Shift C", Act::Colours(true))],
            ),
            row("Dark or light", &[("D", Act::Tone)]),
            row(
                "Next visualizer, previous",
                &[("V", Act::Style(false)), ("Shift V", Act::Style(true))],
            ),
            row("Colours of the visualizer", &[("Alt V", Act::Tint)]),
            row("Theatre mode", &[("T", Act::Whole)]),
            row(
                "Next statue, previous",
                &[("G", Act::Statue(false)), ("Shift G", Act::Statue(true))],
            ),
        ],
    ),
    (
        "Getting around",
        &[
            row("Search everything", &[("Ctrl K", Act::Search), ("/", Act::Search)]),
            many(
                "Home, search, library, radio, downloads",
                "Ctrl 1 \u{2013} 5",
                &[
                    ("Ctrl 1", Act::Go(Page::Home)),
                    ("Ctrl 2", Act::Go(Page::Search)),
                    ("Ctrl 3", Act::Go(Page::Library)),
                    ("Ctrl 4", Act::Go(Page::Radio)),
                    ("Ctrl 5", Act::Go(Page::Downloads)),
                ],
            ),
            row("Settings", &[("Ctrl ,", Act::Go(Page::Settings))]),
            row("Back", &[("Alt \u{2190}", Act::Back)]),
            row("Undo: bring back what you took away", &[("Ctrl Z", Act::Undo)]),
            row("Reload the page", &[("F5", Act::Reload)]),
            row("Close what is open", &[("Esc", Act::Close)]),
            row("All shortcuts", &[("?", Act::Keys)]),
        ],
    ),
];

fn usual() -> impl Iterator<Item = &'static (&'static str, Act)> {
    SHEET.iter().flat_map(|g| g.1).flat_map(|r| r.keys)
}

/// "Queue \u{b7} Q", for the hint on a button.
pub fn hint(what: &str, act: Act) -> String {
    match key_of(act).as_str() {
        "" => what.into(),
        key => format!("{what} \u{b7} {key}"),
    }
}
/// The first key that does it. Empty if the user switched it off.
pub fn key_of(act: Act) -> String {
    let own = own();
    let mut keys = usual().filter(|k| k.1 == act).map(|k| own.key(k.0));
    keys.find(|k| !k.is_empty()).unwrap_or_default().to_string()
}

/// How [`SHEET`] writes this combination.
fn written(key: &Key, typed: &Key, physical: Physical, mods: Modifiers) -> Option<String> {
    if mods.logo() {
        return None;
    }
    let mut shift = mods.shift();
    let name = match key.as_ref() {
        Key::Named(n) => match n {
            Named::ArrowLeft => "\u{2190}",
            Named::ArrowRight => "\u{2192}",
            Named::ArrowUp => "\u{2191}",
            Named::ArrowDown => "\u{2193}",
            Named::Space => "Space",
            Named::Enter => "Enter",
            Named::Escape => "Esc",
            Named::Home => "Home",
            Named::End => "End",
            Named::PageUp => "Page up",
            Named::PageDown => "Page down",
            Named::Insert => "Insert",
            Named::Delete => "Delete",
            Named::F1 => "F1",
            Named::F2 => "F2",
            Named::F3 => "F3",
            Named::F4 => "F4",
            Named::F5 => "F5",
            Named::F6 => "F6",
            Named::F7 => "F7",
            Named::F8 => "F8",
            Named::F9 => "F9",
            Named::F10 => "F10",
            Named::F11 => "F11",
            Named::F12 => "F12",
            _ => return None,
        }
        .to_string(),
        Key::Character(_) => {
            // Symbols and digits sit elsewhere on other keyboards, so what counts is what was
            // typed. A letter counts by its key, also where that types another alphabet.
            let sign = match typed.as_ref() {
                Key::Character(t) if t.len() == 1 => {
                    t.chars().next().filter(|c| !c.is_ascii_alphabetic())
                }
                _ => None,
            };
            match sign {
                // Ctrl with the number row, on keyboards that type digits with Shift.
                Some(c) if mods.control() && !c.is_ascii_digit() && c != ',' => {
                    Key::Character("\u{400}".into()).to_latin(physical)?.to_string()
                }
                Some(c) => {
                    shift = false;
                    c.to_string()
                }
                None => key.to_latin(physical)?.to_uppercase().to_string(),
            }
        }
        _ => return None,
    };
    let mut s = String::new();
    for (on, m) in [(mods.control(), "Ctrl "), (mods.alt(), "Alt "), (shift, "Shift ")] {
        if on {
            s += m;
        }
    }
    Some(s + &name)
}

/// What this key press does. Shift is ignored where it has no meaning of its own.
pub fn find(ev: &Event) -> Option<Act> {
    let Event::KeyPressed { key, modified_key, physical_key, modifiers, .. } = ev else {
        return None;
    };
    if *key == Key::Named(Named::MediaPlayPause) {
        return Some(Act::Play);
    }
    let name = written(key, modified_key, *physical_key, *modifiers)?;
    let own = own();
    let get = |n: &str| own.find(n).map(|k| k.1);
    get(&name).or_else(|| get(&name.replacen("Shift ", "", 1)))
}

/// The key that was pressed, for choosing a new one. Shift or Ctrl alone is not one yet.
fn pressed(ev: &Event) -> Option<String> {
    let Event::KeyPressed { key, modified_key, physical_key, modifiers, repeat: false, .. } = ev
    else {
        return None;
    };
    written(key, modified_key, *physical_key, *modifiers)
}

/// Works while typing too, so a text field must not take it.
pub fn even_typing(ev: &Event) -> bool {
    let Event::KeyPressed { key, modifiers, .. } = ev else { return false };
    let types = !modifiers.control() && !modifiers.alt();
    let high = pressed(ev).is_some_and(|k| {
        let last = k.rsplit(' ').next().unwrap_or_default();
        last.len() > 1 && last.starts_with('F')
    });
    let moves = matches!(
        key.as_ref(),
        Key::Named(Named::Home | Named::End | Named::Delete | Named::Insert)
    );
    (!types || high) && !(moves && types) && !for_the_field(ev) && find(ev).is_some()
}
/// A key that belongs to the text field it is pressed in.
pub fn for_the_field(ev: &Event) -> bool {
    pressed(ev).is_some_and(|k| taken(&k).is_some())
}

impl App {
    /// The next key is for `place`: what it usually has, as in [`SHEET`].
    pub fn choose_key(&mut self, ev: &Event) -> Option<Task<Message>> {
        let place = self.settings.hearing?;
        let Event::KeyPressed { key, modifiers, .. } = ev else { return None };
        let plain = modifiers.is_empty();
        let said = match key.as_ref() {
            Key::Named(Named::Escape) => {
                self.settings.hearing = None;
                return Some(Task::none());
            }
            Key::Named(Named::Backspace) if plain => {
                own_mut().0.insert(place, String::new());
                ("Switched off".to_string(), ToastKind::Info)
            }
            _ => {
                let Some(new) = pressed(ev) else { return Some(Task::none()) };
                match own_mut().give(place, &new) {
                    Ok(None) => (format!("{new} it is"), ToastKind::Success),
                    Ok(Some(act)) => {
                        let from = format!("{new}, taken from \u{201c}{}\u{201d}", name_of(act));
                        (from, ToastKind::Info)
                    }
                    // Keep listening for another one.
                    Err(why) => return Some(self.say(why, ToastKind::Error)),
                }
            }
        };
        self.settings.hearing = None;
        self.save_keys();
        Some(self.say(said.0, said.1))
    }
    fn save_keys(&mut self) {
        self.prefs.set("keys", own().saved());
        self.prefs.save();
    }
    /// Back to the usual key, everywhere or in one place.
    pub fn usual_key(&mut self, place: Option<&'static str>) -> Task<Message> {
        let taken = {
            let mut own = own_mut();
            match place {
                Some(p) => own.give(p, p).ok().flatten(),
                None => {
                    own.0.clear();
                    None
                }
            }
        };
        self.save_keys();
        match taken {
            Some(act) => {
                let from = format!("Taken from \u{201c}{}\u{201d}", name_of(act));
                self.say(from, ToastKind::Info)
            }
            None => Task::none(),
        }
    }

    fn nudge(&mut self, by: f64) -> Task<Message> {
        let to = (self.pb.shown_position() + by).clamp(0.0, (self.pb.duration - 1.0).max(0.0));
        self.jump(to)
    }
    fn jump(&mut self, to: f64) -> Task<Message> {
        if self.pb.now.is_none() || self.pb.duration <= 0.0 {
            return Task::none();
        }
        self.pb.seek_drag = Some(to);
        self.update(Message::SeekDone)
    }
    fn louder(&mut self, by: f64) -> Task<Message> {
        let step = self.update(Message::VolumeStep(by));
        let say = self.say(format!("Volume {} %", self.pb.volume.round()), ToastKind::Info);
        Task::batch([step, say])
    }

    pub fn shortcut(&mut self, act: Act, held: bool) -> Task<Message> {
        let small = self.mini.is_some();
        if (held && !act.repeats()) || (small && !act.small()) {
            return Task::none();
        }
        let list_open = matches!(self.dialog, Some(Dialog::Keys));
        let busy = self.quick_open()
            || self.menu.is_some()
            || self.dialog.is_some()
            || self.account.is_some();
        match act {
            Act::Search => return self.quick(Q::Palette),
            Act::Keys if list_open => return self.update(Message::CloseOverlay),
            _ if busy => return Task::none(),
            _ => {}
        }
        let call = |m: &'static str| Message::Call(m, json!({}));
        let playing = self.pb.now.is_some();
        let msg = match act {
            Act::Seek(by) => return self.nudge(by),
            Act::Louder(by) => return self.louder(by),
            Act::Tenth(n) => return self.jump(self.pb.duration * n as f64 / 10.0),
            Act::Play if !playing => return Task::none(),
            Act::Play if self.stage || self.focus => Message::CoverClick,
            Act::Play => call("toggle_pause"),
            Act::Next => call("next_track"),
            Act::Previous => call("prev_track"),
            Act::Shuffle => call("toggle_shuffle"),
            Act::Repeat => Message::CycleRepeat,
            Act::Mute => Message::ToggleMute,
            Act::Mini => Message::Mini(crate::ui::mini::M::Toggle),

            Act::Keys => Message::OpenDialog(Dialog::Keys),
            Act::Interface(back) => {
                let next = face::now().step(back);
                let say = self.say(format!("Interface: {}", next.name()), ToastKind::Info);
                return Task::batch([self.update(Message::Interface(next)), say]);
            }
            Act::Colours(back) => return self.next_colours(back),
            Act::Tone => return self.day_or_night(),
            Act::Switch => {
                use crate::ui::film::Shown;
                let next = self.prefs.film_switch().next();
                let put = Message::Set(Set::Pref("videoSwitch", json!(next.key())));
                let say = match next {
                    Shown::Always => "Cover and video switch: always there",
                    Shown::Near => "Cover and video switch: when you point at the cover",
                    Shown::Never => "Cover and video switch: hidden",
                };
                return Task::batch([self.update(put), self.say(say, ToastKind::Info)]);
            }
            Act::Style(back) => return self.next_style(back),
            Act::Tint => {
                self.viz.tint = self.viz.tint.next();
                self.save_viz();
                let now = self.viz.tint.key().to_lowercase();
                return self.say(format!("Colours of the visualizer: {now}"), ToastKind::Info);
            }
            Act::Statue(back) if face::now() == Face::Lithic => Message::StatueNext(back),
            Act::Sound => Message::Sound(if self.sound.is_some() { Snd::Close } else { Snd::Open }),
            Act::Reload => Message::Reload,
            Act::Undo => Message::Undo,
            Act::Back => Message::Back,
            Act::Go(p) if self.page() != p || self.stage => {
                let tab = json!({ "tab": "playlists" });
                Message::Nav(p, if p == Page::Library { tab } else { json!({}) })
            }

            // Everything from here on needs a song.
            Act::Like if playing => Message::ToggleLike,
            Act::Whole if playing => Message::Theatre(!self.theatre),
            Act::Video if playing => Message::Film(crate::ui::film::F::Toggle),
            Act::Card if playing => Message::Card(crate::ui::card::C::Open),
            Act::Words(by) if playing => {
                let _ = self.update(Message::LyricsNudge(by));
                let by = crate::ui::lyrics::offset(self.lyrics.offset_ms);
                return self.say(format!("Lyrics {by}"), ToastKind::Info);
            }
            Act::Lyrics if self.theatre => Message::TheatreWords,
            Act::NowPlaying if self.theatre => Message::Theatre(false),
            Act::NowPlaying => Message::Stage(!self.stage),
            Act::Focus => Message::Focus(!self.focus),
            Act::Queue if !self.focus => Message::Panel(false),
            Act::Lyrics if !self.focus => Message::Panel(true),
            Act::Sidebar if !self.focus => Message::ToggleSidebar,
            Act::Lab if !self.focus => Message::ToggleLab,
            _ => return Task::none(),
        };
        self.update(msg)
    }

    /// The interface's own colours, the desktop's, then every skin.
    fn next_colours(&mut self, back: bool) -> Task<Message> {
        self.scan_skins();
        let mut all = vec![("own".to_string(), "its own".to_string())];
        all.push(("system".into(), "the desktop's".into()));
        all.extend(self.settings.skins().iter().map(|f| (f.id.clone(), f.name.clone())));
        let now = if self.prefs.own_colours() { "own".into() } else { self.prefs.skin() };
        let at = all.iter().position(|a| a.0 == now).unwrap_or(0);
        let (id, name) = all.swap_remove((at + if back { all.len() - 1 } else { 1 }) % all.len());
        let key = self.prefs.colours_key();
        self.prefs.set(key, if id == "own" { "own" } else { "skin" });
        let skin = if id == "own" { self.prefs.skin() } else { id };
        let put = self.update(Message::Set(Set::Pref("skin", json!(skin))));
        Task::batch([put, self.say(format!("Colours: {name}"), ToastKind::Info)])
    }
    fn day_or_night(&mut self) -> Task<Message> {
        let to = if self.look.t.paper_dark() { "light" } else { "dark" };
        let key = if self.prefs.own_colours() { "interfaceTone" } else { "themeMode" };
        let put = self.update(Message::Set(Set::Pref(key, json!(to))));
        Task::batch([put, self.say(sentence(to), ToastKind::Info)])
    }

    pub(crate) fn next_style(&mut self, back: bool) -> Task<Message> {
        use crate::app::Lab;
        use crate::ui::viz::Shape;
        let (lab_on, hero) = (self.lab_on(), self.hero_step(back));
        let on_home = self.page() == crate::app::Page::Home && !self.stage;
        let v = &mut self.viz;
        let name = if self.focus && !self.theatre {
            let next = Shape::cycle(v.focus.then_some(v.shape), back);
            v.focus = next.is_some();
            v.shape = next.unwrap_or(v.shape);
            if v.focus {
                v.shape.key()
            } else {
                "OFF"
            }
        } else if (on_home || self.stage) && !self.theatre && face::now() != Face::Lithic {
            v.face = Shape::cycle(v.face, back);
            v.face.map_or(face::now().picture(), Shape::key)
        } else if on_home || self.theatre {
            v.hero = hero;
            hero.map_or(face::now().picture(), Shape::key)
        } else if !lab_on {
            return self.update(Message::ToggleLab);
        } else {
            match self.lab {
                Lab::Spectrum => {
                    v.shape = v.shape.step(back);
                    v.shape.key()
                }
                Lab::Oscilloscope => {
                    v.trace = v.trace.step(back);
                    v.trace.key()
                }
                Lab::Vectorscope => {
                    v.phase = v.phase.step(back);
                    v.phase.key()
                }
            }
        };
        self.save_viz();
        self.say(format!("Visualizer: {}", name.to_lowercase()), ToastKind::Info)
    }

    pub fn played(&mut self, item: serde_json::Value) {
        self.with_personal(|p, now| crate::personal::note_recent(p, &item, now));
    }

    pub fn with_personal<R>(
        &mut self,
        change: impl FnOnce(&mut serde_json::Value, u64) -> R,
    ) -> Option<R> {
        // Never write before the stored data was read, or an empty store would replace the real
        // one.
        if !self.personal.is_object() {
            return None;
        }
        let out = change(&mut self.personal, crate::personal::now_ms());
        self.personal_saves += 1;
        self.request("set_personal", json!({ "personal": self.personal }), Pending::PersonalSaved);
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::keyboard::{key::Code, Location};

    fn press(key: &str, typed: &str, code: Code, modifiers: Modifiers) -> Event {
        Event::KeyPressed {
            key: Key::Character(key.into()),
            modified_key: Key::Character(typed.into()),
            physical_key: Physical::Code(code),
            location: Location::Standard,
            modifiers,
            text: Some(typed.into()),
            repeat: false,
        }
    }
    const NONE: Modifiers = Modifiers::empty();

    #[test]
    fn no_key_does_two_things() {
        let mut seen = std::collections::HashMap::new();
        for (key, act) in usual() {
            assert!(seen.insert(key, act).is_none(), "{key} is listed twice");
        }
        // Text fields need these.
        for key in ["Ctrl A", "Ctrl C", "Ctrl V", "Ctrl X", "Ctrl \u{2190}"] {
            assert!(!seen.contains_key(&key), "{key} belongs to text fields");
        }
    }

    #[test]
    fn shift_goes_back() {
        for (key, act) in usual() {
            let there = |a: Act| usual().find(|k| k.1 == a).map(|k| k.0);
            let back = match act {
                Act::Interface(false) => there(Act::Interface(true)),
                Act::Colours(false) => there(Act::Colours(true)),
                Act::Style(false) => there(Act::Style(true)),
                Act::Statue(false) => there(Act::Statue(true)),
                _ => continue,
            };
            assert_eq!(back, Some(format!("Shift {key}").as_str()));
        }
    }

    #[test]
    fn every_listed_key_is_found_when_pressed() {
        for (key, act) in usual().filter(|k| k.0.is_ascii()) {
            let (mut mods, mut name) = (NONE, *key);
            for (word, m) in
                [("Ctrl ", Modifiers::CTRL), ("Alt ", Modifiers::ALT), ("Shift ", Modifiers::SHIFT)]
            {
                if let Some(rest) = name.strip_prefix(word) {
                    (mods, name) = (mods | m, rest);
                }
            }
            let mut ev = press(&name.to_lowercase(), name, Code::F20, mods);
            let named = match name {
                "Space" => Some(Named::Space),
                "Enter" => Some(Named::Enter),
                "F5" => Some(Named::F5),
                "Esc" => Some(Named::Escape),
                _ => None,
            };
            if let (Some(n), Event::KeyPressed { key, modified_key, .. }) = (named, &mut ev) {
                (*key, *modified_key) = (Key::Named(n), Key::Named(n));
            }
            assert_eq!(find(&ev), Some(*act), "{key}");
        }
    }

    #[test]
    fn a_key_of_ones_own_takes_the_place_of_the_usual_one() {
        let mut own = Own::default();
        assert_eq!(own.give("N", "J"), Ok(None));
        assert_eq!(own.find("J").map(|k| k.1), Some(Act::Next));
        assert_eq!(own.find("N").map(|k| k.1), None);
        // Mute loses its key, and gets it back when Next goes back to the usual one.
        assert_eq!(own.give("N", "M"), Ok(Some(Act::Mute)));
        assert_eq!((own.key("M"), own.find("M").map(|k| k.1)), ("", Some(Act::Next)));
        assert_eq!(own.give("N", "N"), Ok(None));
        assert_eq!(own.give("M", "M"), Ok(None));
        assert!(own.0.is_empty());

        assert!(own.give("N", "Ctrl C").is_err() && own.give("N", "Ctrl Shift V").is_err());
        assert!(own.give("N", "5").is_err() && own.give("N", "Esc").is_err());
        assert!(own.0.is_empty(), "a refused key changes nothing");
    }

    #[test]
    fn saved_keys_come_back_and_nonsense_does_not() {
        let mut own = Own::default();
        own.give("Ctrl 1", "F2").unwrap();
        own.give("Q", "Alt Q").unwrap();
        own.0.insert("M", String::new());
        assert_eq!(Own::from(&own.saved()).0, own.0);
        let odd = json!({ "5": "J", "Esc": "", "gone": "K", "L": 3, "H": "Ctrl V", "S": "F6" });
        assert_eq!(Own::from(&odd).0, BTreeMap::from([("S", "F6".to_string())]));
        assert!(Own::from(&json!(null)).0.is_empty());
        // Two places with the same key: only one of them keeps it.
        let twice = Own::from(&json!({ "N": "J", "P": "J" }));
        assert_eq!(usual().filter(|k| twice.key(k.0) == "J").count(), 1);
    }

    #[test]
    fn keys_work_on_other_keyboards() {
        // Russian, Arabic and Greek: the letter in that place.
        for (key, code, act) in [
            ("\u{43b}", Code::KeyK, Act::Play),
            ("\u{62d}", Code::KeyP, Act::Previous),
            ("\u{3bc}", Code::KeyM, Act::Mute),
        ] {
            assert_eq!(find(&press(key, key, code, NONE)), Some(act));
        }
        // French: digits need Shift, and Ctrl with the same key goes to a page.
        assert_eq!(find(&press("(", "5", Code::Digit5, Modifiers::SHIFT)), Some(Act::Tenth(5)));
        assert_eq!(
            find(&press("&", "&", Code::Digit1, Modifiers::CTRL)),
            Some(Act::Go(Page::Home))
        );
        // Caps Lock, and Shift held for a key that has no second meaning.
        assert_eq!(find(&press("n", "N", Code::KeyN, NONE)), Some(Act::Next));
        assert_eq!(find(&press("n", "N", Code::KeyN, Modifiers::SHIFT)), Some(Act::Next));
        // Symbols of the desktop's own shortcuts are not ours.
        assert_eq!(find(&press("n", "n", Code::KeyN, Modifiers::LOGO)), None);
        assert_eq!(find(&press("5", "%", Code::Digit5, Modifiers::SHIFT)), None);
    }

    #[test]
    fn typing_only_loses_the_keys_with_ctrl_or_alt() {
        assert!(even_typing(&press("k", "k", Code::KeyK, Modifiers::CTRL)));
        assert!(even_typing(&press("2", "2", Code::Digit2, Modifiers::CTRL)));
        let undo = press("z", "z", Code::KeyZ, Modifiers::CTRL);
        assert!(find(&undo) == Some(Act::Undo) && !even_typing(&undo) && for_the_field(&undo));
        for (key, mods) in
            [("k", NONE), ("2", NONE), ("a", Modifiers::CTRL), ("v", Modifiers::CTRL)]
        {
            assert!(!even_typing(&press(key, key, Code::F20, mods)), "{key}");
        }
    }

    #[test]
    fn hints_and_the_readme_name_the_real_keys() {
        assert_eq!(hint("Queue", Act::Queue), "Queue \u{b7} Q");
        let readme = include_str!("../../../README.md");
        let table = readme.split("## Keyboard").nth(1).unwrap().split("\n## ").next().unwrap();
        let rows: Vec<_> = table.lines().filter(|l| l.starts_with("| `")).collect();
        assert!(rows.len() > 8);
        for row in rows {
            let mut cells = row.trim_matches('|').split('|').map(str::trim);
            let (keys, what) = (cells.next().unwrap(), cells.next().unwrap());
            for key in keys.split('`').filter(|k| !k.trim().is_empty()) {
                let key = match key {
                    "Left" => "\u{2190}",
                    "Right" => "\u{2192}",
                    "Up" => "\u{2191}",
                    "Down" => "\u{2193}",
                    k => k,
                };
                let row =
                    SHEET.iter().flat_map(|g| g.1).find(|r| r.keys.iter().any(|k| k.0 == key));
                assert_eq!(row.map(|r| r.what), Some(what), "{key} in the README");
            }
        }
    }
}
