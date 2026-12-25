//! The mini player of the other interfaces. Each draws its own front (the song as it sees it) and
//! ground; the arrangement around it follows the window: one column with the front, the words or
//! the queue in turn; two when it is wide; a slim bar when it is low.

use super::*;
use crate::ui::mini::{View, M};
use iced::widget::column;

/// Under this the song takes a line, not a picture.
const LOW: f32 = 300.0;
/// From this on the words stand beside the song.
const WIDE: f32 = 580.0;
/// The height of the row of small keys.
pub const TOOLS: f32 = 40.0;

/// Ink, what lights up, and what is quiet, on the ground of a mini player.
fn inks(app: &App) -> [Color; 3] {
    let l = &app.look;
    let ink = match face::now() {
        Face::Material => face::on(face::containers(&l.t, l.accent)[0]),
        _ => l.p.ink,
    };
    [ink, l.accent, alpha(ink, 0.62)]
}

/// The way each draws the line of time.
fn line(app: &App, h: f32) -> El<'_> {
    let [ink, hot, _] = inks(app);
    let c = face::chord(&app.look.t, app.look.accent);
    let (rail, inks) = match face::now() {
        Face::Material => (Rail::Wave, [hot, alpha(hot, 0.28), ink]),
        Face::Glass => (Rail::Round(8.0), [hot, alpha(hot, 0.26), ink]),
        Face::Magazine => (Rail::Rule, [hot, ink, ink]),
        Face::Arcade => (Rail::Pixels, [c[1], ink, ink]),
        Face::Comic => (Rail::Stripes, [c[2], c[1], ink]),
        Face::Ink => (Rail::Brush, [hot, ink, hot]),
        _ => (Rail::Line(3.0), [hot, alpha(ink, 0.18), ink]),
    };
    seek(app, rail, h, inks)
}

/// Like, shuffle, repeat, words, queue and sound, as many as fit in `w`. A bar has no `view` to
/// change; there the video has its key among them.
pub fn tools<'a>(app: &'a App, view: Option<View>, w: f32) -> El<'a> {
    let [ink, hot, quiet] = inks(app);
    let pb = &app.pb;
    let key = |n: &'static str, on: bool, msg: Message| {
        sign(n, 18.0, if on { hot } else { quiet }, if on { ink } else { hot }, msg)
    };
    let id = pb.now.as_ref().map(|n| Track(n).id()).unwrap_or_default();
    let mut r = row![].align_y(Center);
    if crate::ids::provider_of(&id) == "youtube" {
        let on = pb.rating == "like";
        r = r.push(key(if on { "heart-filled" } else { "heart" }, on, Message::ToggleLike));
    }
    if w >= 270.0 || view.is_none() {
        let again = if pb.repeat == "one" { "repeat-one" } else { "repeat" };
        r = r.push(key("shuffle", pb.shuffle, call("toggle_shuffle"))).push(key(
            again,
            pb.repeat != "off",
            Message::CycleRepeat,
        ));
    }
    if let Some(view) = view {
        let turn = |v: View| Message::Mini(M::Tab(if view == v { View::Now } else { v }));
        r = r.push(key("mic", view == View::Lyrics, turn(View::Lyrics))).push(key(
            "queue",
            view == View::Queue,
            turn(View::Queue),
        ));
    } else if app.film.there() {
        r = r.push(key("film", app.film.showing(), Message::Film(film::F::Toggle)));
    }
    if w >= 400.0 {
        r = r.push(volume(app, quiet, hot));
    } else if w >= 310.0 {
        let mute = if pb.volume <= 0.0 { "volume-mute" } else { "volume" };
        r = r.push(key(mute, pb.volume <= 0.0, Message::ToggleMute));
    }
    container(r).center_x(Fill).height(TOOLS).into()
}

/// The three keys, plain.
fn keys<'a>(app: &App, big: f32) -> El<'a> {
    let [ink, hot, _] = inks(app);
    let ground = (hot, app.look.on_accent(hot));
    let round = match face::now() {
        Face::Material if app.playing() => big * 0.3,
        Face::Material | Face::Glass | Face::Ink | Face::Magazine => big / 2.0,
        Face::Comic => big / 2.0,
        _ => 0.0,
    };
    let edge = match face::now() {
        Face::Comic | Face::Arcade => Some((ink, 3.0)),
        _ => None,
    };
    let play = if app.playing() { "pause" } else { "play" };
    row![
        sign("previous", 22.0, ink, hot, call("prev_track")),
        solid(play, big * 0.46, (big, big), round, ground, edge, toggle_play()),
        sign("next", 22.0, ink, hot, call("next_track")),
    ]
    .spacing(6)
    .align_y(Center)
    .into()
}

/// How a small cover is cut.
fn cut(px: f32) -> iced::border::Radius {
    match face::now() {
        Face::Material => face::lobes(12.0, 2.2),
        Face::Glass => (px * 0.24).into(),
        Face::Ink => (px / 2.0).into(),
        _ => 0.0.into(),
    }
}

fn names<'a>(app: &App, size: f32) -> El<'a> {
    let [ink, _, quiet] = inks(app);
    let t = small(app);
    let f = face::now();
    let title =
        if matches!(f, Face::Arcade | Face::Comic) { t.title.to_uppercase() } else { t.title };
    // A few of the types are drawn much larger or smaller than the rest.
    let k = match f {
        Face::Arcade => 0.72,
        Face::Comic => 1.1,
        _ => 1.0,
    };
    let title = label(title)
        .font(f.title().unwrap_or_else(theme::display))
        .size(size * k)
        .color(ink)
        .fill();
    let by = if f == Face::Arcade { size } else { (size * 0.8).max(13.0) };
    column![title, label(t.by).size(by).color(quiet).fill()].spacing(3).width(Fill).into()
}

/// The songs to come, and the one that plays.
fn queue(app: &App, h: f32) -> El<'_> {
    const H: f32 = 54.0;
    let l = &app.look;
    let [ink, hot, quiet] = inks(app);
    let pb = &app.pb;
    let round = match face::now() {
        Face::Material => 18.0,
        Face::Glass => 16.0,
        Face::Ink => 5.0,
        _ => 0.0,
    };
    let shown = crate::ui::tracks::window(pb.queue_items.len(), H, app.queue_scroll, h);
    let mut all = column![space().height(shown.start as f32 * H)];
    for i in shown.clone() {
        let t = Track(&pb.queue_items[i]);
        let on = i == pb.current_index;
        let r = row![
            artwork(app, &t.thumbnail(), 40.0, cut(40.0), "music"),
            column![
                label(t.title()).size(16.0).color(if on { hot } else { ink }).fill(),
                label(t.artists()).size(13.0).color(quiet).fill()
            ]
            .spacing(1)
            .width(Fill),
            label(t.duration()).size(13.0).color(quiet)
        ]
        .spacing(10)
        .align_y(Center);
        let r = container(r).padding([0, 8]).height(H).align_y(Center);
        let (rest, over) = (alpha(ink, if on { 0.08 } else { 0.0 }), alpha(ink, 0.1));
        let b = button(r)
            .padding(0)
            .width(Fill)
            .on_press(Message::Call("play_index", json!({ "index": i })))
            .style(move |_, st| looks::Style {
                background: Some(if st == looks::Status::Active { rest } else { over }.into()),
                text_color: ink,
                border: iced::Border { radius: round.into(), ..Default::default() },
                ..looks::Style::default()
            });
        all = all.push(b);
    }
    let all = all.push(space().height((pb.queue_items.len() - shown.end) as f32 * H));
    if pb.queue_items.is_empty() {
        return container(label("The queue is empty").color(quiet)).center(Fill).into();
    }
    crate::ui::frame::vscroll(l, "queue", all)
        .on_scroll(|v| Message::QueueScrolled(v.absolute_offset().y))
        .into()
}

fn page(app: &App, view: View, h: f32) -> El<'_> {
    if view == View::Queue {
        queue(app, h)
    } else {
        crate::ui::lyrics::view(app, Sing::Mini)
    }
}

/// What the whole window stands on.
fn ground(app: &App, s: Size) -> El<'_> {
    match face::now() {
        Face::Material => material::mini_ground(app),
        Face::Glass => glass::mini_ground(app),
        Face::Ink => ink::mini_ground(app, s),
        _ => space().width(Fill).height(Fill).into(),
    }
}
fn front<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    match face::now() {
        Face::Minimal => minimal::mini(app, s, tools),
        Face::Material => material::mini(app, s, tools),
        Face::Glass => glass::mini(app, s, tools),
        Face::Magazine => magazine::mini(app, s, tools),
        Face::Arcade => arcade::mini(app, s, tools),
        Face::Comic => comic::mini(app, s, tools),
        _ => ink::mini(app, s, tools),
    }
}

pub fn view<'a>(app: &'a App, m: &'a Mini) -> El<'a> {
    let s = m.size;
    let edge = 18.0f32.min(s.width * 0.05);
    let body: El = if s.height < LOW {
        low(app, m, edge)
    } else if s.width >= WIDE {
        let side = if m.view == View::Now { View::Lyrics } else { m.view };
        let left = (s.width * 0.46).clamp(270.0, 420.0);
        let song = Size::new(left, s.height);
        let song = front(app, song, tools(app, Some(side), left - 20.0));
        let page_ = page(app, side, s.height - 40.0);
        let page_ = container(page_).padding(pad(20.0, edge, 18.0, 6.0)).width(Fill).height(Fill);
        // The words stand on the paper, where the front has a ground of its own.
        row![container(song).width(left).height(Fill), page_].into()
    } else if m.view == View::Now {
        front(app, s, tools(app, Some(m.view), s.width - 20.0))
    } else {
        let art = 56.0;
        let t = small(app);
        let pic = playing_cover(app, spot::BAR, &t.art, art, cut(art));
        let [ink, hot, _] = inks(app);
        let head =
            row![grip(row![pic, names(app, 19.0)].spacing(12).align_y(Center)), enlarge(ink, hot)]
                .spacing(4)
                .align_y(Center);
        let middle = s.height - 72.0 - 74.0 - TOOLS - 40.0;
        let page_ = container(page(app, m.view, middle)).height(Fill).width(Fill);
        let foot = column![
            line(app, 20.0),
            container(keys(app, 50.0)).center_x(Fill),
            tools(app, Some(m.view), s.width - 20.0)
        ];
        container(column![head, page_, foot.spacing(4)].spacing(8))
            .padding(pad(14.0, edge, 6.0, edge))
            .into()
    };
    // Another view comes in as the last one leaves.
    let shape = (m.view as u8, s.height < LOW, s.width >= WIDE);
    let body = arrive(shape, (0.0, 14.0), None, body);
    stack![ground(app, s), body].width(Fill).height(Fill).into()
}

/// A bar: the cover, the name, the keys, and the line of time under them.
fn low<'a>(app: &'a App, m: &Mini, edge: f32) -> El<'a> {
    let (w, h) = (m.size.width, m.size.height);
    let [ink, hot, _] = inks(app);
    let t = small(app);
    let rows = h >= 150.0;
    let art = (h - 2.0 * edge).min(w * 0.3).max(48.0);
    let pic = grip(playing_cover(app, spot::MINI, &t.art, art, cut(art)));
    let space_w = w - film::size(app, art).0 - 2.0 * edge;
    let name = grip(names(app, if h >= 200.0 { 24.0 } else { 18.0 }));
    let big = if h >= 110.0 { 48.0 } else { 40.0 };
    let words: El = if rows {
        let mut c = column![
            row![name, enlarge(ink, hot)].align_y(Center),
            space::vertical(),
            line(app, 20.0),
        ];
        let mut k = row![keys(app, big)].align_y(Center);
        if space_w >= 380.0 {
            k = k.push(tools(app, None, space_w - 160.0));
        }
        c = c.push(k);
        if h >= 230.0 && space_w < 380.0 {
            c = c.push(tools(app, None, space_w));
        }
        c.spacing(4).into()
    } else {
        let mut r = row![name].spacing(6).align_y(Center);
        if space_w >= 460.0 {
            r = r.push(container(tools(app, None, 300.0)).width(240));
        }
        r = r.push(keys(app, big)).push(enlarge(ink, hot));
        if h >= 96.0 {
            column![r, line(app, 16.0)].spacing(2).into()
        } else {
            r.into()
        }
    };
    let r = row![pic, container(words).width(Fill)].spacing(16).align_y(Center);
    container(r).padding(edge).height(Fill).align_y(Center).into()
}
