//! Shared pieces: IconButton, Btn, Chip, Artwork, Slider, hairlines, headings (client/components).

use crate::app::{App, Message};
use crate::theme::{self, alpha, fs, Theme};
use crate::widgets::{icon, label};
use iced::widget::{
    button, center, container, image, row, sensor, slider, space, stack, text_input,
};
use iced::{gradient, Background, Border, Color, Element, Fill, Length, Padding, Shadow};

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

pub fn border(color: Color, width: f32, radius: f32) -> Border {
    Border { color, width, radius: radius.into() }
}

pub fn fill_style(bg: impl Into<Background>, b: Border) -> container::Style {
    container::Style { background: Some(bg.into()), border: b, ..Default::default() }
}

/// A filled, bordered box style.
pub fn plate(bg: Color, line: Color, radius: f32) -> impl Fn(&iced::Theme) -> container::Style {
    move |_| fill_style(bg, border(line, 1.0, radius))
}

/// A filled box without a border.
pub fn plate_bare(bg: Color, radius: f32) -> impl Fn(&iced::Theme) -> container::Style {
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
        let (active, primary, outlined, fixed) =
            (self.active, self.primary, self.outlined, self.color);
        let bone = self.fill.unwrap_or(l.p.bone);
        let tip = if self.tip.is_empty() { usual_tip(self.icon) } else { self.tip };
        let b = button(center(icon(self.icon, self.size)))
            .padding(0)
            .width(self.diameter)
            .height(self.diameter)
            .on_press_maybe(msg)
            .style(move |_, st| {
                let hovered = matches!(st, button::Status::Hovered | button::Status::Pressed);
                let pressed = st == button::Status::Pressed;
                let ink = if primary {
                    t.p.ink_on_bone
                } else if st == button::Status::Disabled {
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
                    Some(t.tint10())
                } else {
                    None
                };
                button::Style {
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
pub fn tipped<'a>(l: &Look, what: impl Into<El<'a>>, tip: &'a str) -> El<'a> {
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
            let hovered = matches!(st, button::Status::Hovered | button::Status::Pressed);
            let pressed = st == button::Status::Pressed;
            let back = match (primary, pressed, hovered) {
                (true, true, _) => Some(lighter(t.p.bone, 0.87)),
                (true, _, true) => Some(lighter(t.p.bone, 1.08)),
                (true, _, _) if st == button::Status::Disabled => Some(alpha(t.p.bone, 0.5)),
                (true, _, _) => Some(t.p.bone),
                (_, true, _) => Some(t.tint16()),
                (_, _, true) => Some(t.tint10()),
                _ => None,
            };
            button::Style {
                background: back.map(Background::Color),
                text_color: match (primary, st) {
                    (true, _) => t.p.ink_on_bone,
                    (_, button::Status::Disabled) => alpha(t.p.ink, 0.45),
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
    let t = l.t.clone();
    let knob = container(space())
        .width(18)
        .height(18)
        .style(plate_bare(if on { t.p.ink_on_bone } else { t.p.ink }, 9.0));
    let side = if on { iced::Right } else { iced::Left };
    button(container(knob).width(Fill).height(Fill).align_x(side).align_y(iced::Center))
        .padding([0, 3])
        .width(44)
        .height(24)
        .on_press(msg)
        .style(move |_, _| button::Style {
            background: Some(if on { t.p.sun } else { t.tint16() }.into()),
            text_color: t.p.ink,
            border: border(if on { t.p.sun } else { t.line() }, 1.0, t.radius()),
            shadow: Shadow::default(),
            snap: true,
        })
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
            let pressed = st == button::Status::Pressed;
            let hovered = pressed || st == button::Status::Hovered;
            let fade = if st == button::Status::Disabled { 0.5 } else { 1.0 };
            let back = match (primary, pressed, hovered) {
                (true, true, _) => lighter(t.p.bone, 0.87),
                (true, _, true) => lighter(t.p.bone, 1.08),
                (true, ..) => alpha(t.p.bone, fade),
                (_, true, _) => t.tint16(),
                (_, _, true) => t.tint5(),
                _ => Color::TRANSPARENT,
            };
            let ink = if primary {
                t.p.ink_on_bone
            } else if hovered {
                accent
            } else {
                t.p.ink
            };
            button::Style {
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
    button(center(label(text).size(fs::MD)).width(Length::Shrink).height(Fill))
        .padding([0, 16])
        .height(32)
        .on_press(msg)
        .style(move |_, st| {
            let hovered = matches!(st, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: if active { Some(t.p.bone) } else { hovered.then(|| t.tint10()) }
                    .map(Background::Color),
                text_color: if active {
                    t.p.ink_on_bone
                } else if hovered {
                    t.p.ink
                } else {
                    t.ink_muted()
                },
                border: border(
                    if active {
                        t.p.bone
                    } else if hovered {
                        accent
                    } else {
                        t.line()
                    },
                    1.0,
                    t.radius(),
                ),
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
        .style(move |_, st| button::Style {
            background: base
                .or(matches!(st, button::Status::Hovered | button::Status::Pressed)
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
    let glow = container(space()).width(Fill).height(Fill).style(plate_bare(l.tint5(), l.radius()));
    iced::widget::hover(content, glow)
}

/// Artwork.qml: a rounded cover over a plate with a placeholder glyph while it loads.
pub fn artwork<'a>(app: &App, url: &str, px: f32, radius: f32, placeholder: &str) -> El<'a> {
    let l = &app.look;
    let src = if url.starts_with("duskytunes-collage:") {
        String::new()
    } else {
        crate::art::thumb(url, px * 2.0)
    };
    match app.art.get(&src) {
        Some(a) => over(
            crate::widgets::shown(
                &a.seen,
                image(a.handle.clone())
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

/// Slider.qml: a 2 px track; the knob shows on hover.
pub fn track<'a>(
    l: &Look,
    max: f64,
    value: f64,
    knob: f32,
    moved: impl Fn(f64) -> Message + 'a,
    done: Message,
) -> El<'a> {
    let (accent, rail) = (l.accent, l.line_strong());
    slider(0.0..=max.max(0.001), value.clamp(0.0, max.max(0.001)), moved)
        .step(max.max(0.001) / 1000.0)
        .on_release(done)
        .height(knob + 8.0)
        .style(move |_, st| slider::Style {
            rail: slider::Rail {
                backgrounds: (accent.into(), rail.into()),
                width: 2.0,
                border: border(Color::TRANSPARENT, 0.0, 1.0),
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Circle {
                    radius: if matches!(st, slider::Status::Active) { 0.0 } else { knob / 2.0 },
                },
                background: accent.into(),
                border_width: 0.0,
                border_color: Color::TRANSPARENT,
            },
        })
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
    let t = l.t.clone();
    let accent = l.accent;
    text_input(hint, value)
        .id(id)
        .on_input(on)
        .on_submit(submit)
        .padding(0)
        .size(size)
        .font(theme::UI)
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

/// The tracked mono label ("NOW PLAYING").
pub fn eyebrow<'a>(s: &str, c: Color) -> El<'a> {
    label(s).font(theme::MONO).size(fs::MICRO).tracking(1.4).color(c).into()
}

/// SectionHeading.qml with its leading icon.
pub fn heading<'a>(l: &Look, name: Option<&str>, title: &str, mark: &str) -> El<'a> {
    let (a, b) = (l.line(), l.line_soft());
    let line = container(space()).width(Fill).height(1).style(move |_| {
        let g = gradient::Linear::new(iced::Radians(std::f32::consts::FRAC_PI_2))
            .add_stop(0.0, a)
            .add_stop(0.7, b)
            .add_stop(1.0, alpha(b, 0.0));
        fill_style(g, Border::default())
    });
    let mut r = row![].spacing(8).align_y(iced::Center);
    if let Some(n) = name {
        r = r.push(icon(n, fs::MD).color(l.ink_muted()));
    }
    let mut inner =
        row![label(title).size(fs::LG).color(l.p.ink), line].spacing(12).align_y(iced::Center);
    if l.decor_rich && !mark.is_empty() {
        inner = inner.push(label(mark).size(fs::SM).color(l.ink_faint()));
    }
    r.push(inner).into()
}

/// The small "E" box on explicit tracks.
pub fn explicit<'a>(l: &Look) -> El<'a> {
    container(label("E").size(fs::XS).line_height(1.0).color(l.ink_muted()))
        .center(16)
        .style(plate(Color::TRANSPARENT, l.ink_faint(), 4.0))
        .into()
}

pub fn pad(top: f32, right: f32, bottom: f32, left: f32) -> Padding {
    Padding { top, right, bottom, left }
}

/// `base` with a 2nd element pinned over it.
pub fn over<'a>(base: impl Into<El<'a>>, top: impl Into<El<'a>>) -> El<'a> {
    stack![base.into(), top.into()].into()
}
