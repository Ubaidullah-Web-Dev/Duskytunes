//! MiniPlayer.qml in a window of its own: drag it anywhere, resize it from any edge. It has three
//! arrangements: the QML card, a tall one with the cover on top, and a slim bar.

use super::kit::*;
use crate::app::{App, Message};
use crate::playback::{fmt_time, Track};
use crate::theme::{self, alpha, fs};
use crate::widgets::{icon, label};
use iced::widget::canvas::{Canvas, Frame, Geometry, Path, Program, Stroke};
use iced::widget::{column, container, image, mouse_area, opaque, row, space, stack};
use iced::{
    border::Radius, gradient, mouse, window, Center, Color, Fill, Point, Rectangle, Renderer, Size,
    Task,
};
use serde_json::json;

pub const DEFAULT: Size = Size::new(724.0, 356.0);
pub const MIN: Size = Size::new(300.0, 84.0);

/// Whether a size is one a mini player was dragged to. Larger ones came from a tiling compositor.
pub fn sane(s: Size) -> bool {
    (MIN.width..=1100.0).contains(&s.width) && (MIN.height..=760.0).contains(&s.height)
}
const ROUND: f32 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Now,
    Lyrics,
    Queue,
}

pub struct Mini {
    pub id: window::Id,
    pub size: Size,
    pub view: View,
    /// It floats at its own size: from here on its size and place are the user's doing.
    pub settled: bool,
    /// Where the cover was pressed: moving from here drags the window, letting go plays or pauses.
    grab: Option<Option<Point>>,
}

impl Mini {
    pub fn new(id: window::Id, size: Size) -> Mini {
        Mini { id, size, view: View::Now, settled: false, grab: None }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum M {
    Toggle,
    Tab(View),
    Press,
    Move(Point),
    Release,
    Drag,
    Resize(window::Direction),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    Card,
    Tall,
    Bar,
}

fn shape(s: Size) -> Shape {
    if s.height < 220.0 {
        Shape::Bar
    } else if s.width < 520.0 {
        Shape::Tall
    } else {
        Shape::Card
    }
}

impl App {
    pub fn mini(&mut self, m: M) -> Task<Message> {
        if let M::Toggle = m {
            return if self.mini.is_some() { self.present() } else { self.shrink() };
        }
        let Some(w) = &mut self.mini else { return Task::none() };
        match m {
            M::Tab(v) => {
                w.view = v;
                self.fresh_lyrics();
            }
            M::Press => w.grab = Some(None),
            M::Move(p) => match w.grab {
                Some(None) => w.grab = Some(Some(p)),
                Some(Some(from)) if from.distance(p) > 4.0 => {
                    w.grab = None;
                    return window::drag(w.id);
                }
                _ => {}
            },
            M::Release if w.grab.take().is_some() => {
                self.request("toggle_pause", json!({}), crate::app::Pending::Report)
            }
            M::Drag => return window::drag(w.id),
            M::Resize(d) => return window::drag_resize(w.id, d),
            M::Toggle | M::Release => {}
        }
        Task::none()
    }
}

/// The cover, filling `w` by `h`, dark towards the bottom where words go over it.
fn cover(app: &App, w: f32, h: f32, corners: Radius, shade: bool) -> El<'_> {
    let l = &app.look;
    let url = app.pb.now.as_ref().map(|n| Track(n).thumbnail()).unwrap_or_default();
    let src = crate::art::thumb(&url, 480.0);
    let plate = move |c: Color| {
        move |_: &iced::Theme| fill_style(c, iced::Border { radius: corners, ..Default::default() })
    };
    let pic: El = match app.art.get(&src) {
        Some(a) => {
            // Pictures round all four corners alike: draw past the square edge and cut there.
            let (iw, ih) = (
                if corners.top_right == 0.0 { w + ROUND } else { w },
                if corners.bottom_left == 0.0 { h + ROUND } else { h },
            );
            let pic = image(a.handle.clone())
                .width(iw)
                .height(ih)
                .content_fit(iced::ContentFit::Cover)
                .border_radius(ROUND);
            container(crate::widgets::shown(&a.seen, pic)).width(w).height(h).clip(true).into()
        }
        None => {
            let empty = container(icon("music", 40.0f32.min(h * 0.4)).color(l.ink_faint()))
                .center_x(w)
                .center_y(h)
                .style(plate(l.p.paper_lift));
            if src.is_empty() {
                empty.into()
            } else {
                iced::widget::sensor(empty)
                    .key(src.clone())
                    .on_show(move |_| Message::WantArt(src.clone()))
                    .into()
            }
        }
    };
    if !shade {
        return pic;
    }
    let dark = gradient::Linear::new(iced::Radians(std::f32::consts::PI))
        .add_stop(0.3, alpha(Color::BLACK, 0.01))
        .add_stop(1.0, alpha(Color::BLACK, 0.72));
    let dark = container(space()).width(w).height(h).style(move |_| {
        fill_style(
            gradient::Gradient::from(dark),
            iced::Border { radius: corners, ..Default::default() },
        )
    });
    over(pic, dark)
}

fn draggable<'a>(content: impl Into<El<'a>>) -> El<'a> {
    mouse_area(content)
        .on_press(Message::Mini(M::Press))
        .on_move(|p| Message::Mini(M::Move(p)))
        .on_release(Message::Mini(M::Release))
        .on_right_press(Message::NowMenu)
        .interaction(mouse::Interaction::Pointer)
        .into()
}

/// Buttons over an area that otherwise moves the window.
fn handle<'a>(content: impl Into<El<'a>>) -> El<'a> {
    mouse_area(content)
        .on_press(Message::Mini(M::Drag))
        .interaction(mouse::Interaction::Grab)
        .into()
}

fn words(app: &App) -> (String, String, &'static str) {
    match &app.pb.now {
        Some(n) => (Track(n).title(), Track(n).artists(), crate::ids::source_glyph(&Track(n).id())),
        None => ("Nothing playing".into(), "Duskytunes is ready".into(), ""),
    }
}

fn artist_line<'a>(app: &App, size: f32, c: Color) -> El<'a> {
    let (_, artists, glyph) = words(app);
    let mut r = row![].spacing(5).align_y(Center);
    if !glyph.is_empty() {
        r = r.push(icon(glyph, 14.0).color(c));
    }
    r.push(label(artists).size(size).color(c).fill()).into()
}

fn mono(s: impl Into<String>, c: Color) -> crate::widgets::label::Label {
    label(s).font(theme::MONO).size(8.0).tracking(0.8).color(c)
}

fn like(app: &App) -> Option<El<'_>> {
    let id = app.pb.now.as_ref().map(|n| Track(n).id())?;
    (crate::ids::provider_of(&id) == "youtube").then(|| {
        ib("heart")
            .size(16.0)
            .dia(32.0)
            .active(app.pb.rating == "like")
            .on(&app.look, Some(Message::ToggleLike))
    })
}

fn transport(app: &App, all: bool) -> El<'_> {
    let (l, pb) = (&app.look, &app.pb);
    let call = |m: &'static str| Some(Message::Call(m, json!({})));
    let b = |n: &'static str| ib(n).size(16.0).dia(32.0);
    let mut r = row![].spacing(if all { 7 } else { 4 }).align_y(Center);
    if all {
        r = r.push(b("shuffle").active(pb.shuffle).on(l, call("toggle_shuffle")));
    }
    r = r
        .push(b("previous").on(l, call("prev_track")))
        .push(b(if pb.paused { "play" } else { "pause" }).primary().on(l, call("toggle_pause")))
        .push(b("next").on(l, call("next_track")));
    if all {
        r = r.push(
            b(if pb.repeat == "one" { "repeat-one" } else { "repeat" })
                .active(pb.repeat != "off")
                .on(l, Some(Message::CycleRepeat)),
        );
    }
    r.into()
}

fn volume(app: &App, slider: bool) -> El<'_> {
    let l = &app.look;
    let v = app.pb.volume;
    let mut r = row![ib(if v <= 0.0 { "volume-mute" } else { "volume" })
        .size(16.0)
        .dia(32.0)
        .on(l, Some(Message::ToggleMute))]
    .spacing(6)
    .align_y(Center);
    if slider {
        r = r.push(
            container(track(l, 100.0, v, 12.0, Message::Volume, Message::VolumeDone)).width(96),
        );
    }
    r.into()
}

fn seek(app: &App) -> El<'_> {
    let (l, pb) = (&app.look, &app.pb);
    row![
        mono(fmt_time(pb.shown_position()), l.ink_faint()).width(36),
        track(l, pb.duration.max(1.0), pb.shown_position(), 12.0, Message::Seek, Message::SeekDone),
        mono(fmt_time(pb.duration), l.ink_faint()).width(36).align_right()
    ]
    .spacing(10)
    .align_y(Center)
    .height(36)
    .into()
}

fn tabs(app: &App, view: View) -> El<'_> {
    let l = &app.look;
    let tab = |v: View, name: &'static str| -> El<'_> {
        let on = view == v;
        let glyph = icon(name, 16.0).color(if on { l.p.ink } else { l.ink_faint() });
        let mark = container(space())
            .width(10)
            .height(2)
            .style(plate_bare(if on { alpha(l.p.ink, 0.78) } else { Color::TRANSPARENT }, 1.0));
        let face = stack![
            container(glyph).center(Fill),
            container(mark).center_x(Fill).height(Fill).align_y(iced::Bottom).padding(4)
        ];
        container(row_btn(
            l,
            face,
            34.0,
            on.then_some(l.p.paper_lift),
            on.then(|| l.line()),
            Message::Mini(M::Tab(v)),
        ))
        .width(38)
        .into()
    };
    container(
        row![tab(View::Now, "music"), tab(View::Lyrics, "mic"), tab(View::Queue, "queue")]
            .spacing(7),
    )
    .padding(3)
    .height(40)
    .style(plate(alpha(l.p.paper_lift, 0.78), l.line_soft(), 12.0))
    .into()
}

/// What the lyrics and queue tabs show, `h` tall.
fn panel(app: &App, view: View, h: f32) -> El<'_> {
    let l = &app.look;
    let pb = &app.pb;
    let left = pb.queue_items.len().saturating_sub(pb.current_index + 1);
    let (name, tail) = if view == View::Lyrics {
        ("// LYRICS", "AUTO FOLLOW".to_string())
    } else {
        ("// QUEUE", format!("{left} NEXT"))
    };
    let head = container(
        row![mono(name, l.ink_faint()), space::horizontal(), mono(tail, alpha(l.ink_faint(), 0.5))]
            .align_y(Center),
    )
    .padding([0, 5])
    .height(27);
    let body: El = if view == View::Lyrics {
        super::lyrics::view(app, h - 38.0, super::lyrics::Sing::Mini)
    } else {
        const H: f32 = 52.0;
        let shown = super::tracks::window(pb.queue_items.len(), H, app.queue_scroll, h);
        let mut list = column![space().height(shown.start as f32 * H)];
        for i in shown.clone() {
            let t = Track(&pb.queue_items[i]);
            let on = i == pb.current_index;
            let r = row![
                artwork(app, &t.thumbnail(), 40.0, l.radius(), "music"),
                column![
                    label(t.title()).size(fs::SM).color(if on { l.accent } else { l.p.ink }).fill(),
                    label(t.artists()).size(fs::XS).color(l.ink_muted()).fill()
                ]
                .width(Fill),
                label(t.duration()).font(theme::MONO).size(fs::MICRO).color(l.ink_faint())
            ]
            .spacing(8)
            .align_y(Center);
            let base = on.then(|| l.tint5());
            list = list.push(row_btn(
                l,
                container(r).padding([0, 6]),
                H,
                base,
                None,
                Message::Call("play_index", json!({ "index": i })),
            ));
        }
        let list = list.push(space().height((pb.queue_items.len() - shown.end) as f32 * H));
        super::frame::vscroll(l, "queue", list)
            .on_scroll(|v| Message::QueueScrolled(v.absolute_offset().y))
            .into()
    };
    container(column![head, body]).padding(pad(8.0, 0.0, 3.0, 0.0)).height(Fill).into()
}

pub fn view<'a>(app: &'a App, m: &'a Mini) -> El<'a> {
    let l = &app.look;
    let (w, h) = (m.size.width, m.size.height);
    let body = match shape(m.size) {
        Shape::Card => card(app, m, w, h),
        Shape::Tall => tall(app, m, w, h),
        Shape::Bar => bar(app, w, h),
    };
    let base = container(body).width(Fill).height(Fill).style(plate_bare(l.p.paper, ROUND));
    let line = container(space()).width(Fill).height(Fill).style(plate(
        Color::TRANSPARENT,
        alpha(l.p.ink, 0.14),
        ROUND,
    ));
    let menu = super::overlay::menu_only(app, m.size);
    let all = stack![base, line, edges(l), menu].width(Fill).height(Fill);
    crate::widgets::press(
        app.pressed.clone(),
        crate::widgets::wheel(app.prefs.scroll_factor(), all),
    )
    .into()
}

/// MiniPlayer.qml.
fn card<'a>(app: &'a App, m: &Mini, w: f32, h: f32) -> El<'a> {
    let l = &app.look;
    let art_w = (w * 232.0 / 724.0).round().min(h).max(180.0);
    let white = |a: f32| alpha(Color::WHITE, a);
    let badge = container(mono(if app.playing() { "// LIVE" } else { "// PAUSED" }, white(0.88)))
        .padding([0, 8])
        .center_y(20)
        .style(plate(Color::from_rgba8(7, 7, 8, 0.48), white(0.18), 10.0));
    let (title, _, _) = words(app);
    let on_art = column![
        badge,
        space::vertical(),
        label(title.clone()).size(14.0).color(Color::WHITE).fill(),
        artist_line(app, 10.0, white(0.70))
    ]
    .spacing(5);
    let left_round = Radius { top_left: ROUND, bottom_left: ROUND, ..Radius::default() };
    let on_art = container(on_art).padding(pad(15.0, 17.0, 18.0, 17.0)).width(art_w).height(h);
    let art = draggable(over(cover(app, art_w, h, left_round, true), on_art));

    let roomy = w - art_w >= 420.0;
    let mut head = row![].spacing(14).align_y(Center);
    if roomy {
        let dash = container(space()).width(17).height(1).style(bg(alpha(l.p.ink_dim, 0.58)));
        head = head.push(
            row![dash, label("DUSKYTUNES").size(8.0).tracking(1.35).color(l.p.ink_dim)]
                .spacing(8)
                .align_y(Center),
        );
    }
    let mut ends = row![].spacing(6).align_y(Center);
    if let Some(b) = like(app) {
        ends = ends.push(b);
    }
    let ends =
        ends.push(ib("rail-expand").size(16.0).dia(32.0).on(l, Some(Message::Mini(M::Toggle))));
    let head =
        head.push(space::horizontal()).push(tabs(app, m.view)).push(space::horizontal()).push(ends);
    let head = column![
        handle(container(head).height(53).padding(pad(0.0, 0.0, 9.0, 0.0)).align_y(Center)),
        hline(l.line_soft())
    ];

    let foot = row![
        transport(app, w - art_w >= 330.0),
        space::horizontal(),
        volume(app, w - art_w >= 400.0)
    ]
    .align_y(Center);
    let foot = column![
        hline(l.line_soft()),
        container(foot).height(65).padding(pad(11.0, 0.0, 0.0, 0.0)).align_y(Center)
    ];
    let mid_h = h - 24.0 - 54.0 - 66.0;
    let mid: El = if m.view == View::Now {
        let name = column![
            label(title).font(theme::DISPLAY).size(29.0).color(l.p.ink).fill(),
            artist_line(app, 11.0, l.ink_muted())
        ]
        .spacing(8);
        let next = app
            .pb
            .queue_items
            .get(app.pb.current_index + 1)
            .map(|n| format!("NEXT \u{b7} {}", Track(n).title()));
        let next = row![
            icon("queue", 12.0).color(l.ink_faint()),
            mono(next.unwrap_or("QUEUE \u{b7} END".into()), l.ink_faint()).fill()
        ]
        .spacing(7)
        .height(30)
        .align_y(Center);
        let mut c =
            column![handle(container(name).padding([0, 4]).center_y(Fill).width(Fill)), seek(app)];
        if mid_h >= 130.0 {
            c = c.push(next);
        }
        c.into()
    } else {
        panel(app, m.view, mid_h)
    };
    let main = column![head, container(mid).height(Fill).width(Fill), foot];
    row![art, container(main).padding(pad(11.0, 18.0, 13.0, 19.0)).width(Fill).height(Fill)].into()
}

fn tall<'a>(app: &'a App, m: &Mini, w: f32, h: f32) -> El<'a> {
    let l = &app.look;
    let foot_h = 156.0;
    let top_h = h - foot_h;
    let (title, _, _) = words(app);
    let top_round = Radius { top_left: ROUND, top_right: ROUND, ..Radius::default() };
    let mut ends = row![].spacing(4).align_y(Center);
    if let Some(b) = like(app) {
        ends = ends.push(b);
    }
    let ends =
        ends.push(ib("rail-expand").size(16.0).dia(32.0).on(l, Some(Message::Mini(M::Toggle))));
    let head = |on: bool| {
        let plate = plate_bare(if on { alpha(l.p.paper, 0.55) } else { Color::TRANSPARENT }, 12.0);
        container(
            row![tabs(app, m.view), space::horizontal(), container(ends).padding(4).style(plate)]
                .align_y(Center),
        )
        .padding(10)
    };
    let top: El = if m.view == View::Now {
        over(
            draggable(cover(app, w, top_h, top_round, false)),
            if top_h >= 90.0 { El::from(head(true)) } else { space().into() },
        )
    } else {
        column![
            handle(head(false).width(Fill)),
            container(panel(app, m.view, top_h - 60.0)).padding([0, 14])
        ]
        .height(top_h)
        .into()
    };
    let name = column![
        label(title).size(fs::MD).color(l.p.ink).fill(),
        artist_line(app, 11.0, l.ink_muted())
    ]
    .spacing(3);
    let foot = column![
        handle(container(name).width(Fill).padding(pad(12.0, 0.0, 4.0, 0.0))),
        seek(app),
        row![transport(app, w >= 330.0), space::horizontal(), volume(app, w >= 420.0)]
            .align_y(Center)
    ]
    .spacing(4);
    column![top, container(foot).padding([0, 16]).height(foot_h).width(Fill)].into()
}

fn bar(app: &App, w: f32, h: f32) -> El<'_> {
    let l = &app.look;
    let (title, _, _) = words(app);
    let left_round = Radius { top_left: ROUND, bottom_left: ROUND, ..Radius::default() };
    let art_w = h.min(w * 0.36);
    let name = column![
        label(title).size(fs::MD).color(l.p.ink).fill(),
        artist_line(app, 11.0, l.ink_muted())
    ]
    .spacing(3);
    let two = h >= 128.0;
    let mut tail = row![transport(app, w >= 560.0)].spacing(4).align_y(Center);
    if two {
        tail = tail.push(space::horizontal());
    }
    if w >= 470.0 {
        tail = tail.push(volume(app, w >= 620.0));
    }
    let tail =
        tail.push(ib("rail-expand").size(16.0).dia(32.0).on(l, Some(Message::Mini(M::Toggle))));
    let name = handle(container(name).width(Fill).center_y(if two { iced::Shrink } else { Fill }));
    let col = if two {
        column![name, seek(app), tail].spacing(4)
    } else {
        column![
            row![name, tail].spacing(8).align_y(Center).height(Fill),
            container(seek(app)).height(20).align_y(Center)
        ]
    };
    let main = container(col).padding(pad(8.0, 14.0, 8.0, 14.0)).width(Fill).center_y(Fill);
    row![draggable(cover(app, art_w, h, left_round, false)), main].into()
}

/// Thin strips along the border that resize the window, and a mark in the corner to say so.
fn edges<'a>(l: &Look) -> El<'a> {
    use window::Direction as D;
    const E: f32 = 6.0;
    let grab = |w: iced::Length, h: iced::Length, d: D, i: mouse::Interaction| -> El<'a> {
        opaque(
            mouse_area(container(space()).width(w).height(h))
                .on_press(Message::Mini(M::Resize(d)))
                .interaction(i),
        )
    };
    let (e, fill) = (iced::Length::Fixed(E), Fill);
    let (we, ns) =
        (mouse::Interaction::ResizingHorizontally, mouse::Interaction::ResizingVertically);
    let (nwse, nesw) =
        (mouse::Interaction::ResizingDiagonallyDown, mouse::Interaction::ResizingDiagonallyUp);
    let c = iced::Length::Fixed(14.0);
    let mark = Canvas::new(Corner(alpha(l.p.ink, 0.35))).width(14).height(14);
    let corner = over(mark, grab(c, c, D::SouthEast, nwse));
    column![
        row![
            grab(c, e, D::NorthWest, nwse),
            grab(fill, e, D::North, ns),
            grab(c, e, D::NorthEast, nesw)
        ],
        row![grab(e, fill, D::West, we), space::horizontal(), grab(e, fill, D::East, we)]
            .height(Fill),
        row![grab(c, e, D::SouthWest, nesw), grab(fill, e, D::South, ns), corner]
            .align_y(iced::Bottom),
    ]
    .into()
}

struct Corner(Color);
impl Program<Message> for Corner {
    type State = ();
    fn draw(
        &self,
        _: &(),
        r: &Renderer,
        _: &iced::Theme,
        b: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut f = Frame::new(r, b.size());
        for d in [4.0, 7.5] {
            let s = Stroke::default().with_color(self.0).with_width(1.0);
            f.stroke(
                &Path::line(
                    Point::new(b.width - 4.0 - d, b.height - 4.0),
                    Point::new(b.width - 4.0, b.height - 4.0 - d),
                ),
                s,
            );
        }
        vec![f.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_rearranges_as_it_is_resized() {
        assert_eq!(shape(DEFAULT), Shape::Card);
        assert_eq!(shape(Size::new(340.0, 480.0)), Shape::Tall);
        assert_eq!(shape(MIN), Shape::Bar);
        assert!(sane(DEFAULT) && sane(MIN) && !sane(Size::new(1728.0, 972.0)));
        assert_eq!(shape(Size::new(700.0, 120.0)), Shape::Bar);
    }
}
