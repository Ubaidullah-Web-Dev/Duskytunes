//! Shared pieces: IconButton, Btn, Chip, Artwork, Slider, hairlines, headings (client/components).

use crate::app::{App, Message};
use crate::theme::{self, alpha, fs, Theme};
use crate::widgets::{button, icon, label};
use iced::widget::{
    button as looks, center, container, image, row, sensor, space, stack, text_input,
};
use iced::{Background, Border, Color, Element, Fill, Length, Padding, Shadow};

pub type El<'a> = Element<'a, Message>;

/// The colours a view needs, copied out of the app so style closures can own them.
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
    // The ordinary line is as heavy as the interface draws its lines.
    let width = if width == 1.0 { crate::face::now().line() } else { width };
    Border { color, width, radius: radius.into() }
}

pub fn fill_style(bg: impl Into<Background>, b: Border) -> container::Style {
    container::Style { background: Some(bg.into()), border: b, ..Default::default() }
}

/// A filled, bordered box style.
pub fn plate(
    bg: Color,
    line: Color,
    radius: impl Into<iced::border::Radius>,
) -> impl Fn(&iced::Theme) -> container::Style {
    let radius = radius.into();
    move |_| fill_style(bg, border(line, 1.0, radius))
}

/// A filled box without a border.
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

pub fn hline<'a>(c: Color) -> El<'a> {
    container(space()).width(Fill).height(1).style(bg(c)).into()
}
pub fn vline<'a>(c: Color, h: impl Into<Length>) -> El<'a> {
    container(space()).width(1).height(h).style(bg(c)).into()
}

fn lighter(c: Color, k: f32) -> Color {
    Color { r: (c.r * k).min(1.0), g: (c.g * k).min(1.0), b: (c.b * k).min(1.0), a: c.a }
}

/// IconButton.qml.
pub struct IconBtn {
    pub icon: &'static str,
    pub size: f32,
    pub diameter: f32,
    pub active: bool,
    pub primary: bool,
    pub outlined: bool,
    pub color: Option<Color>,
    /// A primary button's own fill (a card's play button wears the accent).
    pub fill: Option<Color>,
    /// On a plate of its own even at rest.
    pub plated: bool,
    /// Wider than it is high.
    pub width: Option<f32>,
    pub tip: &'static str,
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
        tip: "",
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
    /// Shown after the pointer rests on it.
    pub fn tip(mut self, s: &'static str) -> Self {
        self.tip = s;
        self
    }
    /// `None` disables the button.
    pub fn on<'a>(self, l: &Look, msg: Option<Message>) -> El<'a> {
        let (t, accent) = (l.t.clone(), l.accent);
        let (active, primary, outlined, plated, fixed) =
            (self.active, self.primary, self.outlined, self.plated, self.color);
        let bone = self.fill.unwrap_or(l.accent);
        let on_bone = l.on_accent(bone);
        let tip = if self.tip.is_empty() { usual_tip(self.icon) } else { self.tip };
        let b = button(center(icon(self.icon, self.size)))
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

/// A text box that lights its edge while it is typed in.
pub fn typed<'a>(l: &Look, content: impl Into<El<'a>>) -> El<'a> {
    crate::widgets::ring(l.line_strong(), l.radius(), content).into()
}

/// What an icon button does, with its key where it has one.
fn usual_tip(icon: &str) -> &'static str {
    match icon {
        "shuffle" => "Shuffle \u{b7} S",
        "previous" => "Previous track \u{b7} P",
        "next" => "Next track \u{b7} N",
        "sidebar" => "Navigation \u{b7} B",
        "arrow-left" => "Back",
        "account" => "Accounts",
        "rail-collapse" => "Collapse \u{b7} B",
        "chevron-right" => "Hide this panel",
        "mic" => "Lyrics \u{b7} Y",
        "queue" => "Queue \u{b7} Q",
        "expand" => "Now Playing \u{b7} E",
        "rail-expand" => "Open full Duskytunes \u{b7} I",
        "more" => "More",
        _ => "",
    }
}

/// A few words under the thing the pointer rests on.
pub fn tipped<'a>(l: &Look, what: impl Into<El<'a>>, tip: impl Into<String>) -> El<'a> {
    use iced::widget::tooltip;
    let words = container(label(tip).size(fs::XS).color(l.p.ink)).padding([4, 8]).style(plate(
        l.p.paper_lift,
        l.line_strong(),
        l.radius(),
    ));
    tooltip(what, words, tooltip::Position::Bottom)
        .gap(6)
        .delay(std::time::Duration::from_millis(450))
        .into()
}

/// The same above it, for what sits at the window's foot.
pub fn tipped_above<'a>(l: &Look, what: impl Into<El<'a>>, tip: String) -> El<'a> {
    use iced::widget::tooltip;
    let words = container(label(tip).size(fs::SM).color(l.p.ink)).padding([6, 10]).style(plate(
        l.p.paper_lift,
        l.line_strong(),
        l.radius(),
    ));
    tooltip(what, words, tooltip::Position::Top)
        .gap(8)
        .delay(std::time::Duration::from_millis(350))
        .into()
}

/// Btn.qml: a 36 px text button, bone-filled when primary.
pub fn btn<'a>(
    l: &Look,
    name: Option<&'static str>,
    text: &str,
    primary: bool,
    msg: Message,
) -> El<'a> {
    sized_btn(l, name, text, primary, Some(msg), Length::Shrink)
}
/// The same, as wide as its column.
pub fn wide_btn<'a>(
    l: &Look,
    name: Option<&'static str>,
    text: &str,
    primary: bool,
    msg: Message,
) -> El<'a> {
    sized_btn(l, name, text, primary, Some(msg), Fill)
}
/// A plain button that `None` greys out.
pub fn maybe_btn<'a>(
    l: &Look,
    name: Option<&'static str>,
    text: &str,
    msg: Option<Message>,
) -> El<'a> {
    sized_btn(l, name, text, false, msg, Length::Shrink)
}
/// A bone button that `None` greys out.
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
    let accent = l.accent;
    let on_it = l.on_accent(accent);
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
                    if primary { 0.0 } else { 1.0 },
                    t.radius(),
                ),
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into()
}

/// Toggle.qml.
pub fn toggle<'a>(l: &Look, on: bool, msg: Message) -> El<'a> {
    use crate::widgets::switch::{Look as Face, Switch};
    let t = &l.t;
    Switch {
        on,
        off_look: Face { ground: t.tint16(), line: t.line(), knob: t.p.ink },
        on_look: Face { ground: l.accent, line: l.accent, knob: l.on_accent(l.accent) },
        radius: t.radius(),
        msg,
    }
    .into()
}

/// Pill.qml: 40 px, small text, faded when disabled.
pub fn pill<'a>(
    l: &Look,
    name: Option<&'static str>,
    text: &str,
    primary: bool,
    msg: Option<Message>,
) -> El<'a> {
    sized_pill(l, name, text, primary, msg, 20.0)
}
/// The same for a card, where two must share a narrow row.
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
    let (t, accent) = (l.t.clone(), l.accent);
    let on_it = l.on_accent(accent);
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
                (_, true, _) => t.tint16(),
                (_, _, true) => t.tint5(),
                _ => Color::TRANSPARENT,
            };
            let ink = if primary {
                on_it
            } else if hovered {
                accent
            } else {
                t.p.ink
            };
            looks::Style {
                background: Some(back.into()),
                text_color: alpha(ink, fade),
                border: border(
                    if hovered { accent } else { t.line() },
                    if primary { 0.0 } else { 1.0 },
                    t.radius(),
                ),
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into()
}

/// Chip.qml.
pub fn chip<'a>(l: &Look, text: &str, active: bool, msg: Message) -> El<'a> {
    let t = l.t.clone();
    let accent = l.accent;
    let on_it = l.on_accent(accent);
    button(center(label(text).size(fs::MD)).width(Length::Shrink).height(Fill))
        .padding([0, 16])
        .height(32)
        .on_press(msg)
        .style(move |_, st| {
            let hovered = matches!(st, looks::Status::Hovered | looks::Status::Pressed);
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

/// A row-shaped button: transparent until hovered.
pub fn row_btn<'a>(
    l: &Look,
    content: impl Into<El<'a>>,
    h: f32,
    base: Option<Color>,
    line: Option<Color>,
    msg: Message,
) -> El<'a> {
    let t = l.t.clone();
    button(container(content).height(Fill).align_y(iced::Center))
        .padding(0)
        .width(Fill)
        .height(h)
        .on_press(msg)
        .style(move |_, st| looks::Style {
            background: base
                .or(matches!(st, looks::Status::Hovered | looks::Status::Pressed)
                    .then(|| t.tint5()))
                .map(Background::Color),
            text_color: t.p.ink,
            border: border(
                line.unwrap_or(Color::TRANSPARENT),
                if line.is_some() { 1.0 } else { 0.0 },
                t.radius(),
            ),
            shadow: Shadow::default(),
            snap: true,
        })
        .into()
}

/// Content that lights up under the pointer without being a button itself.
pub fn hovered_row<'a>(l: &Look, content: impl Into<El<'a>>) -> El<'a> {
    let t = l.t.clone();
    let glow =
        button(space().width(Fill).height(Fill)).width(Fill).height(Fill).style(move |_, _| {
            looks::Style {
                background: Some(t.tint5().into()),
                border: border(Color::TRANSPARENT, 0.0, t.radius()),
                ..looks::Style::default()
            }
        });
    crate::widgets::reveal(content, glow).into()
}

/// The address a cover is known by at the size it is drawn in.
pub fn cover_key(app: &App, url: &str, px: f32) -> String {
    if url.starts_with("duskytunes-collage:") {
        return String::new();
    }
    // In the arcade a cover is a picture in large pixels: a small one, shown as it is.
    let coarse = crate::face::now() == crate::face::Face::Arcade && px >= 60.0;
    crate::art::thumb(url, if coarse { 64.0 } else { px * app.density() })
}
fn cover_filter() -> image::FilterMethod {
    if crate::face::now() == crate::face::Face::Arcade {
        image::FilterMethod::Nearest
    } else {
        image::FilterMethod::Linear
    }
}

/// The cover of what plays, in one of the places (`cover::FRONT`, `cover::BAR`) it travels between.
pub fn playing_cover<'a>(
    app: &App,
    name: &'static str,
    url: &str,
    px: f32,
    radius: impl Into<iced::border::Radius>,
) -> El<'a> {
    use crate::widgets::cover::BAR;
    if app.film.showing() && name != BAR {
        let (w, h) = super::film::size(app, px);
        return super::film::switched(app, super::film::screen(app, name, url, w, h), w);
    }
    let radius = radius.into();
    let pic = crate::widgets::cover::Cover {
        name,
        base: artwork(app, url, px, radius, "music"),
        handle: app.art.get(&cover_key(app, url, px)).map(|a| a.handle.clone()),
        radius,
        filter: cover_filter(),
        flies: name != crate::widgets::cover::MINI
            && (app.stage || app.theatre || app.route().media.scroll < 4.0),
        film: false,
    };
    if name == BAR {
        pic.into()
    } else {
        super::film::switched(app, pic, px)
    }
}

/// Artwork.qml: a rounded cover over a plate with a placeholder glyph while it loads.
pub fn artwork<'a>(
    app: &App,
    url: &str,
    px: f32,
    radius: impl Into<iced::border::Radius>,
    placeholder: &str,
) -> El<'a> {
    let l = &app.look;
    let radius = radius.into();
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
            container(space()).width(px).height(px).style(plate(
                Color::TRANSPARENT,
                l.line_soft(),
                radius,
            )),
        ),
        None => {
            let plate = container(icon(placeholder, (px * 0.42).round()).color(l.ink_faint()))
                .center(px)
                .style(plate(l.p.paper_lift, l.line_soft(), radius));
            if src.is_empty() {
                return plate.into();
            }
            // Fetched when it scrolls into view (or is about to).
            let want = src.clone();
            sensor(plate)
                .key(src)
                .anticipate(200)
                .on_show(move |_| Message::WantArt(want.clone()))
                .into()
        }
    }
}

/// The seek and volume bar.
pub fn track<'a>(
    l: &Look,
    max: f64,
    value: f64,
    moved: impl Fn(f64) -> Message + 'a,
    done: Message,
) -> El<'a> {
    track_from(l, max, 0.0, value, moved, done)
}

/// A value that goes both ways from where it rests.
pub fn track_from<'a>(
    l: &Look,
    max: f64,
    rest: f64,
    value: f64,
    moved: impl Fn(f64) -> Message + 'a,
    done: Message,
) -> El<'a> {
    let rail = alpha(l.p.ink, if l.paper_dark() { 0.18 } else { 0.24 });
    crate::widgets::blade(max, value, moved, done, (l.accent, rail, l.p.ink)).rest(rest).into()
}

/// The timeline of what plays, `height` tall. Tall ones stand on a ground that mirrors them.
pub fn timeline(app: &App, height: f32) -> El<'_> {
    let l = &app.look;
    let pb = &app.pb;
    // A station has no end.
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

/// A bare text field; the caller draws the box.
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
/// The same in type of its own.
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
    text_input(hint, value)
        .id(id)
        .on_input(on)
        .on_submit(submit)
        .padding(0)
        .size(size)
        .font(font)
        .style(move |_, _| text_input::Style {
            background: Color::TRANSPARENT.into(),
            border: Border::default(),
            icon: t.ink_muted(),
            placeholder: t.ink_faint(),
            value: t.p.ink,
            selection: alpha(accent, 0.35),
        })
        .into()
}

/// "NOW PLAYING" as "Now playing": capitals all through are for names only.
pub fn sentence(s: &str) -> String {
    if s.chars().any(char::is_lowercase) {
        return s.to_string();
    }
    let mut c = s.chars();
    c.next().map(|f| f.to_string() + &c.as_str().to_lowercase()).unwrap_or_default()
}

/// A small quiet line over or beside something.
pub fn eyebrow<'a>(s: &str, c: Color) -> El<'a> {
    label(s).size(fs::XS).color(c).into()
}

/// A shelf's title.
pub fn heading<'a>(l: &Look, name: Option<&str>, title: &str) -> El<'a> {
    let mut r = row![].spacing(10).align_y(iced::Center);
    if let Some(n) = name {
        r = r.push(icon(n, fs::LG).color(l.accent));
    }
    r.push(label(title).font(theme::display()).size(fs::XL + 2.0).color(l.p.ink).fill()).into()
}

/// The small "E" box on explicit tracks.
pub fn explicit<'a>(l: &Look) -> El<'a> {
    container(label("E").size(fs::XS).line_height(1.0).color(l.ink_muted()))
        .center(16)
        .style(plate(Color::TRANSPARENT, l.ink_faint(), -3.0))
        .into()
}

pub fn pad(top: f32, right: f32, bottom: f32, left: f32) -> Padding {
    Padding { top, right, bottom, left }
}

/// `base` with a 2nd element pinned over it.
pub fn over<'a>(base: impl Into<El<'a>>, top: impl Into<El<'a>>) -> El<'a> {
    stack![base.into(), top.into()].into()
}
