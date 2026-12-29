//! Now Playing and Focus: the big cover with its lyrics.

use super::kit::*;
use crate::app::{text, App, Message};
use crate::face::{self, Face};
use crate::playback::{fmt_time, Track};
use crate::theme::{self, alpha, fs, mix, size};
use crate::widgets::cover::FRONT;
use crate::widgets::{button, icon, label};
use iced::widget::canvas::{
    self, gradient::Linear, Action, Frame, Geometry, LineCap, Path, Stroke, Style,
};
use iced::widget::{
    button as looks, column, container, image, mouse_area, row, space, stack, text as para, Canvas,
};
use iced::{mouse, Center, Color, Fill, Point, Rectangle, Renderer, Shadow, Size};
use serde_json::{json, Value};

fn count(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(v) => v
            .as_f64()
            .map(|n| super::media::fmt_count(n.max(0.0).round() as u64))
            .unwrap_or_default(),
        None => String::new(),
    }
}

fn source(app: &App, id: &str) -> &'static str {
    match crate::ids::provider_of(id) {
        "soundcloud" => "SoundCloud",
        "spotify" => "Spotify",
        "tidal" => "TIDAL",
        "local" => "Local music",
        "radio" => "Radio",
        _ if app.pb.provider == "spotify" => "Spotify",
        _ => "YouTube Music",
    }
}

fn stage_pill<'a>(
    l: &Look,
    before: Option<&'static str>,
    name: &str,
    after: Option<&'static str>,
    radius: f32,
    msg: Message,
) -> El<'a> {
    let t = l.t.clone();
    let mut r = row![].spacing(6).align_y(Center);
    if let Some(i) = before {
        r = r.push(icon(i, fs::SM).color(l.p.ink_dim));
    }
    r = r.push(label(name).size(fs::SM).color(l.p.ink_dim));
    if let Some(i) = after {
        r = r.push(icon(i, fs::MD).color(l.p.ink_dim));
    }
    button(container(r).height(Fill).align_y(Center))
        .padding([0, 12])
        .height(36)
        .on_press(msg)
        .style(move |_, st| {
            let hot = matches!(st, looks::Status::Hovered | looks::Status::Pressed);
            looks::Style {
                background: Some(if hot { t.tint10() } else { t.p.paper_lift }.into()),
                text_color: t.p.ink_dim,
                border: border(if hot { t.line_strong() } else { t.line() }, 1.0, radius),
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into()
}

/// How many lines these words need when `n` letters go in one. Long words are broken.
fn lines_of(s: &str, n: usize) -> usize {
    let n = n.max(1);
    let (mut lines, mut used) = (1, 0);
    for word in s.split_whitespace() {
        let long: usize = word.chars().map(|c| if c as u32 >= 0x2e80 { 2 } else { 1 }).sum();
        let gap = usize::from(used > 0);
        if used + gap + long <= n {
            used += gap + long;
        } else {
            lines += usize::from(used > 0) + (long - 1) / n;
            used = (long - 1) % n + 1;
        }
    }
    lines
}

pub fn two_lines(s: &str, size: f32, w: f32) -> (String, f32) {
    // Chinese and Japanese letters are twice as wide.
    let em = theme::letter(theme::display());
    let room = |size: f32| (2.0 * w / (size * em) * 0.84) as usize;
    let n: usize = s.chars().map(|c| if c as u32 >= 0x2e80 { 2 } else { 1 }).sum();
    let one = |size: f32| (w / (size * em)) as usize;
    let fits = |z: &f32| n <= room(*z) && lines_of(s, one(*z)) <= 2;
    match [1.0, 0.85, 0.72, 0.6].into_iter().map(|k| size * k).find(fits) {
        Some(z) => (s.to_string(), z),
        None => {
            let z = size * 0.6;
            let cut: String = s.chars().take(room(z).saturating_sub(1)).collect();
            (format!("{}\u{2026}", cut.trim_end()), z)
        }
    }
}

fn title_lines<'a>(s: String, size: f32, w: f32, c: Color, centred: bool) -> El<'a> {
    let (s, size) = two_lines(&s, size, w);
    let t = para(s)
        .font(theme::display())
        .size(size)
        .line_height(theme::natural_line(theme::display()))
        .color(c)
        .width(Fill);
    if centred { t.center() } else { t }.into()
}

pub fn now_playing(app: &App, w: f32, h: f32) -> El<'_> {
    let l = &app.look;
    let Some(now) = &app.pb.now else { return space().into() };
    let t = Track(now);
    let id = t.id();
    let sc = id.starts_with("sc:");
    let head = row![
        container(eyebrow(&format!("{}  \u{b7}  Now playing", source(app, &id)), l.ink_faint()))
            .width(Fill),
        stage_pill(l, Some("expand"), "Focus", None, l.radius(), Message::Focus(true)),
        stage_pill(l, None, "Collapse", Some("chevron-down"), l.radius(), Message::Stage(false))
    ]
    .spacing(16)
    .align_y(Center);

    // In a narrow window the song stands above the words.
    let slim = w < 640.0;
    let col_w = if slim { w - 40.0 } else { (w * 0.34).round().min(440.0) };
    let art = if slim { 84.0 } else { (h - 340.0).min(col_w).max(160.0) };
    if slim {
        let pic = playing_cover(app, FRONT, &t.thumbnail(), art, l.slab());
        let pic = mouse_area(pic)
            .on_press(Message::CoverClick)
            .on_right_press(Message::NowMenu)
            .interaction(mouse::Interaction::Pointer);
        let words = column![
            title_lines(t.title(), fs::LG, w - 40.0 - art - 16.0, l.p.ink, false),
            label(t.artists()).size(fs::SM).color(l.ink_muted()).fill()
        ]
        .spacing(4);
        let key =
            |n: &'static str, tip: &str, m| ib(n).dia(34.0).tip(tip.to_string()).on(l, Some(m));
        let keys = column![
            key("chevron-down", "Collapse", Message::Stage(false)),
            key("expand", "Focus", Message::Focus(true))
        ];
        let song = row![pic, container(words).width(Fill), keys].spacing(16).align_y(Center);
        let sung = container(super::lyrics::view(app, super::verse::Sing::Stage));
        return container(column![song, sung.width(Fill).height(Fill)].spacing(20))
            .padding(20)
            .width(Fill)
            .height(Fill)
            .into();
    }
    let cover: El = if app.film.showing() {
        let pic = super::film::screen(app, FRONT, &t.thumbnail(), col_w, col_w * 9.0 / 16.0);
        super::film::switched(app, pic, col_w)
    } else {
        playing_cover(app, FRONT, &t.thumbnail(), art, l.slab())
    };
    let flash: El = if app.flash.is_empty() {
        space().into()
    } else {
        let disc = container(icon(app.flash, fs::XL).color(Color::WHITE))
            .center(56)
            .style(plate_bare(alpha(Color::BLACK, 0.55), -14.0));
        container(disc).center(super::film::size(app, art).1).into()
    };
    let cover = mouse_area(over(cover, flash))
        .on_press(Message::CoverClick)
        .on_right_press(Message::NowMenu)
        .interaction(mouse::Interaction::Pointer);

    let mut facts = Vec::new();
    if sc {
        let plays = count(now.get("plays"));
        let likes = count(now.get("likes"));
        facts.extend((!plays.is_empty()).then(|| format!("{plays} Plays")));
        facts.extend((!likes.is_empty()).then(|| format!("{likes} Likes")));
        facts.push(text(now, "genre").to_string());
    } else if let Some(i) = app.pb.queue_items.get(app.pb.current_index) {
        facts.push(text(i, "album").to_string());
    }
    if app.pb.duration > 0.0 {
        facts.push(fmt_time(app.pb.duration));
    }
    facts.retain(|f| !f.is_empty());
    let words = column![
        title_lines(t.title(), fs::XL, art, l.p.ink, false),
        label(t.artists()).size(fs::SM).color(l.ink_muted()).fill(),
        label(facts.join("  \u{b7}  "))
            .font(theme::mono())
            .size(fs::MICRO)
            .color(l.ink_faint())
            .fill()
    ]
    .spacing(4)
    .width(art);
    let body = row![
        container(column![cover, words].spacing(20)).width(col_w).height(Fill).align_y(Center),
        container(super::lyrics::view(app, super::verse::Sing::Stage)).width(Fill).height(Fill)
    ]
    .spacing(48)
    .height(Fill);

    let foot: El = if sc {
        let samples = app.waves.get(&id).cloned().unwrap_or_default();
        let bars = Bars {
            samples,
            at: app.pb.shown_position(),
            of: app.pb.duration,
            played: l.accent,
            rest: l.ink_faint(),
            l: l.clone(),
        };
        Canvas::new(bars).width(Fill).height(56).into()
    } else {
        let live = app.playing();
        let wave =
            Wave { live, from: l.accent, to: l.p.ink, strength: if live { 0.6 } else { 0.25 } };
        Canvas::new(wave).width(Fill).height(56).into()
    };
    container(column![head, body, foot].spacing(24))
        .padding(pad(32.0, 48.0, 48.0, 48.0))
        .width(Fill)
        .height(Fill)
        .into()
}

pub fn focus(app: &App) -> El<'_> {
    let l = &super::faces::outside(&app.look);
    let Some(now) = &app.pb.now else { return space().into() };
    let t = Track(now);
    let (w, h) = (app.size.width, app.size.height);
    // What is left for the cover and the words between the two lines, and how high the words are.
    let (above, below) = (101.0, 185.0);
    let room = h - above - below;
    let art = (w * 0.31).min(room - 150.0).clamp(160.0, 560.0).round();
    let (name, big) = two_lines(&t.title(), fs::TITLE, art.max(260.0));
    let fit = (art.max(260.0) / (big * theme::letter(theme::display()))) as usize;
    let lines = lines_of(&name, fit) as f32;
    let words_h =
        lines * big * theme::natural_line(theme::display()) + 1.3 * (fs::MD + fs::XS) + 8.0;
    let icon_now = match app.flash {
        "" if app.pb.paused => "play",
        "" => "pause",
        f => f,
    };
    let f = face::now();
    // A dark square would stand over covers of another shape.
    let square = matches!(f, Face::Lithic | Face::Minimal | Face::Magazine | Face::Metro);
    let sign = icon(icon_now, fs::TITLE).color(Color::WHITE);
    let veil = if square {
        container(sign).center(art).style(plate_bare(alpha(Color::BLACK, 0.4), l.slab()))
    } else {
        let spot = container(sign).center(96).style(plate_bare(alpha(Color::BLACK, 0.5), 48.0));
        container(spot).center(art)
    };
    let mut films = None;
    let cover = match f {
        Face::Lithic => playing_cover(app, FRONT, &t.thumbnail(), art, l.slab()),
        Face::Scrapbook => super::faces::scrapbook::large(app, &t.thumbnail(), (art * 0.8).round()),
        Face::Deco if !app.film.showing() => {
            super::faces::deco::framed_now(app, FRONT, &t.thumbnail(), (art * 0.92).round())
        }
        Face::Chrono if !app.film.showing() => {
            films = super::film::switch(app, 400.0);
            super::faces::chrono::watch(app, FRONT, art, app.playing())
        }
        Face::Blueprint => super::faces::blueprint::held(app, FRONT, art),
        Face::Cards => super::faces::cards::held(app, FRONT, art),
        Face::Comic => {
            super::faces::comic::playing(app, FRONT, &t.thumbnail(), (art * 0.86).round(), -0.05)
        }
        Face::Cosmos if !app.film.showing() => {
            let pic = playing_cover(app, FRONT, &t.thumbnail(), art - 20.0, (art - 20.0) / 2.0);
            super::faces::cosmos::ringed(l, pic, art, 10.0)
        }
        Face::Cinema => {
            use super::faces::cinema;
            let wide = (w * 0.35).min(room * 1.2).clamp(200.0, 760.0).round();
            let size = (wide, (wide / 1.85).round());
            let pic = cinema::now_showing(app, FRONT, &t.thumbnail(), size);
            films = super::film::switch(app, 400.0);
            let edge = || cinema::holes(l, 12.0);
            column![edge(), pic, edge()].width(wide).into()
        }
        Face::Gallery => {
            films = super::film::switch(app, 400.0);
            super::faces::gallery::shown(app, FRONT, &t.thumbnail(), (art, art)).0
        }
        Face::Summit => {
            films = super::film::switch(app, 400.0);
            let px = (art * 0.96).round();
            let pic = super::faces::summit::shown(app, FRONT, &t.thumbnail(), (px, px)).0;
            container(pic).padding(pad(0.0, 0.0, 14.0, 0.0)).into()
        }
        Face::Piano => {
            films = super::film::switch(app, 400.0);
            bare_cover(app, FRONT, &t.thumbnail(), art, 2.0)
        }
        Face::Departures => {
            films = super::film::switch(app, 400.0);
            super::faces::departures::shown(app, FRONT, &t.thumbnail(), (art, art)).0
        }
        Face::Pool => {
            films = super::film::switch(app, 400.0);
            let px = (art * 0.94).round();
            let raft = super::faces::pool::shown(app, FRONT, &t.thumbnail(), (px, px), 4.0).0;
            container(raft).padding(pad(0.0, 0.0, 14.0, 0.0)).into()
        }
        Face::Mercury => {
            films = super::film::switch(app, 400.0);
            super::faces::mercury::ringed(app, FRONT, &t.thumbnail(), (art, art))
        }
        _ => playing_cover(app, FRONT, &t.thumbnail(), art, super::theatre::round(art)),
    };
    let cover: El = if app.film.showing() || !square && app.flash.is_empty() {
        cover
    } else if app.flash.is_empty() {
        crate::widgets::reveal(cover, veil).from(0.0, 14.0).into()
    } else {
        over(cover, veil)
    };
    let cover = mouse_area(cover)
        .on_press(Message::CoverClick)
        .on_right_press(Message::NowMenu)
        .interaction(mouse::Interaction::Pointer);
    let words = column![
        title_lines(t.title(), fs::TITLE, art.max(260.0), l.p.ink, true),
        label(t.artists()).size(fs::MD).color(l.ink_muted()),
        eyebrow(source(app, &t.id()), l.ink_faint())
    ]
    .spacing(4)
    .push(films.map(|s| container(s).padding([8, 0])))
    .align_x(Center)
    .width(art.max(260.0));
    let left_w = (w * 0.39).round().max(art);
    let left =
        container(column![cover, words].spacing(16).align_x(Center)).center(Fill).width(left_w);

    let brand = label("Duskytunes").font(theme::display()).size(26.0).color(l.p.ink);
    let head = row![
        brand,
        space::horizontal(),
        ib("card")
            .dia(36.0)
            .tip(crate::keys::hint("Lyric card", crate::keys::Act::Card))
            .on(l, Some(Message::Card(super::card::C::Open))),
        ib("theatre")
            .dia(36.0)
            .tip(crate::keys::hint("Whole screen", crate::keys::Act::Whole))
            .on(l, Some(Message::Theatre(true))),
        ib("close")
            .dia(36.0)
            .outlined()
            .tip(crate::keys::hint("Leave focus mode", crate::keys::Act::Focus))
            .on(l, Some(Message::Focus(false)))
    ]
    .align_y(Center);

    let time = |s: f64| label(fmt_time(s)).font(theme::mono()).size(fs::XS).color(l.ink_faint());
    let pb = &app.pb;
    let seek = row![time(pb.shown_position()), timeline(app, 52.0), time(pb.duration)]
        .spacing(12)
        .align_y(Center);
    let call = |m: &'static str| Some(Message::Call(m, json!({})));
    let buttons = row![
        ib("shuffle").active(pb.shuffle).on(l, call("toggle_shuffle")),
        ib("previous").dia(40.0).on(l, call("prev_track")),
        ib(if pb.paused { "play" } else { "pause" })
            .size(fs::XL)
            .dia(52.0)
            .primary()
            .on(l, Some(Message::CoverClick)),
        ib("next").dia(40.0).on(l, call("next_track")),
        ib(if pb.repeat == "one" { "repeat-one" } else { "repeat" })
            .active(pb.repeat != "off")
            .on(l, Some(Message::CycleRepeat)),
    ]
    .spacing(16)
    .align_y(Center);
    if f == Face::Desktop {
        use super::faces::desktop;
        use crate::widgets::pane::Sign;
        let words = super::lyrics::view(app, super::verse::Sing::Focus);
        let bars: El = if app.viz.focus && app.playing() {
            let mut pic = app.viz.picture(true, l.accent, l.p.sun, None);
            pic.strength = 0.35;
            let pic = pic.view(iced::Length::Fixed((h * 0.3).round()));
            container(pic).height(Fill).align_y(iced::Bottom).into()
        } else {
            space().into()
        };
        let words = stack![bars, words].width(Fill).height(Fill);
        let words = desktop::field(l, words).width(Fill).height(Fill);
        let inside = column![
            row![left, words].spacing(12).height(Fill),
            seek,
            container(buttons).center_x(Fill)
        ];
        let inside = container(inside.spacing(14)).padding(16);
        let name = format!("{}, {}", t.title(), t.artists());
        let all = desktop::window(app, (desktop::DISC, &name, true), inside, (Fill, Fill))
            .key(Sign::Large, Some(Message::Theatre(true)))
            .key(Sign::Cross, Some(Message::Focus(false)));
        return stack![desktop::back(app, true), container(all).padding(26)].into();
    }
    let body = column![
        head,
        hline(l.line()),
        row![
            left,
            container(super::lyrics::view(app, super::verse::Sing::Focus)).width(Fill).height(Fill)
        ]
        .spacing(20)
        .height(Fill),
        hline(l.line()),
        column![seek, container(buttons).center_x(Fill)].spacing(12)
    ]
    .spacing(20);
    let front = container(body).padding(pad(24.0, 40.0, 28.0, 40.0)).width(Fill).height(Fill);
    // Some have a place of their own, in the others the room takes the colours of the cover.
    let own = matches!(
        f,
        Face::Arcade
            | Face::Comic
            | Face::Ink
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
            | Face::Summit
    );
    let behind: El = match &app.room {
        _ if own => {
            // Small words stand right on it, so the strong ones are toned down.
            let k = match f {
                Face::Arcade => 0.66,
                Face::Ink => 0.5,
                _ => 0.0,
            };
            let veil = container(space()).width(Fill).height(Fill).style(bg(alpha(l.p.paper, k)));
            // The first one gives the size, and a plain ground has none of its own.
            let ground = container(super::faces::backdrop(app)).width(Fill).height(Fill);
            stack![ground, veil].into()
        }
        Some(r) => {
            image(r.clone()).width(Fill).height(Fill).content_fit(iced::ContentFit::Fill).into()
        }
        None => space().into(),
    };
    let seen: El = if app.viz.focus && app.playing() {
        let mut pic = app.viz.picture(true, l.accent, l.p.sun, None);
        pic.strength = 0.5;
        let round = app.viz.shape == super::viz::Shape::Radial;
        if round {
            let tall = super::film::size(app, art).1;
            let y = above + (room - 16.0 - words_h) / 2.0;
            pic.ring = Some((Point::new(40.0 + left_w / 2.0, y), tall * 0.74));
        }
        let pic = pic.view(if round { Fill } else { iced::Length::Fixed((h * 0.38).round()) });
        container(pic).height(Fill).align_y(iced::Bottom).into()
    } else {
        space().into()
    };
    container(stack![behind, seen, front]).width(Fill).height(Fill).style(bg(l.p.paper)).into()
}

pub fn area_height(app: &App) -> f32 {
    let all = app.size.height - super::offline::height(app);
    if face::now() != Face::Lithic {
        let always = face::now() == Face::Desktop;
        let bar = if app.pb.now.is_some() || always { super::faces::foot() } else { 0.0 };
        return (all - super::faces::top() - bar).max(0.0);
    }
    let bar = if app.pb.now.is_some() { size::PLAYER_BAR_H } else { 0.0 };
    (all - size::TITLE_BAR_H - bar).max(0.0)
}

struct Wave {
    live: bool,
    from: Color,
    to: Color,
    strength: f32,
}

fn level_at(levels: &[f32], t: f32) -> f32 {
    if levels.is_empty() {
        return 0.0;
    }
    let p = (t * levels.len() as f32 - 0.5).clamp(0.0, (levels.len() - 1) as f32);
    let i = p as usize;
    let k = p - i as f32;
    let k = k * k * (3.0 - 2.0 * k);
    let next = levels[(i + 1).min(levels.len() - 1)];
    levels[i] + (next - levels[i]) * k
}

impl canvas::Program<Message> for Wave {
    type State = ();
    fn update(
        &self,
        _: &mut (),
        ev: &canvas::Event,
        _: Rectangle,
        _: mouse::Cursor,
    ) -> Option<Action<Message>> {
        super::viz::beat(self.live, ev)
    }
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &iced::Theme,
        b: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, b.size());
        let (w, h) = (b.width, b.height);
        let mid = h / 2.0;
        let levels = super::viz::levels();
        let steps = (w / 5.0).max(2.0) as usize;
        let half = |i: usize| {
            (level_at(&levels, i as f32 / steps as f32).clamp(0.0, 1.0) * h * 0.5).max(1.5)
        };
        let at =
            |i: usize, sign: f32| Point::new(w * i as f32 / steps as f32, mid + sign * half(i));
        let shine = |a: f32| {
            let c = |t: f32, k: f32| alpha(mix(self.from, self.to, t), a * k * self.strength);
            Linear::new(Point::new(0.0, mid), Point::new(w, mid))
                .add_stop(0.0, c(0.0, 0.0))
                .add_stop(0.035, c(0.035, 1.0))
                .add_stop(0.5, c(0.5, 1.0))
                .add_stop(0.965, c(0.965, 1.0))
                .add_stop(1.0, c(1.0, 0.0))
        };
        let area = Path::new(|p| {
            p.move_to(at(0, -1.0));
            (1..=steps).for_each(|i| p.line_to(at(i, -1.0)));
            (0..=steps).rev().for_each(|i| p.line_to(at(i, 1.0)));
            p.close();
        });
        for (width, a) in [(14.0, 0.05), (8.0, 0.09), (4.0, 0.16)] {
            f.stroke(
                &area,
                Stroke {
                    style: Style::Gradient(shine(a).into()),
                    width,
                    line_cap: LineCap::Round,
                    ..Stroke::default()
                },
            );
        }
        f.fill(&area, shine(0.8));
        vec![f.into_geometry()]
    }
}

struct Bars {
    samples: Vec<f32>,
    at: f64,
    of: f64,
    played: Color,
    rest: Color,
    l: Look,
}
impl Bars {
    fn seconds(&self, x: f32, w: f32) -> f64 {
        (x / w.max(1.0)).clamp(0.0, 1.0) as f64 * self.of
    }
}
impl canvas::Program<Message> for Bars {
    type State = bool;
    fn update(
        &self,
        held: &mut bool,
        ev: &canvas::Event,
        b: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        let canvas::Event::Mouse(ev) = ev else { return None };
        if self.of <= 0.0 {
            return None;
        }
        match ev {
            mouse::Event::ButtonPressed(mouse::Button::Left) if cursor.is_over(b) => *held = true,
            mouse::Event::CursorMoved { .. } if *held => {}
            mouse::Event::CursorMoved { .. } => return Some(Action::request_redraw()),
            mouse::Event::ButtonReleased(mouse::Button::Left) if *held => {
                *held = false;
                return Some(Action::publish(Message::SeekDone).and_capture());
            }
            _ => return None,
        }
        let x = cursor.position()?.x - b.x;
        Some(Action::publish(Message::Seek(self.seconds(x, b.width))).and_capture())
    }
    fn mouse_interaction(
        &self,
        held: &bool,
        b: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if *held || cursor.is_over(b) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }
    fn draw(
        &self,
        _: &bool,
        renderer: &Renderer,
        _: &iced::Theme,
        b: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        const N: usize = 240;
        let mut f = Frame::new(renderer, b.size());
        if self.samples.is_empty() {
            return vec![f.into_geometry()];
        }
        let peak = self.samples.iter().copied().fold(1.0, f32::max);
        let slot = b.width / N as f32;
        let bar = (slot * 0.66).max(1.0);
        let base = b.height * 0.7;
        let done =
            if self.of > 0.0 { (self.at / self.of).clamp(0.0, 1.0) as f32 * N as f32 } else { 0.0 };
        for i in 0..N {
            let a = (self.samples[i * self.samples.len() / N] / peak).max(0.05);
            let x = i as f32 * slot + (slot - bar) / 2.0;
            let c = if (i as f32) < done { self.played } else { self.rest };
            f.fill_rectangle(Point::new(x, base - a * base), Size::new(bar, a * base), c);
            f.fill_rectangle(
                Point::new(x, base),
                Size::new(bar, a * b.height * 0.3),
                alpha(c, c.a * 0.35),
            );
        }
        if let Some(p) = cursor.position_in(b) {
            f.fill_rectangle(
                Point::new(p.x, 0.0),
                Size::new(1.0, b.height),
                alpha(self.l.p.ink, 0.35),
            );
            let left = (p.x - 20.0).clamp(0.0, (b.width - 40.0).max(0.0));
            f.fill(
                &Path::rounded_rectangle(Point::new(left, 0.0), Size::new(40.0, 18.0), 6.0.into()),
                self.l.accent,
            );
            f.fill_text(canvas::Text {
                content: fmt_time(self.seconds(p.x, b.width)),
                position: Point::new(left + 20.0, 9.0),
                color: self.l.on_accent(self.l.accent),
                size: fs::XS.into(),
                font: theme::mono(),
                align_x: iced::widget::text::Alignment::Center,
                align_y: iced::alignment::Vertical::Center,
                ..canvas::Text::default()
            });
        }
        vec![f.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_titles_shrink_before_they_are_cut() {
        assert_eq!(lines_of("On Melancholy Hill", 10), 3);
        assert_eq!(lines_of("On Melancholy Hill", 13), 2);
        assert_eq!(lines_of("Donaudampfschifffahrt", 10), 3);
        assert_eq!(two_lines("Short", 46.0, 440.0), ("Short".into(), 46.0));
        let (s, z) = two_lines("Seekae - Test & Recognise (Flume Re-work)", 54.0, 440.0);
        assert!(!s.ends_with('\u{2026}') && z < 54.0);
        let (s, _) = two_lines(&"word ".repeat(80), 46.0, 440.0);
        assert!(s.ends_with('\u{2026}') && s.chars().count() < 80);
    }
    #[test]
    fn the_wave_passes_through_every_band() {
        let l = [0.0, 1.0, 0.5];
        assert_eq!(level_at(&[], 0.5), 0.0);
        assert!((level_at(&l, 0.5) - 1.0).abs() < 1e-5 && (level_at(&l, 1.0) - 0.5).abs() < 1e-5);
        assert!((level_at(&l, 1.0 / 3.0) - 0.5).abs() < 1e-5);
    }
    #[test]
    fn counts() {
        assert_eq!(count(Some(&json!(1_250_000))), "1.2M");
        assert_eq!(count(Some(&json!("3K"))), "3K");
        assert_eq!(count(None), "");
    }
}
