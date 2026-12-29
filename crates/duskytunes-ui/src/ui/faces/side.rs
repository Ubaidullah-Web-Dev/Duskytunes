//! The queue and the lyrics beside the page. Lithic has its own in `frame.rs`.

use super::*;
use crate::theme::size::PANEL_W;
use crate::ui::{float, frame};
use iced::widget::column;

/// The floating bars of Material and Glass can reach under the panel, which then ends above them.
fn above_bar(app: &App) -> f32 {
    let win = app.size.width;
    let (gap, h, room) = match face::now() {
        Face::Material => (26.0, 88.0, win - rail(win) - 40.0),
        Face::Glass => (32.0, 96.0, win - 60.0),
        _ => return 16.0,
    };
    let beside = 20.0 + (room - room.min(1320.0)) / 2.0;
    if app.pb.now.is_none() || beside >= PANEL_W {
        gap
    } else {
        gap + h + 14.0
    }
}

pub fn view(app: &App) -> El<'_> {
    let l = &app.look;
    let (f, sung) = (face::now(), app.panel_lyrics);
    let name = |s: &str| if f == Face::Arcade { s.to_uppercase() } else { s.to_string() };
    let go = |to: bool| if to == sung { Message::Noop } else { Message::Panel(to) };
    let tabs = vec![(name("Queue"), !sung, go(false)), (name("Lyrics"), sung, go(true))];
    if f == Face::Desktop {
        let content =
            if sung { crate::ui::lyrics::view(app, Sing::Panel) } else { frame::queue(app) };
        let way = if sung { 26.0 } else { -26.0 };
        let content = arrive(("side", sung), (way, 0.0), None, content);
        let tabs = float::segments(l, "side", tabs);
        let pane =
            desktop::beside_page(app, if sung { "Lyrics" } else { "Queue" }, tabs, content.into());
        return container(pane)
            .padding(pad(22.0, 24.0, 22.0, 0.0))
            .width(PANEL_W)
            .height(Fill)
            .into();
    }
    let hide = ib("chevron-right").on(l, Some(Message::TogglePanel));
    let head = row![float::segments(l, "side", tabs), space::horizontal(), hide].align_y(Center);
    let content = if sung { crate::ui::lyrics::view(app, Sing::Panel) } else { frame::queue(app) };
    let way = if sung { 26.0 } else { -26.0 };
    let content = arrive(("side", sung), (way, 0.0), None, content);
    let all = column![container(head).padding(pad(14.0, 10.0, 6.0, 14.0)), content].height(Fill);

    let below = above_bar(app);
    let line = l.p.ink;
    let body: El = match f {
        Face::Minimal => {
            return row![
                container(space()).width(1).height(Fill).style(bg(alpha(line, 0.16))),
                container(all).padding([0, 8])
            ]
            .width(PANEL_W)
            .into()
        }
        Face::Magazine => {
            let rule = |h: f32| container(space()).width(Fill).height(h).style(bg(line));
            return container(column![rule(5.0), space().height(3), rule(1.0), all])
                .padding(pad(14.0, 26.0, 0.0, 0.0))
                .width(PANEL_W)
                .into();
        }
        Face::Material => {
            let c = mix(l.p.paper, l.accent, if l.paper_dark() { 0.08 } else { 0.06 });
            container(all).style(plate_bare(c, 30.0)).into()
        }
        Face::Glass => {
            let under = alpha(l.p.paper, if l.paper_dark() { 0.34 } else { 0.2 });
            glass::pane(app, 32.0, [0.26, 0.07, 0.125], under, all)
        }
        Face::Arcade => {
            let back = l.p.paper_lift;
            container(all)
                .padding(4)
                .style(move |_| fill_style(back, border(line, 4.0, 0.0)))
                .into()
        }
        Face::Comic => {
            let (back, black) = (l.p.paper_lift, l.p.ink);
            let shadow = iced::Shadow {
                color: if l.paper_dark() { Color::BLACK } else { black },
                offset: iced::Vector::new(6.0, 6.0),
                blur_radius: 0.0,
            };
            let style = container::Style { shadow, ..fill_style(back, border(black, 4.0, 0.0)) };
            container(all).padding(4).style(move |_| style).into()
        }
        Face::Metro => {
            let head = container(space()).width(Fill).height(6).style(bg(l.accent));
            let sheet = container(all).height(Fill).style(plate_bare(l.p.paper_lift, 0.0));
            column![head, sheet].into()
        }
        Face::Cinema => {
            let edge = || cinema::holes(l, 10.0);
            let sheet = container(all).height(Fill).style(plate_bare(l.p.paper_lift, 0.0));
            column![edge(), sheet, edge()].into()
        }
        // A leaf of a map with its fold in the light.
        Face::Summit => {
            let fold = |a: f32, w: f32| {
                let line = plate_bare(alpha(l.p.ink, a), 0.0);
                container(space()).width(w).height(Fill).style(line)
            };
            let sheet = container(all).height(Fill).style(plate_bare(l.p.paper_lift, 0.0));
            row![fold(0.2, 1.0), fold(0.05, 7.0), sheet].into()
        }
        // A strip of felt along the side of the lid.
        Face::Piano => {
            let g = piano::grand(l);
            let felt = container(space()).width(5).height(Fill).style(plate_bare(g.felt, 0.0));
            let line = container(space()).width(1.5).height(Fill).style(plate_bare(g.brass, 0.0));
            let sheet = container(all).height(Fill).style(plate_bare(l.p.paper_lift, 0.0));
            row![felt, line, sheet].into()
        }
        Face::Departures => {
            let g = departures::port(l);
            let head = container(space()).width(Fill).height(6).style(plate_bare(g.sign, 0.0));
            let sheet = container(all).height(Fill).style(plate_bare(l.p.paper_lift, 0.0));
            column![head, sheet].into()
        }
        Face::Pool => {
            let g = pool::basin(l);
            let all = container(all).height(Fill).padding(5);
            all.style(plate(l.p.paper_lift, g.edge, 14.0)).into()
        }
        Face::Gallery => {
            let g = gallery::hall(l);
            let all = container(all).height(Fill).padding(7);
            all.style(plate(l.p.paper_lift, g.frame, 2.0)).into()
        }
        Face::Mercury => container(all).height(Fill).style(plate_bare(l.p.paper_lift, 30.0)).into(),
        Face::Dither => {
            let all = container(all).height(Fill).style(plate_bare(l.p.paper_lift, 0.0));
            dither::based(l, all)
        }
        Face::Blueprint => {
            let all = blueprint::margin(l, container(all).height(Fill), 6.0);
            let edge = plate(l.p.paper_lift, alpha(l.p.ink, 0.8), 0.0);
            container(all).height(Fill).style(edge).into()
        }
        Face::Cards => {
            let all = cards::corners(l, 0, container(all).height(Fill), 7.0);
            container(all).height(Fill).style(plate_bare(l.p.paper_lift, 14.0)).into()
        }
        // The wall in the pit lane.
        Face::Prix => {
            let sheet = container(all).height(Fill).style(plate_bare(l.p.paper_lift, 0.0));
            column![prix::band(l, 9.0), sheet].into()
        }
        Face::Chrono => {
            let [dark, bright] = chrono::steel(l);
            let rim = if l.paper_dark() { dark } else { mix(dark, bright, 0.45) };
            let all = column![chrono::minutes(l, 12.0), all.height(Fill)];
            container(all).height(Fill).style(plate(l.p.paper_lift, rim, 14.0)).into()
        }
        Face::Cosmos => {
            let back = alpha(l.p.paper_lift, 0.86);
            container(cosmos::framed(l, container(all).height(Fill)))
                .style(plate_bare(back, 0.0))
                .height(Fill)
                .into()
        }
        Face::Deco => {
            let back = plate_bare(l.p.paper_lift, face::steps(14.0));
            let all = container(all).padding(9).height(Fill).width(Fill);
            deco::gilt(l, container(all).style(back), (14.0, 2.4, 6.0)).into()
        }
        // A page of a spiral pad.
        Face::Scrapbook => {
            let all = container(all).padding(pad(16.0, 0.0, 0.0, 0.0)).height(Fill);
            scrapbook::pad_page(l, all.width(Fill))
        }
        // A hanging scroll with a rod at each end.
        _ => {
            let rod = || container(space()).width(Fill).height(12).style(plate_bare(line, 6.0));
            let sheet = container(all).height(Fill).style(ink::paper(app));
            column![rod(), container(sheet).padding([0, 8]).height(Fill), rod()].into()
        }
    };
    container(body).padding(pad(14.0, 18.0, below, 0.0)).width(PANEL_W).height(Fill).into()
}

/// The small words above a part of the queue.
pub fn part<'a>(l: &Look, words: &str) -> El<'a> {
    let (size, c) = match face::now() {
        Face::Lithic => return container(eyebrow(words, l.ink_faint())).padding([4, 16]).into(),
        Face::Arcade => (12.0, l.accent),
        Face::Material => (15.0, l.accent),
        Face::Comic | Face::Magazine | Face::Metro => (20.0, l.p.ink),
        Face::Cosmos => (21.0, l.accent),
        Face::Scrapbook => (33.0, l.p.ink),
        Face::Cinema => (25.0, l.p.ink),
        Face::Summit => (20.0, l.p.ink),
        Face::Piano => (22.0, l.p.ink),
        Face::Departures => (24.0, l.p.ink),
        Face::Pool => (21.0, l.p.ink),
        Face::Gallery => (23.0, l.p.ink),
        Face::Mercury => (16.0, l.p.ink),
        Face::Dither => (27.0, l.p.ink),
        Face::Blueprint => (19.0, l.p.ink),
        Face::Cards => (22.0, l.p.ink),
        Face::Prix => (26.0, l.p.ink),
        Face::Chrono => (20.0, l.accent),
        Face::Deco => (22.0, l.accent),
        Face::Minimal => (14.0, l.ink_muted()),
        Face::Desktop => (15.0, l.p.ink_dim),
        _ => (16.0, l.p.ink),
    };
    let font = if face::now() == Face::Minimal { theme::ui() } else { theme::display() };
    container(label(words).font(font).size(size).color(c)).padding(pad(6.0, 16.0, 6.0, 16.0)).into()
}

/// The song that plays, on top of the queue.
pub fn now<'a>(app: &'a App, t: &Track) -> El<'a> {
    let l = &app.look;
    let f = face::now();
    let c = face::chord(&l.t, l.accent);
    let tones = face::containers(&l.t, l.accent);
    let (ink, size) = match f {
        Face::Material => (tones[1], 17.0),
        Face::Comic => (face::on(c[1]), 21.0),
        Face::Arcade => (l.p.ink, 13.0),
        Face::Minimal => (l.p.ink, 24.0),
        Face::Magazine => (l.p.ink, 26.0),
        Face::Metro => (l.p.paper, 18.0),
        Face::Cosmos => (l.p.ink, 23.0),
        Face::Scrapbook => (l.p.ink, 33.0),
        Face::Deco => (l.p.ink, 23.0),
        Face::Desktop => (Color::WHITE, 17.0),
        Face::Cinema => (l.p.ink, 26.0),
        Face::Summit => (l.p.ink, 21.0),
        Face::Piano => (l.p.ink, 25.0),
        Face::Departures => (l.p.ink, 24.0),
        Face::Pool => (l.p.ink, 22.0),
        Face::Gallery => (l.p.ink, 24.0),
        Face::Mercury => (l.p.ink, 19.0),
        Face::Dither => (l.p.ink, 25.0),
        Face::Blueprint => (l.p.ink, 19.0),
        Face::Cards => (l.p.ink, 21.0),
        Face::Prix => (prix::chalk(l), 25.0),
        Face::Chrono => (l.p.ink, 21.0),
        _ => (l.p.ink, 17.0),
    };
    let title = label(t.title()).font(theme::display()).size(size).color(ink).fill();
    let by = label(t.artists()).size(fs::MD).color(alpha(ink, 0.72)).fill();
    let words = column![title, by].spacing(3).width(Fill);
    let art = |px: f32, r: f32| artwork(app, &t.thumbnail(), px, r, "music");
    if matches!(f, Face::Minimal | Face::Magazine) {
        let thick = if f == Face::Minimal { 2.0 } else { 4.0 };
        let line = container(space()).width(Fill).height(thick).style(bg(l.accent));
        let body = column![words, line].spacing(12).padding(pad(2.0, 4.0, 4.0, 4.0));
        return container(mouse_area(body).on_right_press(Message::NowMenu))
            .padding([2, 12])
            .into();
    }
    let card = |pic: El<'a>| row![pic, words].spacing(14).align_y(Center);
    let body: El = match f {
        Face::Material => {
            container(card(art(56.0, 28.0))).padding(10).style(plate_bare(tones[0], 38.0)).into()
        }
        Face::Glass => container(card(art(54.0, 16.0)))
            .padding(10)
            .style(plate(alpha(l.p.ink, 0.12), alpha(l.p.ink, 0.2), 24.0))
            .into(),
        Face::Arcade => {
            let pic = container(art(48.0, 0.0)).padding(3).style(bg(l.p.ink));
            let edge = border(c[2], 3.0, 0.0);
            let back = l.p.paper;
            container(card(pic.into())).padding(10).style(move |_| fill_style(back, edge)).into()
        }
        Face::Comic => {
            let pic = container(art(52.0, 0.0)).padding(3).style(bg(Color::BLACK));
            comic::panel(
                app,
                c[1],
                None,
                Some(comic::rays(app, c[1], 0.12, 0.5, true)),
                container(card(pic.into())).padding(10),
            )
        }
        // The sign of the station the train stands in.
        Face::Metro => {
            container(card(art(54.0, 0.0))).padding(10).style(plate_bare(l.p.ink, 4.0)).into()
        }
        Face::Cosmos => card(cosmos::ringed(l, art(56.0, 28.0), 66.0, 5.0)).into(),
        Face::Scrapbook => card(art(66.0, 0.0)).into(),
        Face::Deco => card(deco::framed(l, art(56.0, 0.0), 56.0).into()).into(),
        Face::Summit => card(art(60.0, 2.0)).into(),
        Face::Piano => card(art(60.0, 2.0)).into(),
        Face::Departures => card(departures::black(l, art(58.0, 1.0), 2.0)).into(),
        Face::Pool => card(art(60.0, 8.0)).into(),
        Face::Gallery => card(gallery::framed(app, &t.thumbnail(), 66.0, "music")).into(),
        Face::Mercury => card(art(58.0, 29.0)).into(),
        Face::Dither => card(art(60.0, 0.0)).into(),
        Face::Blueprint => {
            let pic = blueprint::cover(app, &t.thumbnail(), 62.0, "music");
            card(blueprint::cornered(l, pic, 62.0)).into()
        }
        Face::Cards => {
            let pic = plain_art(app, &t.thumbnail(), 50.0, 0.0, "music");
            card(cards::upright(l, pic, 50.0, cards::now_card(app))).into()
        }
        Face::Prix => {
            let pic =
                row![container(space()).width(5).height(56).style(bg(l.accent)), art(56.0, 0.0)];
            container(card(pic.into()))
                .padding(pad(8.0, 12.0, 8.0, 8.0))
                .style(bg(prix::tar(l)))
                .into()
        }
        Face::Chrono => card(chrono::going(app, art(56.0, 28.0), 74.0)).into(),
        Face::Cinema => {
            card(cinema::still(app, &t.thumbnail(), (100.0, 56.0), 2.0, "music")).into()
        }
        Face::Desktop => container(card(art(50.0, 0.0)))
            .padding(8)
            .style(plate_bare(desktop::select(l), 0.0))
            .into(),
        _ => {
            let ring = ink::enso(app, 74.0, 5.0, 0.93, 3.0);
            let pic = stack![ring, iced::widget::center(art(50.0, 25.0)).width(74).height(74)];
            card(pic.into()).into()
        }
    };
    container(mouse_area(body).on_right_press(Message::NowMenu)).padding([2, 12]).into()
}

/// Cover, name and artist of a song that is still to come. `n`: how many songs away it is.
pub fn song<'a>(app: &App, t: &Track, n: usize, tail: El<'a>) -> El<'a> {
    let l = &app.look;
    let f = face::now();
    let art = |px: f32, r: f32| artwork(app, &t.thumbnail(), px, r, "music");
    let number = |font: Font, size: f32, c: Color| -> El<'a> {
        container(label(n.to_string()).font(font).size(size).color(c)).center_x(44).into()
    };
    let pic: El = match f {
        Face::Minimal => number(theme::ui(), 15.0, l.ink_faint()),
        Face::Magazine => number(theme::display(), 27.0, l.accent),
        Face::Material => art(48.0, if n % 2 == 1 { 24.0 } else { 14.0 }),
        Face::Glass => art(46.0, 14.0),
        Face::Arcade => container(art(42.0, 0.0)).padding(2).style(bg(l.p.ink)).into(),
        Face::Comic => container(art(44.0, 0.0)).padding(2).style(bg(Color::BLACK)).into(),
        Face::Ink | Face::Cosmos => art(44.0, 22.0),
        Face::Metro => row![stop(l, n), art(44.0, 0.0)].spacing(10).align_y(Center).into(),
        Face::Lithic => art(48.0, l.radius()),
        Face::Scrapbook | Face::Deco => art(46.0, 0.0),
        Face::Desktop => art(40.0, 0.0),
        Face::Cinema => cinema::still(app, &t.thumbnail(), (76.0, 43.0), 2.0, "music"),
        Face::Summit => art(44.0, 2.0),
        Face::Piano => art(44.0, 2.0),
        Face::Departures => art(44.0, 2.0),
        Face::Pool => artwork(app, &t.thumbnail(), 44.0, 6.0, "music"),
        Face::Gallery => gallery::framed(app, &t.thumbnail(), 46.0, "music"),
        Face::Mercury => art(44.0, 22.0),
        Face::Dither => dither::place(app, &t.thumbnail(), n),
        Face::Blueprint => blueprint::place(app, &t.thumbnail(), n),
        Face::Cards => cards::place(l, art(40.0, 1.5), n, app.pb.current_index),
        Face::Prix => prix::place(l, art(42.0, 0.0), n),
        Face::Chrono => chrono::little(l, art(38.0, 19.0), 50.0, n, -1.0),
    };
    let mut title = label(t.title()).size(fs::MD).color(l.p.ink).fill();
    if !matches!(f, Face::Lithic | Face::Minimal) {
        title = title.font(theme::bold());
    }
    let mut first = row![title].spacing(4).align_y(Center);
    if t.explicit() {
        first = first.push(explicit(l));
    }
    let by = label(t.artists()).size(fs::SM).color(l.ink_muted()).fill();
    let gap = if f == Face::Lithic { 8 } else { 12 };
    let r = row![pic, column![first, by].spacing(1).width(Fill), tail];
    let left = if f == Face::Lithic { 0.0 } else { 6.0 };
    container(r.spacing(gap).align_y(Center)).padding(pad(0.0, 0.0, 0.0, left)).into()
}

/// A station on the line that runs down beside the queue.
pub fn stop<'a>(l: &Look, n: usize) -> El<'a> {
    let (back, ink, c) = (l.p.paper_lift, l.p.ink, l.accent);
    let line = column![
        container(space()).width(8).height(Fill).style(bg(if n > 1 { c } else { alpha(c, 0.0) })),
        container(space()).width(8).height(Fill).style(bg(c))
    ];
    let ring = container(space()).width(20).height(20);
    let ring = ring.style(move |_| {
        fill_style(back, iced::Border { color: ink, width: 4.0, radius: 10.0.into() })
    });
    let all = stack![iced::widget::center(line.width(8)), iced::widget::center(ring)];
    container(all).width(22).height(Fill).into()
}

/// What separates two songs.
pub fn between<'a>(l: &Look) -> Option<El<'a>> {
    let (c, h) = match face::now() {
        Face::Minimal => (l.line_soft(), 1.0),
        Face::Magazine => (alpha(l.p.ink, 0.3), 1.0),
        Face::Comic => (alpha(l.p.ink, 0.85), 2.0),
        Face::Arcade => (alpha(l.p.ink, 0.25), 2.0),
        Face::Ink => (alpha(l.p.ink, 0.14), 1.0),
        _ => return None,
    };
    let line = container(space()).width(Fill).height(h).style(bg(c));
    Some(container(line).height(Fill).align_y(iced::Bottom).into())
}
