//! Comic: panels, speech bubbles and loud lettering.

use super::*;
use crate::face::{BANG, COMIC};
use crate::widgets::shout::Shout;
use iced::widget::column;

const LINE: f32 = 6.0;

const NIB: Color = Color::from_rgb8(0x11, 0x11, 0x11);

fn caps(s: &str) -> String {
    s.to_uppercase()
}
fn colours(app: &App) -> [Color; 6] {
    face::chord(&app.look.t, app.look.accent)
}
fn black(app: &App) -> Color {
    app.look.p.ink
}
fn page(app: &App) -> Color {
    app.look.p.paper_lift
}
fn wide(app: &App) -> (f32, f32) {
    let w = super::super::home::full_width(app);
    (w, side(w))
}
/// The outline of letters is always dark, even where panels have light lines.
fn outline(app: &App) -> Color {
    if app.look.paper_dark() {
        mix(app.look.p.paper, Color::BLACK, 0.5)
    } else {
        app.look.p.ink
    }
}
fn bang(app: &App, s: &str, size: f32, c: Color) -> Shout {
    shout(caps(s), size, c, outline(app)).font(BANG, 0.96)
}
fn cry(s: &str) -> String {
    let s = caps(s);
    if s.ends_with(|c: char| c.is_alphanumeric()) {
        s + "!"
    } else {
        s
    }
}

pub(super) fn panel<'a>(
    app: &App,
    c: Color,
    h: Option<f32>,
    under: Option<Scene>,
    content: impl Into<El<'a>>,
) -> El<'a> {
    let line = black(app);
    let mut s = stack![content.into()].width(Fill);
    if let Some(p) = under {
        s = s.push_under(p);
    }
    let mut b = container(s).padding(LINE).width(Fill).style(plate_line(c, line, LINE));
    if let Some(h) = h {
        b = b.height(h);
    }
    b.into()
}
fn plate_line(c: Color, line: Color, w: f32) -> impl Fn(&iced::Theme) -> container::Style {
    move |_| fill_style(c, border(line, w, 0.0))
}
pub(super) fn rays(app: &App, c: Color, x: f32, y: f32, dots: bool) -> Scene {
    let dark = mix(c, outline(app), 0.42);
    let inks = [c, mix(c, Color::WHITE, 0.26), alpha(dark, 0.33)];
    let on = if dots { 1.0 } else { 0.0 };
    scene(Pic::Rays, &[x, y, 15f32.to_radians(), on, 14.0, 0.32], &inks)
}
fn dots(c: Color) -> Scene {
    scene(Pic::Dots, &[0.0, 0.0, 0.0, 0.0, 14.0, 0.32], &[c])
}
fn shade(app: &App, c: Color) -> Color {
    alpha(mix(c, outline(app), 0.42), 0.4)
}

fn caption<'a>(app: &App, s: &str, c: Color) -> El<'a> {
    let words = label(caps(s)).font(BANG).size(28.0).color(face::on(c));
    let back = scene(Pic::Sheet, &[-0.021, 4.0, 0.0], &[c, black(app)]);
    stack![container(words).padding([14, 22])].push_under(back).into()
}
pub fn playing<'a>(app: &App, name: &'static str, url: &str, px: f32, angle: f32) -> El<'a> {
    if !app.film.showing() {
        return film::switched(app, tilted(app, url, px, angle), px);
    }
    let pic = playing_cover(app, name, url, px, 0.0);
    container(pic).padding(LINE).style(plate_bare(black(app), 0.0)).into()
}
fn tilted<'a>(app: &App, url: &str, px: f32, angle: f32) -> El<'a> {
    let (line, fall) = ((px * 0.022).clamp(5.0, 9.0), (px * 0.038).clamp(7.0, 16.0));
    let all = px + 2.0 * line;
    let room = all * (angle.abs().sin() + angle.cos()) + fall + 2.0;
    let k = black(app);
    let back =
        scene(Pic::Sheet, &[angle, line, fall, 0.0, all, all], &[page(app), k]).size(room, room);
    let pic: El = match app.art.get(&crate::art::thumb(url, px * app.density())) {
        Some(a) => image(a.handle.clone())
            .width(px)
            .height(px)
            .content_fit(iced::ContentFit::Cover)
            .rotation(iced::Rotation::Floating(iced::Radians(angle)))
            .into(),
        None => artwork(app, url, px, 0.0, "music"),
    };
    let pad_ = (room - fall - px) / 2.0;
    stack![
        container(space()).width(room).height(room),
        back,
        container(pic).padding(pad(pad_, 0.0, 0.0, pad_))
    ]
    .into()
}
fn bubble<'a>(app: &App, tail: (f32, f32), flat: bool, content: impl Into<El<'a>>) -> El<'a> {
    let (long, y) = if flat { (24.0, 18.0) } else { (42.0, 34.0) };
    let back = scene(Pic::Bubble, &[LINE, tail.0, long, tail.1], &[page(app), black(app)]);
    let c = container(content).width(Fill).center_x(Fill).padding(pad(y, 44.0, y + long, 44.0));
    stack![c].push_under(back).into()
}
fn key<'a>(
    app: &App,
    name: &'static str,
    d: f32,
    (ground, ink): (Color, Color),
    msg: Message,
) -> El<'a> {
    if matches!(name, "play" | "pause") {
        return sealed(&app.look, name, d, Some((ground, ink)), msg);
    }
    solid(name, d * 0.47, (d, d), 0.0, (ground, ink), Some((black(app), 4.0)), msg)
}
fn loud<'a>(app: &App, s: &str, size: f32) -> crate::widgets::label::Label {
    label(caps(s)).font(BANG).size(size).color(app.look.p.ink)
}

pub fn nav(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let name =
        bang(app, "Duskytunes!", if w >= 1000.0 { 46.0 } else { 32.0 }, colours(app)[1]).thick(3.5);
    let small = w < 860.0;
    let name = mouse_area(name)
        .on_press(go(app, Page::Home))
        .interaction(iced::mouse::Interaction::Pointer);
    let mut r = row![].spacing(if small { 2 } else { 8 }).align_y(Center);
    if !slim(app) {
        r = r.push(name).push(space::horizontal());
    }
    let (k, y) = (l.p.ink, colours(app)[2]);
    for (name, _, page) in PAGES {
        let on = here(app, page);
        let b = button(label(caps(name)).font(BANG).size(if small { 23.0 } else { 27.0 }))
            .padding([6, if small { 10 } else { 16 }])
            .on_press(go(app, page));
        let soft = alpha(y, 0.9);
        let b = b.style(move |_, st| looks::Style {
            background: match (on, st) {
                (true, _) | (_, looks::Status::Active) => None,
                _ => Some(soft.into()),
            },
            text_color: if on {
                if face::on(k) == Color::WHITE {
                    y
                } else {
                    face::on(k)
                }
            } else if st == looks::Status::Active {
                k
            } else {
                face::on(y)
            },
            ..looks::Style::default()
        });
        r = r.push(marked(b, on.then(|| mark_of("nav", k, iced::Border::default()))));
    }
    if slim(app) {
        r = r.push(space::horizontal());
    }
    let r = r.push(space().width(8)).push(corner(app, l.p.ink, l.accent));
    container(r).padding([0.0, edge]).height(top()).align_y(Center).into()
}

pub fn bar(app: &App) -> El<'_> {
    let l = &app.look;
    let c = colours(app);
    let (w, edge) = (app.size.width, side(app.size.width));
    let ground = outline(app);
    let ink = Color::WHITE;
    let t = small(app);
    let words = column![
        label(caps(&t.title)).font(BANG).size(29.0).color(ink).fill(),
        label(t.by).font(COMIC).size(19.0).color(ink).fill()
    ]
    .spacing(2);
    let pic = container(playing_cover(app, spot::BAR, &t.art, 66.0, 0.0))
        .padding(4)
        .style(plate_bare(ink, 0.0));
    let song = row![pic, rolled(app, words)].spacing(22).align_y(Center);
    let open = if app.stage { Message::Stage(false) } else { Message::Poster };
    let mut r = row![
        container(to_stage(song, open)).width(Length::FillPortion(if w < 1100.0 { 4 } else { 3 })),
        back_key(app, 30.0, ink, c[2]),
        key(app, t.icon, 70.0, (c[2], face::on(c[2])), toggle_play()),
        sign("next", 30.0, ink, c[2], call("next_track")),
    ]
    .spacing(16)
    .align_y(Center);
    if w >= 820.0 {
        let clock = |s: f64| label(time(s)).size(20.0).color(ink);
        r = r
            .push((w >= 1100.0).then(|| clock(app.pb.shown_position())))
            .push(
                container(seek(app, Rail::Stripes, 32.0, [c[2], c[1], ink]))
                    .width(Length::FillPortion(4)),
            )
            .push((w >= 1100.0).then(|| clock(app.pb.duration)));
    }
    let r = r.push(extras_in(app, w, ink, if l.paper_dark() { l.accent } else { c[2] }));
    let r = container(r).padding([0.0, edge]).height(foot()).align_y(Center);
    floor(app, ground, 0.0, r)
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let c = colours(app);
    let mut all = column![].spacing(20).width(Fill);
    let gap = || space().height(16);
    if d.mood.is_empty() {
        all = all.push(hero(app, w));
        if !d.recent.is_empty() {
            let (n, cell) = columns(w, 230.0, 16.0, 4);
            let cards = d.recent.iter().take(if n == 3 { 6 } else { 8 }).enumerate();
            let cards = cards.map(|(i, it)| card(app, it, cell, c[(i * 5 + i / 4) % 6]));
            all = all
                .push(gap())
                .push(led(
                    app,
                    caption(app, "Earlier that day...", c[2]),
                    About::Things,
                    &d.ways.recent,
                ))
                .push(table(cards.collect(), n, cell, 16.0, 16.0));
        }
        if !d.mixes.1.is_empty() {
            let (n, cell) = columns(w - 8.0, 200.0, 18.0, 6);
            let cards =
                d.mixes.1.iter().take(n).enumerate().map(|(i, m)| issue(app, m, cell, i, c[i % 6]));
            all = all
                .push(gap())
                .push(led(
                    app,
                    caption(app, "Collect them all!", c[0]),
                    About::Lists,
                    &d.ways.mixes,
                ))
                .push(table(cards.collect(), n, cell, 18.0, 24.0));
        }
        if !d.artists.is_empty() {
            let (n, cell) = columns(w - 80.0, 150.0, 14.0, 8);
            let cast = d.artists.iter().take(n).map(|a| {
                let px = cell.min(144.0);
                let pic = container(cover(app, a, px, px / 2.0))
                    .padding(LINE)
                    .style(plate_bare(black(app), px));
                let name = label(text(a, "title")).font(COMIC).size(18.0).color(app.look.p.ink);
                let name = container(name).padding([4, 10]).max_width(cell).style(plate_line(
                    page(app),
                    black(app),
                    4.0,
                ));
                let c = column![pic, name].spacing(-14.0).align_x(Center);
                container(tap(app, a, c)).center_x(cell).into()
            });
            let red = c[1];
            let body = column![
                led(app, caption(app, "The cast", c[2]), About::People, &d.ways.artists),
                table(cast.collect(), n, cell, 14.0, 14.0)
            ];
            let body = container(body.spacing(20)).padding([26, 34]);
            all = all.push(gap()).push(panel(app, red, None, Some(dots(alpha(c[2], 0.4))), body));
        }
        if d.songs.1.len() >= 3 {
            let n = d.songs.1.len().min(6);
            let rows = (0..n).map(|i| {
                let it = &d.songs.1[i];
                let r = strip(
                    app,
                    i,
                    text(it, "thumbnail"),
                    text(it, "title"),
                    text(it, "subtitle").into(),
                    text(it, "duration").into(),
                    false,
                    w,
                    &Track(it),
                );
                tap_song(app, &d.songs, i, r)
            });
            all = all
                .push(gap())
                .push(led(app, caption(app, &d.songs.0, c[3]), About::Things, &d.ways.songs))
                .push(column(rows).spacing(8));
        }
        if d.fresh.1.len() >= 2 {
            let (n, cell) = columns(w, 230.0, 16.0, 5);
            let cards = d
                .fresh
                .1
                .iter()
                .take(n)
                .enumerate()
                .map(|(i, it)| card(app, it, cell, c[(i + 2) % 6]));
            all = all
                .push(gap())
                .push(led(
                    app,
                    caption(app, "Hot off the press!", c[4]),
                    About::Things,
                    &d.ways.fresh,
                ))
                .push(table(cards.collect(), n, cell, 16.0, 16.0));
        }
    }
    if !d.moods.is_empty() {
        let words = (0..d.moods.len()).map(|i| {
            let on = d.moods[i].1 == d.mood;
            let size = [92.0, 84.0, 74.0, 74.0, 76.0, 96.0, 78.0, 80.0][i % 8]
                * if w >= 1000.0 { 1.0 } else { 0.62 };
            let end = ["!", "!!", "", "...", "", "!!", "", ""][i % 8];
            let c = if on { Color::WHITE } else { c[i % 6] };
            let word = bang(app, &format!("{}{end}", d.moods[i].0), size, c).shadow(5.0);
            let word = mouse_area(word)
                .on_press(mood_msg(d, i))
                .interaction(iced::mouse::Interaction::Pointer);
            reveal(word, space()).lift(6.0).into()
        });
        let words = row(words).spacing(30).wrap().vertical_spacing(10.0);
        all = all.push(gap()).push(caption(app, "Pick a sound effect!", c[2])).push(words);
    }
    if d.has_more(app) {
        all = all.push(gap()).push(d.more(app));
    }
    container(all).padding(pad(4.0, edge, 0.0, edge)).into()
}

fn card<'a>(app: &App, it: &Value, w: f32, c: Color) -> El<'a> {
    let k = black(app);
    let px = w * 0.72;
    let pic = container(cover(app, it, px, 0.0)).padding(5).style(plate_bare(k, 0.0));
    let pic = container(pic).center_x(Fill).padding([20, 0]);
    let words = column![
        loud(app, text(it, "title"), 28.0).fill(),
        label(text(it, "subtitle")).font(COMIC).size(18.0).color(app.look.p.ink).fill()
    ];
    let words = container(words).padding([10, 18]).width(Fill).style(bg(page(app)));
    let line = container(space()).width(Fill).height(5).style(bg(k));
    let body = column![pic, line, words];
    container(tap(app, it, panel(app, c, None, Some(dots(shade(app, c))), body))).width(w).into()
}
fn issue<'a>(app: &App, it: &Value, w: f32, i: usize, c: Color) -> El<'a> {
    let k = black(app);
    let line = || container(space()).width(Fill).height(5).style(bg(k));
    let ink = app.look.p.ink;
    let top = row![
        label(format!("No. {}", i + 1)).size(18.0).color(ink),
        label(text(it, "subtitle")).size(18.0).color(ink).fill().align_right()
    ];
    let top = container(top.spacing(10)).padding([7, 12]).style(bg(page(app)));
    let name = bang(app, text(it, "title"), 50.0, Color::WHITE).thick(4.0).center().within(2.0);
    let name = container(name).padding([0, 8]).center_y(130);
    let body = column![top, line(), name, line(), cover(app, it, w - 2.0 * LINE, 0.0)];
    let b = container(panel(app, c, None, None, body)).width(w).style(move |_| container::Style {
        shadow: iced::Shadow { color: k, offset: iced::Vector::new(8.0, 8.0), blur_radius: 0.0 },
        ..fill_style(k, border(Color::TRANSPARENT, 0.0, 0.0))
    });
    tap(app, it, b)
}

fn hero(app: &App, w: f32) -> El<'_> {
    let l = &app.look;
    let c = colours(app);
    let t = top_song(app);
    let two = w >= 1080.0;
    let main_w = if two { w - 516.0 } else { w };
    // In a narrow window the title stands below the cover.
    let slim = main_w < 520.0;
    let h = if w >= 760.0 || slim { 560.0 } else { 400.0 };
    let art = (main_w * 0.38).clamp(if slim { 150.0 } else { 120.0 }, 360.0);
    let when = match crate::clock::hour() {
        5..12 if main_w < 760.0 => "That morning...",
        12..18 if main_w < 760.0 => "That afternoon...",
        _ if main_w < 760.0 => "That evening...",
        5..12 => "That morning, you pressed play...",
        12..18 => "That afternoon, you pressed play...",
        _ => "That evening, you pressed play...",
    };
    let by = loud(app, &t.by, 30.0);
    let by = container(by).padding([10, 18]).style(plate_line(page(app), black(app), 4.0));
    // Leave room for the names below, however long the title is.
    let lines = match t.title.chars().count() {
        19.. => 3.0,
        _ if t.title.contains(' ') => 2.0,
        _ => 1.0,
    };
    let taken = if slim { 190.0 + art * 1.2 } else { 190.0 };
    let size = (main_w * 0.155).min(156.0).min((h - taken) / lines);
    let pic = to_stage(playing(app, spot::FRONT, &t.art, art, 0.07), Message::Poster);
    let (above, beside) =
        if slim { (Some(container(pic).center_x(Fill)), None) } else { (None, Some(pic)) };
    let words = column![
        caption(app, when, c[2]),
        space::vertical(),
        above,
        bang(app, &cry(&t.title), size, c[2]).shadow(9.0).within(3.0),
        space().height(14),
        by,
        space::vertical()
    ];
    let r = row![container(words).width(Fill).height(Fill), beside].spacing(16).align_y(Center);
    let r = container(r).padding(pad(18.0, 26.0, 18.0, 26.0)).height(Fill);
    let main = panel(app, c[0], Some(h), Some(rays(app, c[0], 0.5, 0.5, true)), r);
    if !two {
        return main;
    }
    let star = scene(Pic::Burst, &[14.0, 0.66, 9.0], &[c[1], black(app)])
        .size(300.0, 236.0)
        .live(app.hero_live());
    let word = if app.playing() { "WHAM!" } else { "PLAY\nIT!" };
    let word = shout(word, 44.0, Color::WHITE, outline(app)).thick(3.0).center();
    let star: El = match chosen_in(app, 200.0, (NIB, NIB)) {
        Some(p) => container(p).width(300).into(),
        None => stack![star, container(word).center(Fill)].width(300).height(236).into(),
    };
    let keys = column![
        key(app, t.icon, 92.0, (page(app), l.p.ink), t.play),
        key(app, "next", 66.0, (black(app), page(app)), call("next_track")),
    ]
    .spacing(16)
    .align_x(Center);
    let r = row![keys, space::horizontal(), star].align_y(Center);
    let one = container(r).padding([0, 22]).height(Fill).align_y(Center);
    let one = panel(app, c[2], Some(h / 2.0 - 8.0), Some(dots(alpha(c[4], 0.55))), one);
    let mut next = column![loud(app, "Next, in this issue", 30.0), space().height(8)];
    for (i, s) in coming(app, 4) {
        let t = Track(s);
        let r = row![
            label(t.title()).size(20.0).color(l.p.ink).fill(),
            label(t.duration()).size(20.0).color(l.p.ink)
        ];
        let line = container(space()).width(Fill).height(3).style(bg(black(app)));
        next = next.push(line).push(tap_next(
            app,
            i,
            container(r.spacing(12)).height(44).align_y(Center),
        ));
    }
    let two = panel(app, page(app), Some(h / 2.0 - 8.0), None, container(next).padding([16, 24]));
    row![main, column![one, two].spacing(16).width(500)].spacing(16).into()
}

#[allow(clippy::too_many_arguments)]
fn strip<'a>(
    app: &App,
    i: usize,
    art: &str,
    name: &str,
    by: String,
    long: String,
    on: bool,
    w: f32,
    like: &Track,
) -> El<'a> {
    let c = colours(app);
    let k = black(app);
    let col = c[i % 6];
    let back = if on { c[2] } else { page(app) };
    let ink = if on { face::on(back) } else { app.look.p.ink };
    let n: El = if on {
        sounding(app, 32.0, face::on(col))
    } else {
        label((i + 1).to_string()).font(BANG).size(30.0).color(face::on(col)).into()
    };
    let n = container(n).center_x(60).center_y(Fill).style(bg(col));
    let line = container(space()).width(4).height(Fill).style(bg(k));
    let pic = container(artwork(app, art, 38.0, 0.0, "music")).padding(3).style(plate_bare(k, 0.0));
    let mut r = row![n, line, pic, label(caps(name)).font(BANG).size(26.0).color(ink).fill()]
        .spacing(14)
        .align_y(Center);
    if w >= 620.0 {
        r = r.push(label(by).font(COMIC).size(19.0).color(ink).width(w * 0.26).align_right());
    }
    let red = if on { ink } else { c[1] };
    let r = r
        .push(row_heart(app, like, (ink, red)))
        .push(label(long).size(19.0).color(ink).width(56).align_right());
    container(container(r).padding(pad(0.0, 16.0, 0.0, 0.0)))
        .padding(4)
        .height(56)
        .width(Fill)
        .style(plate_line(back, k, 4.0))
        .into()
}

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    let c = colours(app);
    let (full, edge) = wide(app);
    let left_w = (full * 0.315).clamp(280.0, 500.0);
    let k = black(app);
    let area = app.size.height - top() - foot() - 24.0;
    let top_line = row![
        label("No. 1").size(19.0).color(app.look.p.ink),
        label(list.meta.clone()).size(19.0).color(app.look.p.ink).fill().align_right()
    ];
    let top_line = container(top_line.spacing(12)).padding([9, 16]).style(bg(page(app)));
    let art = (left_w - 150.0).min(area - 430.0).clamp(130.0, 330.0);
    let pic = container(artwork(app, list.art, art, 0.0, "playlist"))
        .padding(7)
        .style(plate_bare(k, 0.0));
    let name = bang(app, &cry(list.title), 120.0, c[2]).shadow(8.0).center().within(2.0);
    let d = if left_w < 340.0 { 70.0 } else { 96.0 };
    let play = key(app, "play", d, (c[1], face::on(c[1])), Message::PlayFrom(None, Some(false)));
    let tools = container(list.tools(app)).padding([2, 8]).style(plate_line(page(app), k, 4.0));
    let body = column![
        top_line,
        container(space()).width(Fill).height(LINE).style(bg(k)),
        container(name).padding(pad(18.0, 16.0, 10.0, 16.0)),
        container(pic).center_x(Fill),
        container(row![tools, space::horizontal(), play].align_y(Center)).padding([14, 18]),
    ];
    let left = panel(app, c[0], None, Some(rays(app, c[0], 0.5, 0.5, false)), body);
    let find = container(super::super::media::filter(app, "Find in it"));
    let left = column![left, find].spacing(14);
    let w = full - 2.0 * edge - left_w - 24.0;
    let right = list.rows(app, 64.0, |i| {
        let t = list.song(i);
        let e = strip(
            app,
            i,
            &t.thumbnail(),
            &t.title(),
            t.artists(),
            t.duration(),
            list.plays(app, i),
            w,
            &t,
        );
        list.press(app, i, reveal(e, space()).lift(2.0))
    });
    beside(app, &list, left_w, 24.0, 4.0, left.into(), right)
}

pub fn search(app: &App) -> El<'_> {
    let l = &app.look;
    let c = colours(app);
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let field = row![icon("search", 38.0).color(l.p.ink), ask(app, 42.0, BANG, "WHO COULD IT BE?")]
        .spacing(20)
        .align_y(Center);
    let field = panel(
        app,
        page(app),
        Some(92.0),
        None,
        container(field).padding([0, 24]).height(Fill).align_y(Center),
    );
    let f = match found(app) {
        Ok(f) => f,
        Err(e) => {
            let body = container(e).padding(pad(20.0, 0.0, 0.0, 0.0)).height(Fill);
            return column![field, answer(app, (0.0, 0.0), body)]
                .padding(pad(4.0, edge, 0.0, edge))
                .into();
        }
    };
    let two = w >= 1000.0;
    let left_w = (w * 0.41).min(620.0);
    let songs = f.songs.iter().take(8).enumerate().map(|(i, s)| {
        let t = Track(s);
        let r = row![
            loud(app, &t.title(), 28.0).fill(),
            label(t.artists()).size(18.0).color(l.p.ink_dim).width(170).align_right(),
            row_heart(app, &t, (l.p.ink, c[1])),
            label(t.duration()).size(19.0).color(l.p.ink).width(56).align_right()
        ];
        let line = if i > 0 { black(app) } else { Color::TRANSPARENT };
        let line = container(space()).width(Fill).height(3).style(bg(line));
        let r = container(r.spacing(12).align_y(Center)).height(52).align_y(Center);
        column![line, song_press(app, s, r)].into()
    });
    let songs = panel(
        app,
        page(app),
        None,
        None,
        container(column(songs).push(more_songs(app, &f))).padding([12, 26]),
    );
    let mut right = column![songs].spacing(16).width(Fill);
    if !f.albums.is_empty() {
        let names = f.albums.iter().take(8).map(|a| {
            let n = label(text(a, "title")).size(19.0).color(l.p.ink);
            let n = container(n).padding([6, 14]).max_width(320).style(plate_line(
                page(app),
                black(app),
                4.0,
            ));
            tap(app, a, n)
        });
        let head = label("THE ALBUMS").font(BANG).size(30.0).color(face::on(c[0]));
        let head = led(app, head, About::Things, &found_all(&f.albums, "albums"));
        let b = column![head, row(names).spacing(10).wrap().vertical_spacing(10.0)].spacing(14);
        right =
            right.push(panel(app, c[0], None, None, container(b).padding([18, 24]).width(Fill)));
    }
    if !f.playlists.is_empty() {
        let room = if two { w - left_w - 16.0 } else { w };
        let (n, cell) = columns(room, 200.0, 16.0, 4);
        let cards = f
            .playlists
            .iter()
            .take(n)
            .enumerate()
            .map(|(i, it)| card(app, it, cell, c[(i + 3) % 6]));
        let name = caption(app, "The box sets", c[2]);
        right = right
            .push(led(app, name, About::Lists, &found_all(&f.playlists, "playlists")))
            .push(table(cards.collect(), n, cell, 16.0, 16.0));
    }
    let right = scrolled(app, right.push(space().height(under(app))));
    let right = column![field, answer(app, (0.0, 0.0), right)].spacing(16).width(Fill);
    let body: El = match f.top.as_ref().filter(|_| two) {
        Some(t) => {
            let area = app.size.height - top() - foot() - 24.0;
            let px = (area - 370.0).min(left_w * 0.6).clamp(120.0, 370.0);
            let glass = container(cover(app, t, px, px / 2.0))
                .padding(16)
                .style(plate_bare(black(app), px));
            let name = bang(app, &cry(text(t, "title")), 112.0, Color::WHITE)
                .shadow(7.0)
                .center()
                .within(2.0);
            let b = column![
                caption(app, "But who could it be?", page(app)),
                space::vertical(),
                container(glass).center_x(Fill),
                space::vertical(),
                name
            ];
            let b = container(b).padding(18).height(Fill);
            let left = panel(app, c[2], Some(area), Some(rays(app, c[2], 0.5, 0.42, false)), b);
            row![container(tap(app, t, left)).width(left_w), right].spacing(16).into()
        }
        None => right.into(),
    };
    container(body).padding(pad(4.0, edge, 0.0, edge)).into()
}

pub fn lyrics(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let t = top_song(app);
    let c = colours(app);
    if !sings(app) {
        let art = (w * 0.24).clamp(120.0, 340.0);
        let left =
            beside_words(container(playing(app, spot::FRONT, &t.art, art, -0.07)).padding(20));
        let r = row![left, container(verses(app)).width(Fill).height(Fill)].spacing(24);
        let r = container(r).padding(16).height(Fill);
        return container(panel(app, page(app), None, None, r))
            .padding(pad(4.0, edge, 16.0, edge))
            .into();
    }
    let area = app.size.height - top() - foot() - 20.0;
    let low = (area * 0.35).clamp(150.0, 262.0);
    let high = area - low - 16.0;
    let ink = l.p.ink;
    let say = |step: i32, size: f32, tall: f32| {
        sung(app, step, size, BANG, (ink, alpha(ink, 0.22)))
            .voice(Voice::Slam(l.accent))
            .capitals()
            .centred()
            .leading(1.04)
            .within(tall)
    };
    let two = w >= 1050.0;
    let art = (high * 0.6).min(280.0);
    let main_w = w - 2.0 * edge - if two { 476.0 } else { 0.0 };
    let size = (main_w * 0.05).clamp(26.0, 56.0);
    let talk = bubble(app, (0.2, -0.6), false, say(0, size, high * 0.5));
    let pic = container(to_stage(playing(app, spot::FRONT, &t.art, art, -0.07), Message::Poster))
        .height(Fill)
        .align_y(iced::Bottom);
    let talk = container(talk).padding(pad(6.0, 0.0, 0.0, 0.0)).width(Fill);
    // In a small window the bubble needs all of the panel.
    let r = if w < 620.0 { row![talk] } else { row![pic, talk].spacing(6) };
    let r = container(r).padding(24).height(Fill);
    let tools = container(lyric_tools(app, black(app), l.p.ink)).padding([2, 10]);
    let tools = container(tools.style(plate_bare(page(app), 0.0)))
        .width(Fill)
        .height(Fill)
        .align_x(iced::Right)
        .align_y(iced::Bottom);
    let r = stack![r, tools];
    let turn = app.lyrics.song.score(app.lyric_pos_ms()).1 / 3;
    let word = flourish::bang_word((turn, "line"));
    let star = [c[2], c[0], black(app)];
    let r = r.push(flourish::boom(turn, word, (0.86, 0.2), size * 0.8, BANG, star));
    let main = panel(app, c[1], Some(high), Some(rays(app, c[1], 0.5, 0.5, true)), r);
    let flat = low < 210.0;
    let (size, room) = if flat { (19.0, low - 84.0) } else { (23.0, 60.0) };
    let quiet = |step: i32, tail: f32| bubble(app, (tail, -0.6), flat, say(step, size, room));
    let mut upper = row![main].spacing(16);
    if two {
        let b = column![caption(app, "A moment ago...", c[2]), quiet(-2, 0.6), quiet(-1, 0.38)]
            .spacing(12);
        let b = container(b).padding(16).height(Fill).clip(true);
        upper = upper.push(
            container(panel(app, c[0], Some(high), Some(dots(shade(app, c[0]))), b)).width(460),
        );
    }
    let n = if w >= 900.0 {
        3
    } else if slim(app) {
        1
    } else {
        2
    };
    let mut strip = row![].height(Fill);
    for i in 0..n {
        if i > 0 {
            strip = strip.push(container(space()).width(LINE).height(Fill).style(bg(black(app))));
        }
        let b = quiet(i + 1, [0.34, 0.56, 0.44][i as usize]);
        strip = strip.push(container(b).padding([0, 24]).center_y(Fill).width(Fill));
    }
    let lower = panel(app, c[2], Some(low), Some(dots(alpha(c[4], 0.5))), strip);
    container(column![upper, lower].spacing(16)).padding(pad(4.0, edge, 0.0, edge)).into()
}

pub fn player(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let t = top_song(app);
    let c = colours(app);
    let area = app.size.height - 56.0 - 16.0;
    let low = (area * 0.24).clamp(120.0, 200.0);
    let high = area - low;
    let two = w >= 1080.0;
    let main_w = w - 2.0 * edge - if two { 486.0 } else { 0.0 };
    let art = (main_w * 0.44).min(high - 220.0).clamp(120.0, 440.0);
    let by = container(loud(app, &t.by, 32.0)).padding([12, 20]).style(plate_line(
        page(app),
        black(app),
        4.0,
    ));
    let words = column![
        caption(app, "Meanwhile, in your headphones...", c[2]),
        space::vertical(),
        bang(app, &cry(&t.title), (main_w * 0.17).min(172.0), c[2]).shadow(10.0).within(3.0),
        space().height(18),
        by,
        space::vertical()
    ];
    let pic = to_stage(playing(app, spot::FRONT, &t.art, art, 0.07), Message::Stage(true));
    let r = row![container(words).width(Fill).height(Fill), pic].spacing(16).align_y(Center);
    let r = container(r).padding(24).height(Fill);
    let star = scene(Pic::Burst, &[16.0, 0.7, 0.0], &[alpha(c[2], 0.55), Color::TRANSPARENT])
        .live(app.hero_live());
    let star =
        container(star).width(Fill).height(Fill).padding(pad(10.0, 0.0, 10.0, main_w * 0.48));
    let main = panel(app, c[0], Some(high), Some(rays(app, c[0], 0.5, 0.5, true)), stack![star, r]);
    let mut upper = row![main].spacing(16);
    if two {
        let mut next = column![loud(app, "In this issue", 38.0), space().height(8)];
        let n = ((high - 100.0) / 82.0).floor().max(1.0) as usize;
        for (i, s) in coming(app, n) {
            let t = Track(s);
            let art = t.thumbnail();
            let pic = container(artwork(app, &art, 50.0, 0.0, "music"))
                .padding(4)
                .style(plate_bare(black(app), 0.0));
            let words = column![
                loud(app, &t.title(), 25.0).fill(),
                label(t.artists()).size(18.0).color(l.p.ink).fill()
            ];
            let r = row![pic, words, label(t.duration()).size(19.0).color(l.p.ink)]
                .spacing(16)
                .align_y(Center);
            let line = container(space()).width(Fill).height(4).style(bg(black(app)));
            next = next.push(line).push(tap_next(app, i, container(r).height(78).align_y(Center)));
        }
        upper = upper.push(
            container(panel(app, page(app), Some(high), None, container(next).padding([18, 24])))
                .width(470),
        );
    }
    let white = (page(app), l.p.ink);
    let clock = |s: f64| label(time(s)).font(BANG).size(30.0).color(face::on(c[2]));
    let tools = row![
        key(app, "mic", 54.0, white, Message::Stage(true)),
        key(app, "chevron-down", 54.0, white, Message::Stage(false))
    ]
    .spacing(10);
    let r = row![
        key(app, "previous", 76.0, white, call("prev_track")),
        key(app, t.icon, low.min(150.0) - 34.0, (c[1], face::on(c[1])), toggle_play()),
        key(app, "next", 76.0, white, call("next_track")),
        clock(app.pb.shown_position()),
        seek(app, Rail::Stripes, 48.0, [c[0], c[1], black(app)]),
        clock(app.pb.duration),
        tools
    ]
    .spacing(22)
    .align_y(Center);
    let lower = panel(
        app,
        c[2],
        Some(low),
        Some(dots(alpha(c[4], 0.5))),
        container(r).padding([0, 32]).height(Fill).align_y(Center),
    );
    container(column![upper, lower].spacing(16)).padding(pad(28.0, edge, 28.0, edge)).into()
}

pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let l = &app.look;
    let c = colours(app);
    let t = small(app);
    let low = 112.0 + small::TOOLS;
    let high = s.height - low;
    let art = (high - 104.0).min(s.width - 140.0).max(60.0);
    let name = bang(app, &cry(&t.title), (s.width * 0.15).clamp(30.0, 58.0), c[2])
        .thick(4.5)
        .shadow(5.0)
        .center()
        .within(1.0);
    let pic = container(playing(app, spot::MINI, &t.art, art, 0.052))
        .center_x(Fill)
        .padding(pad(12.0, 0.0, 0.0, 0.0));
    let name = container(name)
        .height(high - 2.0 * LINE)
        .align_y(iced::Bottom)
        .padding(pad(0.0, 6.0, 8.0, 6.0));
    let up = stack![container(pic).height(high - 2.0 * LINE), name];
    let up = panel(app, c[0], Some(high), Some(rays(app, c[0], 0.5, 0.5, true)), grip(up));
    let keys = row![
        sign("previous", 32.0, l.p.ink, l.accent, call("prev_track")),
        key(app, t.icon, 70.0, (c[1], face::on(c[1])), toggle_play()),
        sign("next", 32.0, l.p.ink, l.accent, call("next_track")),
    ]
    .spacing(20)
    .align_y(Center);
    let line = seek(app, Rail::Stripes, 18.0, [c[2], c[1], black(app)]);
    let keys =
        column![container(keys).center_x(Fill), container(line).padding([0, 16]), tools].spacing(3);
    let down =
        panel(app, page(app), Some(low + LINE), None, container(keys).height(Fill).align_y(Center));
    let open = container(enlarge(Color::WHITE, c[2])).width(Fill).align_x(iced::Right).padding(8);
    stack![column![up, down].spacing(-LINE), open].into()
}
