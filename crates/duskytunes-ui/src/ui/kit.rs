//! Shared building blocks: buttons, chips, covers, sliders, lines and headings.

use crate::app::{App, Message};
use crate::theme::{self, alpha, fs, Theme};
use crate::widgets::{button, icon, label};
use iced::widget::{
    button as looks, center, container, image, row, sensor, space, stack, text_input,
};
use iced::{Background, Border, Color, Element, Fill, Length, Padding, Shadow};
use std::borrow::Cow;

pub type El<'a> = Element<'a, Message>;

/// A copy of the colours a view needs, so style closures can own them.
#[derive(Debug, Clone)]
pub struct Look {
    pub t: Theme,
    pub accent: Color,
}

impl std::ops::Deref for Look {
    type Target = Theme;
    fn deref(&self) -> &Theme {
        &self.t
    }
}

pub fn border(color: Color, width: f32, radius: impl Into<iced::border::Radius>) -> Border {
    let width = if width == 1.0 { crate::face::now().line() } else { width };
    Border { color, width, radius: radius.into() }
}

pub fn fill_style(bg: impl Into<Background>, b: Border) -> container::Style {
    container::Style { background: Some(bg.into()), border: b, ..Default::default() }
}

pub fn plate(
    bg: Color,
    line: Color,
    radius: impl Into<iced::border::Radius>,
) -> impl Fn(&iced::Theme) -> container::Style {
    let radius = radius.into();
    move |_| fill_style(bg, border(line, 1.0, radius))
}

pub fn plate_bare(
    bg: Color,
    radius: impl Into<iced::border::Radius>,
) -> impl Fn(&iced::Theme) -> container::Style {
    let radius = radius.into();
    move |_| fill_style(bg, border(Color::TRANSPARENT, 0.0, radius))
}

pub fn bg(c: Color) -> impl Fn(&iced::Theme) -> container::Style {
    move |_| fill_style(c, Border::default())
}

pub fn nothing<'a>() -> El<'a> {
    space().into()
}
pub fn hline<'a>(c: Color) -> El<'a> {
    container(space()).width(Fill).height(1).style(bg(c)).into()
}
pub fn vline<'a>(c: Color, h: impl Into<Length>) -> El<'a> {
    container(space()).width(1).height(h).style(bg(c)).into()
}

/// What a filled button is made of, and what stands on it.
pub fn filled(l: &Look) -> (Color, Color) {
    match crate::face::now() {
        crate::face::Face::Summit => super::faces::summit::key(l),
        crate::face::Face::Piano => super::faces::piano::plate(l),
        crate::face::Face::Departures => super::faces::departures::plate(l),
        _ => (l.accent, l.on_accent(l.accent)),
    }
}
fn lighter(c: Color, k: f32) -> Color {
    // Black does not get any brighter that way.
    if k > 1.0 && theme::luma(c) < 0.08 {
        return theme::mix(c, Color::WHITE, 0.13);
    }
    Color { r: (c.r * k).min(1.0), g: (c.g * k).min(1.0), b: (c.b * k).min(1.0), a: c.a }
}

pub struct IconBtn {
    pub icon: &'static str,
    pub size: f32,
    pub diameter: f32,
    pub active: bool,
    pub primary: bool,
    pub outlined: bool,
    pub color: Option<Color>,
    pub fill: Option<Color>,
    pub plated: bool,
    pub width: Option<f32>,
    pub tip: Cow<'static, str>,
    pub likes: Option<String>,
}

/// Stands for the album that is open, only one has a heart at a time.
pub const SAVED: &str = "open album";

/// A heart, with its animation when the user presses it. `id`: what is liked.
pub fn like_btn(id: &str, on: bool) -> IconBtn {
    IconBtn { likes: Some(id.into()), active: on, ..ib("heart") }
}
pub fn ib(icon: &'static str) -> IconBtn {
    IconBtn {
        icon,
        size: fs::LG,
        diameter: 32.0,
        active: false,
        primary: false,
        outlined: false,
        color: None,
        fill: None,
        plated: false,
        width: None,
        tip: "".into(),
        likes: None,
    }
}

impl IconBtn {
    pub fn size(mut self, s: f32) -> Self {
        self.size = s;
        self
    }
    pub fn dia(mut self, d: f32) -> Self {
        self.diameter = d;
        self
    }
    pub fn active(mut self, a: bool) -> Self {
        self.active = a;
        self
    }
    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }
    pub fn plated(mut self) -> Self {
        self.plated = true;
        self
    }
    pub fn wide(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    pub fn outlined(mut self) -> Self {
        self.outlined = true;
        self
    }
    pub fn tip(mut self, s: impl Into<Cow<'static, str>>) -> Self {
        self.tip = s.into();
        self
    }
    pub fn on<'a>(self, l: &Look, msg: Option<Message>) -> El<'a> {
        let (t, accent) = (l.t.clone(), l.accent);
        let (active, primary, outlined, plated, fixed) =
            (self.active, self.primary, self.outlined, self.plated, self.color);
        let bone = self.fill.unwrap_or(l.accent);
        let (old, grey) = (old(), super::faces::desktop::grey(l));
        let on_bone = l.on_accent(bone);
        let tip = if self.tip.is_empty() { usual_tip(self.icon) } else { self.tip };
        let face: El = match &self.likes {
            Some(id) => crate::widgets::heart(id, active, self.size, accent).into(),
            None => icon(self.icon, self.size).into(),
        };
        let plays = matches!(self.icon, "play" | "pause") && primary && self.width.is_none();
        if let (true, Some(msg)) =
            (plays && crate::face::now() != crate::face::Face::Minimal, msg.clone())
        {
            let look = self.fill.map(|c| (c, on_bone));
            let b = super::faces::sealed(l, self.icon, self.diameter, look, msg);
            return if tip.is_empty() { b } else { tipped(l, b, tip) };
        }
        let b = button(center(face))
            .quiet(self.likes.is_some())
            .padding(0)
            .width(self.width.unwrap_or(self.diameter))
            .height(self.diameter)
            .on_press_maybe(msg)
            .style(move |_, st| {
                let hovered = matches!(st, looks::Status::Hovered | looks::Status::Pressed);
                let pressed = st == looks::Status::Pressed;
                let ink = if primary {
                    on_bone
                } else if st == looks::Status::Disabled {
                    alpha(t.ink_faint(), 0.68 * 0.45)
                } else if let Some(c) = fixed {
                    c
                } else if active {
                    accent
                } else if hovered {
                    t.p.ink
                } else {
                    t.ink_muted()
                };
                let back = if primary {
                    Some(if pressed {
                        lighter(bone, 0.87)
                    } else if hovered {
                        lighter(bone, 1.08)
                    } else {
                        bone
                    })
                } else if pressed {
                    Some(t.tint16())
                } else if hovered {
                    Some(if plated { t.tint16() } else { t.tint10() })
                } else if plated {
                    Some(alpha(t.p.ink, 0.12))
                } else {
                    None
                };
                if old {
                    // It stands out as soon as the pointer is near, and stays pressed while it is on.
                    let key = primary || hovered || plated || outlined || active;
                    let ground = if primary { back } else { key.then_some(grey) };
                    let radius = if active && !primary { crate::face::SUNK } else { t.radius() };
                    return looks::Style {
                        background: ground.map(Background::Color),
                        text_color: if active && !primary { t.p.ink } else { ink },
                        border: border(t.p.ink, f32::from(key), radius),
                        shadow: Shadow::default(),
                        snap: true,
                    };
                }
                looks::Style {
                    background: back.map(Background::Color),
                    text_color: ink,
                    border: border(
                        if outlined && hovered { accent } else { t.line() },
                        if outlined { 1.0 } else { 0.0 },
                        t.radius(),
                    ),
                    shadow: Shadow::default(),
                    snap: true,
                }
            });
        if tip.is_empty() {
            return b.into();
        }
        tipped(l, b, tip)
    }
}

/// Whether everything has the light and dark edges of an old computer.
fn old() -> bool {
    crate::face::now() == crate::face::Face::Desktop
}

/// The box around a text field.
pub fn boxed<'a>(l: &Look, f: El<'a>) -> container::Container<'a, Message> {
    if old() {
        let line = border(l.p.ink, 2.0, crate::face::FIELD);
        let paper = l.p.paper;
        return container(f)
            .padding([0, 10])
            .height(36)
            .align_y(iced::Center)
            .style(move |_| fill_style(paper, line));
    }
    container(f).padding([0, 8]).height(36).align_y(iced::Center).style(plate(
        l.p.paper_lift,
        l.line(),
        l.radius(),
    ))
}
pub fn typed<'a>(l: &Look, content: impl Into<El<'a>>) -> El<'a> {
    if old() {
        // The dark edge of the field says enough.
        return content.into();
    }
    crate::widgets::ring(l.line_strong(), l.radius(), content).into()
}

fn usual_tip(icon: &str) -> Cow<'static, str> {
    use crate::keys::{hint, Act};
    let (what, act) = match icon {
        "shuffle" => ("Shuffle", Act::Shuffle),
        "previous" => ("Previous song", Act::Previous),
        "next" => ("Next song", Act::Next),
        "sidebar" => ("Navigation", Act::Sidebar),
        "arrow-left" => ("Back", Act::Back),
        "account" => return "Accounts".into(),
        "rail-collapse" => ("Collapse", Act::Sidebar),
        "chevron-right" => return "Hide this panel".into(),
        "mic" => ("Lyrics", Act::Lyrics),
        "queue" => ("Queue", Act::Queue),
        "expand" => ("Now Playing", Act::NowPlaying),
        "rail-expand" => ("Open full Duskytunes", Act::Mini),
        "more" => return "More".into(),
        _ => return "".into(),
    };
    hint(what, act).into()
}

pub fn tipped<'a>(l: &Look, what: impl Into<El<'a>>, tip: impl Into<String>) -> El<'a> {
    use iced::widget::tooltip;
    let words = super::float::tip(l, tip.into(), fs::XS);
    tooltip(what, words, tooltip::Position::Bottom)
        .gap(6)
        .delay(std::time::Duration::from_millis(450))
        .into()
}

pub fn tipped_above<'a>(l: &Look, what: impl Into<El<'a>>, tip: String) -> El<'a> {
    use iced::widget::tooltip;
    let words = super::float::tip(l, tip, fs::SM);
    tooltip(what, words, tooltip::Position::Top)
        .gap(8)
        .delay(std::time::Duration::from_millis(350))
        .into()
}

pub fn btn<'a>(
    l: &Look,
    name: Option<&'static str>,
    text: &str,
    primary: bool,
    msg: Message,
) -> El<'a> {
    sized_btn(l, name, text, primary, Some(msg), Length::Shrink)
}
pub fn wide_btn<'a>(
    l: &Look,
    name: Option<&'static str>,
    text: &str,
    primary: bool,
    msg: Message,
) -> El<'a> {
    sized_btn(l, name, text, primary, Some(msg), Fill)
}
pub fn maybe_btn<'a>(
    l: &Look,
    name: Option<&'static str>,
    text: &str,
    msg: Option<Message>,
) -> El<'a> {
    sized_btn(l, name, text, false, msg, Length::Shrink)
}
pub fn maybe_primary<'a>(
    l: &Look,
    name: Option<&'static str>,
    text: &str,
    msg: Option<Message>,
) -> El<'a> {
    sized_btn(l, name, text, true, msg, Length::Shrink)
}
fn sized_btn<'a>(
    l: &Look,
    name: Option<&'static str>,
    text: &str,
    primary: bool,
    msg: Option<Message>,
    w: Length,
) -> El<'a> {
    let t = l.t.clone();
    let (accent, on_it) = filled(l);
    let (old, grey) = (old(), super::faces::desktop::grey(l));
    let mut r = row![].spacing(8).align_y(iced::Center);
    if let Some(n) = name {
        r = r.push(icon(n, fs::MD));
    }
    r = r.push(label(text).size(fs::MD));
    button(center(r).width(w).height(Fill))
        .padding([0, 16])
        .width(w)
        .height(theme::size::CTL_H)
        .on_press_maybe(msg)
        .style(move |_, st| {
            let hovered = matches!(st, looks::Status::Hovered | looks::Status::Pressed);
            let pressed = st == looks::Status::Pressed;
            let back = match (primary, pressed, hovered) {
                (true, true, _) => Some(lighter(accent, 0.87)),
                (true, _, true) => Some(lighter(accent, 1.08)),
                (true, _, _) if st == looks::Status::Disabled => Some(alpha(accent, 0.5)),
                (true, _, _) => Some(accent),
                _ if old => Some(if hovered { theme::mix(grey, Color::WHITE, 0.14) } else { grey }),
                (_, true, _) => Some(t.tint16()),
                (_, _, true) => Some(t.tint10()),
                _ => None,
            };
            looks::Style {
                background: back.map(Background::Color),
                text_color: match (primary, st) {
                    (true, _) => on_it,
                    (_, looks::Status::Disabled) => alpha(t.p.ink, 0.45),
                    _ => t.p.ink,
                },
                border: border(
                    if hovered { accent } else { t.line() },
                    if primary && !old { 0.0 } else { 1.0 },
                    t.radius(),
                ),
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into()
}

pub fn toggle<'a>(l: &Look, on: bool, msg: Message) -> El<'a> {
    use crate::widgets::switch::{Inks, Switch};
    let inks = Inks {
        ink: l.p.ink,
        paper: if old() { super::faces::desktop::grey(l) } else { l.p.paper_lift },
        line: l.line(),
        tint: l.tint16(),
        accent: l.accent,
        on_accent: l.on_accent(l.accent),
        loud: crate::face::chord(&l.t, l.accent)[2],
    };
    Switch { on, inks, msg }.into()
}

pub fn pill<'a>(
    l: &Look,
    name: Option<&'static str>,
    text: &str,
    primary: bool,
    msg: Option<Message>,
) -> El<'a> {
    sized_pill(l, name, text, primary, msg, 20.0)
}
pub fn tight_pill<'a>(
    l: &Look,
    name: Option<&'static str>,
    text: &str,
    primary: bool,
    msg: Option<Message>,
) -> El<'a> {
    sized_pill(l, name, text, primary, msg, 12.0)
}
fn sized_pill<'a>(
    l: &Look,
    name: Option<&'static str>,
    text: &str,
    primary: bool,
    msg: Option<Message>,
    side: f32,
) -> El<'a> {
    let (t, hot) = (l.t.clone(), l.accent);
    let (accent, on_it) = filled(l);
    let (old, grey) = (old(), super::faces::desktop::grey(l));
    let mut r = row![].spacing(8).align_y(iced::Center);
    if let Some(n) = name {
        r = r.push(icon(n, fs::MD));
    }
    r = r.push(label(text).size(fs::SM));
    button(center(r).width(Length::Shrink).height(Fill))
        .padding([0.0, side])
        .height(40)
        .on_press_maybe(msg)
        .style(move |_, st| {
            let pressed = st == looks::Status::Pressed;
            let hovered = pressed || st == looks::Status::Hovered;
            let fade = if st == looks::Status::Disabled { 0.5 } else { 1.0 };
            let back = match (primary, pressed, hovered) {
                (true, true, _) => lighter(accent, 0.87),
                (true, _, true) => lighter(accent, 1.08),
                (true, ..) => alpha(accent, fade),
                _ if old => {
                    if hovered {
                        theme::mix(grey, Color::WHITE, 0.14)
                    } else {
                        grey
                    }
                }
                (_, true, _) => t.tint16(),
                (_, _, true) => t.tint5(),
                _ => Color::TRANSPARENT,
            };
            let ink = if primary {
                on_it
            } else if hovered && !old {
                hot
            } else {
                t.p.ink
            };
            looks::Style {
                background: Some(back.into()),
                text_color: alpha(ink, fade),
                border: border(
                    if hovered { accent } else { t.line() },
                    if primary && !old { 0.0 } else { 1.0 },
                    t.radius(),
                ),
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into()
}

pub fn chip<'a>(l: &Look, text: &str, active: bool, msg: Message) -> El<'a> {
    let t = l.t.clone();
    let (accent, on_it) = filled(l);
    let (old, grey) = (old(), super::faces::desktop::grey(l));
    button(center(label(text).size(fs::MD)).width(Length::Shrink).height(Fill))
        .padding([0, 16])
        .height(32)
        .on_press(msg)
        .style(move |_, st| {
            let hovered = matches!(st, looks::Status::Hovered | looks::Status::Pressed);
            if old {
                // The one that is taken stays pressed in.
                let radius = if active { crate::face::SUNK } else { crate::face::RAISED };
                let lit = theme::mix(grey, Color::WHITE, if active || hovered { 0.3 } else { 0.0 });
                return looks::Style {
                    background: Some(lit.into()),
                    text_color: t.p.ink,
                    border: border(t.p.ink, 1.0, radius),
                    shadow: Shadow::default(),
                    snap: true,
                };
            }
            looks::Style {
                background: if active { Some(accent) } else { hovered.then(|| t.tint10()) }
                    .map(Background::Color),
                text_color: if active {
                    on_it
                } else if hovered {
                    t.p.ink
                } else {
                    t.ink_muted()
                },
                border: border(if active || hovered { accent } else { t.line() }, 1.0, t.radius()),
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into()
}

pub fn row_btn<'a>(
    l: &Look,
    content: impl Into<El<'a>>,
    h: f32,
    base: Option<Color>,
    line: Option<Color>,
    msg: Message,
) -> El<'a> {
    let t = l.t.clone();
    let row = button(container(content).height(Fill).align_y(iced::Center))
        .padding(0)
        .width(Fill)
        .height(h)
        .on_press(msg)
        .style(move |_, _| looks::Style {
            background: base.map(Background::Color),
            text_color: t.p.ink,
            border: border(
                line.unwrap_or(Color::TRANSPARENT),
                if line.is_some() { 1.0 } else { 0.0 },
                t.radius(),
            ),
            shadow: Shadow::default(),
            snap: true,
        });
    hovered_row(l, row)
}

pub fn hovered_row<'a>(l: &Look, content: impl Into<El<'a>>) -> El<'a> {
    hovered(l, content).into()
}
/// The same, but the content does not move aside. `ends`: the corners of the panel around it.
/// `calm`: only what is on the row can be clicked.
pub fn firm_row<'a>(
    l: &Look,
    content: impl Into<El<'a>>,
    (above, below): (f32, f32),
    calm: bool,
) -> El<'a> {
    hovered(l, content).firm().ends(above, below).calm(calm).into()
}
fn hovered<'a>(l: &Look, content: impl Into<El<'a>>) -> crate::widgets::hover::Hover<'a, Message> {
    let look = crate::widgets::hover::Look {
        ground: l.p.paper,
        accent: l.accent,
        ink: l.p.ink,
        loud: crate::face::chord(&l.t, l.accent)[2],
        radius: l.radius(),
        ends: None,
    };
    crate::widgets::hover(look, content)
}

pub fn cover_key(app: &App, url: &str, px: f32) -> String {
    if url.starts_with("duskytunes-collage:") {
        return String::new();
    }
    // Arcade shows covers as large pixels, by drawing a tiny version without smoothing.
    let coarse = crate::face::now() == crate::face::Face::Arcade && px >= 60.0;
    crate::art::thumb(url, if coarse { 64.0 } else { px * app.density() })
}
/// The cover of the song that plays: its picture, whether that is only a stand-in of another size, and
/// a number for which cover it is.
pub fn cover_now(app: &App, name: &str, url: &str, px: f32) -> (Option<image::Handle>, bool, u64) {
    use std::hash::{Hash, Hasher};
    if !crate::widgets::cover::little(name) {
        crate::art::LARGE.store((px * app.density()) as u32, std::sync::atomic::Ordering::Relaxed);
    }
    let mut which = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut which);
    let own = app.art.get(&cover_key(app, url, px));
    let any = || app.art.any(url);
    let rough = own.is_none();
    let handle = own.or_else(any).map(|a| a.handle.clone());
    (handle.clone(), rough && handle.is_some(), which.finish())
}
fn cover_filter() -> image::FilterMethod {
    if crate::face::now() == crate::face::Face::Arcade {
        image::FilterMethod::Nearest
    } else {
        image::FilterMethod::Linear
    }
}

pub fn playing_cover<'a>(
    app: &App,
    name: &'static str,
    url: &str,
    px: f32,
    radius: impl Into<iced::border::Radius>,
) -> El<'a> {
    let pic = bare_cover(app, name, url, px, radius);
    if crate::widgets::cover::little(name) {
        return pic;
    }
    let w = if app.film.showing() { super::film::size(app, px).0 } else { px };
    super::film::switched(app, pic, w)
}
/// The same without the switch between cover and video.
pub fn bare_cover<'a>(
    app: &App,
    name: &'static str,
    url: &str,
    px: f32,
    radius: impl Into<iced::border::Radius>,
) -> El<'a> {
    use crate::widgets::cover::{little, travels};
    if app.film.showing() && !little(name) {
        let size = super::film::size(app, px);
        let radius = match crate::face::now() {
            crate::face::Face::Deco => radius.into(),
            crate::face::Face::Dither => super::faces::dither::corners(app, url, size.0),
            _ => super::film::round(app),
        };
        return super::film::cut_screen(app, name, url, size, radius);
    }
    let radius = match crate::face::now() {
        crate::face::Face::Dither => super::faces::dither::corners(app, url, px),
        _ => radius.into(),
    };
    let (handle, rough, which) = cover_now(app, name, url, px);
    let pic = crate::widgets::cover::Cover {
        name,
        base: match crate::face::now() {
            crate::face::Face::Scrapbook
            | crate::face::Face::Cards
            | crate::face::Face::Gallery
            | crate::face::Face::Pool
            | crate::face::Face::Departures
            | crate::face::Face::Piano
            | crate::face::Face::Summit => plain_art(app, url, px, radius, "music"),
            crate::face::Face::Dither => super::faces::dither::own(app, url, px),
            _ => artwork(app, url, px, radius, "music"),
        },
        handle,
        rough,
        which,
        radius,
        filter: cover_filter(),
        flies: travels(name) && (app.stage || app.theatre || app.route().media.scroll < 4.0),
        film: false,
    };
    pic.into()
}

/// Paler while it cannot be played because there is no internet.
pub fn reachable<'a>(app: &App, item: &serde_json::Value, el: impl Into<El<'a>>) -> El<'a> {
    crate::widgets::dim::dim(!app.pb.within_reach(item), el).into()
}

/// Only the picture, without a line around it, for what brings a frame of its own.
pub fn plain_art<'a>(
    app: &App,
    url: &str,
    px: f32,
    radius: impl Into<iced::border::Radius>,
    placeholder: &str,
) -> El<'a> {
    let src = cover_key(app, url, px);
    let radius = radius.into();
    if let Some(a) = app.art.get(&src) {
        let pic = image(a.handle.clone()).width(px).height(px).border_radius(radius);
        return crate::widgets::shown(&a.seen, pic.content_fit(iced::ContentFit::Cover)).into();
    }
    // In Gallery it lies on the white paper of a frame.
    let c = match crate::face::now() {
        crate::face::Face::Gallery => {
            let l = &app.look;
            alpha(crate::face::hall(l.p.paper, l.p.ink, l.accent).frame, 0.45)
        }
        crate::face::Face::Summit => alpha(app.look.p.ink, 0.42),
        crate::face::Face::Piano => alpha(app.look.p.ink, 0.42),
        crate::face::Face::Departures => alpha(Color::WHITE, 0.45),
        crate::face::Face::Pool => alpha(app.look.p.ink, 0.4),
        _ => alpha(Color::WHITE, 0.4),
    };
    let empty = container(icon(placeholder, (px * 0.36).round()).color(c)).center(px);
    // A plain towel, or the bare ground of a raft.
    let empty: El = match crate::face::now() {
        crate::face::Face::Piano | crate::face::Face::Summit => {
            // As a picture too, or the frames around it would lie below.
            let ground = theme::mix(app.look.p.paper, app.look.p.ink, 0.13);
            let ground = image(one_colour(ground)).width(px).height(px).border_radius(radius);
            iced::widget::stack![ground.content_fit(iced::ContentFit::Fill), empty].into()
        }
        crate::face::Face::Departures => {
            // As a picture too, for the labels that swing.
            let g = super::faces::departures::port(&app.look);
            let ground = image(one_colour(g.upper)).width(px).height(px).border_radius(radius);
            iced::widget::stack![ground.content_fit(iced::ContentFit::Fill), empty].into()
        }
        crate::face::Face::Pool => {
            // As a picture, because it is turned with what it lies on.
            let ground = crate::theme::mix(app.look.p.paper_lift, app.look.accent, 0.16);
            let ground = image(one_colour(ground)).width(px).height(px).border_radius(radius);
            iced::widget::stack![ground.content_fit(iced::ContentFit::Fill), empty].into()
        }
        _ => empty.into(),
    };
    if src.is_empty() {
        return empty;
    }
    let want = src.clone();
    sensor(empty).key(src).anticipate(200).on_show(move |_| Message::WantArt(want.clone())).into()
}
/// A picture that is only this colour. The last one is kept, or it would be sent again every time.
fn one_colour(c: Color) -> image::Handle {
    use std::cell::RefCell;
    thread_local! {
        static LAST: RefCell<Option<([u8; 4], image::Handle)>> = const { RefCell::new(None) };
    }
    let rgba = c.into_rgba8();
    LAST.with(|l| {
        let mut l = l.borrow_mut();
        match &*l {
            Some((of, pic)) if *of == rgba => pic.clone(),
            _ => {
                let pic = image::Handle::from_rgba(1, 1, rgba.to_vec());
                *l = Some((rgba, pic.clone()));
                pic
            }
        }
    })
}

pub fn artwork<'a>(
    app: &App,
    url: &str,
    px: f32,
    radius: impl Into<iced::border::Radius>,
    placeholder: &str,
) -> El<'a> {
    let l = &app.look;
    let radius = radius.into();
    if crate::face::now() == crate::face::Face::Scrapbook && px >= 30.0 {
        let round = radius.top_left >= px / 2.0 - 1.0;
        return super::faces::scrapbook::print(app, url, px, round, placeholder);
    }
    if crate::face::now() == crate::face::Face::Dither {
        let round = radius.top_left >= px / 2.0 - 1.0;
        return super::faces::dither::print(app, url, px, round, placeholder);
    }
    // Every larger cover has the edge of a card, except for people.
    if crate::face::now() == crate::face::Face::Cards
        && px >= 90.0
        && radius.top_left < px / 2.0 - 1.0
    {
        return super::faces::cards::cover(app, url, px, placeholder);
    }
    // And in a museum it hangs in a frame.
    if crate::face::now() == crate::face::Face::Gallery
        && px >= 90.0
        && radius.top_left < px / 2.0 - 1.0
    {
        return super::faces::gallery::print(app, url, px, placeholder);
    }
    if crate::face::now() == crate::face::Face::Pool
        && px >= 90.0
        && radius.top_left < px / 2.0 - 1.0
    {
        return super::faces::pool::print(app, url, px, placeholder);
    }
    if crate::face::now() == crate::face::Face::Summit
        && px >= 90.0
        && radius.top_left < px / 2.0 - 1.0
    {
        return super::faces::summit::print(app, url, px, placeholder);
    }
    if crate::face::now() == crate::face::Face::Piano
        && px >= 90.0
        && radius.top_left < px / 2.0 - 1.0
    {
        return super::faces::piano::print(app, url, px, placeholder);
    }
    if crate::face::now() == crate::face::Face::Departures
        && px >= 90.0
        && radius.top_left < px / 2.0 - 1.0
    {
        return super::faces::departures::print(app, url, px, placeholder);
    }
    let deco = crate::face::now() == crate::face::Face::Deco;
    let (radius, line) = match deco && px >= 30.0 && radius.top_left.abs() < 1.0e5 {
        // Eight sides for artists, a step in every corner for all others.
        true if radius.top_left >= px / 2.0 - 1.0 => ((-(px * 0.293).round()).into(), l.accent),
        true => (crate::face::steps((px * 0.07).round().max(3.0)).into(), alpha(l.accent, 0.6)),
        false if old() => (0.0.into(), alpha(l.p.ink, 0.55)),
        false => (radius, l.line_soft()),
    };
    let src = cover_key(app, url, px);
    match app.art.get(&src) {
        Some(a) => over(
            crate::widgets::shown(
                &a.seen,
                image(a.handle.clone())
                    .filter_method(cover_filter())
                    .width(px)
                    .height(px)
                    .content_fit(iced::ContentFit::Cover)
                    .border_radius(radius),
            ),
            container(space()).width(px).height(px).style(plate(Color::TRANSPARENT, line, radius)),
        ),
        None => {
            let plate = container(icon(placeholder, (px * 0.42).round()).color(l.ink_faint()))
                .center(px)
                .style(plate(l.p.paper_lift, line, radius));
            if src.is_empty() {
                return plate.into();
            }
            // Only fetched when it is on screen or about to be.
            let want = src.clone();
            sensor(plate)
                .key(src)
                .anticipate(200)
                .on_show(move |_| Message::WantArt(want.clone()))
                .into()
        }
    }
}

pub fn track<'a>(
    l: &Look,
    max: f64,
    value: f64,
    moved: impl Fn(f64) -> Message + 'a,
    done: Message,
) -> El<'a> {
    track_from(l, max, 0.0, value, moved, done)
}

pub fn track_from<'a>(
    l: &Look,
    max: f64,
    rest: f64,
    value: f64,
    moved: impl Fn(f64) -> Message + 'a,
    done: Message,
) -> El<'a> {
    crate::widgets::blade(max, value, moved, done, slider_inks(l)).rest(rest).into()
}
/// The key that opens all of a row, on the ground `inks` are made for.
pub fn further_in<'a>(
    about: crate::widgets::further::About,
    inks: crate::widgets::slider::Inks,
    msg: Message,
) -> El<'a> {
    use crate::face::{self as f, Face};
    let letters = match f::now() {
        Face::Lithic => (theme::bold(), fs::SM),
        Face::Minimal => (theme::ui(), 18.0),
        Face::Material => (f::FLEX_BOLD, 15.5),
        Face::Glass => (f::ROUND_BOLD, 15.5),
        Face::Magazine => (f::DIDONE_IT, 22.0),
        Face::Arcade => (f::PRESS, 13.0),
        Face::Comic => (f::BANG, 19.0),
        Face::Ink => (f::MINCHO_BOLD, 19.0),
        Face::Metro => (f::SIGNS_BOLD, 16.0),
        Face::Cosmos => (f::ORBIT, 18.0),
        Face::Scrapbook => (f::PEN, 36.0),
        Face::Deco => (f::DECO_BOLD, 18.0),
        Face::Desktop => (f::SYSTEM, 16.0),
        Face::Cinema => (f::TITLE, 23.0),
        Face::Summit => (f::TRAIL_BOLD, 15.5),
        Face::Piano => (f::SCORE_BOLD, 16.0),
        Face::Departures => (f::GATE_BOLD, 17.0),
        Face::Pool => (f::LANE_BOLD, 16.0),
        Face::Gallery => (f::LABEL_BOLD, 16.5),
        Face::Mercury => (f::SHADE_BOLD, 16.5),
        Face::Dither => (f::SHADE_BOLD, 16.5),
        Face::Blueprint => (f::PLAN_BOLD, 17.0),
        Face::Cards => (f::CARD, 17.0),
        Face::Prix => (f::RACE_BOLD, 18.5),
        Face::Chrono => (f::DIAL, 19.0),
    };
    crate::widgets::further::further(about, letters, inks, msg)
}
pub fn further<'a>(l: &Look, about: crate::widgets::further::About, msg: Message) -> El<'a> {
    further_in(about, slider_inks(l), msg)
}
pub fn slider_inks(l: &Look) -> crate::widgets::slider::Inks {
    let lithic = crate::face::now() == crate::face::Face::Lithic;
    crate::widgets::slider::Inks {
        accent: l.accent,
        on_accent: l.on_accent(l.accent),
        ink: l.p.ink,
        paper: match lithic {
            _ if old() => super::faces::desktop::grey(l),
            true => l.p.paper,
            false => l.p.paper_lift,
        },
        loud: crate::face::chord(&l.t, l.accent)[2],
    }
}

pub fn timeline(app: &App, height: f32) -> El<'_> {
    if let Some(own) = super::faces::own_timeline(app, height) {
        return own;
    }
    let l = &app.look;
    let pb = &app.pb;
    if pb.duration <= 0.0 {
        return track(l, 1.0, 0.0, Message::Seek, Message::SeekDone);
    }
    let offset = app.lyrics.offset_ms as f64;
    crate::widgets::frieze::Frieze {
        max: pb.duration,
        value: pb.shown_position().clamp(0.0, pb.duration),
        shape: app.strand.shape.clone(),
        height,
        pitch: if height > 40.0 { 5.0 } else { 4.0 },
        inks: crate::widgets::frieze::Inks {
            played: l.accent,
            ink: l.p.ink,
            rest: alpha(l.p.ink, if l.paper_dark() { 0.22 } else { 0.28 }),
            paper: l.p.paper_lift,
            line: l.line_strong(),
        },
        mirror: height > 40.0,
        moved: Box::new(Message::Seek),
        done: Message::SeekDone,
        tell: Box::new(move |s| {
            (crate::playback::fmt_time(s), app.lyrics.song.at(s * 1000.0 - offset))
        }),
    }
    .into()
}

pub fn field<'a>(
    l: &Look,
    id: &'static str,
    hint: &str,
    value: &str,
    size: f32,
    on: impl Fn(String) -> Message + 'a,
    submit: Message,
) -> El<'a> {
    field_in(l, id, hint, value, size, theme::ui(), on, submit)
}
#[allow(clippy::too_many_arguments)]
pub fn field_in<'a>(
    l: &Look,
    id: &'static str,
    hint: &str,
    value: &str,
    size: f32,
    font: iced::Font,
    on: impl Fn(String) -> Message + 'a,
    submit: Message,
) -> El<'a> {
    let t = l.t.clone();
    let accent = l.accent;
    let field = text_input(hint, value).id(id).on_input(on).on_submit(submit).padding(0).style(
        move |_, _| text_input::Style {
            background: Color::TRANSPARENT.into(),
            border: Border::default(),
            icon: t.ink_muted(),
            placeholder: t.ink_faint(),
            value: t.p.ink,
            selection: alpha(accent, 0.35),
        },
    );
    crate::widgets::keep(field, if value.is_empty() { hint } else { value }, font, size)
}

pub fn sentence(s: &str) -> String {
    if s.chars().any(char::is_lowercase) {
        return s.to_string();
    }
    let mut c = s.chars();
    c.next().map(|f| f.to_string() + &c.as_str().to_lowercase()).unwrap_or_default()
}

/// Words about something that is still on its way, with the sign the interface has for that.
pub fn busy<'a>(words: &str, c: Color) -> El<'a> {
    let words = label(words).size(fs::MD).color(c);
    row![icon("loading", 20.0).color(c), words].spacing(12).align_y(iced::Center).into()
}

pub fn eyebrow<'a>(s: &str, c: Color) -> El<'a> {
    label(s).size(fs::XS).color(c).into()
}

pub fn heading<'a>(l: &Look, name: Option<&str>, title: &str) -> El<'a> {
    let mut r = row![].spacing(10).align_y(iced::Center);
    if let Some(n) = name {
        r = r.push(icon(n, fs::LG).color(l.accent));
    }
    r.push(
        label(title).font(theme::display()).size(theme::head(fs::XL + 2.0)).color(l.p.ink).fill(),
    )
    .into()
}

pub fn explicit<'a>(l: &Look) -> El<'a> {
    container(label("E").size(fs::XS).line_height(1.0).color(l.ink_muted()))
        .center(16)
        .style(plate(Color::TRANSPARENT, l.ink_faint(), -3.0))
        .into()
}

pub fn pad(top: f32, right: f32, bottom: f32, left: f32) -> Padding {
    Padding { top, right, bottom, left }
}

pub fn over<'a>(base: impl Into<El<'a>>, top: impl Into<El<'a>>) -> El<'a> {
    stack![base.into(), top.into()].into()
}
