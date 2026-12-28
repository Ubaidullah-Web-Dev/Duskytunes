//! Glass: see-through sheets over coloured light.

use super::*;
use crate::face::ROUND_BOLD;
use iced::widget::column;

pub fn light(app: &App) -> Scene {
    let l = &app.look;
    let mut c = face::chord(&l.t, l.accent);
    if !l.paper_dark() {
        // Paler in light mode, so dark text stays readable.
        c = c.map(|c| mix(c, Color::WHITE, 0.5));
    }
    let k = if l.t.skin_id.starts_with("own:") {
        [0.9, 0.9, 0.75, 0.85, 0.8, 0.8]
    } else {
        [0.62, 0.55, 0.5, 0.55, 0.45, 0.5]
    };
    let wall = l.p.paper;
    let i = |n: usize| alpha(c[n], k[n]);
    scene(Pic::Light, &[1.3], &[wall, i(0), i(1), i(2), i(3), i(4), i(5)])
}

fn sheet<'a>(app: &App, round: f32, content: impl Into<El<'a>>) -> El<'a> {
    pane(app, round, [0.26, 0.07, 0.125], Color::TRANSPARENT, content)
}
pub(super) fn pane<'a>(
    app: &App,
    round: f32,
    k: [f32; 3],
    under: Color,
    content: impl Into<El<'a>>,
) -> El<'a> {
    let l = &app.look;
    let shine = if l.paper_dark() { Color::WHITE } else { mix(Color::WHITE, l.accent, 0.04) };
    let k = if l.paper_dark() { k } else { k.map(|v| (v * 2.6).min(0.86)) };
    let glass = scene(Pic::Pane, &k, &[shine, under]).round(round);
    stack![content.into()].push_under(glass).into()
}
fn ink(app: &App, a: f32) -> Color {
    alpha(app.look.p.ink, a)
}
fn width(app: &App) -> (f32, f32) {
    let w = super::super::home::full_width(app);
    (w, side(w))
}

pub fn nav(app: &App) -> El<'_> {
    let l = &app.look;
    let words = PAGES.map(|(name, _, page)| {
        let on = here(app, page);
        let c = l.p.ink;
        let font = if on { theme::bold() } else { theme::ui() };
        let mark = on.then(|| {
            let round = iced::Border { radius: 18.0.into(), ..Default::default() };
            mark_of("nav", alpha(c, 0.22), round)
        });
        let b = button(label(name).size(if slim(app) { 16.0 } else { 17.0 }).font(font))
            .padding([8, if slim(app) { 9 } else { 20 }])
            .on_press(go(app, page))
            .style(move |_, st| looks::Style {
                background: match (on, st) {
                    (true, _) | (_, looks::Status::Active) => None,
                    _ => Some(alpha(c, 0.1).into()),
                },
                text_color: c,
                border: iced::Border { radius: 18.0.into(), ..Default::default() },
                ..looks::Style::default()
            });
        marked(b, mark)
    });
    let pill = container(row(words).spacing(if slim(app) { 1 } else { 6 }).align_y(Center))
        .padding([0, 8])
        .center_y(52);
    let pill = sheet(app, 26.0, pill);
    let tools = container(corner(app, ink(app, 0.8), l.p.ink)).width(Fill).align_x(iced::Right);
    let brand = label("Duskytunes").font(ROUND_BOLD).size(20.0).color(l.p.ink);
    let brand = link(brand, l.p.ink, ink(app, 0.7), go(app, Page::Home));
    let (_, edge) = width(app);
    let brand: El = if tight(app) { space().into() } else { container(brand).width(Fill).into() };
    let r = row![brand, pill, tools].align_y(Center);
    container(r).padding([0.0, edge]).height(top()).align_y(Center).into()
}

pub fn bar(app: &App) -> El<'_> {
    let l = &app.look;
    let w = (app.size.width - 60.0).min(1320.0);
    let t = small(app);
    let words = column![
        label(t.title).font(ROUND_BOLD).size(17.0).color(l.p.ink).fill(),
        label(t.by).size(15.0).color(ink(app, 0.75)).fill()
    ]
    .spacing(2);
    let song = row![playing_cover(app, spot::BAR, &t.art, 64.0, 20.0), rolled(app, words)]
        .spacing(16)
        .align_y(Center);
    let song = mouse_area(song)
        .on_press(Message::Stage(!app.stage))
        .on_right_press(Message::NowMenu)
        .interaction(iced::mouse::Interaction::Pointer);
    let c = l.p.ink;
    let line = seek(app, Rail::Round(8.0), 28.0, [l.accent, alpha(l.accent, 0.25), c]);
    let mut r = row![
        container(song).width(Length::FillPortion(if w < 1000.0 { 4 } else { 3 })),
        back_key(app, 26.0, c, ink(app, 0.6)),
        play_key(app, t.icon, 62.0, toggle_play()),
        sign("next", 26.0, c, ink(app, 0.6), call("next_track")),
    ]
    .spacing(14)
    .align_y(Center);
    if w >= 700.0 {
        r = r.push(container(line).width(Length::FillPortion(4)));
    }
    let r = r.push(extras(app, app.size.width - 100.0));
    // Text scrolls under this one, so it is less see-through than the others.
    let under = alpha(mix(l.p.paper, l.accent, if l.paper_dark() { 0.06 } else { 0.0 }), 0.93);
    let body = container(r).padding([0, 24]).width(w).height(96).align_y(Center);
    let glass = pane(app, 48.0, [0.32, 0.16, 0.2], Color::TRANSPARENT, body);
    container(floor(app, under, 48.0, glass)).width(w).height(96).into()
}

fn title<'a>(app: &App, s: &str) -> El<'a> {
    label(s).font(ROUND_BOLD).size(27.0).color(app.look.p.ink).fill().into()
}

fn line<'a>(
    app: &App,
    art: &str,
    name: String,
    by: String,
    long: String,
    on: bool,
    like: Option<&Track>,
) -> El<'a> {
    let l = &app.look;
    let words = column![
        label(name).size(17.0).color(l.p.ink).fill(),
        label(by).size(15.0).color(ink(app, 0.75)).fill()
    ]
    .spacing(2);
    let mut r = row![artwork(app, art, 50.0, 15.0, "music"), words].spacing(16).align_y(Center);
    if let Some(t) = like {
        r = r.push(row_heart(app, t, (l.p.ink, l.accent)));
    }
    if on {
        r = r.push(sounding(app, 26.0, l.p.ink));
    }
    let r = r.push(label(long).size(16.0).color(ink(app, 0.75)));
    let back = if on { ink(app, 0.17) } else { Color::TRANSPARENT };
    container(r)
        .padding([0, 14])
        .height(68)
        .width(Fill)
        .align_y(Center)
        .style(plate_bare(back, 22.0))
        .into()
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let l = &app.look;
    let (full, edge) = width(app);
    let w = full - 2.0 * edge;
    let mut all = column![].spacing(20).width(Fill);
    let gap = || space().height(12);
    if d.mood.is_empty() {
        all = all.push(hero(app, w));
        if !d.recent.is_empty() {
            let (n, cell) = columns(w, 160.0, 26.0, 7);
            let cards = d.recent.iter().take(n).map(|it| {
                let c = column![
                    cover(app, it, cell, 34.0),
                    space().height(6),
                    label(text(it, "title")).font(ROUND_BOLD).size(17.0).color(l.p.ink).fill(),
                    label(text(it, "subtitle")).size(15.0).color(ink(app, 0.75)).fill()
                ];
                tap(app, it, c.spacing(3).width(cell))
            });
            all = all
                .push(gap())
                .push(led(app, title(app, "Jump back in"), About::Things, &d.ways.recent))
                .push(table(cards.collect(), n, cell, 26.0, 20.0));
        }
    }
    if !d.moods.is_empty() {
        let chips = (0..d.moods.len()).map(|i| {
            let on = d.moods[i].1 == d.mood;
            let c = l.p.ink;
            let b =
                button(label(&d.moods[i].0).size(17.0)).padding([13, 22]).on_press(mood_msg(d, i));
            let b = b.style(move |_, st| looks::Style {
                background: (on || st != looks::Status::Active)
                    .then(|| alpha(c, if on { 0.28 } else { 0.12 }).into()),
                text_color: c,
                border: iced::Border { radius: 24.0.into(), ..Default::default() },
                ..looks::Style::default()
            });
            sheet(app, 24.0, b)
        });
        all = all.push(gap()).push(row(chips).spacing(12).wrap().vertical_spacing(12));
    }
    if !d.mixes.1.is_empty() {
        let (n, cell) = columns(w, 330.0, 24.0, 3);
        let cards = d.mixes.1.iter().take(n * 2).map(|m| {
            let words = column![
                label(text(m, "title")).font(ROUND_BOLD).size(23.0).color(l.p.ink).fill(),
                label(text(m, "subtitle")).size(16.0).color(ink(app, 0.75)).fill()
            ]
            .spacing(4);
            let r = row![
                cover(app, m, 140.0, 28.0),
                words,
                play_key(app, "play", 52.0, Message::PlayCard(m.clone()))
            ]
            .spacing(20)
            .align_y(Center);
            tap(app, m, sheet(app, 38.0, container(r).padding(20).width(cell)))
        });
        all = all
            .push(gap())
            .push(led(app, title(app, &d.mixes.0), About::Lists, &d.ways.mixes))
            .push(table(cards.collect(), n, cell, 24.0, 24.0));
    }
    if !d.artists.is_empty() {
        let (n, cell) = columns(w, 150.0, 20.0, 8);
        let px = (cell - 18.0).min(150.0);
        let cards = d.artists.iter().take(n).map(|a| {
            let ring = sheet(app, 200.0, container(cover(app, a, px, px / 2.0)).padding(9));
            let c =
                column![ring, label(text(a, "title")).size(17.0).color(l.p.ink).fill().center()];
            container(tap(app, a, c.spacing(12).width(px + 18.0).align_x(Center)))
                .center_x(cell)
                .into()
        });
        all = all
            .push(gap())
            .push(led(app, title(app, "Your artists"), About::People, &d.ways.artists))
            .push(table(cards.collect(), n, cell, 20.0, 20.0));
    }
    let two = w >= 900.0;
    let mut halves: Vec<El> = Vec::new();
    if d.songs.1.len() >= 3 {
        let rows = (0..d.songs.1.len().min(5)).map(|i| {
            let it = &d.songs.1[i];
            tap_song(
                app,
                &d.songs,
                i,
                line(
                    app,
                    text(it, "thumbnail"),
                    text(it, "title").into(),
                    text(it, "subtitle").into(),
                    text(it, "duration").into(),
                    false,
                    Some(&Track(it)),
                ),
            )
        });
        let c = column![
            container(led(
                app,
                label(d.songs.0.clone()).font(ROUND_BOLD).size(23.0).color(l.p.ink).fill(),
                About::Things,
                &d.ways.songs
            ))
            .padding([0, 14]),
            column(rows)
        ];
        halves.push(sheet(app, 38.0, container(c.spacing(12)).padding([26, 20])));
    }
    if d.fresh.1.len() >= 2 {
        let rows = d.fresh.1.iter().take(5).map(|it| {
            tap(
                app,
                it,
                line(
                    app,
                    text(it, "thumbnail"),
                    text(it, "title").into(),
                    text(it, "subtitle").into(),
                    String::new(),
                    false,
                    None,
                ),
            )
        });
        let c = column![
            container(led(
                app,
                label(d.fresh.0.clone()).font(ROUND_BOLD).size(23.0).color(l.p.ink).fill(),
                About::Things,
                &d.ways.fresh
            ))
            .padding([0, 14]),
            column(rows)
        ];
        halves.push(sheet(app, 38.0, container(c.spacing(12)).padding([26, 20])));
    }
    if !halves.is_empty() {
        all = all.push(gap());
        all = if two {
            all.push(row(halves.into_iter().map(|h| container(h).width(Fill).into())).spacing(24))
        } else {
            all.push(column(halves).spacing(20))
        };
    }
    if d.has_more(app) {
        all = all.push(gap()).push(d.more(app));
    }
    container(all).padding(pad(12.0, edge, 0.0, edge)).into()
}

fn hero(app: &App, w: f32) -> El<'_> {
    let l = &app.look;
    let t = top_song(app);
    let art = if w >= 860.0 { 340.0 } else { (w * 0.34).max(130.0) };
    let from =
        if t.album.is_empty() { t.by.clone() } else { format!("{}, from {}", t.by, t.album) };
    let pic = mouse_area(playing_cover(app, spot::FRONT, &t.art, art, 38.0))
        .on_press(Message::Stage(true))
        .on_right_press(Message::NowMenu)
        .interaction(iced::mouse::Interaction::Pointer);
    let words = column![
        label(t.hello).size(20.0).color(ink(app, 0.75)).fill(),
        big(t.title, (w * 0.05).clamp(34.0, 70.0), ROUND_BOLD, 1.04, l.p.ink, 2.0),
        label(from).size(24.0).color(ink(app, 0.75)).fill(),
        space().height(8),
        row![
            play_key(app, t.icon, 84.0, t.play),
            sign("next", 32.0, l.p.ink, ink(app, 0.6), call("next_track")),
            like(app, 28.0, (l.p.ink, ink(app, 0.6), l.accent)),
        ]
        .spacing(14)
        .align_y(Center)
    ]
    .spacing(12)
    .width(Fill);
    let mut r = row![pic, words].spacing(46).align_y(Center);
    if w >= 1080.0 {
        let c = l.accent;
        let bars = chosen(app, 260.0).unwrap_or_else(|| {
            scene(Pic::Bars, &[26.0, 0.54, 0.04, 0.0, 1.0], &[c, c])
                .size(Fill, 260.0)
                .live(app.hero_live())
                .into()
        });
        r = r.push(container(bars).width(w * 0.31));
    }
    sheet(app, 52.0, container(r).padding(40).height(art + 80.0).width(Fill).align_y(Center))
}

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    let l = &app.look;
    let (full, _) = width(app);
    let wide = (full * 0.27).clamp(270.0, 420.0);
    let art = (wide - 68.0).min(app.size.height * 0.38);
    let left = column![
        artwork(app, list.art, art, 44.0, "playlist"),
        space().height(6),
        big_middle(list.title, 52.0, ROUND_BOLD, 1.04, l.p.ink, 2.0),
        label(list.meta.clone()).size(17.0).color(ink(app, 0.75)).fill().center(),
        space().height(6),
        play_key(app, "play", 84.0, Message::PlayFrom(None, Some(false))),
        list.tools(app),
        super::super::media::filter(app, "Find in it"),
    ]
    .spacing(12)
    .align_x(Center);
    let left = sheet(app, 38.0, container(left).padding(34).width(wide));
    let rows = list.rows(app, 70.0, |i| {
        let t = list.song(i);
        let e = line(
            app,
            &t.thumbnail(),
            t.title(),
            t.artists(),
            t.duration(),
            list.plays(app, i),
            Some(&t),
        );
        list.press(app, i, hovered_row(l, e))
    });
    let right = sheet(app, 38.0, container(rows).padding([16, 20]).width(Fill));
    beside(app, &list, wide, 34.0, 12.0, left, right)
}

pub fn search(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = width(app);
    let w = (full - 2.0 * edge).min(1040.0);
    let field =
        row![icon("search", 30.0).color(l.p.ink), ask(app, 28.0, theme::ui(), "Search your music")]
            .spacing(20)
            .align_y(Center);
    let field =
        sheet(app, 44.0, container(field).padding([0, 32]).height(88).align_y(Center).width(w));
    let head = container(field).center_x(Fill).padding(pad(16.0, 0.0, 0.0, 0.0));
    let body: El = match found(app) {
        Err(e) => container(container(e).width(w))
            .center_x(Fill)
            .height(Fill)
            .padding(pad(20.0, 0.0, 0.0, 0.0))
            .into(),
        Ok(f) => {
            let rows = f.songs.iter().take(8).map(|s| {
                let t = Track(s);
                song_press(
                    app,
                    s,
                    line(
                        app,
                        &t.thumbnail(),
                        t.title(),
                        t.artists(),
                        t.duration(),
                        false,
                        Some(&t),
                    ),
                )
            });
            let mut r = row![].spacing(26);
            if let Some(t) = f.top.as_ref().filter(|_| w >= 720.0) {
                let round = text(t, "kind") == "artist";
                let c = column![
                    cover(app, t, 270.0, if round { 135.0 } else { 34.0 }),
                    big_middle(text(t, "title"), 30.0, ROUND_BOLD, 1.1, l.p.ink, 2.0),
                    label(sentence(&text(t, "kind").to_uppercase()))
                        .size(17.0)
                        .color(ink(app, 0.75)),
                    play_key(app, "play", 64.0, Message::PlayCard(t.clone()))
                ];
                r = r.push(tap(app, t, c.spacing(12).align_x(Center).width(270)));
            }
            let sheet_ = sheet(
                app,
                38.0,
                container(r.push(column(rows).push(more_songs(app, &f)).width(Fill)))
                    .padding(24)
                    .width(w),
            );
            let mut all = column![sheet_].spacing(22).width(w);
            for (name, some, key) in
                [("Albums", &f.albums, "albums"), ("Playlists", &f.playlists, "playlists")]
            {
                if !some.is_empty() {
                    all = all
                        .push(led(app, title(app, name), About::Things, &found_all(some, key)))
                        .push(super::super::home::cards(app, some, 176.0, 22.0));
                }
            }
            let all = container(all.push(space().height(under(app)))).center_x(Fill);
            scrolled(app, all.padding(pad(22.0, 0.0, 0.0, 0.0)))
        }
    };
    column![head, answer(app, ((full - w) / 2.0, (full - w) / 2.0), body)].into()
}

pub fn lyrics(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = width(app);
    let t = top_song(app);
    let art = (w * 0.27).min(app.size.height * 0.44).clamp(140.0, 440.0);
    let left = column![
        to_stage(playing_cover(app, spot::FRONT, &t.art, art, 30.0), Message::Stage(false)),
        space().height(10),
        big_middle(t.title, 28.0, ROUND_BOLD, 1.04, l.p.ink, 2.0),
        label(t.by).size(17.0).color(ink(app, 0.75)).fill().center()
    ]
    .spacing(10)
    .width(film::size(app, art).0);
    let mut r = row![].spacing(56);
    if w >= 860.0 {
        r = r.push(beside_words(sheet(app, 48.0, container(left).padding(22))));
    }
    container(r.push(container(verses(app)).width(Fill).height(Fill)))
        .padding(pad(20.0, edge, 130.0, edge))
        .into()
}

pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let l = &app.look;
    let t = small(app);
    let film = app.film.showing();
    let mut art = (s.height - 262.0).min(s.width - 80.0).max(60.0);
    // A video is wider than a cover, so keep it below the button in the corner.
    art *= ((s.width - 48.0) / super::super::film::size(app, art).0).min(1.0);
    let top = if film { 50.0 } else { 24.0 };
    let words = column![
        label(t.title).font(ROUND_BOLD).size(26.0).color(l.p.ink).fill().center(),
        label(t.by).size(16.0).color(ink(app, 0.8)).fill().center()
    ]
    .spacing(2);
    let c = l.p.ink;
    let keys = row![
        sign("previous", 26.0, c, ink(app, 0.6), call("prev_track")),
        play_key(app, t.icon, 52.0, toggle_play()),
        sign("next", 26.0, c, ink(app, 0.6), call("next_track")),
        container(seek(app, Rail::Round(8.0), 24.0, [l.accent, alpha(l.accent, 0.26), c]))
            .width(Fill)
    ]
    .spacing(12)
    .align_y(Center);
    let keys = sheet(app, 36.0, container(keys).padding([0, 18]).height(72).align_y(Center));
    let body = column![
        grip(container(playing_cover(app, spot::MINI, &t.art, art, 34.0)).center_x(Fill)),
        grip(container(words).padding([0, 24])),
        space::vertical(),
        container(keys).padding([0, 24]),
        tools
    ]
    .spacing(8);
    let open = container(enlarge(c, ink(app, 0.6))).width(Fill).align_x(iced::Right).padding(12);
    let body = container(body).padding(pad(top, 0.0, 8.0, 0.0)).width(Fill).height(Fill);
    stack![body, open].into()
}
pub fn mini_ground(app: &App) -> El<'_> {
    light(app).round(40.0).into()
}
