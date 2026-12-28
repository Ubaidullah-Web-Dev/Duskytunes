//! Material You: soft shapes, two quiet colours from the skin and a wavy timeline.

use super::*;
use crate::face::{containers, lobes, FLEX_BOLD};
use iced::border::Radius;
use iced::widget::column;

fn tones(app: &App) -> [Color; 4] {
    containers(&app.look.t, app.look.accent)
}
fn full(app: &App) -> f32 {
    super::super::home::full_width(app)
}

pub fn rail(app: &App) -> El<'_> {
    let l = &app.look;
    let [pc, opc, tc, otc] = tones(app);
    let find = solid("search", 28.0, (64.0, 64.0), 20.0, (tc, otc), None, go(app, Page::Search));
    let item = |sign: &'static str, name: &'static str, page: Page| -> El<'_> {
        let on = here(app, page);
        let (ink, tint) = (l.p.ink, l.tint10());
        let face = container(icon(sign, 23.0)).center_x(64).center_y(36);
        let quiet = l.p.ink_dim;
        let b = button(face).padding(0).on_press(go(app, page)).style(move |_, st| looks::Style {
            background: match (on, st) {
                (true, _) | (_, looks::Status::Active) => None,
                _ => Some(tint.into()),
            },
            text_color: if on { opc } else { quiet },
            border: iced::Border { radius: 18.0.into(), ..Default::default() },
            ..looks::Style::default()
        });
        let font = if on { theme::bold() } else { theme::ui() };
        let mark = on.then(|| {
            let round = iced::Border { radius: 18.0.into(), ..Default::default() };
            mark_of("nav", pc, round)
        });
        let b = marked(b, mark);
        let word = label(name).size(14.0).font(font).color(if on { ink } else { quiet });
        column![b, word].spacing(5).align_x(Center).into()
    };
    let foot = column![
        sign("minimize", 21.0, l.p.ink_dim, l.accent, Message::Mini(super::super::mini::M::Toggle)),
        sign("account", 21.0, l.p.ink_dim, l.accent, Message::AccountMenu),
        sign("more", 21.0, l.p.ink_dim, l.accent, Message::OpenMenu(MenuFor::App)),
    ]
    .align_x(Center);
    let mut col = column![find, space().height(10)].spacing(18).align_x(Center).width(Fill);
    for (name, sign, page) in PAGES {
        col = col.push(item(sign, name, page));
    }
    col = col.push(item("download", "Saved", Page::Downloads));
    if app.size.height >= 720.0 {
        col = col.push(item("settings", "Settings", Page::Settings));
    }
    if app.stack.len() > 1 && app.size.height >= 800.0 {
        col = col.push(sign("arrow-left", 22.0, l.p.ink_dim, l.accent, Message::Back));
    }
    container(col.push(space::vertical()).push(foot))
        .padding(pad(24.0, 0.0, 14.0, 0.0))
        .width(super::rail(app.size.width))
        .height(Fill)
        .into()
}

pub fn bar(app: &App) -> El<'_> {
    let l = &app.look;
    let [pc, opc, tc, otc] = tones(app);
    let ground = if app.stage { l.p.paper } else { pc };
    let back = if app.stage { pc } else { l.p.paper };
    let w = (app.size.width - super::rail(app.size.width) - if slim(app) { 20.0 } else { 40.0 })
        .min(1320.0);
    let t = small(app);
    let words = column![
        label(t.title).font(theme::bold()).size(17.0).color(opc).fill(),
        label(t.by).size(15.0).color(alpha(opc, 0.8)).fill()
    ]
    .spacing(2);
    let pic = if slim(app) { 50.0 } else { 64.0 };
    let song = row![playing_cover(app, spot::BAR, &t.art, pic, pic / 2.0), rolled(app, words)]
        .spacing(if slim(app) { 10 } else { 16 })
        .align_y(Center);
    let song = mouse_area(song)
        .on_press(Message::Stage(!app.stage))
        .on_right_press(Message::NowMenu)
        .interaction(iced::mouse::Interaction::Pointer);
    let left = Radius { top_left: 30.0, bottom_left: 30.0, top_right: 12.0, bottom_right: 12.0 };
    let right = Radius { top_left: 12.0, bottom_left: 12.0, top_right: 30.0, bottom_right: 30.0 };
    // A small window shows the cover and the name, and play.
    let small_ = w < 460.0;
    let mut keys = row![].spacing(6);
    if !small_ {
        let look = (back, opc);
        let msg = call("prev_track");
        keys = keys.push(solid("previous", 23.0, (60.0, 60.0), left, look, None, msg));
    }
    let keys = keys
        .push(solid(
            t.icon,
            30.0,
            (if small_ { 64.0 } else { 110.0 }, 60.0),
            if app.playing() { 18.0 } else { 30.0 },
            (l.accent, l.on_accent(l.accent)),
            None,
            toggle_play(),
        ))
        .push(solid(
            "next",
            23.0,
            (if small_ { 48.0 } else { 60.0 }, 60.0),
            right,
            (back, opc),
            None,
            call("next_track"),
        ));
    let mut r = row![container(song).width(Length::FillPortion(3))]
        .spacing(if small_ { 10 } else { 18 })
        .align_y(Center);
    if w >= 820.0 {
        let wave = seek(app, Rail::Wave, 28.0, [l.accent, alpha(l.accent, 0.25), opc]);
        let clock = label(time(app.pb.shown_position())).size(14.0).color(alpha(opc, 0.75));
        r = r.push(
            container(row![clock, wave].spacing(10).align_y(Center)).width(Length::FillPortion(4)),
        );
    }
    r = r.push(keys);
    if w >= 640.0 {
        let on = app.pb.rating == "like";
        let look = if on { (otc, tc) } else { (tc, otc) };
        let heart = heart_now(app, 23.0, look.1);
        r = r.push(solid_with(
            heart,
            (60.0, 60.0),
            lobes(8.0, 2.4),
            look,
            None,
            Message::ToggleLike,
        ));
    }
    if w >= 980.0 {
        let small = |n: &'static str, m: Message| sign(n, 21.0, opc, l.accent, m);
        r = r.push(
            row![small("mic", Message::Stage(!app.stage)), small("queue", Message::Panel(false))]
                .spacing(0),
        );
    }
    if w >= 1240.0 {
        r = r.push(volume(app, opc, l.accent));
    }
    let shade = iced::Shadow {
        color: Color { a: 0.18, ..Color::BLACK },
        offset: iced::Vector::new(0.0, 8.0),
        blur_radius: 26.0,
    };
    let r = container(r).padding([0, 14]).height(88).align_y(Center);
    container(floor(app, Color::TRANSPARENT, 44.0, r))
        .width(w)
        .height(88)
        .style(move |_| container::Style {
            shadow: shade,
            ..fill_style(ground, border(Color::TRANSPARENT, 0.0, 44.0))
        })
        .into()
}

fn title<'a>(app: &App, s: &str) -> El<'a> {
    container(label(s).font(FLEX_BOLD).size(28.0).color(app.look.p.ink).fill())
        .padding(pad(20.0, 0.0, 0.0, 0.0))
        .into()
}

fn shape(i: usize, px: f32) -> Radius {
    match i % 6 {
        0 => lobes(12.0, 2.2),
        1 => (px / 2.0).into(),
        2 => Radius {
            top_left: px * 0.33,
            top_right: px * 0.33,
            bottom_right: px * 0.12,
            bottom_left: px * 0.12,
        },
        3 => lobes(8.0, 3.4),
        4 => Radius {
            top_left: px * 0.12,
            top_right: px * 0.5,
            bottom_right: px * 0.12,
            bottom_left: px * 0.5,
        },
        _ => lobes(4.0, 6.0),
    }
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let l = &app.look;
    let w = full(app) - 2.0 * side(full(app)) - 4.0;
    let mut all = column![].spacing(18).width(Fill);
    if d.mood.is_empty() {
        all = all.push(hero(app, d, w));
    }
    if !d.moods.is_empty() {
        let chips = (0..d.moods.len()).map(|i| {
            let on = d.moods[i].1 == d.mood;
            let (accent, on_it, s1, ink) =
                (l.accent, l.on_accent(l.accent), l.p.paper_lift, l.p.ink);
            button(label(&d.moods[i].0).size(17.0))
                .padding([12, 22])
                .on_press(mood_msg(d, i))
                .style(move |_, st| looks::Style {
                    background: Some(match (on, st) {
                        (true, _) => accent.into(),
                        (_, looks::Status::Active) => s1.into(),
                        _ => mix(s1, accent, 0.18).into(),
                    }),
                    text_color: if on { on_it } else { ink },
                    border: iced::Border {
                        radius: if on { 24.0 } else { 14.0 }.into(),
                        ..Default::default()
                    },
                    ..looks::Style::default()
                })
                .into()
        });
        all = all.push(row(chips).spacing(8).wrap().vertical_spacing(8));
    }
    if !d.recent.is_empty() {
        let (n, cell) = columns(w, 260.0, 12.0, 4);
        let cards = d.recent.iter().map(|it| {
            let words = column![
                label(text(it, "title")).font(theme::bold()).size(18.0).color(l.p.ink).fill(),
                label(text(it, "subtitle")).size(16.0).color(l.p.ink_dim).fill()
            ]
            .spacing(3);
            let r = row![cover(app, it, 92.0, 22.0), words].spacing(18).align_y(Center);
            let r = container(r).padding(pad(0.0, 14.0, 0.0, 0.0)).width(cell);
            tap(app, it, r.style(plate_bare(l.p.paper_lift, 22.0)))
        });
        all = all
            .push(led(app, title(app, "Jump back in"), About::Things, &d.ways.recent))
            .push(table(cards.collect(), n, cell, 12.0, 12.0));
    }
    let shelf = |all: iced::widget::Column<'a, Message>,
                 name: &str,
                 some: &[Value],
                 way: &Option<Message>,
                 shapes: bool| {
        if some.len() < 2 {
            return all;
        }
        let (n, cell) = columns(w, 170.0, 24.0, 6);
        let px = cell.min(230.0);
        let cards = some.iter().take(n).enumerate().map(|(i, it)| {
            let r = if shapes { shape(i, px) } else { 36.0.into() };
            let mut name =
                label(text(it, "title")).font(theme::bold()).size(17.0).color(l.p.ink).fill();
            let mut by = label(text(it, "subtitle")).size(15.0).color(l.p.ink_dim).fill();
            if shapes {
                (name, by) = (name.center(), by.center());
            }
            let c =
                column![cover(app, it, px, r), space().height(6), name, by].spacing(4).width(px);
            container(tap(app, it, c)).center_x(cell).into()
        });
        all.push(led(app, title(app, name), About::Lists, way)).push(table(
            cards.collect(),
            n,
            cell,
            24.0,
            20.0,
        ))
    };
    all = shelf(all, &d.mixes.0, &d.mixes.1, &d.ways.mixes, true);
    if !d.artists.is_empty() {
        let (n, cell) = columns(w - 68.0, 140.0, 18.0, 8);
        let px = cell.min(150.0);
        let cards = d.artists.iter().take(n).enumerate().map(|(i, a)| {
            let r = match i % 4 {
                0 => lobes(12.0, 2.2),
                1 => (px / 2.0).into(),
                2 => lobes(8.0, 3.4),
                _ => 44.0.into(),
            };
            let c = column![
                cover(app, a, px, r),
                label(text(a, "title")).size(17.0).color(l.p.ink).fill().center()
            ];
            container(tap(app, a, c.spacing(12).width(px))).center_x(cell).into()
        });
        let sheet = container(table(cards.collect(), n, cell, 18.0, 18.0))
            .padding([28, 34])
            .width(Fill)
            .style(plate_bare(l.p.paper_lift, 48.0));
        all = all
            .push(led(app, title(app, "Your artists"), About::People, &d.ways.artists))
            .push(sheet);
    }
    if d.songs.1.len() >= 3 {
        let n = d.songs.1.len().min(6);
        let rows = (0..n).map(|i| {
            let it = &d.songs.1[i];
            let r = entry(
                app,
                text(it, "thumbnail"),
                text(it, "title").into(),
                text(it, "subtitle").into(),
                text(it, "duration").into(),
                i,
                n,
                false,
                &Track(it),
            );
            tap_song(app, &d.songs, i, r)
        });
        all = all
            .push(led(app, title(app, &d.songs.0), About::Things, &d.ways.songs))
            .push(column(rows).spacing(4));
    }
    all = shelf(all, &d.fresh.0, &d.fresh.1, &d.ways.fresh, false);
    if d.has_more(app) {
        all = all.push(container(d.more(app)).padding(pad(20.0, 0.0, 0.0, 0.0)));
    }
    container(all).padding(pad(24.0, side(full(app)), 0.0, 4.0)).into()
}

fn hero<'a>(app: &'a App, d: &Day, w: f32) -> El<'a> {
    let l = &app.look;
    let [pc, opc, tc, otc] = tones(app);
    let t = top_song(app);
    let second = w >= 1080.0 && !d.mixes.1.is_empty();
    // In a narrow window the song stands below its cover.
    let slim = w < 480.0;
    let high = if slim { 480.0 } else { 380.0 };
    let art = if w >= 860.0 { 300.0 } else { (w * 0.3).max(if slim { 156.0 } else { 130.0 }) };
    let glow = scene(Pic::Cookie, &[12.0, 0.022], &[alpha(l.accent, 0.32)])
        .size(art + 44.0, art + 44.0)
        .live(app.hero_live());
    let pic = mouse_area(playing_cover(app, spot::FRONT, &t.art, art, lobes(12.0, 2.2)))
        .on_press(Message::Stage(true))
        .on_right_press(Message::NowMenu)
        .interaction(iced::mouse::Interaction::Pointer);
    let pic: El = if app.film.showing() {
        pic.into()
    } else {
        stack![glow, container(pic).center(art + 44.0)].into()
    };
    let size = (w * 0.056).clamp(if slim { 32.0 } else { 38.0 }, 84.0);
    let words = column![
        label(if slim { t.hello.to_string() } else { format!("{}, pick up here", t.hello) })
            .size(if slim { 17.0 } else { 20.0 })
            .color(opc)
            .fill(),
        big(t.title, size, FLEX_BOLD, 0.97, opc, 2.0),
        label(t.by).size(if slim { 18.0 } else { 24.0 }).color(opc).fill(),
        space().height(6),
        row![
            solid(
                t.icon,
                34.0,
                (150.0, 72.0),
                28.0,
                (l.accent, l.on_accent(l.accent)),
                None,
                t.play
            ),
            solid("next", 28.0, (80.0, 72.0), 36.0, (l.p.paper, opc), None, call("next_track")),
        ]
        .spacing(10)
    ]
    .spacing(12)
    .width(Fill);
    let main: El = if slim {
        column![container(pic).center_x(Fill), words].spacing(8).into()
    } else {
        row![pic, words].spacing(30).align_y(Center).into()
    };
    let main = container(main).padding([0, 26]).width(Fill).height(high).align_y(Center);
    use crate::ui::viz::Shape;
    let round = matches!(app.viz.face, Some(Shape::Radial | Shape::Helios));
    let main: El = match chosen(app, if round { 230.0 } else { 150.0 }) {
        // Round ones stand on the right, clear of the buttons.
        Some(p) if round => {
            let p = container(p)
                .width(iced::FillPortion(2))
                .height(Fill)
                .align_y(Center)
                .padding(pad(0.0, 20.0, 0.0, 0.0));
            let p = row![space().width(iced::FillPortion(5)), p];
            stack![main].push_under(p).into()
        }
        Some(p) => {
            stack![container(p).height(Fill).align_y(iced::Bottom).padding([0, 40]), main].into()
        }
        None => {
            // Soft pillars that rise behind the song.
            let ink = |c: Color| alpha(mix(pc, c, 0.5), 0.55);
            let bars = scene(Pic::Bars, &[22.0, 0.72, 0.02, 0.0, 1.0], &[ink(l.accent), ink(tc)])
                .size(Fill, 250.0)
                .live(app.hero_live());
            let bars = container(bars).height(Fill).align_y(iced::Bottom).padding([0, 36]);
            stack![main].push_under(bars).into()
        }
    };
    let main = container(main).height(high).style(plate_bare(pc, 48.0));
    if !second {
        return main.into();
    }
    let m = &d.mixes.1[0];
    let low = row![
        cover(app, m, 190.0, 60.0),
        space::horizontal(),
        sealed(&app.look, "play", 88.0, Some((otc, tc)), Message::PlayCard(m.clone()))
    ]
    .align_y(iced::Bottom);
    let card =
        column![big(text(m, "title"), 46.0, FLEX_BOLD, 1.0, otc, 2.0), space::vertical(), low];
    let card = container(card).padding(36).width((w * 0.29).min(420.0)).height(380);
    row![main, tap(app, m, card.style(plate_bare(tc, 48.0)))].spacing(20).into()
}

#[allow(clippy::too_many_arguments)]
fn entry<'a>(
    app: &App,
    art: &str,
    name: String,
    by: String,
    long: String,
    i: usize,
    n: usize,
    on: bool,
    like: &Track,
) -> El<'a> {
    let l = &app.look;
    let ink = if on { l.on_accent(l.accent) } else { l.p.ink };
    let words = column![
        label(name).size(17.0).color(ink).fill(),
        label(by).size(15.0).color(alpha(ink, 0.75)).fill()
    ]
    .spacing(2);
    let mark: El = if on { sounding(app, 24.0, ink) } else { space().into() };
    let r = row![
        artwork(app, art, 48.0, 12.0, "music"),
        words,
        mark,
        row_heart(app, like, (ink, if on { ink } else { l.accent })),
        label(long).size(16.0).color(alpha(ink, 0.75))
    ]
    .spacing(16)
    .align_y(Center);
    let (up, down) = (if i == 0 { 30.0 } else { 12.0 }, if i + 1 == n { 30.0 } else { 12.0 });
    let round = if on {
        34.0.into()
    } else {
        Radius { top_left: up, top_right: up, bottom_right: down, bottom_left: down }
    };
    container(r)
        .padding([0, 20])
        .height(68)
        .width(Fill)
        .align_y(Center)
        .style(plate_bare(if on { l.accent } else { l.p.paper_lift }, round))
        .into()
}

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    let l = &app.look;
    let [pc, opc, ..] = tones(app);
    let wide = (full(app) * 0.32).clamp(280.0, 480.0);
    let art = (wide - 88.0).min(app.size.height * 0.4);
    let left = column![
        artwork(app, list.art, art, lobes(12.0, 2.2), "playlist"),
        big_middle(list.title, 68.0, FLEX_BOLD, 1.0, opc, 2.0),
        label(list.meta.clone()).size(20.0).color(opc).fill().center(),
        space().height(8),
        row![
            solid(
                "play",
                38.0,
                (190.0, 84.0),
                34.0,
                (l.accent, l.on_accent(l.accent)),
                None,
                Message::PlayFrom(None, Some(false))
            ),
            solid(
                "shuffle",
                28.0,
                (84.0, 84.0),
                42.0,
                (l.p.paper, opc),
                None,
                Message::PlayFrom(None, Some(true))
            )
        ]
        .spacing(10),
        list.more(app),
        super::super::media::filter(app, "Find in it"),
    ]
    .spacing(12)
    .align_x(Center);
    let left = container(left).padding([40, 40]).width(wide).style(plate_bare(pc, 48.0));
    let n = list.len();
    let right = list.rows(app, 72.0, |i| {
        let t = list.song(i);
        let e = entry(
            app,
            &t.thumbnail(),
            t.title(),
            t.artists(),
            t.duration(),
            i,
            n,
            list.plays(app, i),
            &t,
        );
        list.press(app, i, hovered_row(l, e))
    });
    let page = beside(app, &list, wide, 20.0, 24.0, left.into(), right);
    page
}

pub fn search(app: &App) -> El<'_> {
    let l = &app.look;
    let [_, _, tc, otc] = tones(app);
    let edge = side(full(app));
    let w = full(app) - 2.0 * edge;
    let mut field =
        row![icon("search", 30.0).color(l.p.ink), ask(app, 26.0, theme::ui(), "Search your music")]
            .spacing(20)
            .align_y(Center);
    if !app.search.query.is_empty() {
        field = field.push(sign(
            "close",
            22.0,
            l.p.ink_dim,
            l.accent,
            Message::SearchQuery(String::new()),
        ));
    }
    let field = container(field)
        .padding([0, 30])
        .height(84)
        .align_y(Center)
        .style(plate_bare(l.p.paper_lift, 42.0));
    let head = container(field).padding(pad(24.0, edge, 0.0, 4.0));
    let body: El = match found(app) {
        Err(e) => container(e).padding(pad(22.0, edge, 0.0, 4.0)).height(Fill).into(),
        Ok(f) => {
            let n = f.songs.len().min(7);
            let rows = f.songs.iter().take(n).enumerate().map(|(i, s)| {
                let t = Track(s);
                song_press(
                    app,
                    s,
                    entry(
                        app,
                        &t.thumbnail(),
                        t.title(),
                        t.artists(),
                        t.duration(),
                        i,
                        n,
                        false,
                        &t,
                    ),
                )
            });
            let mut right =
                column![column(rows).spacing(4)].push(more_songs(app, &f)).spacing(8).width(Fill);
            if !f.albums.is_empty() {
                let chips = f
                    .albums
                    .iter()
                    .take(8)
                    .map(|a| chip(l, text(a, "title"), false, Message::OpenCard(a.clone())));
                right = right
                    .push(led(
                        app,
                        title(app, "Albums"),
                        About::Things,
                        &found_all(&f.albums, "albums"),
                    ))
                    .push(row(chips).spacing(8).wrap().vertical_spacing(8));
            }
            let mut r = row![].spacing(20);
            if let Some(t) = f.top.as_ref().filter(|_| w >= 820.0) {
                let wide = (w * 0.33).min(480.0);
                let art = (wide - 80.0).min(320.0);
                let c = column![
                    cover(app, t, art, lobes(8.0, 3.4)),
                    big_middle(text(t, "title"), 60.0, FLEX_BOLD, 1.0, otc, 2.0),
                    label(sentence(&text(t, "kind").to_uppercase())).size(17.0).color(otc)
                ]
                .spacing(18)
                .align_x(Center);
                let c = container(c).padding(40).width(wide).style(plate_bare(tc, 48.0));
                r = r.push(tap(app, t, c));
            }
            let mut all = column![r.push(right)].spacing(20);
            if !f.playlists.is_empty() {
                all = all
                    .push(led(
                        app,
                        title(app, "Playlists"),
                        About::Lists,
                        &found_all(&f.playlists, "playlists"),
                    ))
                    .push(super::super::home::cards(app, &f.playlists, 176.0, 18.0));
            }
            scrolled(app, all.push(space().height(under(app))).padding(pad(20.0, edge, 0.0, 4.0)))
        }
    };
    column![head, answer(app, (4.0, edge), body)].into()
}

pub fn lyrics(app: &App) -> El<'_> {
    let [_, opc, ..] = tones(app);
    let w = full(app);
    let t = top_song(app);
    let art = (w * 0.25).min(app.size.height * 0.42).clamp(130.0, 400.0);
    let round = art + (art * 0.16).round();
    let glow = scene(Pic::Cookie, &[12.0, 0.022], &[alpha(app.look.accent, 0.34)])
        .size(round, round)
        .live(app.playing());
    let pic = playing_cover(app, spot::FRONT, &t.art, art, lobes(12.0, 2.2));
    let film = app.film.showing();
    let pic: El = if film { pic } else { stack![glow, container(pic).center(round)].into() };
    let pic = to_stage(pic, Message::Stage(false));
    let left = column![
        pic,
        big_middle(t.title, 32.0, FLEX_BOLD, 1.0, opc, 2.0),
        label(t.by).size(18.0).color(opc).fill().center()
    ]
    .spacing(14)
    .align_x(Center)
    .width(if film { film::size(app, art).0 } else { round });
    let mut r = row![].spacing(56);
    if w >= 860.0 {
        r = r.push(beside_words(left));
    }
    let float = if app.pb.now.is_some() { 120.0 } else { 20.0 };
    container(r.push(container(verses(app)).width(Fill).height(Fill)))
        .padding(pad(44.0, side(w), float, 4.0))
        .into()
}

pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let l = &app.look;
    let [_, opc, ..] = tones(app);
    let t = small(app);
    let art = (s.height - 290.0).min(s.width - 80.0).max(60.0);
    let left = Radius { top_left: 39.0, bottom_left: 39.0, top_right: 16.0, bottom_right: 16.0 };
    let right = Radius { top_left: 16.0, bottom_left: 16.0, top_right: 39.0, bottom_right: 39.0 };
    let keys = row![
        solid("previous", 26.0, (74.0, 78.0), left, (l.p.paper, opc), None, call("prev_track")),
        solid(
            t.icon,
            38.0,
            (150.0, 78.0),
            if app.playing() { 22.0 } else { 39.0 },
            (l.accent, l.on_accent(l.accent)),
            None,
            toggle_play()
        ),
        solid("next", 26.0, (74.0, 78.0), right, (l.p.paper, opc), None, call("next_track")),
    ]
    .spacing(8);
    let words = column![
        label(t.title).font(FLEX_BOLD).size(30.0).color(opc).fill().center(),
        label(t.by).size(17.0).color(opc).fill().center()
    ]
    .spacing(2);
    let wave = seek(app, Rail::Wave, 34.0, [l.accent, alpha(l.accent, 0.28), opc]);
    let body = column![
        grip(playing_cover(app, spot::MINI, &t.art, art, lobes(12.0, 2.2))),
        grip(container(words).padding([0, 24])),
        container(wave).padding([0, 32]),
        keys,
        tools
    ]
    .spacing(9)
    .align_x(Center);
    let open = container(enlarge(opc, l.accent)).width(Fill).align_x(iced::Right).padding(16);
    stack![container(body).center(Fill), open].width(Fill).height(Fill).into()
}
pub fn mini_ground(app: &App) -> El<'_> {
    let ground = plate_bare(tones(app)[0], 44.0);
    container(space()).width(Fill).height(Fill).style(ground).into()
}
