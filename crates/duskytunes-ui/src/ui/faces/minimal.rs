//! Minimal: text, space and one thin line that moves with the music.

use super::*;
use crate::face::{GROTESK, TIGHT};
use iced::widget::column;

fn quiet(app: &App) -> Color {
    app.look.p.ink_dim
}
fn faint(app: &App) -> Color {
    mix(app.look.p.paper, app.look.p.ink, 0.14)
}

pub fn nav(app: &App) -> El<'_> {
    let l = &app.look;
    let edge = side(super::super::home::full_width(app));
    let gap = if slim(app) { 18 } else { 36 };
    let mut r = row![].spacing(gap).align_y(Center);
    if !tight(app) {
        let brand = label("Duskytunes").size(18.0).font(theme::bold());
        r = r.push(link(brand, l.p.ink, l.accent, go(app, Page::Home)));
        r = r.push(space::horizontal());
    }
    for (name, _, page) in PAGES {
        let c = if here(app, page) { l.p.ink } else { quiet(app) };
        let word = link(label(name).size(18.0), c, l.p.ink, go(app, page));
        let line: El = if here(app, page) {
            mark_of("nav", l.accent, iced::Border::default()).height(2).into()
        } else {
            space().width(Fill).height(2).into()
        };
        r = r.push(column![space().height(6), word, line].spacing(4).width(Length::Shrink));
    }
    if tight(app) {
        r = r.push(space::horizontal());
    }
    r = r.push(corner(app, quiet(app), l.p.ink));
    container(r).padding(pad(34.0, edge - 10.0, 0.0, edge)).height(top()).align_y(Center).into()
}

pub fn bar(app: &App) -> El<'_> {
    let l = &app.look;
    let w = app.size.width;
    let edge = side(w);
    let t = small(app);
    let words = if slim(app) {
        row![label(t.title).size(18.0).color(l.p.ink).fill()]
    } else {
        row![
            label(t.title).size(18.0).color(l.p.ink),
            label(t.by).size(18.0).color(quiet(app)).fill()
        ]
    };
    let words = words.spacing(16).align_y(Center);
    let words = mouse_area(rolled(app, words))
        .on_press(Message::Stage(!app.stage))
        .on_right_press(Message::NowMenu)
        .interaction(iced::mouse::Interaction::Pointer);
    let keys = row![
        back_key(app, 20.0, l.p.ink, quiet(app)),
        sign(t.icon, 26.0, l.p.ink, quiet(app), toggle_play()),
        sign("next", 20.0, l.p.ink, quiet(app), call("next_track")),
    ]
    .spacing(16)
    .align_y(Center);
    let clock = format!("{} / {}", time(app.pb.shown_position()), time(app.pb.duration));
    let mut tail = row![extras(app, w)].spacing(18).align_y(Center);
    if !slim(app) {
        tail = tail.push(label(clock).size(18.0).color(quiet(app)));
    }
    let end = if slim(app) { Length::Shrink } else { Fill };
    let body =
        row![container(words).width(Fill), keys, container(tail).width(end).align_x(iced::Right)]
            .spacing(20)
            .align_y(Center);
    let line = seek(app, Rail::Line(3.0), 15.0, [l.accent, faint(app), l.p.ink]);
    let body = container(body).padding([0.0, edge]).height(foot()).align_y(Center);
    floor(app, Color::TRANSPARENT, 0.0, stack![body, container(line)])
}

fn part<'a>(app: &App, w: f32, name: &str, content: impl Into<El<'a>>) -> El<'a> {
    part_of(app, w, name, &None, content)
}
fn part_of<'a>(
    app: &App,
    w: f32,
    name: &str,
    way: &Option<Message>,
    content: impl Into<El<'a>>,
) -> El<'a> {
    let l = &app.look;
    let name = label(name).size(18.0).color(quiet(app));
    let body: El = if w >= 1000.0 {
        let key = way.clone().map(|m| further(l, About::Things, m));
        let name = column![name.fill()].push(key).spacing(10).width(240);
        row![name, container(content).width(Fill)].spacing(20).into()
    } else {
        column![led(app, name, About::Things, way), content.into()].spacing(18).into()
    };
    column![hline(alpha(l.p.ink, 0.14)), body].spacing(34).into()
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let l = &app.look;
    let full = super::super::home::full_width(app);
    let edge = side(full);
    let w = full - 2.0 * edge;
    let inside = if w >= 1000.0 { w - 260.0 } else { w };
    let mut all = column![].spacing(70).width(Fill);
    if d.mood.is_empty() {
        all = all.push(hero(app, w));
        if !d.recent.is_empty() {
            let (n, cell) = columns(inside, 170.0, 28.0, 4);
            let cards = d.recent.iter().take(if n == 3 { 6 } else { 8 }).map(|it| {
                let words = column![
                    label(text(it, "title")).size(19.0).color(l.p.ink).fill(),
                    label(text(it, "subtitle")).size(19.0).color(quiet(app)).fill()
                ]
                .spacing(2);
                tap(app, it, column![cover(app, it, cell, 0.0), words].spacing(14).width(cell))
            });
            all = all.push(part_of(
                app,
                w,
                "Recently played",
                &d.ways.recent,
                table(cards.collect(), n, cell, 28.0, 44.0),
            ));
        }
        if !d.mixes.1.is_empty() {
            let rows = d.mixes.1.iter().take(7).map(|m| {
                let face = row![
                    label(text(m, "title")).font(TIGHT).size(40.0).fill(),
                    label(short(text(m, "subtitle"))).size(18.0).color(quiet(app))
                ]
                .spacing(24)
                .align_y(Center);
                big_row(l, face, 62.0, m)
            });
            all = all.push(part_of(app, w, &d.mixes.0, &d.ways.mixes, column(rows)));
        }
        if d.songs.1.len() >= 3 {
            let rows = (0..d.songs.1.len().min(6)).map(|i| {
                let it = &d.songs.1[i];
                let r = row![
                    label((i + 1).to_string()).size(19.0).color(quiet(app)).width(44),
                    label(text(it, "title")).size(19.0).color(l.p.ink).fill(),
                    label(text(it, "subtitle")).size(19.0).color(quiet(app)).fill(),
                ];
                tap_song(app, &d.songs, i, container(r.align_y(Center)).height(50).align_y(Center))
            });
            all = all.push(part_of(app, w, &d.songs.0, &d.ways.songs, column(rows)));
        }
        if !d.artists.is_empty() {
            let (n, cell) = columns(inside, 180.0, 28.0, 4);
            let names = d.artists.iter().take(8).map(|a| {
                link(
                    label(text(a, "title")).size(21.0).fill(),
                    l.p.ink,
                    quiet(app),
                    Message::OpenCard(a.clone()),
                )
            });
            let names = table(names.collect(), n, cell, 28.0, 16.0);
            all = all.push(part_of(app, w, "Artists", &d.ways.artists, names));
        }
        if d.fresh.1.len() >= 2 {
            let (n, cell) = columns(inside, 170.0, 28.0, 4);
            let cards = d.fresh.1.iter().take(n).map(|it| {
                let words = column![
                    label(text(it, "title")).size(19.0).color(l.p.ink).fill(),
                    label(text(it, "subtitle")).size(19.0).color(quiet(app)).fill()
                ]
                .spacing(2);
                tap(app, it, column![cover(app, it, cell, 0.0), words].spacing(14).width(cell))
            });
            let cards = table(cards.collect(), n, cell, 28.0, 44.0);
            all = all.push(part_of(app, w, &d.fresh.0, &d.ways.fresh, cards));
        }
    }
    if !d.moods.is_empty() {
        let size = if w >= 1000.0 { 58.0 } else { 38.0 };
        let mut words: Vec<El> = Vec::new();
        for i in 0..d.moods.len() {
            if i > 0 {
                words.push(label("/").font(TIGHT).size(size).color(faint(app)).into());
            }
            let on = d.moods[i].1 == d.mood;
            let c = if on { l.accent } else { l.p.ink };
            words.push(link(
                label(&d.moods[i].0).font(TIGHT).size(size),
                c,
                quiet(app),
                mood_msg(d, i),
            ));
        }
        all = all.push(part(app, w, "Moods", row(words).spacing(16).wrap().vertical_spacing(4)));
    }
    if d.has_more(app) {
        all = all.push(part(app, w, "More", d.more(app)));
    }
    container(all).padding(pad(if d.mood.is_empty() { 40.0 } else { 10.0 }, edge, 0.0, edge)).into()
}

fn short(s: &str) -> String {
    s.split([',', '\u{2022}', '\u{b7}']).next().unwrap_or_default().trim().to_string()
}

fn big_row<'a>(l: &Look, face: impl Into<El<'a>>, h: f32, it: &Value) -> El<'a> {
    let (ink, hot) = (l.p.ink, l.accent);
    let b = button(container(face).height(h).align_y(Center).width(Fill))
        .padding(0)
        .width(Fill)
        .on_press(Message::OpenCard(it.clone()))
        .style(move |_, st| looks::Style {
            text_color: if st == looks::Status::Active { ink } else { alpha(hot, 0.6) },
            ..looks::Style::default()
        });
    mouse_area(b).on_right_press(Message::OpenMenu(MenuFor::Card(it.clone()))).into()
}

fn hero(app: &App, w: f32) -> El<'_> {
    let l = &app.look;
    let t = top_song(app);
    let wide = w >= 1000.0;
    let art = if wide { 380.0 } else { (w * 0.36).clamp(120.0, 300.0) };
    let size = if wide { 92.0 } else { (w * 0.085).clamp(40.0, 80.0) };
    let left = (app.pb.duration - app.pb.shown_position()).max(0.0);
    let by = if app.pb.now.is_some() && app.pb.duration > 0.0 {
        format!("{}, {} left", t.by, time(left))
    } else {
        t.by.clone()
    };
    let song = column![
        label(t.title).size(26.0).color(l.p.ink).fill(),
        label(by).size(20.0).color(quiet(app)).fill(),
        space().height(14),
        row![
            sign("previous", 24.0, l.p.ink, quiet(app), call("prev_track")),
            sign(t.icon, 34.0, l.p.ink, quiet(app), t.play),
            sign("next", 24.0, l.p.ink, quiet(app), call("next_track")),
        ]
        .spacing(18)
        .align_y(Center)
    ]
    .spacing(4);
    let song = arrive(&t.art, (0.0, 10.0), Some(l.p.paper), song);
    let hello = big(t.hello, size, TIGHT, 0.95, l.p.ink, 2.0);
    let words = column![container(hello).max_width(size * 5.0), space::vertical(), song]
        .height(art.max(size * 2.0 + 170.0));
    let pic = to_stage(playing_cover(app, spot::FRONT, &t.art, art, 0.0), Message::Stage(true));
    let mut r = row![].spacing(20);
    if wide {
        r = r.push(space().width(240));
    }
    let r = r.push(container(words).width(Fill)).push(pic);
    let line = chosen(app, 110.0).unwrap_or_else(|| {
        scene(Pic::Thread, &[1.6], &[l.accent]).size(Fill, 110.0).live(app.hero_live()).into()
    });
    column![r, space().height(24), line].into()
}

fn song<'a>(app: &'a App, list: &List<'a>, i: usize, w: f32) -> El<'a> {
    let l = &app.look;
    let t = list.song(i);
    let on = list.plays(app, i);
    let c = if on { l.accent } else { l.p.ink };
    let q = if on { alpha(l.accent, 0.8) } else { quiet(app) };
    let cell = |s: String, c: Color| label(s).size(19.0).color(c).fill();
    let first: El = if on {
        sounding(app, 21.0, l.accent)
    } else {
        label((i + 1).to_string()).size(19.0).color(q).into()
    };
    let mut r = row![
        container(first).width(44),
        container(cell(t.title(), c)).width(Length::FillPortion(12)),
        container(cell(t.artists(), q)).width(Length::FillPortion(10))
    ]
    .align_y(Center);
    if w >= 760.0 && !list.album {
        r = r.push(container(cell(t.album(), q)).width(Length::FillPortion(10)));
    }
    let r = r
        .push(row_heart(app, &t, (c, l.accent)))
        .push(label(t.duration()).size(19.0).color(q).width(60).align_right())
        .spacing(14);
    list.row(app, i, 54.0, r)
}

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    let l = &app.look;
    let full = super::super::home::full_width(app);
    let art = (full * 0.262).clamp(220.0, 420.0);
    let left = column![
        artwork(app, list.art, art, 0.0, "playlist"),
        space().height(16),
        big(list.title, 72.0, TIGHT, 0.98, l.p.ink, 2.0),
        label(list.meta.clone()).size(18.0).color(quiet(app)).fill(),
        space().height(6),
        row![
            solid(
                "play",
                24.0,
                (92.0, 48.0),
                0.0,
                (l.accent, l.on_accent(l.accent)),
                None,
                Message::PlayFrom(None, Some(false))
            ),
            list.tools(app)
        ]
        .spacing(14)
        .align_y(Center),
        super::super::media::filter(app, "Find in it"),
    ]
    .spacing(12)
    .width(art);
    let w = full - 2.0 * side(full) - art - 80.0;
    let right = list.rows(app, 54.0, |i| song(app, &list, i, w));
    beside(app, &list, art, 80.0, 34.0, left.into(), right)
}

pub fn search(app: &App) -> El<'_> {
    let l = &app.look;
    let full = super::super::home::full_width(app);
    let edge = side(full);
    let w = full - 2.0 * edge;
    let size = (w * 0.085).clamp(44.0, 120.0);
    let head = column![ask(app, size, TIGHT, "Search"), hline(l.p.ink)].spacing(18);
    let head = container(head).padding(pad(30.0, edge, 0.0, edge));
    let body: El = match found(app) {
        Err(e) => container(e).padding(pad(26.0, edge, 0.0, edge)).height(Fill).into(),
        Ok(f) => {
            let name = |s: &str| {
                container(label(s).size(18.0).color(quiet(app))).padding(pad(0.0, 0.0, 8.0, 0.0))
            };
            let line = |a: String, b: String, like: Option<&Track>| {
                let r = row![
                    label(a).size(21.0).color(l.p.ink).fill(),
                    like.map(|t| row_heart(app, t, (l.p.ink, l.accent))),
                    label(b).size(21.0).color(quiet(app))
                ]
                .spacing(16)
                .align_y(Center);
                container(r).height(52).align_y(Center)
            };
            let songs = f.songs.iter().take(8).map(|s| {
                let t = Track(s);
                song_press(app, s, line(t.title(), t.duration(), Some(&t)))
            });
            let songs = column![name("Songs"), column(songs)].push(more_songs(app, &f));
            let albums = f.albums.iter().take(8).map(|a| {
                let r =
                    hovered_row(l, line(text(a, "title").into(), year(text(a, "subtitle")), None));
                mouse_area(r)
                    .on_press(Message::OpenCard(a.clone()))
                    .on_right_press(Message::OpenMenu(MenuFor::Card(a.clone())))
                    .interaction(iced::mouse::Interaction::Pointer)
                    .into()
            });
            let albums = column![
                led(app, name("Albums"), About::Things, &found_all(&f.albums, "albums")),
                column(albums)
            ];
            let mut r = row![].spacing((w * 0.05).min(70.0));
            if let Some(t) = &f.top {
                let px = (w * 0.21).clamp(150.0, 300.0);
                let kind = sentence(&text(t, "kind").to_uppercase());
                let words = column![
                    cover(app, t, px, 0.0),
                    label(text(t, "title")).size(26.0).color(l.p.ink).fill()
                ];
                r = r
                    .push(column![name(&kind), tap(app, t, words.spacing(16).width(px))].width(px));
            }
            r = r.push(songs.width(Length::FillPortion(6)));
            if w >= 860.0 && !f.albums.is_empty() {
                r = r.push(albums.width(Length::FillPortion(4)));
            }
            let mut all = column![r].spacing(60);
            if !f.playlists.is_empty() {
                let cards = super::super::home::cards(app, &f.playlists, 176.0, 28.0);
                let way = found_all(&f.playlists, "playlists");
                all = all.push(part_of(app, w, "Playlists", &way, cards));
            }
            scrolled(app, all.push(space().height(under(app))).padding(pad(40.0, edge, 0.0, edge)))
        }
    };
    column![head, answer(app, (edge, edge), body)].into()
}

pub fn year(s: &str) -> String {
    let y = s.split(|c: char| !c.is_ascii_digit()).find(|p| p.len() == 4);
    y.map(str::to_string).unwrap_or_default()
}

pub fn lyrics(app: &App) -> El<'_> {
    let l = &app.look;
    let full = super::super::home::full_width(app);
    let edge = side(full);
    let t = top_song(app);
    let art = (full * 0.26).min(app.size.height * 0.5).clamp(140.0, 480.0);
    let left = column![
        to_stage(playing_cover(app, spot::FRONT, &t.art, art, 0.0), Message::Stage(false)),
        space().height(12),
        big(t.title, 24.0, TIGHT, 1.1, l.p.ink, 2.0),
        label(t.by).size(17.0).color(quiet(app)).fill()
    ]
    .spacing(6)
    .width(film::size(app, art).0);
    let mut r = row![].spacing(if full >= 1100.0 { 72 } else { 28 });
    if full >= 760.0 {
        r = r.push(beside_words(left));
    }
    let r = r.push(container(verses(app)).width(Fill).height(Fill));
    container(r).padding(pad(20.0, edge, 10.0, edge)).into()
}

pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let l = &app.look;
    let t = small(app);
    let inside = s.width - 48.0;
    let art = inside.min(s.height - 212.0).max(60.0);
    let words = column![
        label(t.title).font(TIGHT).size(25.0).color(l.p.ink).fill(),
        label(t.by).font(GROTESK).size(16.0).color(quiet(app)).fill()
    ]
    .spacing(3)
    .width(Fill);
    let words = row![grip(words), enlarge(quiet(app), l.p.ink)].align_y(Center);
    let keys = row![
        sign("previous", 20.0, l.p.ink, quiet(app), call("prev_track")),
        sign(t.icon, 30.0, l.p.ink, quiet(app), toggle_play()),
        sign("next", 20.0, l.p.ink, quiet(app), call("next_track")),
    ]
    .spacing(12)
    .align_y(Center);
    let body = column![
        grip(playing_cover(app, spot::MINI, &t.art, art, 0.0)),
        space::vertical(),
        words,
        keys,
        tools
    ]
    .spacing(6)
    .align_x(Center);
    let line = seek(app, Rail::Line(3.0), 12.0, [l.accent, faint(app), l.p.ink]);
    let body = container(body).padding(pad(24.0, 24.0, 0.0, 24.0)).center_x(Fill).height(Fill);
    column![body, line].into()
}
