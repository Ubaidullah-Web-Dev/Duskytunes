//! LyricsPanel.qml: lines that follow the music, word by word where the timing is known.

use super::frame::vscroll;
use super::kit::*;
use crate::app::{text, App, Message};
use crate::theme::{self, alpha, fs};
use crate::widgets::{icon, label};
use iced::advanced::widget::operation::{Operation, Outcome, Scrollable};
use iced::advanced::widget::Id;
use iced::widget::{column, container, mouse_area, row, space, stack, text as para};
use iced::{Center, Color, Fill, Rectangle, Vector};
use serde_json::Value;
use std::time::{Duration, Instant};

pub const SCROLL: &str = "lyrics";
const ACTIVE: &str = "lyrics-active";
const FIRST: &str = "lyrics-first";
/// Room above the first line and below the last, as a part of the view.
const MARGIN: f32 = 0.34;
const GLIDE: Duration = Duration::from_millis(260);
/// How long scrolling by hand holds the view before it follows again.
pub const HOLD: Duration = Duration::from_secs(5);

/// How long scroll reports after opening are the list settling, not a hand.
const SETTLE: Duration = Duration::from_millis(400);

#[derive(Default)]
pub struct Lyrics {
    /// The track these are for.
    pub id: String,
    pub data: Option<Value>,
    pub loading: bool,
    pub offset_ms: i64,
    pub active: Option<usize>,
    /// When the daemon last said where playback is.
    pub heard: Option<Instant>,
    pub held: Option<Instant>,
    pub glide: Option<(f32, f32, Instant)>,
    pub scroll: f32,
    /// Where our own scrolling put the view: anything else is the user's hand.
    pub expected: f32,
    /// Just opened: go straight to the right place, without a glide.
    pub unplaced: bool,
    /// When that was: the list still reports where it was for a moment.
    pub placed: Option<Instant>,
}

impl Lyrics {
    pub fn lines(&self) -> &[Value] {
        self.data
            .as_ref()
            .and_then(|d| d.get("lines"))
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
    fn flag(&self, k: &str) -> bool {
        self.data.as_ref().and_then(|d| d.get(k)).and_then(Value::as_bool).unwrap_or(false)
    }
    pub fn synced(&self) -> bool {
        self.flag("synced")
    }
    pub fn worded(&self) -> bool {
        self.synced() && self.lines().iter().any(|l| !words(l).is_empty())
    }
    /// Is a view at `y` where the user put it, not us?
    pub fn by_hand(&self, y: f32) -> bool {
        let settling = self.unplaced || self.placed.is_some_and(|t| t.elapsed() < SETTLE);
        !settling && self.glide.is_none() && (y - self.expected).abs() > 2.0
    }
    /// The glide's offset now, and whether it is over.
    pub fn glide_at(&self, now: Instant) -> Option<(f32, bool)> {
        let (from, to, start) = self.glide?;
        let t = (now.saturating_duration_since(start).as_secs_f32() / GLIDE.as_secs_f32()).min(1.0);
        Some((from + (to - from) * (1.0 - (1.0 - t).powi(3)), t >= 1.0))
    }
}

pub fn words(line: &Value) -> &[Value] {
    line.get("words").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
}
pub fn time_ms(line: &Value) -> Option<f64> {
    line.get("time_ms").and_then(Value::as_f64)
}

/// The last timed line that has started.
pub fn active_line(lines: &[Value], pos_ms: f64) -> Option<usize> {
    lines
        .iter()
        .enumerate()
        .filter_map(|(i, l)| Some((i, time_ms(l)?)))
        .take_while(|(_, t)| *t <= pos_ms)
        .last()
        .map(|(i, _)| i)
}

/// Finds where the active line is, and the offset that centres it.
pub struct Centre {
    view: Option<Rectangle>,
    line: Option<Rectangle>,
    first: Option<Rectangle>,
    content: f32,
}
pub fn centre() -> Centre {
    Centre { view: None, line: None, first: None, content: 0.0 }
}
impl Operation<f32> for Centre {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<f32>)) {
        operate(self);
    }
    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&Id::new(ACTIVE)) {
            self.line = Some(bounds);
        }
        if id == Some(&Id::new(FIRST)) {
            self.first = Some(bounds);
        }
    }
    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        _: Vector,
        _: &mut dyn Scrollable,
    ) {
        if id == Some(&Id::new(SCROLL)) {
            self.view = Some(bounds);
            self.content = content.height;
        }
    }
    fn finish(&self) -> Outcome<f32> {
        let Some(v) = self.view else { return Outcome::None };
        // Before the singing starts, the first line sits at the top.
        let y = match (self.line, self.first) {
            (Some(l), _) => l.center_y() - v.y - v.height / 2.0,
            (_, Some(f)) => f.y - v.y,
            _ => return Outcome::None,
        };
        Outcome::Some(y.clamp(0.0, (self.content - v.height).max(0.0)))
    }
}

/// The height LyricsPanel has in the side panel.
pub fn panel_height(app: &App) -> f32 {
    app.size.height - theme::size::TITLE_BAR_H - 44.0 - theme::size::PLAYER_BAR_H - 40.0
}

/// Where the lines are: how large they sing, and only the panel has a footer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sing {
    Panel,
    Focus,
    Mini,
}

/// `view_h` is roughly the height the lines get; Focus sings larger and drops the footer.
pub fn view(app: &App, view_h: f32, sing: Sing) -> El<'_> {
    let focus = sing == Sing::Focus;
    let l = &app.look;
    let ly = &app.lyrics;
    let now = app.pb.now.as_ref();
    let get = |k: &str| now.map(|n| text(n, k)).unwrap_or_default();
    let mono = |s: &str| label(s).font(theme::MONO).size(fs::XS).tracking(1.2).color(l.ink_faint());
    if ly.loading {
        return container(
            column![
                mono("// RESOLVING LYRICS"),
                label(get("title")).size(fs::MD).color(l.p.ink),
                label(get("artists")).size(fs::SM).color(l.ink_muted())
            ]
            .spacing(4)
            .padding([0, 16]),
        )
        .center(Fill)
        .into();
    }
    let instrumental = ly.flag("instrumental");
    if instrumental || ly.lines().is_empty() {
        let (title, sub) = match (now.is_some(), instrumental) {
            (false, _) => ("Nothing is playing.", String::new()),
            (_, true) => (
                "Instrumental track.",
                "There are no vocal lines to follow for this recording.".into(),
            ),
            _ => (
                "No lyrics found for this track.",
                format!("{} \u{b7} {}", get("title"), get("artists")),
            ),
        };
        let mut c = column![
            icon("mic", fs::XL).color(l.ink_faint()),
            label(title).size(fs::MD).color(l.p.ink),
            para(sub).size(fs::SM).color(l.ink_muted()).center()
        ]
        .spacing(6)
        .align_x(Center);
        if now.is_some() && !instrumental {
            c = c.push(btn(l, Some("loading"), "Retry lookup", false, Message::LyricsRetry));
        }
        return container(c).padding(16).center(Fill).into();
    }

    let view_h = view_h.max(100.0);
    let pitch = if focus { 56.0 } else { 46.0 };
    let pos = app.lyric_pos_ms();
    let readings = ly.lines().iter().any(|x| !text(x, "romanized").is_empty());
    let mut col = column![space().height(view_h * MARGIN)].width(Fill);
    for (i, line) in ly.lines().iter().enumerate() {
        let on = ly.active == Some(i);
        let past = ly.active.is_some_and(|a| i < a);
        // Lines fade with distance from the one being sung; reading by hand shows them all.
        let fade = match ly.active {
            Some(a) if ly.held.is_none() => {
                1.0 - ((i.abs_diff(a) as f32 * pitch / view_h).min(1.0)).powf(0.45)
            }
            // Nothing sung yet: they fade with distance from the middle of the view.
            None if ly.held.is_none() => {
                let y = view_h * MARGIN + (i as f32 + 0.5) * pitch - ly.scroll;
                1.0 - ((y - view_h / 2.0).abs() / view_h).min(1.0).powf(0.45)
            }
            _ => 0.85,
        };
        let base = match (ly.synced(), on, past) {
            (false, ..) => l.p.ink,
            (_, true, _) => l.accent,
            (_, _, true) => l.ink_faint(),
            _ => l.ink_muted(),
        };
        let tone = |c: Color| alpha(c, c.a * fade.max(0.06));
        let size = match (on, focus) {
            (true, true) => fs::TITLE,
            (true, false) | (false, true) => fs::XL,
            _ => fs::LG,
        };
        let big = |s: String, c: Color| {
            para(s).font(theme::DISPLAY).size(size).line_height(1.48).color(c)
        };
        let ws = words(line);
        let sung: El = if on && !ws.is_empty() {
            let at = ws
                .iter()
                .rposition(|w| w.get("start_ms").and_then(Value::as_f64).unwrap_or(0.0) <= pos);
            row(ws.iter().enumerate().map(|(k, w)| {
                let c = match at {
                    Some(a) if k == a => l.accent,
                    Some(a) if k < a => l.p.ink,
                    _ => alpha(l.ink_muted(), 0.72),
                };
                big(text(w, "text").trim_end().to_string(), c).into()
            }))
            .spacing(4)
            .wrap()
            .into()
        } else {
            let s = text(line, "text");
            big(if s.is_empty() { "\u{266a}".into() } else { s.into() }, tone(base))
                .width(Fill)
                .into()
        };
        let mut c = column![sung].spacing(2).width(Fill);
        if !text(line, "romanized").is_empty() {
            c = c.push(
                para(text(line, "romanized"))
                    .size(fs::SM)
                    .color(tone(alpha(base, 0.72)))
                    .width(Fill),
            );
        }
        if !text(line, "translation").is_empty() {
            c = c.push(
                para(text(line, "translation")).size(fs::SM).color(tone(l.ink_muted())).width(Fill),
            );
        }
        let gap = if readings { 8.0 } else { 4.0 };
        // A reading column: never wider than 560, in the middle.
        let mut boxed = container(container(c).max_width(560))
            .padding(pad(gap, 16.0, gap, 16.0))
            .center_x(Fill);
        if on {
            boxed = boxed.id(ACTIVE);
        } else if i == 0 {
            boxed = boxed.id(FIRST);
        }
        col = col.push(match time_ms(line).filter(|_| ly.synced()) {
            Some(t) => mouse_area(boxed)
                .on_press(Message::LyricsSeek(t))
                .interaction(iced::mouse::Interaction::Pointer)
                .into(),
            None => El::from(boxed),
        });
    }
    let list = vscroll(l, SCROLL, col.push(space().height(view_h * MARGIN)))
        .on_scroll(|v| Message::LyricsScrolled(v.absolute_offset().y));
    let hint: El = if ly.held.is_some() && ly.active.is_some() {
        let pill = container(
            label("CURRENT LINE").font(theme::MONO).size(fs::XS).tracking(1.2).color(l.p.ink_dim),
        )
        .padding([0, 8])
        .center_y(28)
        .style(plate(l.p.paper_lift, l.line_strong(), 14.0));
        container(mouse_area(pill).on_press(Message::LyricsFollow)).center_x(Fill).padding(8).into()
    } else {
        space().into()
    };

    if sing != Sing::Panel {
        return stack![list, hint].width(Fill).height(Fill).into();
    }
    let source = ly.data.as_ref().map(|d| text(d, "source")).unwrap_or_default();
    let credit = match source {
        "" => String::new(),
        s if s.starts_with("Source:") => s.to_uppercase(),
        s => format!("LYRICS FROM {}", s.to_uppercase()),
    };
    let mut foot = row![label(credit)
        .font(theme::MONO)
        .size(fs::MICRO)
        .tracking(1.4)
        .color(l.ink_faint())
        .fill()]
    .spacing(4)
    .align_y(Center);
    if ly.synced() {
        let nudge = |s: &str, d: i64| {
            let t = label(s).font(theme::MONO).size(fs::MICRO).color(l.p.ink_dim);
            row_btn(l, container(t).center_x(Fill), 24.0, None, None, Message::LyricsNudge(d))
        };
        foot = foot
            .push(
                label(format!("Timing {}", offset(ly.offset_ms)))
                    .font(theme::MONO)
                    .size(fs::MICRO)
                    .color(l.ink_faint()),
            )
            .push(container(nudge("\u{2212}0.5", -500)).width(34))
            .push(container(nudge("Reset", 0)).width(40))
            .push(container(nudge("+0.5", 500)).width(34));
    }
    column![
        stack![list, hint].width(Fill).height(Fill),
        hline(l.line_soft()),
        container(foot).padding([8, 12])
    ]
    .into()
}

fn offset(ms: i64) -> String {
    match ms {
        0 => "0.0s".into(),
        _ => format!("{}{:.1}s", if ms > 0 { "+" } else { "" }, ms as f64 / 1000.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn the_line_being_sung() {
        let l =
            [json!({ "time_ms": 1000 }), json!({ "text": "untimed" }), json!({ "time_ms": 3000 })];
        assert_eq!(active_line(&l, 500.0), None);
        assert_eq!(active_line(&l, 1000.0), Some(0));
        assert_eq!(active_line(&l, 2999.0), Some(0));
        assert_eq!(active_line(&l, 9e9), Some(2));
    }
    #[test]
    fn opening_the_list_is_not_scrolling_by_hand() {
        let mut ly = Lyrics { expected: 200.0, unplaced: true, ..Lyrics::default() };
        assert!(!ly.by_hand(0.0));
        (ly.unplaced, ly.placed) = (false, Some(Instant::now()));
        assert!(!ly.by_hand(0.0));
        ly.placed = Instant::now().checked_sub(SETTLE);
        assert!(ly.by_hand(0.0) && !ly.by_hand(201.0));
    }
    #[test]
    fn a_glide_ends_where_it_should() {
        let t = Instant::now();
        let ly = Lyrics { glide: Some((0.0, 100.0, t)), ..Lyrics::default() };
        assert_eq!(ly.glide_at(t), Some((0.0, false)));
        let (mid, done) = ly.glide_at(t + GLIDE / 2).unwrap();
        assert!(mid > 50.0 && mid < 100.0 && !done);
        assert_eq!(ly.glide_at(t + GLIDE * 2), Some((100.0, true)));
    }
}
