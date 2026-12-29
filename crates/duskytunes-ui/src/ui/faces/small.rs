//! The mini players of the other interfaces. The layout follows the window: one column, two columns
//! when wide, and a slim bar when low.

use super::*;
use crate::ui::mini::{View, M};
use iced::widget::column;

/// Below this height the song gets a line instead of a picture.
const LOW: f32 = 300.0;
const WIDE: f32 = 580.0;
pub const TOOLS: f32 = 40.0;

fn inks(app: &App) -> [Color; 3] {
    let l = &app.look;
    let ink = match face::now() {
        Face::Material => face::on(face::containers(&l.t, l.accent)[0]),
        // Out on the asphalt.
        Face::Departures => {
            let l = departures::outside(l);
            return [l.p.ink, l.accent, l.p.ink_dim];
        }
        // Everything is in the water.
        Face::Pool => {
            let g = pool::basin(l);
            return [g.white, g.sun, alpha(g.white, 0.84)];
        }
        _ => l.p.ink,
    };
    [ink, l.accent, alpha(ink, 0.62)]
}

fn line(app: &App, h: f32) -> El<'_> {
    let [ink, hot, _] = inks(app);
    line_on(app, h, ink, hot, app.look.p.paper)
}
/// The timeline of the interface on some other ground.
pub fn line_on(app: &App, h: f32, ink: Color, hot: Color, ground: Color) -> El<'_> {
    let c = face::chord(&app.look.t, app.look.accent);
    let (rail, inks) = match face::now() {
        Face::Material => (Rail::Wave, [hot, alpha(hot, 0.28), ink]),
        Face::Glass => (Rail::Round(8.0), [hot, alpha(hot, 0.26), ink]),
        Face::Magazine => (Rail::Rule, [hot, ink, ink]),
        Face::Arcade => (Rail::Pixels, [c[1], ink, ink]),
        Face::Comic => (Rail::Stripes, [c[2], c[1], ink]),
        Face::Ink => (Rail::Brush, [hot, ink, hot]),
        Face::Metro => {
            let rail = Rail::Train {
                thick: h * 0.22,
                first: h * 1.5,
                last: 9.0,
                on: false,
                single: true,
                ground,
            };
            (rail, [hot, mix(hot, ground, 0.56), ink])
        }
        Face::Cosmos => (Rail::Ruler, [hot, ink, alpha(hot, 0.5)]),
        Face::Scrapbook => (Rail::Squiggle, [c[1], ink, c[2]]),
        Face::Deco => (Rail::Gems { ground }, [hot, alpha(hot, 0.5), ink]),
        Face::Summit => summit::low_rail(&app.look, h, false),
        Face::Piano => piano::rail(&app.look, 0.0, h >= 34.0),
        Face::Departures => departures::rail(&app.look, 1.0, false),
        Face::Pool => pool::rail(&app.look, 0.0, h >= 26.0, false),
        Face::Gallery => gallery::rail(&app.look, false),
        Face::Mercury => mercury::rail(&app.look),
        Face::Dither => (dither::ridge(app).0, [hot, ink, ink]),
        Face::Blueprint => {
            let (rail, [on, off, _]) = blueprint::ruler(&app.look, ground);
            let on = if hot == app.look.accent { on } else { hot };
            (rail, [on, if ink == app.look.p.ink { off } else { ink }, on])
        }
        Face::Cards => cards::rail(&app.look),
        Face::Prix => {
            let (rail, [on, car, dark]) = prix::rail(&app.look);
            (rail, [if hot == app.look.accent { on } else { hot }, car, dark])
        }
        Face::Chrono => {
            let [on, off, hand] = chrono::scale_inks(&app.look);
            (Rail::Scale, [if hot == app.look.accent { on } else { hot }, off, hand])
        }
        Face::Cinema => {
            use cinema::{celluloid, lamp, screen};
            let l = &app.look;
            (Rail::Strip, [lamp(l), celluloid(l), screen(l).0])
        }
        Face::Desktop => {
            (Rail::Groove, [desktop::select(&app.look), ink, desktop::grey(&app.look)])
        }
        _ => (Rail::Line(3.0), [hot, alpha(ink, 0.18), ink]),
    };
    seek(app, rail, h, inks)
}

/// The small buttons, as many as fit in `w`.
pub fn tools<'a>(app: &'a App, view: Option<View>, w: f32) -> El<'a> {
    let [ink, hot, quiet] = inks(app);
    let pb = &app.pb;
    let key = |n: &'static str, on: bool, msg: Message| {
        sign(n, 18.0, if on { hot } else { quiet }, if on { ink } else { hot }, msg)
    };
    let id = pb.now.as_ref().map(|n| Track(n).id()).unwrap_or_default();
    let mut r = row![].align_y(Center);
    if crate::ids::provider_of(&id) == "youtube" {
        r = r.push(like(app, 18.0, (quiet, hot, hot)));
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

fn keys<'a>(app: &App, big: f32) -> El<'a> {
    let [ink, hot, _] = inks(app);
    if face::now() == Face::Desktop {
        return desktop::small_keys(app, big);
    }
    let name = if app.playing() { "pause" } else { "play" };
    let play = if face::now() == Face::Minimal {
        solid(
            name,
            big * 0.46,
            (big, big),
            0.0,
            (hot, app.look.on_accent(hot)),
            None,
            toggle_play(),
        )
    } else {
        // The gold of Deco brings its own shades, and cards are white.
        let own = (!matches!(face::now(), Face::Deco | Face::Cards | Face::Blueprint))
            .then(|| (hot, app.look.on_accent(hot)));
        let own = match face::now() {
            Face::Pool => Some(pool::board(&app.look)),
            Face::Summit => Some(summit::key(&app.look)),
            Face::Piano => Some(piano::key(&app.look)),
            Face::Departures => Some(departures::key(&app.look)),
            _ => own,
        };
        // Its marks reach further out than a button does.
        let big = if face::now() == Face::Blueprint { big * 0.92 } else { big };
        sealed(&app.look, name, big, own, toggle_play())
    };
    row![
        sign("previous", 22.0, ink, hot, call("prev_track")),
        play,
        sign("next", 22.0, ink, hot, call("next_track")),
    ]
    .spacing(6)
    .align_y(Center)
    .into()
}

fn cut(px: f32) -> iced::border::Radius {
    match face::now() {
        Face::Material => face::lobes(12.0, 2.2),
        Face::Glass => (px * 0.24).into(),
        Face::Ink | Face::Cosmos | Face::Chrono | Face::Mercury => (px / 2.0).into(),
        Face::Deco => face::steps((px * 0.07).round().max(3.0)).into(),
        _ => 0.0.into(),
    }
}

/// The cover of a small player. On the white of its photo in Scrapbook.
fn held<'a>(app: &'a App, name: &'static str, art: &str, px: f32) -> El<'a> {
    if face::now() == Face::Deco && !app.film.showing() {
        return deco::framed_now(app, name, art, px);
    }
    if face::now() == Face::Gallery {
        return gallery::framed_now(app, name, art, px);
    }
    if face::now() == Face::Summit {
        return summit::shown_small(app, name, art, px);
    }
    if face::now() == Face::Piano {
        return piano::shown_small(app, name, art, px);
    }
    if face::now() == Face::Departures {
        return departures::shown_small(app, name, art, px);
    }
    if face::now() == Face::Pool {
        return pool::shown_small(app, name, art, px);
    }
    if face::now() != Face::Scrapbook {
        return playing_cover(app, name, art, px, cut(px));
    }
    scrapbook::snap_now(app, name, art, (px * 0.84).round(), None, -2.6, None)
}

fn names<'a>(app: &App, size: f32) -> El<'a> {
    let [ink, _, quiet] = inks(app);
    let t = small(app);
    let f = face::now();
    let title = if matches!(f, Face::Arcade | Face::Comic | Face::Cinema) {
        t.title.to_uppercase()
    } else {
        t.title
    };
    let k = match f {
        Face::Arcade => 0.72,
        Face::Comic => 1.1,
        Face::Cinema if size < 19.0 => 1.14,
        Face::Cinema => 1.4,
        Face::Scrapbook => 1.55,
        Face::Deco if size < 19.0 => 0.94,
        Face::Deco => 1.08,
        _ => 1.0,
    };
    let title = label(title).font(title_font()).size(size * k).color(ink).fill();
    let by = if f == Face::Arcade { size } else { (size * 0.8).max(13.0) };
    column![title, label(t.by).size(by).color(quiet).fill()].spacing(3).width(Fill).into()
}

/// How tall a song in the queue is.
pub const MINI_ROW: f32 = 54.0;

fn queue(app: &App, h: f32) -> El<'_> {
    const H: f32 = MINI_ROW;
    let l = &app.look;
    let [ink, hot, quiet] = inks(app);
    let pb = &app.pb;
    let round = match face::now() {
        Face::Material => 18.0,
        Face::Glass => 16.0,
        Face::Ink => 5.0,
        Face::Cosmos => 3.0,
        Face::Summit => 3.0,
        Face::Piano => 3.0,
        Face::Departures => 4.0,
        Face::Pool => 9.0,
        Face::Deco => face::steps(5.0),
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
        let stop = (face::now() == Face::Metro).then(|| super::side::stop(l, i + 1));
        let r = row![].push(stop).push(r).spacing(10).align_y(Center);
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
    let page =
        if view == View::Queue { queue(app, h) } else { crate::ui::lyrics::view(app, Sing::Mini) };
    if face::now() == Face::Desktop {
        return desktop::field(&app.look, page).height(Fill).into();
    }
    page
}

fn ground(app: &App, s: Size) -> El<'_> {
    match face::now() {
        Face::Material => material::mini_ground(app),
        Face::Glass => glass::mini_ground(app),
        Face::Ink => ink::mini_ground(app, s),
        Face::Cosmos => cosmos::sky(app, app.playing()),
        Face::Scrapbook => scrapbook::page(app),
        Face::Deco => deco::house(app, s, app.playing()).into(),
        Face::Desktop => desktop::mini_ground(app),
        Face::Chrono => chrono::desk(app, true),
        Face::Summit => summit::sky(app, s),
        Face::Piano => piano::stage(app),
        Face::Departures => departures::apron(app),
        Face::Pool => pool::sea(app, (s.width, s.height), 0.0).into(),
        Face::Blueprint => blueprint::mini_ground(app),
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
        Face::Metro => metro::mini(app, s, tools),
        Face::Cosmos => cosmos::mini(app, s, tools),
        Face::Scrapbook => scrapbook::mini(app, s, tools),
        Face::Deco => deco::mini(app, s, tools),
        Face::Desktop => desktop::mini(app, s, tools),
        Face::Cinema => cinema::mini(app, s, tools),
        Face::Summit => summit::mini(app, s, tools),
        Face::Piano => piano::mini(app, s, tools),
        Face::Departures => departures::mini(app, s, tools),
        Face::Pool => pool::mini(app, s, tools),
        Face::Gallery => gallery::mini(app, s, tools),
        Face::Mercury => mercury::mini(app, s, tools),
        Face::Dither => dither::mini(app, s, tools),
        Face::Blueprint => blueprint::mini(app, s, tools),
        Face::Cards => cards::mini(app, s, tools),
        Face::Prix => prix::mini(app, s, tools),
        Face::Chrono => chrono::mini(app, s, tools),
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
        let tools = tools(app, Some(side), left - 20.0);
        let page_ = page(app, side, s.height - 40.0);
        let page_ = container(page_).padding(pad(20.0, edge, 18.0, 6.0)).width(Fill).height(Fill);
        if face::now() == Face::Piano {
            piano::mini_wide(app, s, left, tools, page_.into())
        } else {
            let song = front(app, song, tools);
            row![container(song).width(left).height(Fill), page_].into()
        }
    } else if m.view == View::Now {
        let w = match face::now() {
            Face::Desktop => desktop::mini_tools(app, s),
            Face::Summit => summit::mini_tools(s),
            Face::Piano => piano::mini_tools(s),
            Face::Departures => departures::mini_tools(s),
            Face::Pool => pool::mini_tools(s),
            Face::Gallery => gallery::mini_tools(s),
            Face::Mercury => mercury::mini_tools(s),
            Face::Dither => dither::mini_tools(s),
            Face::Blueprint => blueprint::mini_tools(s),
            Face::Cards => cards::mini_tools(s),
            Face::Prix => prix::mini_tools(s),
            _ => s.width - 20.0,
        };
        front(app, s, tools(app, Some(m.view), w))
    } else {
        let art = 56.0;
        let t = small(app);
        let pic = held(app, spot::SMALL, &t.art, art);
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
    let shape = (m.view as u8, s.height < LOW, s.width >= WIDE);
    let body = arrive(shape, (0.0, 14.0), None, body);
    stack![ground(app, s), body].width(Fill).height(Fill).into()
}

/// The hairlines of the magazine's headlines are too thin to be seen this small.
fn title_font() -> Font {
    match face::now() {
        Face::Magazine => face::DIDONE,
        f => f.title().unwrap_or_else(theme::display),
    }
}

/// The line that is being sung, for the free place in the middle of a wide player.
fn singing(app: &App, h: f32) -> Option<El<'_>> {
    if !app.lyrics.synced() || app.lyrics.song.lines.is_empty() {
        return None;
    }
    let [ink, _, _] = inks(app);
    let f = face::now();
    let size = match f {
        Face::Arcade => h * 0.42,
        Face::Scrapbook => h * 0.86,
        _ => h * 0.58,
    };
    let font = title_font();
    let mut words =
        sung(app, 0, size, font, (ink, alpha(ink, 0.45))).centred().within(h).least(11.0);
    if matches!(f, Face::Arcade | Face::Comic | Face::Cinema) {
        words = words.capitals();
    }
    Some(container(words).height(h).center_x(Fill).align_y(Center).into())
}

/// Song line and timeline side by side with the names and buttons.
fn between(app: &App) -> El<'_> {
    let [_, _, quiet] = inks(app);
    let pb = &app.pb;
    let clock = |s: f64| label(time(s)).size(13.0).color(quiet);
    let track = row![clock(pb.shown_position()), line(app, 18.0), clock(pb.duration)]
        .spacing(10)
        .align_y(Center);
    column![].push(singing(app, 28.0)).push(track).width(Fill).into()
}

/// Nearly square and small: cover and names above, the line being sung, then timeline and buttons
/// over the whole width.
fn close(app: &App, s: Size, edge: f32) -> El<'_> {
    const LINE: f32 = 22.0;
    const SUNG: f32 = 32.0;
    let [ink, hot, quiet] = inks(app);
    let t = small(app);
    let f = face::now();
    let big_key = if s.height >= 300.0 { 50.0 } else { 42.0 };
    let room = s.height - 2.0 * edge - LINE - big_key - 32.0;
    let words = (room >= 118.0).then(|| singing(app, SUNG)).flatten();
    let art = if words.is_some() { room - SUNG } else { room };
    let shape = film::size(app, 1.0);
    let art = art.min((s.width - 2.0 * edge) * 0.46 / shape.0.max(1.0)).max(48.0);
    let pic = grip(held(app, spot::MINI, &t.art, art));
    let (title, k) = match f {
        Face::Arcade => (t.title.to_uppercase(), 0.7),
        Face::Comic => (t.title.to_uppercase(), 1.12),
        Face::Scrapbook => (t.title, 1.5),
        _ => (t.title, 1.0),
    };
    let size = (art * 0.23).clamp(17.0, 25.0);
    let font = title_font();
    let names = column![
        big(title, size * k, font, 1.12, ink, 2.0),
        label(t.by).size((size * 0.72).max(13.0)).color(quiet).fill()
    ]
    .spacing(4);
    let names = container(grip(names)).width(Fill);
    let head = row![pic, names].spacing(14).align_y(Center);

    let id = app.pb.now.as_ref().map(|n| Track(n).id()).unwrap_or_default();
    let heart: El = if crate::ids::provider_of(&id) == "youtube" {
        like(app, 18.0, (quiet, hot, hot))
    } else {
        space().width(40).into()
    };
    let c = if app.pb.shuffle { hot } else { quiet };
    let mix = sign("shuffle", 18.0, c, hot, call("toggle_shuffle"));
    let keys = row![heart, container(keys(app, big_key)).center_x(Fill), mix].align_y(Center);
    let body = column![head, space::vertical()]
        .push(words)
        .push(line(app, LINE))
        .push(container(keys).padding(pad(5.0, 0.0, 0.0, 0.0)))
        .spacing(5);
    let body = container(body).padding(pad(edge, edge, edge * 0.7, edge)).height(Fill);
    let open = container(enlarge(ink, hot)).width(Fill).align_x(iced::Right).padding(2);
    stack![body, open].into()
}

fn low<'a>(app: &'a App, m: &Mini, edge: f32) -> El<'a> {
    let (w, h) = (m.size.width, m.size.height);
    if h >= 190.0 && w < 430.0 {
        return close(app, m.size, edge);
    }
    let [ink, hot, _] = inks(app);
    let t = small(app);
    let rows = h >= 150.0;
    let art = (h - 2.0 * edge).min(w * 0.3).max(48.0);
    let pic = grip(held(app, spot::MINI, &t.art, art));
    let space_w = w - film::size(app, art).0 - 2.0 * edge;
    let name = grip(names(app, if h >= 200.0 { 24.0 } else { 18.0 }));
    let big = if h >= 110.0 { 48.0 } else { 40.0 };
    let words: El = if rows {
        let mut c = column![
            row![name]
                .push((space_w >= 520.0).then(|| singing(app, 34.0)).flatten())
                .push(enlarge(ink, hot))
                .align_y(Center),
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
    } else if h >= 108.0 && space_w < 330.0 {
        // The buttons go down to the timeline, or next to them nothing is left for the title.
        let less = matches!(
            face::now(),
            Face::Cinema
                | Face::Cards
                | Face::Gallery
                | Face::Pool
                | Face::Departures
                | Face::Piano
                | Face::Summit
        );
        let big = if less { 32.0 } else { 38.0 };
        let foot = row![keys(app, big), line(app, 16.0)].spacing(8).align_y(Center);
        column![row![name, enlarge(ink, hot)].align_y(Center), space::vertical(), foot]
            .height(h - 2.0 * edge)
            .into()
    } else {
        let under = h >= 96.0;
        // What names, keys and gaps leave over. The timeline matters more than the small buttons.
        let free = space_w - 180.0 - 210.0 - 30.0;
        let with_tools = if under { space_w >= 460.0 } else { free >= 170.0 + 170.0 };
        let middle = if with_tools { free - 170.0 } else { free };
        let mut r = row![].spacing(6).align_y(Center);
        let fill = if under { singing(app, 26.0) } else { Some(between(app)) };
        r = match fill.filter(|_| middle >= 150.0) {
            Some(fill) => r.push(container(name).width(180)).push(fill),
            None => r.push(name),
        };
        if with_tools || (!under && middle < 150.0 && space_w >= 460.0) {
            r = r.push(container(tools(app, None, 300.0)).width(170));
        }
        r = r.push(keys(app, big)).push(enlarge(ink, hot));
        if under {
            column![r, line(app, 16.0)].spacing(2).into()
        } else {
            r.into()
        }
    };
    let r = row![pic, container(words).width(Fill)].spacing(16).align_y(Center);
    container(r).padding(edge).height(Fill).align_y(Center).into()
}
