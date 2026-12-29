//! The mini player window. Lithic's has three layouts: wide, tall and a slim bar.

use super::kit::*;
use crate::app::{App, Message};
use crate::face::{self, Face};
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

pub fn usual() -> Size {
    super::faces::mini_size()
}
pub fn keys() -> (&'static str, &'static str) {
    if face::now() == Face::Lithic {
        ("miniWidth", "miniHeight")
    } else {
        ("faceMiniWidth", "faceMiniHeight")
    }
}

/// Only sizes the user could have dragged it to. Larger ones came from a tiling window manager.
pub fn sane(s: Size) -> bool {
    (MIN.width..=1100.0).contains(&s.width) && (MIN.height..=760.0).contains(&s.height)
}
const ROUND: f32 = -14.0;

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
    pub settled: bool,
    /// Where the cover was pressed. Moving from here drags the window, letting go plays or pauses.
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

/// How tall a song in the queue is.
const ROW: f32 = 52.0;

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
                self.lyrics.held = false;
                if v == View::Queue {
                    // The song that plays, with the one before it still in sight.
                    let above = self.pb.current_index.saturating_sub(1) as f32;
                    let y = above
                        * if face::now() == Face::Lithic {
                            ROW
                        } else {
                            super::faces::small::MINI_ROW
                        };
                    let to = iced::widget::scrollable::AbsoluteOffset { x: 0.0, y };
                    return iced::widget::operation::scroll_to("queue", to);
                }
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

fn cover(app: &App, w: f32, h: f32, corners: Radius, shade: bool) -> El<'_> {
    let l = &app.look;
    let url = app.pb.now.as_ref().map(|n| Track(n).thumbnail()).unwrap_or_default();
    if app.film.showing() {
        let name = crate::widgets::cover::MINI;
        return super::film::screen(app, name, &url, w, h);
    }
    let src = crate::art::thumb(&url, w.max(h) * app.density());
    let plate = move |c: Color| {
        move |_: &iced::Theme| fill_style(c, iced::Border { radius: corners, ..Default::default() })
    };
    let pic: El = match app.art.get(&src) {
        Some(a) => {
            // iced can only round all four corners alike, so draw past the edge and cut it off.
            let (iw, ih) = (
                if corners.top_right == 0.0 { w - ROUND } else { w },
                if corners.bottom_left == 0.0 { h - ROUND } else { h },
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

pub fn draggable<'a>(content: impl Into<El<'a>>) -> El<'a> {
    mouse_area(content)
        .on_press(Message::Mini(M::Press))
        .on_move(|p| Message::Mini(M::Move(p)))
        .on_release(Message::Mini(M::Release))
        .on_right_press(Message::NowMenu)
        .interaction(mouse::Interaction::Pointer)
        .into()
}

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

fn artist_middle<'a>(app: &App, size: f32, c: Color) -> El<'a> {
    let (_, artists, glyph) = words(app);
    let mut r = row![].spacing(5).align_y(Center);
    if !glyph.is_empty() {
        r = r.push(icon(glyph, 14.0).color(c));
    }
    container(r.push(label(artists).size(size).color(c))).center_x(Fill).into()
}

fn centred<'a>(middle: El<'a>, right: El<'a>) -> El<'a> {
    let side = container(right).width(Fill).align_x(iced::Right).center_y(36);
    stack![side, container(middle).center_x(Fill).center_y(36)].into()
}

fn mono(s: impl Into<String>, c: Color) -> crate::widgets::label::Label {
    label(s).font(theme::mono()).size(fs::MICRO).color(c)
}

fn like(app: &App) -> Option<El<'_>> {
    let id = app.pb.now.as_ref().map(|n| Track(n).id())?;
    (crate::ids::provider_of(&id) == "youtube").then(|| {
        like_btn(&id, app.pb.rating == "like")
            .size(16.0)
            .dia(32.0)
            .on(&app.look, Some(Message::ToggleLike))
    })
}

/// Cover or video. A button among the others: on a cover this small the usual switch would lie on top
/// of them.
fn film(app: &App) -> Option<El<'_>> {
    app.film.there().then(|| {
        ib("film")
            .size(16.0)
            .dia(32.0)
            .active(app.film.showing())
            .tip(crate::keys::hint("Video", crate::keys::Act::Video))
            .on(&app.look, Some(Message::Film(super::film::F::Toggle)))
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
        r = r.push(container(track(l, 100.0, v, Message::Volume, Message::VolumeDone)).width(96));
    }
    r.into()
}

fn seek(app: &App) -> El<'_> {
    let (l, pb) = (&app.look, &app.pb);
    row![
        mono(fmt_time(pb.shown_position()), l.ink_faint()).width(36),
        timeline(app, 24.0),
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
        let glyph = icon(name, 16.0).color(if on { l.p.ink } else { l.ink_muted() });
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
    .style(plate(alpha(l.p.paper_lift, 0.88), l.line_soft(), -10.0))
    .into()
}

fn panel(app: &App, view: View, h: f32) -> El<'_> {
    let l = &app.look;
    let pb = &app.pb;
    let left = pb.queue_items.len().saturating_sub(pb.current_index + 1);
    let (name, tail) = if view == View::Lyrics {
        ("Lyrics", "Auto follow".to_string())
    } else {
        ("Queue", format!("{left} Next"))
    };
    let head = container(
        row![mono(name, l.ink_faint()), space::horizontal(), mono(tail, alpha(l.ink_faint(), 0.5))]
            .align_y(Center),
    )
    .padding([0, 5])
    .height(27);
    let body: El = if view == View::Lyrics {
        super::lyrics::view(app, super::verse::Sing::Mini)
    } else {
        const H: f32 = ROW;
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
                label(t.duration()).font(theme::mono()).size(fs::MICRO).color(l.ink_faint())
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
    let round = super::faces::mini_round();
    let body = match shape(m.size) {
        _ if face::now() != Face::Lithic => super::faces::mini(app, m),
        Shape::Card => card(app, m, w, h),
        Shape::Tall => tall(app, m, w, h),
        Shape::Bar => bar(app, w, h),
    };
    let base = container(body).width(Fill).height(Fill).style(plate_bare(l.p.paper, round));
    let line = container(space()).width(Fill).height(Fill).style(plate(
        Color::TRANSPARENT,
        alpha(l.p.ink, 0.14),
        round,
    ));
    let menu = super::overlay::menu_only(app, m.size);
    let clicks = crate::widgets::tap::taps(super::frame::tap_inks(l));
    let all = stack![base, line, edges(l), menu, clicks].width(Fill).height(Fill);
    let back = app.window_coming();
    let all = crate::widgets::pop(all)
        .from(1.0, 1.0)
        .small(0.7)
        .veil(l.p.paper, round)
        .over(std::time::Duration::from_millis(280))
        .closing(back);
    crate::widgets::press(
        app.pressed.clone(),
        crate::widgets::wheel(app.prefs.scroll_factor(), all),
    )
    .into()
}

fn card<'a>(app: &'a App, m: &Mini, w: f32, h: f32) -> El<'a> {
    let l = &app.look;
    let art_w = (w * 232.0 / 724.0).round().min(h).max(180.0);
    let white = |a: f32| alpha(Color::WHITE, a);
    let badge = container(mono(if app.playing() { "Live" } else { "Paused" }, white(0.88)))
        .padding([0, 8])
        .center_y(20)
        .style(plate(Color::from_rgba8(7, 7, 8, 0.48), white(0.18), -8.0));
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
    let ends = row![].spacing(6).align_y(Center).push(film(app)).push(like(app));
    let ends =
        ends.push(ib("rail-expand").size(16.0).dia(32.0).on(l, Some(Message::Mini(M::Toggle))));
    let head: El = if roomy {
        let dash = container(space()).width(17).height(1).style(bg(alpha(l.p.ink_dim, 0.58)));
        let name =
            row![dash, label("Duskytunes").size(8.0).color(l.p.ink_dim)].spacing(8).align_y(Center);
        let sides = row![name, space::horizontal(), ends].height(40).align_y(Center);
        // In the middle of the window, whatever stands on the sides.
        stack![sides, container(tabs(app, m.view)).center_x(Fill)].into()
    } else {
        row![tabs(app, m.view), space::horizontal(), ends].align_y(Center).into()
    };
    let head = column![
        handle(container(head).height(53).padding(pad(0.0, 0.0, 9.0, 0.0)).align_y(Center)),
        hline(l.line_soft())
    ];

    let foot = centred(transport(app, w - art_w >= 330.0), volume(app, w - art_w >= 520.0));
    let foot = column![
        hline(l.line_soft()),
        container(foot).height(65).padding(pad(11.0, 0.0, 0.0, 0.0)).align_y(Center)
    ];
    let mid_h = h - 24.0 - 54.0 - 66.0;
    let mid: El = if m.view == View::Now {
        let name = column![
            label(title)
                .font(theme::display())
                .size(theme::head(32.0))
                .color(l.p.ink)
                .fill()
                .center(),
            artist_middle(app, fs::SM, l.ink_muted())
        ]
        .spacing(8);
        let next = app
            .pb
            .queue_items
            .get(app.pb.current_index + 1)
            .map(|n| format!("Next \u{b7} {}", Track(n).title()));
        let next = row![
            icon("queue", 12.0).color(l.ink_faint()),
            mono(next.unwrap_or("Queue \u{b7} end".into()), l.ink_faint()).fill()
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
    let ends = row![].spacing(4).align_y(Center).push(film(app)).push(like(app));
    let ends =
        ends.push(ib("rail-expand").size(16.0).dia(32.0).on(l, Some(Message::Mini(M::Toggle))));
    let head = |on: bool| {
        let plate =
            plate_bare(if on { alpha(l.p.paper_lift, 0.88) } else { Color::TRANSPARENT }, -10.0);
        container(
            row![tabs(app, m.view), space::horizontal(), container(ends).padding(4).style(plate)]
                .align_y(Center),
        )
        .padding(10)
    };
    let top: El = if m.view == View::Now {
        let pic = draggable(cover(app, w, top_h, top_round, false));
        // On a small cover the buttons only come when the pointer does, or they would hide it.
        match top_h {
            h if h < 90.0 => pic,
            h if h < 190.0 => crate::widgets::reveal(pic, head(true)).from(0.0, -14.0).into(),
            _ => over(pic, head(true)),
        }
    } else {
        column![
            handle(head(false).width(Fill)),
            container(panel(app, m.view, top_h - 60.0)).padding([0, 14])
        ]
        .height(top_h)
        .into()
    };
    let name = column![
        label(title).size(fs::LG).color(l.p.ink).fill().center(),
        artist_middle(app, fs::SM, l.ink_muted())
    ]
    .spacing(3);
    let foot = column![
        handle(container(name).width(Fill).padding(pad(12.0, 0.0, 4.0, 0.0))),
        seek(app),
        centred(transport(app, w >= 316.0), volume(app, w >= 500.0))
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
    let tail = tail.push(film(app).filter(|_| w >= 440.0));
    let tail =
        tail.push(ib("rail-expand").size(16.0).dia(32.0).on(l, Some(Message::Mini(M::Toggle))));
    let name = handle(container(name).width(Fill).center_y(if two { iced::Shrink } else { Fill }));
    let sings =
        (w >= 700.0 && app.lyrics.synced() && !app.lyrics.song.lines.is_empty()).then(|| {
            let inks = (l.p.ink, alpha(l.p.ink, 0.45));
            let line = super::faces::sung(app, 0, 16.0, theme::display(), inks)
                .centred()
                .within(26.0)
                .least(11.0);
            container(line).center_x(Fill).height(26).align_y(Center)
        });
    let col = if two {
        column![row![name].push(sings).spacing(8).align_y(Center), seek(app), tail].spacing(4)
    } else {
        column![
            row![name].push(sings).push(tail).spacing(8).align_y(Center).height(Fill),
            container(seek(app)).height(20).align_y(Center)
        ]
    };
    let main = container(col).padding(pad(8.0, 14.0, 8.0, 14.0)).width(Fill).center_y(Fill);
    row![draggable(cover(app, art_w, h, left_round, false)), main].into()
}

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
