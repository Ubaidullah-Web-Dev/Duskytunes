//! All keyboard shortcuts. Letters only count while no text field is in use.

use crate::app::{App, Dialog, Message, Page, Pending};
use crate::face::{self, Face};
use crate::playback::ToastKind;
use crate::ui::{kit::sentence, quick::Q, settings::Set, sound::Snd};
use iced::keyboard::{key::Named, Key, Modifiers};
use iced::Task;
use serde_json::json;

pub const SHEET: &[(&str, &[(&str, &str)])] = &[
    (
        "Playback",
        &[
            ("Space  K", "Play or pause"),
            ("N  P", "Next, previous track"),
            ("\u{2190}  \u{2192}", "Back or forward 5 seconds"),
            ("Shift \u{2190} \u{2192}", "Back or forward 15 seconds"),
            ("0 \u{2013} 9", "Jump to 0 % \u{2013} 90 %"),
            ("\u{2191}  \u{2193}", "Volume"),
            ("M", "Mute"),
            ("S  R", "Shuffle, repeat"),
            ("L", "Like"),
        ],
    ),
    (
        "Views",
        &[
            ("E", "Now Playing"),
            ("F", "Focus mode"),
            ("I", "Mini player"),
            ("Q  Y", "Queue, lyrics"),
            ("A", "Audio lab"),
            ("T", "Visualizer on the whole screen"),
            ("V  Shift V", "Visualizer style, colours"),
            ("G", "Statue"),
            ("C", "Lyric card"),
            ("W", "Watch the video, where there is one"),
            ("X", "Sound and equalizer"),
            ("[  ]", "Lyrics earlier, later"),
        ],
    ),
    (
        "Getting around",
        &[
            ("Ctrl K  /", "Search everything"),
            ("Ctrl 1 \u{2013} 6", "Home, search, library, radio, downloads, settings"),
            ("Alt \u{2190}", "Back"),
            ("U  Shift U", "Next interface, previous"),
            ("J  Shift J", "Next colours, previous"),
            ("D", "Light or dark"),
            ("B", "Sidebar"),
            ("F5", "Reload the page"),
            ("Esc", "Close what is open"),
            ("?", "This list"),
        ],
    ),
];

pub fn listed(what: &str) -> bool {
    what != "Statue" || face::now() == Face::Lithic
}

impl App {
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

    pub fn shortcut(
        &mut self,
        key: Key<&str>,
        typed: Key<&str>,
        mods: Modifiers,
        held: bool,
    ) -> Task<Message> {
        let small = self.mini.is_some();
        let busy = self.quick_open()
            || self.menu.is_some()
            || self.dialog.is_some()
            || self.account.is_some();
        if busy {
            return Task::none();
        }
        if mods.command() || mods.alt() || mods.logo() {
            let page = |p: Page| {
                (p, if p == Page::Library { json!({ "tab": "playlists" }) } else { json!({}) })
            };
            let go = match key {
                Key::Named(Named::ArrowLeft) if mods.alt() && !small => {
                    return self.update(Message::Back)
                }
                Key::Character(",") if mods.control() => page(Page::Settings),
                Key::Character(d @ ("1" | "2" | "3" | "4" | "5" | "6")) if mods.control() => {
                    let all = [
                        Page::Home,
                        Page::Search,
                        Page::Library,
                        Page::Radio,
                        Page::Downloads,
                        Page::Settings,
                    ];
                    page(all[d.as_bytes()[0] as usize - b'1' as usize])
                }
                _ => return Task::none(),
            };
            return if small || (self.page() == go.0 && !self.stage) {
                Task::none()
            } else {
                self.update(Message::Nav(go.0, go.1))
            };
        }
        let far = if mods.shift() { 15.0 } else { 5.0 };
        match key {
            Key::Named(Named::ArrowLeft) => return self.nudge(-far),
            Key::Named(Named::ArrowRight) => return self.nudge(far),
            Key::Named(Named::ArrowUp) => return self.louder(5.0),
            Key::Named(Named::ArrowDown) => return self.louder(-5.0),
            // Holding a key repeats these. All others fire once.
            _ if held => return Task::none(),
            _ => {}
        }
        let call = |m: &'static str| Message::Call(m, json!({}));
        let playing = self.pb.now.is_some();
        let msg = match key {
            Key::Named(Named::Space) | Key::Character("k") if playing => {
                if self.stage || self.focus {
                    Message::CoverClick
                } else {
                    call("toggle_pause")
                }
            }
            Key::Named(Named::MediaPlayPause) => call("toggle_pause"),
            Key::Character("n") => call("next_track"),
            Key::Character("p") => call("prev_track"),
            Key::Character("s") => call("toggle_shuffle"),
            Key::Character("r") => Message::CycleRepeat,
            Key::Character("m") => Message::ToggleMute,
            Key::Character("l") if playing => Message::ToggleLike,
            Key::Character("i") => Message::Mini(crate::ui::mini::M::Toggle),
            Key::Character(d)
                if typed == key && d.len() == 1 && d.as_bytes()[0].is_ascii_digit() =>
            {
                return self.jump(self.pb.duration * (d.as_bytes()[0] - b'0') as f64 / 10.0);
            }
            _ if small => return Task::none(),
            _ if typed == Key::Character("?") => Message::OpenDialog(Dialog::Keys),
            Key::Character("/") => return self.quick(Q::Palette),
            Key::Character("u") => {
                let next = face::now().step(mods.shift());
                let say = self.say(format!("Interface: {}", next.name()), ToastKind::Info);
                return Task::batch([self.update(Message::Interface(next)), say]);
            }
            Key::Character("j") => return self.next_colours(mods.shift()),
            Key::Character("d") => return self.day_or_night(),
            Key::Character(k @ ("[" | "]")) if playing => {
                let _ = self.update(Message::LyricsNudge(if k == "[" { -100 } else { 100 }));
                let by = crate::ui::lyrics::offset(self.lyrics.offset_ms);
                return self.say(format!("Lyrics {by}"), ToastKind::Info);
            }
            Key::Character("t") if playing => Message::Theatre(!self.theatre),
            Key::Character("g") if Face::Lithic == face::now() => Message::StatueNext,
            Key::Character("w") if playing => Message::Film(crate::ui::film::F::Toggle),
            Key::Character("c") if playing => Message::Card(crate::ui::card::C::Open),
            Key::Character("y") if self.theatre => Message::TheatreWords,
            Key::Character("e") if self.theatre => Message::Theatre(false),
            Key::Character("e") => Message::Stage(!self.stage),
            Key::Character("f") => Message::Focus(!self.focus),
            Key::Character("q") if !self.focus => Message::Panel(false),
            Key::Character("y") if !self.focus => Message::Panel(true),
            Key::Character("b") if !self.focus => Message::ToggleSidebar,
            Key::Character("a") if !self.focus => Message::ToggleLab,
            Key::Character("x") => {
                Message::Sound(if self.sound.is_some() { Snd::Close } else { Snd::Open })
            }
            Key::Character("v") if mods.shift() => {
                self.viz.tint = self.viz.tint.next();
                self.save_viz();
                return self.say(
                    format!("Colours: {}", self.viz.tint.key().to_lowercase()),
                    ToastKind::Info,
                );
            }
            Key::Character("v") => return self.next_style(),
            Key::Named(Named::F5) => Message::Reload,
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

    pub(crate) fn next_style(&mut self) -> Task<Message> {
        use crate::app::Lab;
        use crate::ui::viz::Shape;
        let (lab_on, hero) = (self.lab_on(), self.hero_shape());
        let on_home = self.page() == crate::app::Page::Home && !self.stage;
        let v = &mut self.viz;
        let name = if self.focus && !self.theatre {
            if !v.focus {
                (v.focus, v.shape) = (true, Shape::default());
            } else if v.shape.next() == Shape::default() {
                v.focus = false;
            } else {
                v.shape = v.shape.next();
            }
            if v.focus {
                v.shape.key()
            } else {
                "OFF"
            }
        } else if (on_home || self.stage) && !self.theatre && face::now() != Face::Lithic {
            v.face = match v.face {
                None => Some(Shape::default()),
                Some(s) if s.next() == Shape::default() => None,
                Some(s) => Some(s.next()),
            };
            v.face.map_or(face::now().picture(), Shape::key)
        } else if on_home || self.theatre {
            let next = hero.next();
            v.hero = Some(next);
            next.key()
        } else if !lab_on {
            return self.update(Message::ToggleLab);
        } else {
            match self.lab {
                Lab::Spectrum => {
                    v.shape = v.shape.next();
                    v.shape.key()
                }
                Lab::Oscilloscope => {
                    v.trace = v.trace.next();
                    v.trace.key()
                }
                Lab::Vectorscope => {
                    v.phase = v.phase.next();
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
