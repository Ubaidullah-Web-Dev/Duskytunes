//! Ink: brush strokes, washed mountains and a red sun. The mountains rise with the music.

use super::*;
use crate::face::{BRUSH, MINCHO, MINCHO_BOLD};
use iced::widget::column;

fn quiet(app: &App) -> Color {
    app.look.p.ink_dim
}
fn seal_ink(app: &App) -> Color {
    app.look.accent
}
fn wide(app: &App) -> (f32, f32) {
    let w = super::super::home::full_width(app);
    (w, side(w))
}
fn brush(app: &App) -> [Color; 3] {
    let ink = alpha(app.look.p.ink, if app.look.paper_dark() { 0.55 } else { 1.0 });
    [ink, app.look.p.paper, seal_ink(app)]
}
pub(super) struct Range {
    pub layers: f32,
    pub seed: f32,
    pub mist: f32,
    pub fade: f32,
    pub sun: [f32; 3],
    pub over: f32,
}
pub(super) fn hills(app: &App, r: Range) -> Scene {
    let [x, y, d] = r.sun;
    scene(Pic::Hills, &[r.layers, r.seed, r.mist, r.fade, x, y, d, r.over.max(1150.0)], &brush(app))
}
pub(super) fn enso(app: &App, d: f32, thick: f32, round: f32, seed: f32) -> Scene {
    scene(Pic::Enso, &[d * 0.43, thick, round, seed], &[app.look.p.ink]).size(d, d)
}
fn stroke<'a>(app: &App, h: f32, thick: f32, seed: f32) -> Scene {
    scene(Pic::Stroke, &[1.0, thick, seed], &[app.look.p.ink]).size(Fill, h)
}
fn seal<'a>(app: &App, d: f32, sign: &str) -> El<'a> {
    let l = &app.look;
    container(label(sign).font(BRUSH).size(d * 0.66).line_height(1.0).color(l.on_accent(l.accent)))
        .center(d)
        .style(plate_bare(seal_ink(app), d * 0.2))
        .into()
}
fn title<'a>(app: &App, s: &str) -> El<'a> {
    label(s).font(MINCHO_BOLD).size(40.0).color(app.look.p.ink).fill().into()
}

/// The characters shown for lists, picked by their names, or else words about music. `taken`: what
/// the ones before it have.
fn kanji(name: &str, taken: &[&str]) -> &'static str {
    const SAID: [(&[&str], &str); 24] = [
        (&["night", "late", "midnight", "sleep"], "\u{591c}"),
        (&["morning", "wake", "sunrise", "coffee"], "\u{671d}"),
        (&["focus", "calm", "quiet", "chill", "relax", "study"], "\u{9759}"),
        (&["rain", "sad"], "\u{96e8}"),
        (&["danc", "party", "club", "workout"], "\u{8e0a}"),
        (
            &["old", "throwback", "favourite", "favorite", "classic", "replay", "90s", "80s"],
            "\u{61d0}",
        ),
        (&["sing", "vocal", "karaoke", "pop"], "\u{6b4c}"),
        (&["spring"], "\u{6625}"),
        (&["summer", "hot"], "\u{590f}"),
        (&["autumn", "fall"], "\u{79cb}"),
        (&["winter", "christmas"], "\u{51ac}"),
        (&["wind"], "\u{98a8}"),
        (&["moon"], "\u{6708}"),
        (&["flower", "bloom"], "\u{82b1}"),
        (&["snow"], "\u{96ea}"),
        (&["star"], "\u{661f}"),
        (&["sea", "ocean", "beach", "wave"], "\u{6d77}"),
        (&["mountain", "rock"], "\u{5c71}"),
        (&["river", "flow"], "\u{5ddd}"),
        (&["sky", "air"], "\u{7a7a}"),
        (&["light", "sun"], "\u{5149}"),
        (&["dream", "sleepy"], "\u{5922}"),
        (&["road", "drive", "commute", "travel"], "\u{9053}"),
        (&["heart", "love", "liked", "romance"], "\u{5fc3}"),
    ];
    const ELSE: [&str; 13] = [
        "\u{97f3}", "\u{8074}", "\u{58f0}", "\u{97ff}", "\u{594f}", "\u{97fb}", "\u{697d}",
        "\u{66f2}", "\u{8a69}", "\u{8abf}", "\u{9234}", "\u{7434}", "\u{821e}",
    ];
    let low = name.to_lowercase();
    let mut said = SAID.iter().filter(|(words, _)| words.iter().any(|w| low.contains(w)));
    let n = number(name) as usize;
    let free = |c: &&str| !taken.contains(c);
    said.find(|s| free(&s.1))
        .map(|s| s.1)
        .or_else(|| (0..ELSE.len()).map(|k| ELSE[(n + k) % ELSE.len()]).find(free))
        .unwrap_or(ELSE[n % ELSE.len()])
}
thread_local! {
    /// The characters on the home page. A list opened from there has the same one.
    static SCROLLS: std::cell::RefCell<Vec<(String, &'static str)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

pub fn nav(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let small = w < 860.0;
    let name = label("Duskytunes").font(MINCHO_BOLD).size(if small { 22.0 } else { 27.0 });
    let mut brand = row![seal(app, if slim(app) { 36.0 } else { 44.0 }, "\u{97f3}")]
        .spacing(if small { 10 } else { 16 });
    if !tight(app) {
        brand = brand.push(name.color(l.p.ink));
    }
    let name = mouse_area(brand.align_y(Center))
        .on_press(go(app, Page::Home))
        .interaction(iced::mouse::Interaction::Pointer);
    let gap = if slim(app) {
        9
    } else if small {
        18
    } else {
        38
    };
    let mut r = row![name, space::horizontal()].spacing(gap).align_y(Center);
    for (name, _, page) in PAGES {
        let on = here(app, page);
        let word = link(
            label(name).size(if slim(app) { 17.0 } else { 19.0 }),
            if on { l.p.ink } else { quiet(app) },
            l.accent,
            go(app, page),
        );
        let line: El = if on {
            mark_of("nav", l.accent, iced::Border::default()).height(3).into()
        } else {
            space().width(Fill).height(3).into()
        };
        r = r.push(column![word, line].spacing(3).width(Length::Shrink));
    }
    let r = r.push(corner(app, quiet(app), l.accent));
    container(r).padding(pad(14.0, edge, 0.0, edge)).height(top()).align_y(Center).into()
}

pub fn bar(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = (app.size.width, side(app.size.width));
    let t = small(app);
    let words = column![
        label(t.title).size(19.0).color(l.p.ink).fill(),
        label(t.by).size(18.0).color(quiet(app)).fill()
    ]
    .spacing(2);
    let song = row![playing_cover(app, spot::BAR, &t.art, 66.0, 33.0), rolled(app, words)]
        .spacing(24)
        .align_y(Center);
    let open = if app.stage { Message::Stage(false) } else { Message::Poster };
    let mut r = row![
        container(to_stage(song, open)).width(Length::FillPortion(if w < 1100.0 { 4 } else { 3 })),
        back_key(app, 24.0, l.p.ink, l.accent),
        play_key(app, t.icon, 52.0, toggle_play()),
        sign("next", 24.0, l.p.ink, l.accent, call("next_track")),
    ]
    .spacing(14)
    .align_y(Center);
    if w >= 820.0 {
        let clock = |s: f64| label(time(s)).size(18.0).color(quiet(app));
        let line = seek(app, Rail::Brush, 30.0, [l.accent, l.p.ink, l.accent]);
        r = r
            .push((w >= 1100.0).then(|| clock(app.pb.shown_position())))
            .push(container(line).width(Length::FillPortion(4)))
            .push((w >= 1100.0).then(|| clock(app.pb.duration)));
    }
    let r = container(r.push(extras(app, w))).padding([0.0, edge]).height(Fill).align_y(Center);
    let r = column![hline(alpha(l.p.ink, 0.2)), r].height(foot());
    floor(app, l.p.paper, 0.0, r)
}

pub(super) fn paper(app: &App) -> impl Fn(&iced::Theme) -> container::Style {
    let c = app.look.p.paper_lift;
    let shade = Color { a: 0.13, ..Color::BLACK };
    move |_| container::Style {
        shadow: iced::Shadow {
            color: shade,
            offset: iced::Vector::new(0.0, 10.0),
            blur_radius: 24.0,
        },
        ..fill_style(c, border(Color::TRANSPARENT, 0.0, 0.0))
    }
}
fn scroll<'a>(
    app: &App,
    sign: &str,
    w: f32,
    h: f32,
    seed: f32,
    on: bool,
    content: Option<El<'a>>,
) -> El<'a> {
    let l = &app.look;
    let rod = || container(space()).width(w + 18.0).height(16).style(plate_bare(l.p.ink, 8.0));
    let c = if on { seal_ink(app) } else { l.p.ink };
    let size = if content.is_some() { w * 0.56 } else { w * 0.7 };
    let sign = label(sign).font(BRUSH).size(size).line_height(1.0).color(c).fill().center();
    let mut over = column![space().height(h * 0.05), sign].align_x(Center).width(w).height(h);
    over = over.push(content);
    let land = Range { layers: 4.0, seed, mist: 0.0, fade: 1.0, sun: [0.0; 3], over: 1150.0 };
    let land = column![space().height(h * 0.2), hills(app, land)].width(w).height(h);
    let sheet = container(stack![land, over]).width(w).height(h).clip(true).style(paper(app));
    column![rod(), sheet, rod()].align_x(Center).into()
}

pub fn home<'a>(app: &'a App, d: &Day) -> El<'a> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let mut all = column![].spacing(84).width(Fill);
    let part = |name: &str, about: About, way: &Option<Message>, body: El<'a>| {
        column![led(app, title(app, name), about, way), body].spacing(28)
    };
    if d.mood.is_empty() {
        if !d.recent.is_empty() {
            let (n, cell) = columns(w, 170.0, 28.0, 6);
            let cards = d.recent.iter().take(n).map(|it| {
                let pic = container(cover(app, it, cell - 28.0, 0.0))
                    .padding(pad(14.0, 14.0, 38.0, 14.0))
                    .style(paper(app));
                let words = column![
                    label(text(it, "title")).size(20.0).color(l.p.ink).fill(),
                    label(text(it, "subtitle")).size(18.0).color(quiet(app)).fill()
                ];
                tap(app, it, column![pic, words.spacing(2)].spacing(16).width(cell))
            });
            all = all.push(part(
                "Heard lately",
                About::Things,
                &d.ways.recent,
                table(cards.collect(), n, cell, 28.0, 34.0),
            ));
        }
        if !d.mixes.1.is_empty() {
            let (n, cell) = columns(w, 190.0, 32.0, 6);
            let sheet = cell - 18.0;
            let mut signs: Vec<&'static str> = Vec::new();
            for m in d.mixes.1.iter().take(n) {
                signs.push(kanji(text(m, "title"), &signs));
            }
            let names = d.mixes.1.iter().map(|m| text(m, "title").to_string());
            SCROLLS.set(names.zip(signs.iter().copied()).collect());
            let cards = d.mixes.1.iter().take(n).enumerate().map(|(i, m)| {
                let words = column![
                    label(text(m, "title")).size(21.0).color(l.p.ink).fill().center(),
                    label(text(m, "subtitle")).size(18.0).color(quiet(app)).fill().center()
                ];
                let sign = signs[i];
                let s = scroll(app, sign, sheet, sheet * 1.9, i as f32 * 5.0 + 2.0, i == 0, None);
                tap(app, m, column![s, words.spacing(2)].spacing(18).width(cell).align_x(Center))
            });
            all = all.push(part(
                &d.mixes.0,
                About::Lists,
                &d.ways.mixes,
                table(cards.collect(), n, cell, 32.0, 40.0),
            ));
        }
        let two = w >= 1080.0;
        let mut halves: Vec<El> = Vec::new();
        if !d.artists.is_empty() {
            let half = if two { w - 610.0 } else { w };
            let (n, cell) = columns(half, 150.0, 20.0, if two { 4 } else { 8 });
            let cards =
                d.artists.iter().take(if two { n * 2 } else { n }).enumerate().map(|(i, a)| {
                    let ring = enso(app, 164.0, 9.0, 5.9, i as f32 + 3.0);
                    let pic = stack![ring, container(cover(app, a, 122.0, 61.0)).center(164)];
                    let name = label(text(a, "title")).size(19.0).color(l.p.ink).fill().center();
                    container(tap(app, a, column![pic, name].spacing(6).width(164)))
                        .center_x(cell)
                        .into()
                });
            halves.push(
                part(
                    "Voices you return to",
                    About::People,
                    &d.ways.artists,
                    table(cards.collect(), n, cell, 20.0, 26.0),
                )
                .width(half)
                .into(),
            );
        }
        let line = |c: El<'a>| -> El<'a> {
            let c = container(c).height(67).align_y(Center);
            column![c, hline(alpha(l.p.ink, 0.14))].into()
        };
        let entry = |it: &Value| -> El<'a> {
            row![
                cover(app, it, 48.0, 0.0),
                label(text(it, "title")).size(21.0).color(l.p.ink).fill(),
                label(text(it, "subtitle")).size(18.0).color(quiet(app)).width(170).align_right()
            ]
            .spacing(18)
            .align_y(Center)
            .into()
        };
        if d.fresh.1.len() >= 2 {
            let rows = d.fresh.1.iter().take(6).map(|it| tap(app, it, line(entry(it))));
            halves.push(
                part("Newly arrived", About::Things, &d.ways.fresh, column(rows).into())
                    .width(Fill)
                    .into(),
            );
        }
        if !halves.is_empty() {
            all = all.push(if two {
                El::from(row(halves).spacing(90))
            } else {
                column(halves).spacing(70).into()
            });
        }
        if d.songs.1.len() >= 3 {
            let rows = (0..d.songs.1.len().min(6))
                .map(|i| tap_song(app, &d.songs, i, line(entry(&d.songs.1[i]))));
            all = all.push(part(&d.songs.0, About::Things, &d.ways.songs, column(rows).into()));
        }
    }
    if !d.moods.is_empty() {
        let words = (0..d.moods.len()).map(|i| {
            let c = if d.moods[i].1 == d.mood { l.accent } else { l.p.ink };
            link(label(&d.moods[i].0).font(MINCHO_BOLD).size(30.0), c, l.accent, mood_msg(d, i))
        });
        let words = row(words).spacing(44).wrap().vertical_spacing(14.0);
        all = all.push(part(
            "By mood",
            About::Things,
            &None,
            column![words, stroke(app, 40.0, 16.0, 4.0)].spacing(20).into(),
        ));
    }
    if d.has_more(app) {
        all = all.push(d.more(app));
    }
    if !d.mood.is_empty() {
        return column![nav(app), container(all).padding(pad(20.0, edge, 0.0, edge))].into();
    }
    let small = full < 900.0;
    let ground = Range {
        layers: 5.0,
        seed: 3.4,
        mist: 0.72,
        fade: 1.0,
        sun: [full * 0.83, 196.0, if small { 46.0 } else { 76.0 }],
        over: full,
    };
    let ground = hills(app, ground).size(Fill, 820.0).live(app.hero_live());
    let front = column![
        nav(app),
        hero(app, w, edge),
        space().height(80),
        container(all).padding([0.0, edge])
    ];
    stack![front].push_under(ground).into()
}

fn hero(app: &App, w: f32, edge: f32) -> El<'_> {
    let l = &app.look;
    let t = top_song(app);
    let d = (w * 0.375).clamp(180.0, 540.0);
    let art = (d * 0.7).round();
    let ring = enso(app, d, d * 0.07, 6.0, 1.0).live(app.hero_live());
    let pic = playing_cover(app, spot::FRONT, &t.art, art, art / 2.0);
    let pic: El =
        if app.film.showing() { pic } else { stack![ring, container(pic).center(d)].into() };
    let mut words = column![
        label(t.hello).size(24.0).color(quiet(app)).fill(),
        big(t.title, (w * 0.086).clamp(40.0, 122.0), MINCHO_BOLD, 1.02, l.p.ink, 2.0),
        label(t.by).size(28.0).color(l.p.ink).fill(),
        space().height(6),
        row![
            play_key(app, t.icon, 84.0, t.play),
            sign("next", 30.0, l.p.ink, l.accent, call("next_track")),
            like(app, 28.0, (l.p.ink, l.accent, l.accent))
        ]
        .spacing(18)
        .align_y(Center)
    ]
    .spacing(14)
    .width(Fill);
    if let Some(p) = chosen(app, 110.0) {
        words = words.push(p);
    }
    let r = row![to_stage(pic, Message::Poster), words].spacing(w * 0.045).align_y(Center);
    container(r).padding(pad(28.0, edge, 0.0, edge)).height(580).align_y(Center).into()
}

pub fn list<'a>(app: &'a App, list: List<'a>) -> El<'a> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let left_w = (full * 0.262).clamp(270.0, 420.0);
    let area = app.size.height - top() - foot() - 90.0;
    let h = area.clamp(480.0, 660.0);
    let words = column![
        big_middle(list.title, 50.0, MINCHO_BOLD, 1.05, l.p.ink, 2.0),
        label(list.meta.clone()).size(18.0).color(l.p.ink).fill().center(),
        space::vertical(),
        play_key(app, "play", 80.0, Message::PlayFrom(None, Some(false))),
        list.tools(app),
        space().height(10)
    ]
    .spacing(10)
    .align_x(Center);
    let words = container(words).padding([0, 20]).height(Fill);
    let sign = SCROLLS.with_borrow(|all| all.iter().find(|a| a.0 == list.title).map(|a| a.1));
    let sign = sign.unwrap_or_else(|| kanji(list.title, &[]));
    let left = scroll(app, sign, left_w - 20.0, h, 2.0, true, Some(words.into()));
    let left = column![left, super::super::media::filter(app, "Find in it")].spacing(14);
    let w = full - 2.0 * edge - left_w - 80.0;
    let right = list.rows(app, 54.0, |i| {
        let t = list.song(i);
        let on = list.plays(app, i);
        let c = if on { l.accent } else { l.p.ink };
        let q = if on { l.accent } else { quiet(app) };
        let number: El = if on {
            sounding(app, 28.0, c)
        } else {
            label((i + 1).to_string()).font(BRUSH).size(24.0).color(c).into()
        };
        let mut r = row![container(number).width(44), label(t.title()).size(21.0).color(c).fill()]
            .align_y(Center)
            .spacing(12);
        if w >= 520.0 {
            r = r.push(label(t.artists()).size(20.0).color(q).fill());
        }
        let r = r
            .push(row_heart(app, &t, (c, l.accent)))
            .push(label(t.duration()).size(20.0).color(q).width(60).align_right());
        let r = column![container(r).height(53).align_y(Center), hline(alpha(l.p.ink, 0.13))];
        list.press(app, i, hovered_row(l, r))
    });
    beside(app, &list, left_w, 80.0, 22.0, left.into(), right)
}

pub fn search(app: &App) -> El<'_> {
    let l = &app.look;
    let (full, edge) = wide(app);
    let w = full - 2.0 * edge;
    let size = (w * 0.105).clamp(48.0, 150.0);
    let head = column![
        ask(app, size, MINCHO_BOLD, "Search"),
        container(stroke(app, 46.0, 22.0, 6.0)).max_width(1000)
    ];
    let head = container(head).padding(pad(14.0, edge, 0.0, edge));
    let body: El = match found(app) {
        Err(e) => container(e).padding(pad(24.0, edge, 0.0, edge)).height(Fill).into(),
        Ok(f) => {
            let line = |a: String, b: String, size: f32, like: Option<&Track>| {
                let r = row![
                    label(a).size(size).color(l.p.ink).fill(),
                    like.map(|t| row_heart(app, t, (l.p.ink, l.accent))),
                    label(b).size(size - 2.0).color(quiet(app))
                ];
                container(r.spacing(12).align_y(Center)).height(56).align_y(Center)
            };
            let songs = f.songs.iter().take(8).map(|s| {
                let t = Track(s);
                let c = column![
                    line(t.title(), t.duration(), 22.0, Some(&t)),
                    hline(alpha(l.p.ink, 0.14))
                ];
                song_press(app, s, c)
            });
            let mut r = row![].spacing(64);
            if let Some(t) = f.top.as_ref().filter(|_| w >= 760.0) {
                let d = (w * 0.25).clamp(200.0, 360.0);
                let art = d * 0.75;
                let pic = stack![
                    enso(app, d, 20.0, 6.0, 2.0),
                    container(cover(app, t, art, art / 2.0)).center(d)
                ];
                let name = label(text(t, "title"))
                    .font(MINCHO_BOLD)
                    .size(28.0)
                    .color(l.p.ink)
                    .fill()
                    .center();
                r = r.push(tap(app, t, column![pic, name].spacing(8).width(d)));
            }
            r = r.push(container(column(songs).push(more_songs(app, &f))).width(Fill));
            if w >= 1060.0 && !f.albums.is_empty() {
                let rows = f.albums.iter().take(7).map(|a| {
                    let year = super::minimal::year(text(a, "subtitle"));
                    tap(app, a, line(text(a, "title").to_string(), year, 21.0, None))
                });
                r = r.push(
                    column![
                        led(
                            app,
                            label("Albums").size(19.0).color(quiet(app)),
                            About::Things,
                            &found_all(&f.albums, "albums")
                        ),
                        column(rows)
                    ]
                    .spacing(8)
                    .width(330),
                );
            }
            let mut all = column![r].spacing(60);
            if !f.playlists.is_empty() {
                let cards = super::super::home::cards(app, &f.playlists, 190.0, 26.0);
                all = all.push(
                    column![
                        led(
                            app,
                            title(app, "Playlists"),
                            About::Lists,
                            &found_all(&f.playlists, "playlists")
                        ),
                        cards
                    ]
                    .spacing(24),
                );
            }
            scrolled(app, all.push(space().height(under(app))).padding(pad(24.0, edge, 0.0, edge)))
        }
    };
    column![head, answer(app, (edge, edge), body)].into()
}

pub fn lyrics(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let area = app.size.height - foot();
    let gone = (app.pb.shown_position() / app.pb.duration.max(1.0)).clamp(0.0, 1.0) as f32;
    let ground = Range {
        layers: 5.0,
        seed: 8.1,
        mist: 0.0,
        fade: 1.0,
        sun: [w * 0.83, (area * (0.16 + 0.42 * gone)).max(110.0), 90.0],
        over: w,
    };
    let mut back = hills(app, ground).live(app.hero_live());
    back = back.faint(0.55);
    let words: El = if sings(app) {
        let size = (w * 0.044).clamp(32.0, 72.0);
        let near = |i: i32, a: f32| {
            sung(app, i, (size * 0.32).max(18.0), MINCHO, (alpha(l.p.ink, a), l.p.ink))
                .leading(1.45)
                .within(size * 0.8)
        };
        column![
            near(-2, 0.5),
            near(-1, 0.5),
            space().height(20),
            sung(app, 0, size, MINCHO_BOLD, (l.p.ink, alpha(l.p.ink, 0.36)))
                .leading(1.12)
                .voice(Voice::Brush(seal_ink(app)))
                .within(area * 0.42),
            space().height(24),
            near(1, 0.8),
            near(2, 0.8),
            near(3, 0.8)
        ]
        .into()
    } else {
        container(verses(app)).height(Fill).into()
    };
    let words = container(words).padding(pad(44.0, edge, 0.0, edge)).height(Fill);
    let mut mark = column![seal(app, 80.0, "\u{6b4c}")].spacing(8).align_x(iced::Right);
    if sings(app) {
        mark = mark.push(lyric_tools(app, quiet(app), l.accent));
    }
    let mark = container(mark).width(Fill).height(Fill).align_x(iced::Right).align_y(iced::Bottom);
    stack![
        back,
        column![nav(app), words],
        mark.padding(pad(0.0, edge, if sings(app) { 14.0 } else { 60.0 }, 0.0))
    ]
    .into()
}

pub fn player(app: &App) -> El<'_> {
    let l = &app.look;
    let (w, edge) = wide(app);
    let inside = w - 2.0 * edge;
    let t = top_song(app);
    let ground = Range {
        layers: 5.0,
        seed: 3.4,
        mist: 0.72,
        fade: 0.0,
        sun: [w * 0.888, 190.0, 74.0],
        over: w,
    };
    let back = hills(app, ground).live(app.hero_live());
    let d = (inside * 0.52).min(app.size.height - top() - 60.0).clamp(200.0, 760.0);
    let art = (d * 0.684).round();
    let ring = enso(app, d, d * 0.07, 4.9, 1.0).live(app.hero_live());
    let pic = playing_cover(app, spot::FRONT, &t.art, art, art / 2.0);
    let pic: El =
        if app.film.showing() { pic } else { stack![ring, container(pic).center(d)].into() };
    let pic = to_stage(pic, Message::Stage(true));
    let clock = format!("{} of {}", time(app.pb.shown_position()), time(app.pb.duration));
    let mut words = column![
        big(t.title, (inside * 0.104).clamp(40.0, 146.0), MINCHO_BOLD, 1.02, l.p.ink, 2.0),
        label(t.by).size(30.0).color(l.p.ink).fill(),
        space().height(14),
        row![
            sign("previous", 34.0, l.p.ink, l.accent, call("prev_track")),
            play_key(app, t.icon, 104.0, toggle_play()),
            sign("next", 34.0, l.p.ink, l.accent, call("next_track")),
            label(clock).size(23.0).color(l.p.ink)
        ]
        .spacing(20)
        .align_y(Center),
        container(seek(app, Rail::Brush, 34.0, [l.accent, l.p.ink, l.accent])).max_width(560),
        row![
            sign("mic", 22.0, l.p.ink, l.accent, Message::Stage(true)),
            sign("chevron-down", 24.0, l.p.ink, l.accent, Message::Stage(false))
        ]
        .spacing(8)
    ]
    .spacing(16)
    .width(Fill);
    if let Some((_, n)) = coming(app, 1).first() {
        let n = Track(n);
        let next = format!("Next, {} by {}", n.title(), n.artists());
        words = words.push(label(next).size(21.0).color(l.p.ink).fill());
    }
    let r = row![pic, words].spacing(inside * 0.055).align_y(Center);
    let r = container(r).padding([0.0, edge]).height(Fill).align_y(Center);
    stack![back, column![nav(app), r]].into()
}

pub fn mini<'a>(app: &'a App, s: Size, tools: El<'a>) -> El<'a> {
    let l = &app.look;
    let t = small(app);
    let d = (s.height - 228.0).min(s.width - 60.0).max(80.0);
    let art = (d * 0.69).round();
    let ring = enso(app, d, d * 0.082, 5.0, 1.0).live(app.playing());
    let pic = playing_cover(app, spot::MINI, &t.art, art, art / 2.0);
    let pic: El =
        if app.film.showing() { pic } else { stack![ring, container(pic).center(d)].into() };
    let words = column![
        label(t.title).font(MINCHO_BOLD).size(31.0).color(l.p.ink).fill().center(),
        label(t.by).size(18.0).color(l.p.ink).fill().center()
    ]
    .spacing(2);
    let keys = row![
        sign("previous", 26.0, l.p.ink, l.accent, call("prev_track")),
        play_key(app, t.icon, 60.0, toggle_play()),
        sign("next", 26.0, l.p.ink, l.accent, call("next_track"))
    ]
    .spacing(18)
    .align_y(Center);
    let line =
        container(seek(app, Rail::Brush, 20.0, [l.accent, l.p.ink, l.accent])).padding([0, 40]);
    let body = column![grip(pic), grip(container(words).padding([0, 20])), keys, line, tools]
        .spacing(5)
        .align_x(Center);
    let open = container(enlarge(l.p.ink, l.accent)).width(Fill).align_x(iced::Right).padding(4);
    stack![container(body).center(Fill), open].into()
}
pub fn mini_ground(app: &App, s: Size) -> El<'_> {
    let ground =
        Range { layers: 3.0, seed: 5.2, mist: 0.0, fade: 0.0, sun: [0.0; 3], over: 1150.0 };
    column![
        space().height(s.height * if s.width > 580.0 { 0.78 } else { 0.62 }),
        hills(app, ground).live(app.playing())
    ]
    .into()
}
