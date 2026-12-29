//! Cinema: the song that plays is a film on a wide screen, with its strip below. Playlists are the
//! posters in the foyer, and songs are set like the credits at the end.

use super::*;
use crate::face::{ORBIT_BOLD, TITLE};
use crate::widgets::roam::roam;
use crate::widgets::wave::wave;
use iced::widget::column;
use iced_wgpu::toning::toned;

/// The size of the cover that is on the film. The bar loads it.
const REEL: f32 = 190.0;

fn quiet(app: &App) -> Color {
    app.look.p.ink_dim
}
fn wide(app: &App) -> (f32, f32) {
    let w = super::super::home::full_width(app);
    (w, side(w))
}
/// White as it is on a screen, and the dark around it. The same by day and by night.
pub fn screen(l: &Look) -> (Color, Color) {
    if l.paper_dark() {
        (l.p.ink, mix(l.p.paper, Color::BLACK, 0.35))
    } else {
        (mix(l.p.paper_lift, l.p.paper, 0.4), mix(l.p.ink, Color::BLACK, 0.45))
    }
}
/// The film itself, which is dark in every light.
pub fn celluloid(l: &Look) -> Color {
    let (white, dark) = screen(l);
    mix(dark, white, 0.07)
}
/// The accent where the ground is always dark.
pub fn lamp(l: &Look) -> Color {
    let white = screen(l).0;
    if l.paper_dark() {
        l.accent
    } else {
        mix(l.accent, white, 0.45)
    }
}

pub fn reel(app: &App) -> Option<image::Handle> {
    let art = Track(app.pb.now.as_ref()?).thumbnail();
    let at = |px: f32| app.art.get(&cover_key(app, &art, px)).map(|a| a.handle.clone());
    [REEL, 330.0, 66.0, 56.0].into_iter().find_map(at)
}
/// The timeline of this interface on any ground.
pub fn strip(app: &App, h: f32) -> El<'_> {
    let l = &app.look;
    seek(app, Rail::Strip, h, [lamp(l), celluloid(l), screen(l).0])
}
/// The edge of a film with its holes, across all of the width.
pub fn holes<'a>(l: &Look, h: f32) -> El<'a> {
    let inks = [celluloid(l), alpha(screen(l).0, 0.82)];
    scene(Pic::Holes, &[h, h * 14.0, 0.0, 0.0], &inks).size(Fill, h).into()
}
/// The dark hall, with the light of the picture on its walls.
pub fn hall(app: &App) -> El<'_> {
    let l = &app.look;
    let h = app.size.height;
    let light: El = match &app.room {
        Some(r) => {
            image(r.clone()).width(Fill).height(Fill).content_fit(iced::ContentFit::Fill).into()
        }
        None => space().into(),
    };
    // Darker behind moving words. All of it in one picture, every layer over the whole screen costs.
    let words = crate::ui::theatre::words(app) == crate::ui::theatre::Words::Moving;
    let dark = if words { 0.3 } else { 0.0 };
    let glass = scene(Pic::Lens, &[0.1, 0.0, h * 0.42, 0.8, dark], &[l.p.paper, l.p.paper]);
    stack![light, glass.live(app.hero_live())].width(Fill).height(Fill).into()
}
pub fn claps(app: &App, song: &str) -> flourish::Flourish {
    let l = &app.look;
    let t = small(app);
    let up = foot();
    let (white, _) = screen(l);
    flourish::claps(song, plain(&t.title).to_uppercase(), t.by, up, [celluloid(l), white, white])
}
/// On pages that all interfaces share.
pub fn line(app: &App, h: f32) -> El<'_> {
    strip(app, h.min(64.0))
}

/// A picture of any shape, cut out of the middle of a cover.
pub fn still<'a>(
    app: &App,
    url: &str,
    (w, h): (f32, f32),
    round: impl Into<iced::border::Radius>,
    empty: &str,
) -> El<'a> {
    let key = cover_key(app, url, w.max(h));
    match app.art.get(&key) {
        Some(a) => crate::widgets::shown(
            &a.seen,
            image(a.handle.clone())
                .width(w)
                .height(h)
                .content_fit(iced::ContentFit::Cover)
                .border_radius(round),
        )
        .into(),
        None => container(artwork(app, url, w.max(h), 0.0, empty))
            .center_x(w)
            .center_y(h)
            .clip(true)
            .into(),
    }
}
/// The cover of the song that plays, or its film, in this size.
pub fn now_showing<'a>(app: &'a App, name: &'static str, art: &str, (w, h): (f32, f32)) -> El<'a> {
    if app.film.showing() && !spot::little(name) {
        return film::cut_screen(app, name, art, (w, h), 0.0.into());
    }
    let px = w.max(h);
    let (handle, rough, which) = cover_now(app, name, art, px);
    spot::Cover {
        name,
        base: still(app, art, (w, h), 0.0, "music"),
        handle,
        rough,
        which,
        radius: 0.0.into(),
        filter: image::FilterMethod::Linear,
        flies: spot::travels(name) && (app.stage || app.theatre || app.route().media.scroll < 4.0),
        film: false,
    }
    .into()
}
/// What lies over it: grain, dark corners, and the page that reaches in from `above` and `below`.
fn glass(app: &App, page: Color, (above, below): (f32, f32), dark: f32, live: bool) -> Scene {
    let l = &app.look;
    let p = [0.13, above, below, 0.74, dark];
    scene(Pic::Lens, &p, &[page, screen(l).1]).live(live)
}
/// How much darker the picture has to be for white words in front of it.
fn needs_shade(app: &App, art: &str) -> f32 {
    if app.film.showing() {
        return 0.28;
    }
    let glare = app.art.get(&cover_key(app, art, REEL)).map_or(0.0, |a| a.glare());
    (1.0 - 0.34 / (glare * 0.78).max(0.01)).clamp(0.0, 0.64)
}
/// Darkens it where words stand: around `middle`, and `reach` above and below.
fn shaded(app: &App, glass: Scene, art: &str, middle: f32, reach: f32) -> Scene {
    glass.with(5, needs_shade(app, art)).with(6, middle).with(7, reach)
}
/// A new song begins behind a picture that fades in from the dark.
fn projected<'a>(
    app: &'a App,
    name: &'static str,
    art: &str,
    size: (f32, f32),
    glass: Scene,
) -> El<'a> {
    let live = app.hero_live() && !app.film.showing();
    // A little less high, so that nothing looks out below the page that covers its end.
    let pic = roam(live, now_showing(app, name, art, (size.0, size.1 - 1.0)));
    stack![pic, glass.size(size.0, size.1)].width(size.0).height(size.1).into()
}

/// The largest size at which this fits into `lines` lines.
fn fits(s: &str, w: f32, lines: f32, most: f32) -> f32 {
    let chars = s.chars().count().max(1) as f32;
    let word = s.split_whitespace().map(|w| w.chars().count()).max().unwrap_or(1) as f32;
    // A second line never gets quite full.
    let room = if lines > 1.0 { lines * 0.84 } else { 1.0 };
    (w * room / (chars * 0.405)).min(w / (word * 0.43)).min(most)
}
/// One line if that is large enough, or else two.
fn headline(s: &str, w: f32, most: f32) -> (f32, f32) {
    let one = fits(s, w, 1.0, most);
    let two = fits(s, w, 2.0, most * 0.62);
    if two > one * 1.12 {
        (two, 2.0)
    } else {
        (one, 1.0)
    }
}
fn long(s: f64) -> String {
    let (m, s) = ((s / 60.0) as u64, (s % 60.0) as u64);
    let many = |n: u64, w: &str| format!("{n} {w}{}", if n == 1 { "" } else { "s" });
    match (m, s) {
        (0, s) => many(s, "second"),
        (m, 0) => many(m, "minute"),
        (m, s) => format!("{} {}", many(m, "minute"), many(s, "second")),
    }
}
/// "from the album Currents, 7 minutes 48 seconds"
fn origin(app: &App, t: &Top) -> String {
    let plays = app.pb.now.is_some() && app.pb.duration > 0.0;
    match (t.album.is_empty(), plays) {
        (false, true) => format!("from the album {}, {}", t.album, long(app.pb.duration)),
        (false, false) => format!("from the album {}", t.album),
        (true, true) => long(app.pb.duration),
        _ => String::new(),
    }
}

fn title<'a>(app: &App, s: &str, w: f32) -> El<'a> {
    let size = (w * 0.034).clamp(30.0, 50.0);
    label(s.to_uppercase()).font(TITLE).size(size).line_height(1.05).color(app.look.p.ink).into()
}

pub fn nav(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let words = if w < 940.0 { 17.0 } else { 19.0 };
    let gap = if w < 600.0 { 16.0 } else { (w * 0.027).clamp(22.0, 44.0) };
    let mut r = row![].align_y(Center).spacing(gap);
    if !tight(app) {
        let brand = label("DUSKYTUNES").font(TITLE).size(33.0);
        r = r.push(link(brand, l.p.ink, l.accent, go(app, Page::Home)));
        r = r.push(space::horizontal());
    }
    for (name, _, page) in PAGES {
        let on = here(app, page);
        let ink = if on { l.p.ink } else { quiet(app) };
        let word = link(label(name).size(words), ink, l.accent, go(app, page));
        // The dot that tells the projectionist to change the reel.
        let round = iced::Border { radius: 4.0.into(), ..Default::default() };
        let mark: El = if on {
            container(mark_of("nav", l.accent, round)).width(7).height(7).into()
        } else {
            space().width(7).height(7).into()
        };
        r = r.push(
            row![word, container(mark).padding(pad(0.0, 0.0, 9.0, 0.0))].spacing(4).align_y(Center),
        );
    }
    if tight(app) {
        r = r.push(space::horizontal());
    }
    let r = r.push(corner(app, l.p.ink, l.accent));
    container(r)
        .padding([0.0, edge])
        .height(top())
        .width(Fill)
        .align_y(Center)
        .style(bg(l.p.paper))
        .into()
}

pub fn bar(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = (app.size.width, side(app.size.width));
    let t = small(app);
    let ground = mix(l.p.paper, l.p.paper_lift, 0.6);
    let name = plain(&t.title).to_uppercase();
    let words = column![
        label(name)
            .font(TITLE)
            .size(if w < 1300.0 { 24.0 } else { 27.0 })
            .line_height(1.1)
            .color(l.p.ink)
            .fill(),
        label(t.by).size(16.0).color(quiet(app)).fill()
    ]
    .spacing(2);
    let wide_ = w >= 1100.0;
    let shape = if wide_ { (112.0, 63.0) } else { (63.0, 63.0) };
    let pic = small_still(app, spot::BAR, &t.art, shape);
    let song = row![pic, rolled(app, words)].spacing(16).align_y(Center);
    let open = if app.stage { Message::Stage(false) } else { Message::Poster };
    let mut r = row![
        container(to_stage(song, open)).width(Length::FillPortion(if w < 1500.0 { 3 } else { 4 })),
        back_key(app, 22.0, l.p.ink, l.accent),
        play_key(app, t.icon, 64.0, toggle_play()),
        sign("next", 22.0, l.p.ink, l.accent, call("next_track")),
    ]
    .spacing(12)
    .align_y(Center);
    if w >= 860.0 {
        let clock = |s: f64| label(time(s)).size(17.0).color(quiet(app));
        let part = Length::FillPortion(if w < 1500.0 { 3 } else { 7 });
        r = r
            .push((w >= 1100.0).then(|| clock(app.pb.shown_position())))
            .push(container(strip(app, 58.0)).width(part))
            .push((w >= 1100.0).then(|| clock(app.pb.duration)));
    }
    let r = container(r.push(extras(app, w))).padding([0.0, edge]).height(Fill).align_y(Center);
    floor(app, ground, 0.0, column![hline(alpha(l.p.ink, 0.14)), r.width(Fill)].height(foot()))
}
/// Loads the size the film is made of, whatever is shown.
fn small_still<'a>(app: &'a App, name: &'static str, art: &str, (w, h): (f32, f32)) -> El<'a> {
    spot::Cover {
        name,
        base: match app.art.get(&cover_key(app, art, REEL)) {
            Some(a) => image(a.handle.clone())
                .width(w)
                .height(h)
                .content_fit(iced::ContentFit::Cover)
                .border_radius(2.0)
                .into(),
            None => container(artwork(app, art, REEL, 0.0, "music"))
                .center_x(w)
                .center_y(h)
                .clip(true)
                .into(),
        },
        handle: app.art.get(&cover_key(app, art, REEL)).map(|a| a.handle.clone()),
        rough: false,
        which: cover_now(app, spot::BAR, art, REEL).2,
        radius: 2.0.into(),
        filter: image::FilterMethod::Linear,
        flies: spot::travels(name) && (app.stage || app.theatre || app.route().media.scroll < 4.0),
        film: false,
    }
    .into()
}

/// Presenter, title and where it is from, as before a film begins.
fn titles<'a>(app: &App, t: &Top, w: f32, most: f32) -> (El<'a>, f32) {
    let l = &app.look;
    let (white, _) = screen(l);
    let name = t.title.to_uppercase();
    let (size, lines) = headline(&name, w, most);
    let by = (size * 0.13).clamp(17.0, 25.0);
    let plays = app.pb.now.is_some();
    let above =
        if plays && !t.by.is_empty() { format!("{} presents", t.by) } else { t.hello.into() };
    let below = if plays { origin(app, t) } else { t.by.clone() };
    let small = |s: String| label(s).size(by).color(alpha(white, 0.9)).fill().center();
    let words =
        column![small(above), big_middle(name, size, TITLE, 1.0, white, lines), small(below)]
            .spacing((size * 0.09).clamp(6.0, 16.0))
            .width(w);
    let tall = size * lines + by * 2.8 + (size * 0.18).clamp(12.0, 32.0);
    (rolled(app, words), tall)
}

/// Between cover and video, in a corner of the screen.
fn chooser(app: &App, edge: f32) -> Option<El<'_>> {
    let s = film::switch(app, 260.0)?;
    Some(container(s).width(Fill).align_x(iced::Right).padding(pad(18.0, edge, 0.0, 0.0)).into())
}

fn hero(app: &App, full: f32) -> El<'_> {
    let l = &app.look;
    let edge = side(full);
    let t = top_song(app);
    let plays = app.pb.now.is_some();
    let (white, _) = screen(l);
    let hot = lamp(l);
    let room = app.size.height - top() - if plays { foot() } else { 0.0 };
    // The row below looks in, so that one knows that there is more.
    let strip_h = (room * 0.13).clamp(52.0, 104.0);
    let foot_ = if plays { strip_h + 40.0 } else { 24.0 };
    // In a narrow window the switch takes a line of its own above the words.
    let ahead = if full < 700.0 && app.film.there() { 50.0 } else { 0.0 };
    let least = 400.0 + ahead;
    let h = (room * 0.86).clamp(least, 1000.0).min(full * 0.72 + foot_).max(least).round();
    let d = (h * 0.13).clamp(60.0, 86.0);
    let own = chosen_in(app, 64.0, (white, hot));
    let used = ahead + foot_ + d + 40.0 + if own.is_some() { 74.0 } else { 0.0 };
    let w = full - 2.0 * edge;
    let (words, _) = titles(app, &t, w, ((h - used) * 0.52).clamp(48.0, 236.0));
    let key = |n: &'static str, size: f32, msg| sign(n, size, white, hot, msg);
    let play = sealed(l, t.icon, d, Some((white, screen(l).1)), t.play.clone());
    let mut keys = row![].spacing(if full < 520.0 { 10 } else { 26 }).align_y(Center);
    if plays {
        let mix = sign(
            "shuffle",
            23.0,
            if app.pb.shuffle { hot } else { white },
            hot,
            call("toggle_shuffle"),
        );
        keys = keys
            .push(like(app, 23.0, (white, hot, hot)))
            .push(key("previous", 27.0, call("prev_track")))
            .push(play)
            .push(key("next", 27.0, call("next_track")))
            .push(mix);
    } else {
        keys = keys.push(play);
    }
    let front =
        column![space().height(ahead), space().height(Fill), words, space().height(24), keys]
            .push(space().height(Fill))
            .push(own)
            .push(space().height(foot_))
            .align_x(Center)
            .width(Fill);
    let glass = glass(app, l.p.paper, (0.0, h * 0.34), 0.26, app.hero_live());
    let glass = shaded(app, glass, &t.art, (h + ahead - foot_) * 0.5, (h - foot_) * 0.44);
    let msg = if plays { Message::Poster } else { t.play.clone() };
    let pic = projected(app, spot::FRONT, &t.art, (full, h), glass);
    let mut all = stack![to_stage(pic, msg), container(front).padding([0.0, edge]).height(h)];
    if plays {
        let under = |s: f64| label(time(s)).size(17.0).color(quiet(app));
        let clocks =
            row![under(app.pb.shown_position()), space::horizontal(), under(app.pb.duration)];
        let film_ = column![strip(app, strip_h), clocks].spacing(4);
        all = all.push(
            container(film_)
                .padding(pad(0.0, edge, 4.0, edge))
                .width(Fill)
                .height(h)
                .align_y(iced::Bottom),
        );
    }
    all.push(chooser(app, edge)).width(Fill).height(h).into()
}

/// The two colours a poster is printed in, and that of its words.
fn print_of(l: &Look, n: usize) -> (Color, Color, Color) {
    let c = face::chord(&l.t, l.accent);
    let (white, dark) = screen(l);
    let field = mix(theme::deep(c[n % 6], 3.2), dark, 0.12);
    (mix(field, dark, 0.62), mix(field, white, 0.72), field)
}
/// A poster. The same name always has the same one: the picture over all of it, below a title, or
/// small in the middle of one colour.
fn poster<'a>(app: &App, art: &str, name: &str, by: &str, n: usize, (w, h): (f32, f32)) -> El<'a> {
    let l = &app.look;
    let (white, _) = screen(l);
    let (dark, light, field) = print_of(l, n);
    let m = (w * 0.075).round();
    let up = name.to_uppercase();
    let inner = w - 2.0 * m;
    let size = fits(&up, inner, 2.0, w * 0.25).max(w * 0.1);
    let lines = if up.chars().count() as f32 * 0.4 * size > inner { 2.0 } else { 1.0 };
    let words = |align: iced::Alignment| -> El<'a> {
        let by_ =
            label(by.to_string()).size((w * 0.07).clamp(13.0, 17.0)).color(alpha(white, 0.82));
        if align == Center {
            let name = big_middle(up.clone(), size, TITLE, 0.98, white, lines);
            column![name, by_.fill().center()].spacing(w * 0.025).width(inner).into()
        } else {
            let name = big(up.clone(), size, TITLE, 0.98, white, lines);
            column![name, by_.fill()].spacing(w * 0.025).width(inner).into()
        }
    };
    let ground = container(space()).width(w).height(h).style(plate_bare(field, 2.0));
    let place = |content: El<'a>, y: iced::alignment::Vertical| {
        container(content).width(w).height(h).padding(m).center_x(w).align_y(y)
    };
    match n % 3 {
        // The whole sheet is the picture.
        0 => {
            let pic = still(app, art, (w, h), toned(dark, light, 0.92, 2.0), "playlist");
            let veil = scene(Pic::Lens, &[0.1, 0.0, h * 0.62, 0.3, 0.0], &[field, dark]);
            stack![
                pic,
                veil.round(2.0).size(w, h),
                place(words(Center), iced::alignment::Vertical::Bottom)
            ]
            .into()
        }
        // The title over the picture.
        1 => {
            let tall = (h * 0.6).round();
            let pic = still(app, art, (w, tall), toned(dark, light, 0.92, 2.0), "playlist");
            let pic = container(pic).height(h).align_y(iced::Bottom);
            let veil = scene(Pic::Lens, &[0.1, tall * 0.4, tall * 0.42, 0.0, 0.0], &[field, dark]);
            let veil = container(veil.size(w, tall)).height(h).align_y(iced::Bottom);
            stack![
                ground,
                pic,
                veil,
                place(words(iced::Alignment::Start), iced::alignment::Vertical::Top)
            ]
            .into()
        }
        // One round picture on plain colour, in the middle of what the words leave free.
        _ => {
            let by_h = (w * 0.07).clamp(13.0, 17.0) * 1.45;
            let free = h - m - lines * size * 0.98 - w * 0.025 - by_h;
            let d = (w * 0.76).min(free - m * 1.7).max(40.0).round();
            let pic = still(app, art, (d, d), toned(dark, light, 0.92, d / 2.0), "playlist");
            let above = ((free - d) / 2.0).round();
            let pic = container(pic).center_x(w).padding(pad(above, 0.0, 0.0, 0.0));
            stack![ground, pic, place(words(Center), iced::alignment::Vertical::Bottom)].into()
        }
    }
}
fn posters<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let gap = 26.0;
    let (n, cell) = columns(w, 176.0, gap, 6);
    let some = if n >= 4 { n } else { (n * 2).max(2) };
    let cards = all.iter().take(some.min(12)).enumerate().map(|(i, m)| {
        let (name, by) = (text(m, "title"), text(m, "subtitle"));
        tap(app, m, poster(app, text(m, "thumbnail"), name, by, i, (cell, (cell * 1.48).round())))
    });
    table(cards.collect(), n, cell, gap, 28.0)
}

/// Scenes as wide as they were filmed.
fn scenes<'a>(app: &'a App, all: &[Value], w: f32, least: f32) -> El<'a> {
    let l = &app.look;
    let gap = 24.0;
    let (n, cell) = columns(w, least, gap, all.len().clamp(1, 4));
    let shape = (cell, (cell * 0.5625).round());
    let cards = all.iter().take(if n < 3 { n * 2 } else { n }).map(|it| {
        let empty = if text(it, "kind") == "artist" { "user" } else { "music" };
        let words = column![
            label(text(it, "title")).size(18.0).color(l.p.ink).fill(),
            label(text(it, "subtitle")).size(16.0).color(quiet(app)).fill()
        ];
        let pic = still(app, text(it, "thumbnail"), shape, 2.0, empty);
        tap(app, it, column![pic, words.spacing(2)].spacing(12).width(cell))
    });
    table(cards.collect(), n, cell, gap, 26.0)
}

/// The cast. Portraits in black and white, in colour under the pointer.
fn cast<'a>(app: &'a App, all: &[Value], w: f32) -> El<'a> {
    let l = &app.look;
    let gap = 22.0;
    let (n, cell) = columns(w, 142.0, gap, all.len().clamp(1, 7));
    let shape = (cell, (cell * 1.24).round());
    let (white, dark) = screen(l);
    let cards = all.iter().take(n).map(|a| {
        let art = text(a, "thumbnail");
        let grey = still(app, art, shape, toned(dark, white, 1.0, 2.0), "user");
        let there = app.art.get(&cover_key(app, art, shape.0.max(shape.1))).is_some();
        let own: El = if there { still(app, art, shape, 2.0, "user") } else { space().into() };
        let name = label(text(a, "title")).size(18.0).color(l.p.ink).fill().center();
        let all = column![reveal(grey, own), name].spacing(12).width(cell);
        mouse_area(all)
            .on_press(Message::OpenCard(a.clone()))
            .on_right_press(Message::OpenMenu(MenuFor::Card(a.clone())))
            .interaction(iced::mouse::Interaction::Pointer)
            .into()
    });
    table(cards.map(|c: El| wave(c).into()).collect(), n, cell, gap, 20.0)
}

/// A line of the credits: what it is ends where whose it is begins.
fn credit<'a>(name: &str, by: &str, (ink, dim): (Color, Color), size: f32, on: bool) -> El<'a> {
    let mut left = label(name.to_string()).size(size).color(ink).fill().align_right();
    if on {
        left = left.font(ORBIT_BOLD);
    }
    let right = label(by.to_string()).size(size).color(dim).fill();
    row![
        container(left).width(Length::FillPortion(1)),
        container(right).width(Length::FillPortion(1))
    ]
    .spacing(28)
    .align_y(Center)
    .into()
}
fn entry<'a>(app: &App, it: &Value) -> El<'a> {
    let inks = (app.look.p.ink, quiet(app));
    let r = credit(text(it, "title"), text(it, "subtitle"), inks, 19.0, false);
    container(r).height(46).align_y(Center).width(Fill).into()
}

fn moods<'a>(app: &'a App, d: &Day, w: f32) -> El<'a> {
    let l = &app.look;
    let size = (w * 0.03).clamp(25.0, 40.0);
    let all = d.moods.iter().enumerate().map(|(i, (name, key))| {
        let on = !d.mood.is_empty() && *key == d.mood;
        let ink = if on { l.accent } else { alpha(l.p.ink, 0.66) };
        let word = label(name.to_uppercase()).font(TITLE).size(size).line_height(1.1);
        container(link(word, ink, l.accent, mood_msg(d, i)))
            .padding(pad(3.0, size * 0.62, 3.0, 0.0))
            .into()
    });
    row(all.collect::<Vec<_>>()).wrap().into()
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let part = |name: &str, about: About, way: &Option<Message>, body: El<'a>| -> El<'a> {
        container(column![led(app, title(app, name, w), about, way), body].spacing(24))
            .padding([0.0, edge])
            .into()
    };
    let mut all = column![].spacing(68).width(Fill);
    if !d.mood.is_empty() {
        let all = all.push(container(moods(app, d, w)).padding([0.0, edge]));
        let more = d.has_more(app).then(|| container(d.more(app)).padding([0.0, edge]));
        return container(all.push(more).spacing(40)).padding(pad(24.0, 0.0, 0.0, 0.0)).into();
    }
    if !d.mixes.1.is_empty() {
        let own = d.mixes.0 == "Your playlists";
        let name = if own { "Your playlists" } else { "Now showing, made for you" };
        all = all.push(part(name, About::Lists, &d.ways.mixes, posters(app, &d.mixes.1, w)));
    }
    if !d.recent.is_empty() {
        let body = scenes(app, &d.recent, w, 230.0);
        all = all.push(part("Recently played", About::Things, &d.ways.recent, body));
    }
    if !d.artists.is_empty() {
        all = all.push(part("The cast", About::People, &d.ways.artists, cast(app, &d.artists, w)));
    }
    if d.songs.1.len() >= 3 {
        let rows = (0..d.songs.1.len().min(8))
            .map(|i| tap_song(app, &d.songs, i, wave(entry(app, &d.songs.1[i]))));
        let rows = container(column(rows)).max_width(980.0);
        let body = container(rows).center_x(Fill).into();
        all = all.push(part(&d.songs.0, About::Things, &d.ways.songs, body));
    }
    if d.fresh.1.len() >= 2 {
        let body = scenes(app, &d.fresh.1, w, 230.0);
        all = all.push(part(&d.fresh.0, About::Things, &d.ways.fresh, body));
    }
    if !d.moods.is_empty() {
        let body = column![title(app, "By mood", w), moods(app, d, w)].spacing(18);
        all = all.push(container(body).padding([0.0, edge]));
    }
    if d.has_more(app) {
        all = all.push(container(d.more(app)).padding([0.0, edge]));
    }
    column![hero(app, full), space().height(48), all].into()
}

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let left_w = (full * 0.225).clamp(240.0, 350.0).round();
    // The keys below must be there without scrolling.
    let room = app.size.height - top() - if app.pb.now.is_some() { foot() } else { 0.0 };
    let h = (left_w * 1.46).min(room - 196.0).max(270.0).round();
    let n = list.title.bytes().map(usize::from).sum::<usize>();
    let sheet = poster(app, list.art, list.title, &list.meta, n * 3, (left_w, h));
    let mix = Message::PlayFrom(None, Some(true));
    let keys = row![
        container(sign("shuffle", 21.0, l.p.ink, l.accent, mix)).width(Fill).align_x(iced::Right),
        play_key(app, "play", 74.0, Message::PlayFrom(None, Some(false))),
        container(list.more(app)).width(Fill),
    ]
    .spacing(12)
    .align_y(Center);
    let left = column![sheet, keys, super::super::media::filter(app, "Find in it")]
        .spacing(18)
        .align_x(Center)
        .width(left_w);
    let gap = (full * 0.045).clamp(30.0, 72.0);
    let w = full - 2.0 * edge - left_w - gap;
    let right = list.rows(app, 50.0, |i| {
        let t = list.song(i);
        let on = list.plays(app, i);
        let (ink, dim) = if on { (l.accent, l.accent) } else { (l.p.ink, quiet(app)) };
        let lead: El = if on {
            sounding(app, 24.0, l.accent)
        } else {
            label((i + 1).to_string()).size(17.0).color(dim).into()
        };
        let words: El = if w >= 600.0 {
            credit(&t.title(), &t.artists(), (ink, dim), 19.0, on)
        } else {
            let name = label(t.title()).size(18.0).color(ink).fill();
            column![name, label(t.artists()).size(15.0).color(dim).fill()].spacing(1).into()
        };
        let r = row![container(lead).center_x(40), container(words).width(Fill)]
            .push(row_heart(app, &t, (l.p.ink, l.accent)))
            .push(label(t.duration()).size(17.0).color(dim).width(52).align_right())
            .spacing(14)
            .align_y(Center);
        list.press(app, i, hovered_row(l, container(r).height(50).align_y(Center)))
    });
    beside(app, &list, left_w, gap, 26.0, left.into(), right)
}

pub fn search(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let size = (w * 0.075).clamp(40.0, 104.0);
    let head = column![ask(app, size, TITLE, "What are we playing?"), hline(alpha(l.p.ink, 0.35))];
    let head = container(head.spacing(4)).padding(pad(10.0, edge, 0.0, edge));
    let body: El = match found(app) {
        Err(e) => container(e).padding(pad(24.0, edge, 0.0, edge)).height(Fill).into(),
        Ok(f) => {
            let mut r = row![].spacing((w * 0.04).clamp(24.0, 60.0));
            if let Some(t) = f.top.as_ref().filter(|_| w >= 780.0) {
                r = r.push(best(app, t, (w * 0.36).clamp(300.0, 560.0).round()));
            }
            let songs = f.songs.iter().take(8).map(|s| {
                let t = Track(s);
                let words = column![
                    label(t.title()).size(18.0).color(l.p.ink).fill(),
                    label(t.artists()).size(15.0).color(quiet(app)).fill()
                ];
                let r = row![
                    still(app, &t.thumbnail(), (75.0, 42.0), 2.0, "music"),
                    words.spacing(1).width(Fill),
                    row_heart(app, &t, (l.p.ink, l.accent)),
                    label(t.duration()).size(16.0).color(quiet(app)).width(48).align_right()
                ]
                .spacing(16)
                .align_y(Center);
                song_press(app, s, container(r).height(58).align_y(Center))
            });
            r = r.push(container(column(songs).push(more_songs(app, &f))).width(Fill));
            let mut all = column![r].spacing(56);
            for (name, some, key) in
                [("Albums", &f.albums, "albums"), ("Playlists", &f.playlists, "playlists")]
            {
                if !some.is_empty() {
                    let way = found_all(some, key);
                    let head = led(app, title(app, name, w), About::Things, &way);
                    all = all.push(column![head, posters(app, some, w)].spacing(24));
                }
            }
            scrolled(app, all.push(space().height(under(app))).padding(pad(26.0, edge, 0.0, edge)))
        }
    };
    column![head, answer(app, (edge, edge), body)].into()
}
/// The best answer on the wide screen, its name in it.
fn best<'a>(app: &'a App, t: &Value, w: f32) -> El<'a> {
    let l = &app.look;
    let (white, dark) = screen(l);
    let h = (w * 0.5625).round().max(210.0);
    let empty = if text(t, "kind") == "artist" { "user" } else { "music" };
    let pic = still(app, text(t, "thumbnail"), (w, h), 2.0, empty);
    let glass =
        scene(Pic::Lens, &[0.12, 0.0, h * 0.72, 0.4, 0.1], &[dark, dark]).round(2.0).size(w, h);
    let m = (w * 0.05).round();
    let name = text(t, "title").to_uppercase();
    let (size, lines) = headline(&name, w - 2.0 * m, h * 0.34);
    let words = column![
        big(name, size, TITLE, 1.0, white, lines),
        label(text(t, "subtitle")).size(17.0).color(alpha(white, 0.86)).fill()
    ];
    let words = container(words.spacing(6)).padding(m).width(w).height(h).align_y(iced::Bottom);
    tap(app, t, stack![pic, glass, words].width(w).height(h))
}

/// The bars above and below a wide picture on a narrower screen.
fn masked<'a>(l: &Look, h: f32) -> El<'a> {
    let bar = || container(space()).width(Fill).height(h).style(bg(screen(l).1));
    column![bar(), space().height(Fill), bar()].width(Fill).height(Fill).into()
}

pub fn lyrics(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let h = app.size.height - foot() - top();
    let (white, dark) = screen(l);
    let t = top_song(app);
    let sung_ = sings(app);
    // The words stand where subtitles do, the next line already in the bar below.
    let bars = (h * 0.13).clamp(44.0, 120.0).round();
    let shade = if sung_ { 0.3 } else { 0.78 };
    let mut glass = glass(app, dark, (bars * 1.2, h * 0.52), shade, app.hero_live());
    if sung_ {
        glass = shaded(app, glass, &t.art, h * 0.68, h * 0.24);
    }
    let pic = projected(app, spot::FRONT, &t.art, (w, h), glass);
    let pic = to_stage(pic, Message::Poster);
    if !sung_ {
        let words = container(verses(app)).padding([0.0, edge]).height(Fill);
        return stack![pic, masked(l, 12.0), words].into();
    }
    let across = (w - 2.0 * edge).min(1300.0);
    let size = (across * 0.05).min(h * 0.095).clamp(25.0, 68.0);
    let less = (size * 0.5).clamp(17.0, 29.0);
    let near = |step: i32, a: f32| {
        let c = alpha(white, a);
        sung(app, step, less, theme::ui(), (c, c)).leading(1.2).within(bars * 0.8).centred()
    };
    let now = sung(app, 0, size, ORBIT_BOLD, (white, alpha(white, 0.42)))
        .leading(1.24)
        .voice(Voice::Caption(alpha(dark, 0.8)))
        .within(h * 0.4)
        .centred();
    let above = container(near(-1, 0.5)).width(across);
    let next = container(near(1, 0.62)).width(across).height(bars).align_y(Center);
    let all = column![
        space().height(Fill),
        above,
        space().height(less * 0.7),
        container(now).width(across)
    ]
    .push(space().height((h * 0.035).max(10.0)))
    .push(next)
    .align_x(Center)
    .width(Fill);
    let tools = container(lyric_tools(app, white, lamp(l)))
        .width(Fill)
        .height(Fill)
        .align_x(iced::Right)
        .padding(pad(8.0, edge, 0.0, 0.0));
    let mut all = stack![pic, masked(l, bars), container(all).clip(true).height(Fill), tools];
    // Beside the lyric tools, or below them where both do not fit.
    let low = if w < 620.0 { bars + 12.0 } else { 7.0 };
    if let Some(s) = film::switch(app, 260.0) {
        all = all.push(container(s).padding(pad(low, 0.0, 0.0, edge)));
    }
    all.width(Fill).height(Fill).into()
}

/// The small print below a film poster. Only what is known.
fn billing(app: &App, t: &Top) -> String {
    let mut all = Vec::new();
    if !t.by.is_empty() {
        all.push(format!("{} presents", t.by));
    }
    all.push(format!("\u{201c}{}\u{201d}", t.title));
    if !t.album.is_empty() {
        all.push(format!("from the album {}", t.album));
    }
    if app.pb.duration > 0.0 {
        all.push(format!("running time {}", long(app.pb.duration)));
    }
    let n = app.pb.queue_items.len();
    if n > 1 {
        all.push(format!("reel {} of {n}", app.pb.current_index + 1));
    }
    if let Some((_, next)) = coming(app, 1).first() {
        all.push(format!("followed by {}", plain(&Track(next).title())));
    }
    all.join("   ").to_uppercase()
}

pub fn player(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let h = app.size.height - top();
    let t = top_song(app);
    let (white, dark) = screen(l);
    let hot = lamp(l);
    let slim = w < 760.0;
    let low = h < 560.0;
    let d = if low { 60.0 } else { 84.0 };
    let glass = glass(app, dark, (h * 0.1, h * 0.74), 0.12, app.hero_live());
    let glass = shaded(app, glass, &t.art, h * 0.58, h * 0.26);
    let pic = projected(app, spot::FRONT, &t.art, (full, h), glass);
    let pic = to_stage(pic, Message::Stage(true));
    let (words, _) = titles(app, &t, w, (h * 0.3).clamp(44.0, 280.0));
    let print =
        label(billing(app, &t)).font(TITLE).size(if slim { 17.0 } else { 20.0 }).tracking(0.6);
    let print = print.color(alpha(white, 0.66)).fill().center();
    let clock = |s: f64| label(time(s)).size(18.0).color(alpha(white, 0.85));
    let strip_h = (h * 0.11).clamp(46.0, 96.0);
    let track = row![clock(app.pb.shown_position()), strip(app, strip_h), clock(app.pb.duration)]
        .spacing(16)
        .align_y(Center);
    let key = |n: &'static str, size: f32, msg| sign(n, size, white, hot, msg);
    let play = sealed(l, t.icon, d, Some((white, dark)), toggle_play());
    let keys = row![
        like(app, 23.0, (white, hot, hot)),
        key("previous", 26.0, call("prev_track")),
        play,
        key("next", 26.0, call("next_track")),
        key("mic", 22.0, Message::Stage(true)),
        key("chevron-down", 24.0, Message::Stage(false)),
    ]
    .spacing(if slim { 6 } else { 18 })
    .align_y(Center);
    let all = column![space().height(Fill), words]
        .push((!low).then_some(print))
        .push(track)
        .push(keys)
        .push(space().height(if low { 10.0 } else { h * 0.02 }))
        .spacing(if low { 10.0 } else { (h * 0.022).clamp(12.0, 24.0) })
        .align_x(Center)
        .width(Fill);
    stack![pic, container(all).padding([0.0, edge]).height(Fill)]
        .push(chooser(app, edge))
        .width(Fill)
        .height(Fill)
        .into()
}

pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let l = &app.look;
    let t = small(app);
    let low = s.height < 380.0;
    let strip_h = if low { 34.0 } else { 46.0 };
    let below = strip_h + small::TOOLS + if low { 118.0 } else { 146.0 };
    let shape = (s.width, (s.height - below).max(70.0).round());
    let glass = glass(app, l.p.paper, (0.0, shape.1 * 0.36), 0.0, app.playing());
    let pic = roam(
        app.playing() && !app.film.showing(),
        now_showing(app, spot::MINI, &t.art, (shape.0, shape.1 - 1.0)),
    );
    let pic = grip(stack![pic, glass.size(shape.0, shape.1)].width(shape.0).height(shape.1));
    let name = t.title.to_uppercase();
    let size = fits(&name, s.width - 40.0, 1.0, if low { 30.0 } else { 42.0 }).max(24.0);
    let words = column![
        label(name).font(TITLE).size(size).line_height(1.05).color(l.p.ink).fill().center(),
        label(t.by).size(if low { 15.0 } else { 17.0 }).color(quiet(app)).fill().center()
    ]
    .spacing(2);
    let keys = row![
        sign("previous", 22.0, l.p.ink, l.accent, call("prev_track")),
        play_key(app, t.icon, if low { 48.0 } else { 62.0 }, toggle_play()),
        sign("next", 22.0, l.p.ink, l.accent, call("next_track"))
    ]
    .spacing(18)
    .align_y(Center);
    let body = column![
        pic,
        grip(container(words).padding([0, 20]).height(if low { 50 } else { 64 }).align_y(Center)),
        container(strip(app, strip_h)).padding([0, 18]),
        keys,
        tools
    ]
    .spacing(if low { 4 } else { 6 })
    .align_x(Center);
    let open = container(enlarge(screen(l).0, lamp(l))).width(Fill).align_x(iced::Right).padding(4);
    stack![body, open].push(film::switch(app, 170.0).map(|s| container(s).padding(8))).into()
}
