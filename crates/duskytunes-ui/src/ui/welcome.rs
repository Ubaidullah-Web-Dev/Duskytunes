//! The welcome when Duskytunes opens for the first time, and what is new after an update.

use super::kit::*;
use super::settings::{face_card, link, service_rows, Set};
use super::{float, keycaps};
use crate::app::{App, Dialog, Message, Page};
use crate::face::{self, Face};
use crate::keys::{self, Act};
use crate::news::{self, Go};
use crate::theme::{self, alpha, fs, mix};
use crate::widgets::drift::{drift, Drift};
use crate::widgets::fade::still;
use crate::widgets::letters::{self, letters};
use crate::widgets::morph::{self, morph, Morph, Plate};
use crate::widgets::pill::pill as marker;
use crate::widgets::scene::{scene, Kind};
use crate::widgets::swarm::{swarm, Form};
use crate::widgets::{button, icon, label};
use iced::keyboard::{key::Named, Event, Key};
use iced::widget::{button as looks, column, container, row, space, stack, text as para};
use iced::{Center, Color, Fill, Task};
use serde_json::json;
use std::time::Duration;

const HELLO: usize = 0;
const LOOK: usize = 1;
const MUSIC: usize = 2;
const KEYS: usize = 3;
const READY: usize = 4;
const STEPS: usize = 5;
/// Comes in when the letters have landed.
const LATE: usize = 8;
/// What is on the plates needs this long to go.
const GO: Duration = Duration::from_millis(170);
/// The marks need this long to fly out of the window.
const LEAVE: Duration = Duration::from_millis(900);

/// The keys to try, what they do, and roughly where they are on a keyboard from left to right.
const TRY: [(Act, &str, f32); 8] = [
    (Act::Play, "Play or pause", 0.42),
    (Act::Next, "Next song", 0.5),
    (Act::Like, "Like the song", 0.55),
    (Act::Lyrics, "Lyrics", 0.78),
    (Act::Focus, "Focus mode", 0.38),
    (Act::Interface(false), "Next interface", 0.6),
    (Act::Search, "Search everything", 0.7),
    (Act::Keys, "All shortcuts", 0.88),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum W {
    Open,
    To(usize),
    /// The old step has left the screen.
    There(u64),
    Press(usize),
    Leave(Then),
    Gone(u64, Then),
}

/// What opens after the welcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Then {
    Nothing,
    Search,
    News,
}

#[derive(Debug, Clone, Default)]
pub struct Welcome {
    step: usize,
    to: Option<usize>,
    back: bool,
    lit: u16,
    taps: u32,
    tapped_at: f32,
    pub leaving: bool,
    /// For somebody who used an older Duskytunes. Only the words differ.
    knows: bool,
    id: u64,
}

impl Welcome {
    pub fn again() -> Welcome {
        Welcome { knows: true, ..Welcome::default() }
    }
    fn then(&self) -> Then {
        if self.knows {
            Then::News
        } else {
            Then::Search
        }
    }
    fn form(&self) -> Form {
        if self.leaving {
            return Form::Away;
        }
        [Form::Wave, Form::Thread, Form::Ring, Form::Board, Form::Sun][self.to.unwrap_or(self.step)]
    }
    fn all_lit(&self) -> bool {
        self.lit.count_ones() as usize == TRY.len()
    }
}

fn after(wait: Duration, msg: W) -> Task<Message> {
    let wait = if still() { Duration::ZERO } else { wait };
    Task::perform(async move { tokio::time::sleep(wait).await }, move |()| Message::Welcome(msg))
}

impl App {
    pub fn welcome(&mut self, msg: W) -> Task<Message> {
        if msg == W::Open {
            self.dialog = None;
            morph::clear();
            letters::clear();
            self.welcome = Some(Welcome::default());
            return Task::none();
        }
        let Some(w) = self.welcome.as_mut().filter(|w| !w.leaving || matches!(msg, W::Gone(..)))
        else {
            return Task::none();
        };
        match msg {
            W::To(n) if n < STEPS && n != w.step && w.to.is_none() => {
                (w.to, w.back) = (Some(n), n < w.step);
                w.id += 1;
                return after(GO, W::There(w.id));
            }
            W::There(id) if id == w.id => {
                w.step = w.to.take().unwrap_or(w.step);
                morph::turn();
            }
            W::Press(i) if i < TRY.len() => {
                w.lit |= 1 << i;
                w.taps += 1;
                w.tapped_at = TRY[i].2;
            }
            W::Leave(then) => {
                w.leaving = true;
                w.id += 1;
                let id = w.id;
                self.prefs.set("welcomed", true);
                self.prefs.set("newsSeen", news::latest());
                self.prefs.save();
                return after(LEAVE, W::Gone(id, then));
            }
            W::Gone(id, then) if id == w.id => {
                self.welcome = None;
                match then {
                    Then::Nothing => {}
                    Then::Search => return self.quick(super::quick::Q::Palette),
                    Then::News => return self.news(None),
                }
            }
            _ => {}
        }
        Task::none()
    }

    pub fn welcome_key(&mut self, ev: &Event) -> Task<Message> {
        let Event::KeyPressed { key, repeat: false, .. } = ev else { return Task::none() };
        let Some(w) = &self.welcome else { return Task::none() };
        let (step, then, act) = (w.step, w.then(), keys::find(ev));
        if step == KEYS {
            if let Some(i) = TRY.iter().position(|t| Some(t.0) == act) {
                return self.welcome(W::Press(i));
            }
        }
        match key.as_ref() {
            Key::Named(Named::Escape) => self.welcome(W::Leave(Then::Nothing)),
            Key::Named(Named::Enter) if step == READY => self.welcome(W::Leave(then)),
            Key::Named(Named::Enter | Named::ArrowRight) => self.welcome(W::To(step + 1)),
            Key::Named(Named::ArrowLeft) if step > 0 => self.welcome(W::To(step - 1)),
            _ => match act {
                Some(a @ (Act::Interface(_) | Act::Colours(_) | Act::Tone)) => {
                    self.shortcut(a, false)
                }
                _ => Task::none(),
            },
        }
    }

    /// The window with the news opens a moment after the app itself.
    pub fn tell_news(&mut self) -> Task<Message> {
        if !std::mem::take(&mut self.news_due) {
            return Task::none();
        }
        let wait = async { tokio::time::sleep(Duration::from_millis(900)).await };
        Task::perform(wait, |()| Message::News(None))
    }
    pub fn news(&mut self, go: Option<Go>) -> Task<Message> {
        let Some(go) = go else {
            // Something is being asked already. The news can wait for the answer.
            if self.dialog.is_some() {
                self.news_due = true;
                return self.tell_news();
            }
            self.news_from = self.prefs.news_seen();
            self.prefs.set("newsSeen", news::latest());
            self.prefs.save();
            return self.apply(Message::OpenDialog(Dialog::News));
        };
        self.dialog = None;
        let section = |s: &str| Message::Nav(Page::Settings, json!({ "section": s }));
        self.apply(match go {
            Go::Look | Go::Settings => section("look"),
            Go::Lyrics => section("lyrics"),
            Go::Keys => Message::OpenDialog(Dialog::Keys),
            Go::Welcome => Message::Welcome(W::Open),
        })
    }
}

fn inks(l: &Look) -> [Color; 3] {
    let chord = face::chord(&l.t, l.accent);
    match face::now() {
        Face::Material | Face::Glass | Face::Arcade | Face::Comic => [l.accent, chord[2], chord[4]],
        _ => [l.accent, mix(l.accent, l.p.ink, 0.55), alpha(l.p.ink, 0.6)],
    }
}

pub fn view<'a>(app: &'a App, w: &'a Welcome) -> El<'a> {
    let l = &app.look;
    let size = app.size;
    let ground = stack![
        container(space()).width(Fill).height(Fill).style(bg(l.p.paper)),
        super::faces::backdrop(app),
    ];
    let ground = drift("ground", 0, (0.0, 0.0), ground.width(Fill).height(Fill)).out(w.leaving);
    let marks = swarm(w.form(), inks(l), (w.taps, w.tapped_at));

    let go = |n: usize| Message::Welcome(W::To(n));
    let to = w.to.unwrap_or(w.step);
    // Always there, so they can fade.
    let shy = |name: &'static str, on: bool, b: El<'a>| -> El<'a> {
        drift(name, 0, (0.0, 12.0), b).out(!on).into()
    };
    let skip = btn(l, None, "Skip", false, Message::Welcome(W::Leave(Then::Nothing)));
    let skip = shy("skip", to < READY, skip);
    let back = btn(l, None, "Back", false, go(w.step.saturating_sub(1)));
    let back = shy("back", to > HELLO, back);
    let next = btn(l, None, "Next", true, go((w.step + 1).min(READY)));
    let next = shy("next", (LOOK..READY).contains(&to), next);
    let side = |x: El<'a>| container(x).width(Fill);
    let foot = row![side(back), places(l, w), side(next).align_right(Fill)].align_y(Center);
    let edge = if size.width < 820.0 { 20.0 } else { 44.0 };
    // Below the bar of the window, if there is one.
    let above = if face::now() == Face::Desktop { 58.0 } else { 22.0 };
    let chrome = column![
        row![space::horizontal(), skip],
        space::vertical(),
        container(foot).height(theme::size::CTL_H)
    ];
    let chrome = container(chrome).padding(pad(above, edge, size.height * 0.085, edge));
    let chrome = drift("chrome", 9, (0.0, 14.0), chrome.width(Fill).height(Fill)).out(w.leaving);

    let (body, tall): (El, f32) = match w.step {
        LOOK => look(app, w),
        MUSIC => music(app, w),
        KEYS => shortcuts(app, w),
        READY => (ready(app, w), 300.0),
        _ => (hello(app, w), 300.0),
    };
    let (above, below) = (above + 42.0, size.height * 0.085 + theme::size::CTL_H + 14.0);
    let room = size.height - above - below;
    let body: El = if tall > room {
        let body = container(body).center_x(Fill).padding(pad(0.0, 14.0, 8.0, 0.0));
        super::frame::vscroll(l, "welcome", body).into()
    } else {
        container(body).center(Fill).into()
    };
    let body = container(body).padding(pad(above, edge, below, edge)).width(Fill).height(Fill);
    // The buttons are on top, but only take what is really pressed on them.
    stack![ground, marks, body, chrome].width(Fill).height(Fill).into()
}

/// Which step this is. The marker slides along.
fn places<'a>(l: &Look, w: &Welcome) -> El<'a> {
    let now = w.to.unwrap_or(w.step);
    let round = match face::now() {
        Face::Lithic => -2.0,
        Face::Material | Face::Glass | Face::Ink | Face::Metro | Face::Cosmos => 3.0,
        Face::Deco => -3.0,
        _ => 0.0,
    };
    let all = (0..STEPS).map(|i| {
        let rest = container(space()).width(Fill).height(Fill);
        let rest = rest.style(plate_bare(alpha(l.p.ink, 0.2), round));
        let mut s = stack![rest];
        if i == now {
            s = s.push(marker("welcome", l.accent, border(Color::TRANSPARENT, 0.0, round)));
        }
        let b = button(container(s.width(26).height(6)).center_y(24)).padding(0);
        b.on_press(Message::Welcome(W::To(i))).style(|_, _| looks::Style::default()).into()
    });
    row(all).spacing(7).align_y(Center).into()
}

/// Something without a plate, `nth` to come in.
fn part<'a>(w: &Welcome, nth: usize, x: impl Into<El<'a>>) -> Drift<'a, Message> {
    let way = if w.back { -1.0 } else { 1.0 };
    drift((w.step, nth), nth, (0.0, 22.0 * way), x).out(w.to.is_some() || w.leaving)
}

/// Something on a plate, which flows from one step into the next.
fn on_plate<'a>(
    w: &Welcome,
    slot: (usize, usize),
    (back, line, round): (Color, Color, f32),
    x: impl Into<El<'a>>,
) -> Morph<'a, Message> {
    morph(slot, Plate { back, line, round }, x).out(w.to.is_some()).gone(w.leaving)
}

/// A button whose ground is a plate.
fn wide_plate<'a>(
    l: &Look,
    w: &Welcome,
    slot: (usize, usize),
    (sign, words): (Option<&'static str>, &str),
    loud: bool,
    msg: W,
) -> El<'a> {
    let (ground, on_it) = filled(l);
    let ink = if loud { on_it } else { l.p.ink };
    let mut face = row![].spacing(9).align_y(Center);
    if let Some(n) = sign {
        face = face.push(icon(n, fs::LG).color(ink));
    }
    let face = face.push(label(words).font(theme::bold()).size(fs::LG).color(ink));
    let b = button(container(face).center_y(Fill)).padding([0, 26]).height(46);
    let b = b.on_press(Message::Welcome(msg)).style(|_, _| looks::Style::default());
    let round = match face::now() {
        Face::Material | Face::Glass | Face::Metro | Face::Cosmos => 23.0,
        Face::Scrapbook => 2.0,
        _ => l.radius(),
    };
    let (back, line, hot) = if loud {
        (
            ground,
            ground,
            mix(ground, if theme::luma(ground) < 0.08 { on_it } else { l.p.ink }, 0.16),
        )
    } else {
        (alpha(l.p.paper_lift, 0.9), l.line_strong(), mix(l.p.paper_lift, l.p.ink, 0.12))
    };
    on_plate(w, slot, (back, line, round), b).hot(hot).into()
}

fn loud(s: &str) -> String {
    if matches!(face::now(), Face::Arcade | Face::Comic) {
        s.to_uppercase()
    } else {
        s.into()
    }
}

/// Little height, so things move closer together.
fn low(app: &App) -> bool {
    app.size.height < 780.0
}

fn head<'a>(app: &App, w: &Welcome, title: &str, sub: &str) -> El<'a> {
    let l = &app.look;
    let room = (app.size.width - 80.0).max(240.0);
    let f = theme::display();
    let fits = room / (title.chars().count() as f32 * theme::letter(f) * 1.12);
    let most = if face::now() == Face::Arcade { 34.0 } else { 58.0 };
    let most = theme::head(if low(app) { most * 0.76 } else { most });
    let title = letters(loud(title), f, fits.min(most), l.p.ink).gone(w.leaving);
    let sub = para(sub.to_string())
        .font(theme::ui())
        .size(fs::LG)
        .line_height(1.4)
        .color(l.p.ink_dim)
        .align_x(Center);
    column![title, part(w, LATE, sub)].spacing(8).align_x(Center).into()
}

fn hello<'a>(app: &'a App, w: &Welcome) -> El<'a> {
    let l = &app.look;
    const NAME: &str = "Duskytunes";
    let f = theme::display();
    let room = app.size.width * 0.84;
    let fits = room / (NAME.len() as f32 * theme::letter(f) * 1.14);
    let size = fits.min(app.size.height * 0.26).min(236.0);
    let name = letters(loud(NAME), f, size, l.p.ink).gone(w.leaving);
    let (hi, sub, go) = if w.knows {
        (
            "Say hello to the new",
            "Twenty-five interfaces, music videos, better lyrics and new shortcuts. Take a quick look around.",
            "Show me",
        )
    } else {
        (
            "Welcome to",
            "Your music, dressed the way you like it. Setting it up takes a minute.",
            "Let's go",
        )
    };
    let hi = label(hi).size(fs::XL).color(l.p.ink_dim);
    let sub = para(sub)
        .font(theme::ui())
        .size(fs::LG)
        .line_height(1.4)
        .color(l.p.ink_dim)
        .align_x(Center);
    let go = wide_plate(l, w, (0, 1), (None, go), true, W::To(LOOK));
    // Not to be seen. It makes the graphics driver prepare the pictures of the next step.
    let warm = scene(Kind::Mark, &[], &[]).size(1.0, 1.0);
    let col = column![
        part(w, 0, hi),
        name,
        part(w, 6, sub),
        space().height(14),
        go,
        warm,
        // Leaves the wave below free.
        space().height(app.size.height * 0.12)
    ];
    col.spacing(10).align_x(Center).into()
}

fn look<'a>(app: &'a App, w: &Welcome) -> (El<'a>, f32) {
    let l = &app.look;
    let low = low(app);
    // There are many, so they are small: all of them should be seen at once.
    let across = match app.size.width {
        x if x >= 1080.0 => 5,
        x if x >= 860.0 => 4,
        x if x >= 620.0 => 3,
        x if x >= 420.0 => 2,
        _ => 1,
    };
    let rows = Face::ALL.len().div_ceil(across) as f32;
    // What the title and the buttons leave of the window, less the name and the edges of a card.
    let pic = ((app.size.height - 404.0) / rows - 67.0).clamp(58.0, 96.0);
    let worn = face::now();
    let rows = Face::ALL.chunks(across).enumerate().map(|(r, some)| {
        let cards = some.iter().enumerate().map(|(c, f)| {
            let ground = (alpha(l.p.paper, 0.86), l.line(), l.radius());
            let slot = (r * across + c, Face::ALL.len());
            let card = on_plate(w, slot, ground, face_card(app, *f, *f == worn, pic));
            container(card).width(Fill).into()
        });
        let free = (some.len()..across).map(|_| space().width(Fill).into());
        row(cards.chain(free)).spacing(12).into()
    });
    let own = app.prefs.own_colours();
    let (key, tone) = if own {
        ("interfaceTone", app.prefs.interface_tone())
    } else {
        ("themeMode", app.prefs.theme_mode())
    };
    let tones = [("system", "Follow the desktop"), ("light", "Light"), ("dark", "Dark")];
    let tones = tones
        .map(|(k, name)| (name.to_string(), tone == k, Message::Set(Set::Pref(key, json!(k)))));
    let tones = float::segments(l, "welcome-tone", tones.into());
    let sub = if w.knows {
        "Lithic is the one you know. The others change the whole app, even how things move."
    } else {
        "The whole app changes with it: pages, menus, lyrics, even how things move."
    };
    let col = column![
        head(app, w, "Pick your look", sub),
        space().height(4),
        part(w, LATE, tones),
        space().height(8),
        column(rows).spacing(12).max_width(1180)
    ];
    let (head, one) = (if low { 170.0 } else { 200.0 }, pic + 68.0);
    let tall = head + Face::ALL.len().div_ceil(across) as f32 * one;
    (col.spacing(12).align_x(Center).into(), tall)
}

fn music<'a>(app: &'a App, w: &Welcome) -> (El<'a>, f32) {
    let l = &app.look;
    let rows = service_rows(app).into_iter().enumerate().map(|(i, r)| {
        let r = container(r).padding([if low(app) { 9 } else { 14 }, 18]).width(Fill);
        on_plate(w, (i, 4), (alpha(l.p.paper_lift, 0.92), l.line(), l.slab()), r).into()
    });
    let sub = if w.knows {
        "Your accounts are as you left them. You can add another here."
    } else {
        "Everything plays without an account. Sign in to bring your likes and playlists."
    };
    let col = column![
        head(app, w, "Bring your music", sub),
        space().height(8),
        column(rows).spacing(10).max_width(660)
    ];
    (col.spacing(12).align_x(Center).into(), if low(app) { 440.0 } else { 520.0 })
}

fn shortcuts<'a>(app: &'a App, w: &Welcome) -> (El<'a>, f32) {
    let l = &app.look;
    let across = if app.size.width >= 760.0 { 4 } else { 2 };
    let chord = face::chord(&l.t, l.accent);
    let cards = TRY.chunks(across).enumerate().map(|(r, some)| {
        let some = some.iter().enumerate().map(|(c, (act, what, _))| {
            let i = r * across + c;
            let on = w.lit & (1 << i) != 0;
            let caps = keycaps::caps(l, &keys::key_of(*act), chord[i % chord.len()]);
            let mut top = row![caps, space::horizontal()].align_y(Center);
            if on {
                let tick = icon("check-circle", fs::XL).color(l.accent);
                top = top.push(drift(("lit", i), 0, (0.0, -16.0), tick));
            }
            let what = label(*what).size(fs::MD).color(if on { l.p.ink } else { l.p.ink_dim });
            let (line, back) = if on {
                (l.accent, mix(l.p.paper_lift, l.accent, 0.14))
            } else {
                (l.line(), l.p.paper_lift)
            };
            let inside = column![container(top).height(30), what.fill()].spacing(14);
            let b = button(inside).padding([16, 18]).width(Fill);
            let b = b.on_press(Message::Welcome(W::Press(i)));
            let b = b.style(|_, _| looks::Style::default());
            let b = on_plate(w, (i, TRY.len()), (alpha(back, 0.94), line, l.slab()), b)
                .hot(mix(back, l.accent, 0.12));
            container(b).width(Fill).into()
        });
        row(some).spacing(12).into()
    });
    let sub = if w.all_lit() {
        "That was all of them. Press ? any time to see the whole list."
    } else if w.knows {
        "Many of them are new. Go on, press them. Here they only light up."
    } else {
        "Go on, press them. Here they only light up."
    };
    let col = column![
        head(app, w, "Learn the keys", sub),
        space().height(8),
        column(cards).spacing(12).max_width(960),
        space().height(app.size.height * 0.05)
    ];
    let tall = 200.0 + TRY.len().div_ceil(across) as f32 * 108.0;
    (col.spacing(12).align_x(Center).into(), tall)
}

fn ready<'a>(app: &'a App, w: &Welcome) -> El<'a> {
    let l = &app.look;
    let (sub, words) = if w.knows {
        (
            "There is more: sharper covers, tidier downloads, a new Settings.",
            (None, "See what's new"),
        )
    } else {
        ("Now find a song you love and press play.", (Some("search"), "Find a song"))
    };
    let find = wide_plate(l, w, (0, 2), words, true, W::Leave(w.then()));
    let around = wide_plate(l, w, (1, 2), (None, "Look around"), false, W::Leave(Then::Nothing));
    column![head(app, w, "You're all set", sub), space().height(8), row![find, around].spacing(12)]
        .spacing(12)
        .align_x(Center)
        .into()
}

pub const NEWS_W: f32 = 620.0;

pub fn news_view(app: &App) -> El<'_> {
    let l = &app.look;
    let new = news::since(&app.news_from);
    // Opened again from Settings, when everything was seen already.
    let new = if new.is_empty() { &news::all()[..news::all().len().min(1)] } else { new };
    let wide = NEWS_W.min(app.size.width - 48.0) - 48.0;
    let mut nth = 1;
    let mut rows = column![].spacing(6);
    let mut high = 0.0;
    for r in new {
        if new.len() > 1 {
            let name = if r.name == news::UNRELEASED { "This version" } else { r.name };
            rows =
                rows.push(container(eyebrow(name, l.ink_muted())).padding(pad(8.0, 0.0, 0.0, 0.0)));
            high += 34.0;
        }
        for it in &r.items {
            let sign = container(icon(it.icon, 20.0).color(l.accent)).center(42);
            let round =
                if matches!(face::now(), Face::Material | Face::Glass) { 14.0 } else { l.radius() };
            let sign = sign.style(plate_bare(alpha(l.accent, 0.14), round));
            let words = column![
                label(it.title).font(theme::bold()).size(fs::LG).color(l.p.ink).fill(),
                para(it.text).font(theme::ui()).size(fs::MD).line_height(1.35).color(l.p.ink_dim)
            ];
            let mut line = row![sign, words.spacing(3).width(Fill)].spacing(14).align_y(Center);
            if let Some(go) = it.go {
                line = line.push(btn(l, None, "Show me", false, Message::News(Some(go))));
            }
            let line = container(line).padding([8, 0]);
            rows = rows.push(drift(("news", it.title), nth, (0.0, 26.0), line));
            nth += 1;
            let letters = (wide - 56.0 - if it.go.is_some() { 110.0 } else { 0.0 }) / 7.0;
            high += 48.0 + (it.text.len() as f32 / letters.max(10.0)).ceil() * 20.0;
        }
    }
    let room = (app.size.height - 330.0).max(140.0);
    let rows: El = if high > room {
        let rows = container(rows).padding(pad(0.0, 14.0, 0.0, 0.0));
        container(super::frame::vscroll(l, "news", rows)).height(room).into()
    } else {
        rows.into()
    };
    let marks = container(swarm(Form::Strip, inks(l), (0, 0.0))).width(Fill).height(64);
    let version = format!("Duskytunes {}", env!("CARGO_PKG_VERSION"));
    let all = "https://github.com/Ubaidullah-Web-Dev/Duskytunes/blob/main/CHANGELOG.md";
    let foot = row![
        link(l, "Everything that changed", all),
        space::horizontal(),
        btn(l, None, "Got it", true, Message::CloseOverlay)
    ];
    column![
        float::head(l, "What's new", Message::CloseOverlay),
        label(version).size(fs::MD).color(l.ink_muted()),
        marks,
        rows,
        space().height(4),
        foot.align_y(Center)
    ]
    .spacing(8)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_forward_back_and_out() {
        let mut a = App::new().0;
        let _ = a.welcome(W::Open);
        let at = |a: &App| a.welcome.as_ref().map(|w| (w.step, w.to));
        assert_eq!(at(&a), Some((HELLO, None)));
        let _ = a.welcome(W::To(LOOK));
        assert_eq!(at(&a), Some((HELLO, Some(LOOK))), "the old step leaves first");
        let _ = a.welcome(W::To(KEYS));
        assert_eq!(at(&a), Some((HELLO, Some(LOOK))), "a double click does not skip one");
        let _ = a.welcome(W::There(0));
        assert_eq!(at(&a), Some((HELLO, Some(LOOK))), "an old timer changes nothing");
        let _ = a.welcome(W::There(1));
        assert_eq!(at(&a), Some((LOOK, None)));
        let _ = a.welcome(W::To(STEPS));
        assert_eq!(at(&a), Some((LOOK, None)));
        let _ = a.welcome(W::Leave(Then::Nothing));
        let _ = a.welcome(W::To(HELLO));
        assert!(a.welcome.as_ref().is_some_and(|w| w.leaving && w.to.is_none()));
        assert_eq!(a.prefs.welcomed(), Some(true));
        let _ = a.welcome(W::Gone(2, Then::Nothing));
        assert!(a.welcome.is_none());
    }
    #[test]
    fn who_knows_duskytunes_ends_at_the_news() {
        let mut a = App::new().0;
        a.welcome = Some(Welcome { step: READY, ..Welcome::again() });
        let then = a.welcome.as_ref().map(|w| w.then());
        assert_eq!(then, Some(Then::News));
        let _ = a.welcome(W::Leave(Then::News));
        let _ = a.welcome(W::Gone(1, Then::News));
        assert!(a.welcome.is_none() && a.dialog.is_some());
        assert_eq!(a.prefs.news_seen(), news::latest(), "not a second time at the next start");
    }
    #[test]
    fn keys_light_up_and_all_of_them_exist() {
        let mut a = App::new().0;
        let _ = a.welcome(W::Open);
        for (i, t) in TRY.iter().enumerate() {
            assert!(!keys::key_of(t.0).is_empty(), "{} has no key", t.1);
            assert!(a.welcome.as_ref().is_some_and(|w| !w.all_lit()));
            let _ = a.welcome(W::Press(i));
        }
        assert!(a.welcome.as_ref().is_some_and(|w| w.all_lit()));
    }
    #[test]
    fn every_step_can_be_drawn_everywhere() {
        let mut a = App::new().0;
        for f in Face::ALL {
            face::put_on(f);
            for (w, h) in [(1920.0, 1080.0), (900.0, 600.0), (480.0, 420.0)] {
                a.size = iced::Size::new(w, h);
                for (step, knows) in (0..STEPS).flat_map(|s| [(s, false), (s, true)]) {
                    let w = Welcome { step, knows, ..Welcome::default() };
                    let _ = view(&a, &w);
                }
                let _ = news_view(&a);
            }
        }
        face::put_on(Face::Lithic);
    }
}
