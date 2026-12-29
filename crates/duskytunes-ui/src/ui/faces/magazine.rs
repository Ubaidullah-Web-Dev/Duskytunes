//! Magazine: big headlines, thin lines, one colour.

use super::*;
use crate::face::{DIDONE, DIDONE_IT, DIDONE_LARGE, DIDONE_LARGE_IT};
use iced::widget::column;

fn quiet(app: &App) -> Color {
    app.look.p.ink_dim
}
fn headline<'a>(s: &str, size: f32, c: Color, lines: f32) -> crate::widgets::shout::Shout {
    shout(s, size, c, c).thick(0.0).font(DIDONE_LARGE, 0.92).tail(DIDONE_LARGE_IT).within(lines)
}
fn italic<'a>(s: impl Into<String>, size: f32, c: Color) -> crate::widgets::label::Label {
    label(s).font(DIDONE_IT).size(size).color(c)
}
fn wide(app: &App) -> (f32, f32) {
    let w = super::super::home::full_width(app);
    (w, side(w))
}
fn rule<'a>(app: &App, h: f32) -> El<'a> {
    container(space()).width(Fill).height(h).style(bg(app.look.p.ink)).into()
}

pub fn nav(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let small = w < 860.0;
    let name = if slim(app) { "D" } else { "Duskytunes" };
    let name = label(name).font(DIDONE_LARGE).size(if small { 32.0 } else { 40.0 });
    let mut r = row![link(name, l.p.ink, l.accent, go(app, Page::Home)), space::horizontal()]
        .spacing(if slim(app) {
            11
        } else if small {
            20
        } else {
            36
        })
        .align_y(Center);
    for (name, _, page) in PAGES {
        let on = here(app, page);
        let (font, c) = if on { (DIDONE_IT, l.accent) } else { (DIDONE, l.p.ink) };
        let word = link(label(name).font(font).size(20.0), c, l.accent, go(app, page));
        let line: El = if on {
            mark_of("nav", l.accent, iced::Border::default()).height(3).into()
        } else {
            space().width(Fill).height(3).into()
        };
        r = r.push(column![space().height(5), word, line].spacing(2).width(Length::Shrink));
    }
    let r = container(r.push(corner(app, l.p.ink, l.accent))).height(Fill).align_y(Center);
    container(column![r, rule(app, 2.0)]).padding(pad(14.0, edge, 0.0, edge)).height(top()).into()
}

pub fn bar(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = (app.size.width, side(app.size.width));
    let t = small(app);
    let words = if slim(app) {
        row![label(t.title).size(22.0).color(l.p.ink).fill()]
    } else {
        row![label(t.title).size(22.0).color(l.p.ink), italic(t.by, 19.0, quiet(app)).fill()]
    };
    let words = words.spacing(22).align_y(Center);
    let line = seek(app, Rail::Rule, 22.0, [l.accent, l.p.ink, l.p.ink]);
    let mut r = row![
        container(to_stage(rolled(app, words), Message::Stage(!app.stage)))
            .width(Length::FillPortion(if w < 1100.0 { 4 } else { 3 })),
        back_key(app, 24.0, l.p.ink, l.accent),
        play_key(app, t.icon, 58.0, toggle_play()),
        sign("next", 24.0, l.p.ink, l.accent, call("next_track")),
    ]
    .spacing(16)
    .align_y(Center);
    if w >= 820.0 {
        r = r
            .push((w >= 1100.0).then(|| label(time(app.pb.shown_position())).size(19.0)))
            .push(container(line).width(Length::FillPortion(4)))
            .push((w >= 1100.0).then(|| label(time(app.pb.duration)).size(19.0)));
    }
    let r = container(r.push(extras(app, w))).padding([0.0, edge]).height(Fill).align_y(Center);
    floor(app, Color::TRANSPARENT, 0.0, column![rule(app, 2.0), r].height(foot()))
}

fn figure<'a>(app: &App, it: &Value, w: f32) -> El<'a> {
    let l = &app.look;
    // The headline letters are too thin to be read small.
    let (size, font) = if w > 400.0 { (44.0, DIDONE_LARGE) } else { (24.0, DIDONE) };
    let words = column![
        label(text(it, "title")).font(font).size(size).color(l.p.ink).fill(),
        italic(text(it, "subtitle"), 19.0, quiet(app)).fill()
    ]
    .spacing(3);
    tap(app, it, column![cover(app, it, w, 0.0), words].spacing(14).width(w))
}
fn section<'a>(app: &App, content: impl Into<El<'a>>) -> El<'a> {
    column![rule(app, 2.0), content.into()].spacing(24).into()
}
fn head<'a>(app: &App, w: f32, title: &str, note: &str, way: &Option<Message>) -> El<'a> {
    let size = (w * 0.066).clamp(44.0, 100.0);
    let note = italic(note, 19.0, quiet(app));
    let name = row![headline(title, size, app.look.p.ink, 1.0), note];
    led(app, name.spacing(20).align_y(iced::Bottom), About::Things, way)
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let mut all = column![].spacing(90).width(Fill);
    if d.mood.is_empty() {
        all = all.push(hero(app, w));
        if !d.recent.is_empty() {
            let first = &d.recent[0];
            let body: El = if w >= 1100.0 && d.recent.len() > 3 {
                let big = (w * 0.42).min(640.0);
                let cell = ((w - big - 44.0 - 2.0 * 26.0) / 3.0).floor();
                let rest = d.recent.iter().skip(1).take(6).map(|it| figure(app, it, cell));
                let rest = table(rest.collect(), 3, cell, 26.0, 30.0);
                row![figure(app, first, big), rest].spacing(44).into()
            } else {
                let (n, cell) = columns(w, 170.0, 24.0, 6);
                let all = d.recent.iter().map(|it| figure(app, it, cell));
                table(all.collect(), n, cell, 24.0, 30.0)
            };
            let top = head(app, w, "Lately, you", "Recently played", &d.ways.recent);
            all = all.push(section(app, column![top, body].spacing(30)));
        }
        if !d.mixes.1.is_empty() {
            let rows = d.mixes.1.iter().take(7).enumerate().map(|(i, m)| {
                let mut r = row![
                    label((i + 1).to_string()).size(50.0).color(l.accent).width(76),
                    label(text(m, "title")).font(DIDONE_LARGE).size(44.0).color(l.p.ink).fill(),
                    cover(app, m, 76.0, 0.0),
                ]
                .spacing(12)
                .align_y(Center);
                if w >= 900.0 {
                    r = r.push(
                        italic(text(m, "subtitle"), 19.0, quiet(app)).width(230).align_right(),
                    );
                }
                let line = if i > 0 { l.p.ink } else { Color::TRANSPARENT };
                tap(app, m, column![hline(line), container(r).padding([14, 0])])
            });
            let name = &d.mixes.0;
            let rows = column(rows);
            let body: El = if w >= 1100.0 {
                let key = d.ways.mixes.clone().map(|m| further(l, About::Lists, m));
                let name = column![headline(name, 100.0, l.p.ink, 3.0)].push(key).spacing(26);
                row![name.width(w * 0.31), rows].spacing(44).into()
            } else {
                column![head(app, w, name, "", &d.ways.mixes), rows].spacing(24).into()
            };
            all = all.push(section(app, body));
        }
        if !d.artists.is_empty() {
            let size = (w * 0.053).clamp(34.0, 78.0);
            let n = d.artists.len().min(9);
            let names = d.artists.iter().take(n).enumerate().map(|(i, a)| {
                let font = if i % 2 == 1 { DIDONE_LARGE_IT } else { DIDONE_LARGE };
                let end = if i + 1 < n { "," } else { "" };
                let name = label(format!("{}{end}", text(a, "title"))).font(font).size(size);
                link(name, l.p.ink, l.accent, Message::OpenCard(a.clone()))
            });
            let names =
                row(names).spacing(size * 0.24).wrap().vertical_spacing(4.0).align_x(Center);
            let c = column![italic("Your artists", 19.0, quiet(app)), names]
                .push(d.ways.artists.clone().map(|m| further(l, About::People, m)))
                .spacing(18);
            let c = container(c.align_x(Center)).center_x(Fill).padding(pad(26.0, 0.0, 0.0, 0.0));
            all = all.push(section(app, c));
        }
        if d.songs.1.len() >= 3 {
            let rows = (0..d.songs.1.len().min(6)).map(|i| {
                let it = &d.songs.1[i];
                let r = entry(
                    app,
                    text(it, "duration").into(),
                    text(it, "title").into(),
                    text(it, "subtitle").into(),
                    false,
                    i > 0,
                    &Track(it),
                );
                tap_song(app, &d.songs, i, r)
            });
            let top = head(app, w, &d.songs.0, "", &d.ways.songs);
            all = all.push(section(app, column![top, column(rows)].spacing(20)));
        }
        if d.fresh.1.len() >= 2 {
            let (n, cell) = columns(w, 210.0, 28.0, 5);
            let cards = d.fresh.1.iter().take(n).map(|it| figure(app, it, cell));
            let cards = table(cards.collect(), n, cell, 28.0, 30.0);
            all = all.push(section(
                app,
                column![head(app, w, &d.fresh.0, "", &d.ways.fresh), cards].spacing(30),
            ));
        }
    }
    if !d.moods.is_empty() {
        let words = (0..d.moods.len()).map(|i| {
            let on = d.moods[i].1 == d.mood;
            let (font, c) = if on { (DIDONE_IT, l.accent) } else { (DIDONE, l.p.ink) };
            let name = label(&d.moods[i].0).font(font).size(30.0);
            link(name, c, l.accent, mood_msg(d, i))
        });
        let words = row(words).spacing(34).wrap().vertical_spacing(12.0);
        all = all.push(section(app, words));
    }
    if d.has_more(app) {
        all = all.push(section(app, d.more(app)));
    }
    container(all).padding(pad(30.0, edge, 0.0, edge)).into()
}

fn hero(app: &App, w: f32) -> El<'_> {
    let l = &app.look;
    let t = top_song(app);
    let lines = if t.title.chars().count() > 18 { 2.0 } else { 1.0 };
    let size = if lines > 1.0 { (w * 0.085).min(128.0) } else { (w * 0.13).min(190.0) };
    let title = headline(&t.title, size, l.p.ink, lines);
    let low = if deep(&t.title) { size * 0.2 } else { 0.0 };
    let title = container(title).padding(pad(0.0, 0.0, low, 0.0));
    let three = w >= 1200.0;
    let art = if three { 560.0 } else { (w * 0.42).max(150.0) };
    let mut about = Vec::new();
    if !t.album.is_empty() {
        about.push(format!("From {}.", t.album));
    }
    let left = app.pb.duration - app.pb.shown_position();
    if app.pb.now.is_some() && left > 0.0 {
        about.push(format!("{} to go.", time(left)));
    }
    let say = match (&app.pb.now, app.pb.paused) {
        (Some(_), false) => format!("{}, playing now", t.by),
        (Some(_), true) => format!("{}, waiting where you left it", t.by),
        _ => t.by.clone(),
    };
    let own = || -> El<'_> {
        scene(Pic::Stems, &[44.0], &[l.p.ink]).size(Fill, 120.0).live(app.hero_live()).into()
    };
    let middle = column![
        big(say, (w * 0.036).clamp(24.0, 52.0), DIDONE_LARGE_IT, 1.04, l.p.ink, 3.0),
        space::vertical(),
        chosen(app, 120.0).unwrap_or_else(own),
        space().height(20),
        para(about.join(" ")).size(19).font(DIDONE).color(quiet(app)),
        space().height(20),
        row![
            play_key(app, t.icon, 84.0, t.play),
            sign("next", 30.0, l.p.ink, l.accent, call("next_track")),
            like(app, 28.0, (l.p.ink, l.accent, l.accent)),
        ]
        .spacing(if slim(app) { 6 } else { 18 })
        .align_y(Center)
    ]
    .height(art.max(330.0));
    let pic = to_stage(playing_cover(app, spot::FRONT, &t.art, art, 0.0), Message::Stage(true));
    let mut r = row![pic, container(middle).width(Fill)].spacing(44);
    let next = coming(app, 9);
    if three && !next.is_empty() {
        let mut col = column![italic("Up next", 30.0, l.p.ink), space().height(8)].width(380);
        for (i, s) in next {
            let t = Track(s);
            let r = row![label(t.title()).size(21.0).fill(), label(t.duration()).size(19.0)];
            let r = container(r.spacing(12).align_y(Center)).height(54).align_y(Center);
            col = col.push(hline(l.p.ink)).push(tap_next(app, i, r));
        }
        r = r.push(col);
    }
    column![title, space().height(30), r].into()
}

fn entry<'a>(
    app: &App,
    long: String,
    name: String,
    by: String,
    on: bool,
    line: bool,
    like: &Track,
) -> El<'a> {
    let l = &app.look;
    let c = if on { l.accent } else { l.p.ink };
    let first: El = if on {
        sounding(app, 26.0, c)
    } else {
        label(long).font(DIDONE).size(23.0).color(c).into()
    };
    let r = row![
        container(first).width(84),
        label(name).size(22.0).color(c).fill(),
        row_heart(app, like, (c, l.accent)),
        container(italic(by, 20.0, if on { c } else { quiet(app) }).fill().align_right())
            .width(Length::FillPortion(1))
    ]
    .spacing(14)
    .align_y(Center);
    let rule = if line { l.p.ink } else { Color::TRANSPARENT };
    column![hline(rule), container(r).height(57).align_y(Center)].into()
}

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    let l = &app.look;
    let (full, _) = wide(app);
    let left_w = (full * 0.4).clamp(280.0, 640.0);
    let art = (left_w * 0.52).clamp(170.0, 330.0);
    let words = list.title.split_whitespace().count().clamp(1, 3) as f32;
    let about = column![
        big(list.meta.clone(), 28.0, DIDONE_IT, 1.15, l.p.ink, 3.0),
        space().height(22),
        play_key(app, "play", 84.0, Message::PlayFrom(None, Some(false))),
        space().height(12),
        list.tools(app)
    ];
    let left = column![
        headline(list.title, (left_w * 0.35).min(220.0), l.p.ink, words),
        row![artwork(app, list.art, art, 0.0, "playlist"), about].spacing(28).align_y(iced::Bottom),
        super::super::media::filter(app, "Find in it"),
    ]
    .spacing(28)
    .width(left_w);
    let right = list.rows(app, 58.0, |i| {
        let t = list.song(i);
        let e = entry(app, t.duration(), t.title(), t.artists(), list.plays(app, i), i > 0, &t);
        list.press(app, i, hovered_row(l, e))
    });
    beside(app, &list, left_w, 56.0, 26.0, left.into(), right)
}

pub fn search(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let size = (w * 0.115).clamp(56.0, 170.0);
    let head = column![ask(app, size, DIDONE_LARGE, "Search"), hline(l.p.ink)].spacing(14);
    let head = container(head).padding(pad(16.0, edge, 0.0, edge));
    let body: El = match found(app) {
        Err(e) => container(e).padding(pad(26.0, edge, 0.0, edge)).height(Fill).into(),
        Ok(f) => {
            let songs = f.songs.iter().take(8).enumerate().map(|(i, s)| {
                let t = Track(s);
                song_press(
                    app,
                    s,
                    entry(app, t.duration(), t.title(), t.artists(), false, i > 0, &t),
                )
            });
            let mut r = row![].spacing(48);
            if let Some(t) = f.top.as_ref().filter(|_| w >= 760.0) {
                r = r.push(figure(app, t, (w * 0.26).clamp(190.0, 400.0)));
            }
            r = r.push(container(column(songs).push(more_songs(app, &f))).width(Fill));
            if w >= 1120.0 && !f.albums.is_empty() {
                let rows = f.albums.iter().take(7).map(|a| {
                    let r = row![
                        label(text(a, "title")).size(22.0).color(l.p.ink).fill(),
                        italic(super::minimal::year(text(a, "subtitle")), 20.0, quiet(app))
                    ];
                    let r = container(r.spacing(12).align_y(Center)).height(54).align_y(Center);
                    tap(app, a, column![hline(l.p.ink), r])
                });
                let c = column![
                    led(
                        app,
                        italic("Albums", 30.0, l.p.ink),
                        About::Things,
                        &found_all(&f.albums, "albums")
                    ),
                    space().height(8),
                    column(rows)
                ];
                r = r.push(c.width(380));
            }
            let mut all = column![r].spacing(60);
            if !f.playlists.is_empty() {
                let cards = super::super::home::cards(app, &f.playlists, 190.0, 26.0);
                let top = super::magazine::head(
                    app,
                    w,
                    "The playlists",
                    "",
                    &found_all(&f.playlists, "playlists"),
                );
                all = all.push(section(app, column![top, cards].spacing(28)));
            }
            scrolled(app, all.push(space().height(under(app))).padding(pad(28.0, edge, 0.0, edge)))
        }
    };
    column![head, answer(app, (edge, edge), body)].into()
}

pub fn lyrics(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let t = top_song(app);
    let side_w = (w * 0.21).clamp(150.0, 330.0);
    let left = column![
        to_stage(playing_cover(app, spot::FRONT, &t.art, side_w, 0.0), Message::Stage(false)),
        space().height(10),
        headline(&t.title, 38.0, l.p.ink, 3.0),
        italic(t.by, 21.0, quiet(app)).fill()
    ]
    .spacing(8)
    .width(film::size(app, side_w).0);
    let right: El = if sings(app) {
        let h = app.size.height - top() - foot() - 60.0;
        let size = ((w - side_w) * 0.07).clamp(34.0, 84.0);
        let near = |i: i32, a: f32| {
            sung(app, i, (size * 0.3).max(19.0), DIDONE_IT, (alpha(l.p.ink, a), l.p.ink))
                .leading(1.25)
                .within(size * 0.8)
        };
        let (_, line, of) = app.lyrics.song.score(app.lyric_pos_ms());
        let place = if slim(app) { String::new() } else { format!("Line {} of {of}", line.max(1)) };
        let folio = row![
            italic(place, 20.0, quiet(app)),
            space::horizontal(),
            lyric_tools(app, quiet(app), l.accent)
        ];
        let mark = label("\u{201c}").font(DIDONE_LARGE).size(size * 1.25).line_height(0.62);
        column![
            folio.align_y(Center),
            hline(alpha(l.p.ink, 0.3)),
            space().height(16),
            near(-2, 0.35),
            near(-1, 0.35),
            container(mark.color(l.accent))
                .padding(pad(size * 0.2, 0.0, 0.0, 0.0))
                .height(size * 0.62),
            sung(app, 0, size, DIDONE_LARGE, (l.p.ink, alpha(l.p.ink, 0.24)))
                .leading(0.95)
                .voice(Voice::Print(l.accent))
                .within(h * 0.5),
            space().height(26),
            near(1, 0.62),
            near(2, 0.62),
            near(3, 0.62),
        ]
        .into()
    } else {
        container(verses(app)).height(Fill).into()
    };
    let mut r = row![].spacing(56);
    if w >= 820.0 {
        r = r.push(beside_words(left));
    }
    container(r.push(container(right).width(Fill))).padding(pad(40.0, edge, 0.0, edge)).into()
}

pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let l = &app.look;
    let t = small(app);
    let title =
        headline(&t.title, (s.width * 0.15).min(s.height * 0.1).clamp(28.0, 58.0), l.p.ink, 2.0);
    let mut art = (s.width - 152.0).min(s.height - 270.0).max(60.0);
    // A video is wider than a cover, so leave room for the buttons beside it.
    let wide = super::super::film::size(app, art).0;
    art *= ((s.width - 138.0) / wide).min(1.0);
    let keys = column![
        sign("previous", 22.0, l.p.ink, l.accent, call("prev_track")),
        play_key(app, t.icon, 58.0, toggle_play()),
        sign("next", 22.0, l.p.ink, l.accent, call("next_track")),
        enlarge(l.p.ink, l.accent)
    ]
    .spacing(10)
    .align_x(Center);
    let low = row![
        grip(playing_cover(app, spot::MINI, &t.art, art, 0.0)),
        container(keys).center_x(Fill)
    ]
    .align_y(iced::Bottom);
    let body = column![
        grip(column![title, italic(t.by, 18.0, quiet(app)).fill()].spacing(4)),
        space::vertical(),
        low,
        seek(app, Rail::Rule, 20.0, [l.accent, l.p.ink, l.p.ink]),
        tools
    ]
    .spacing(8);
    container(body).padding(pad(18.0, 24.0, 4.0, 24.0)).width(Fill).height(Fill).into()
}
