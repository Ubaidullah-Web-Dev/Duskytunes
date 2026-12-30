//! Context menus and dialogs.

use super::float;
use super::kit::*;
use crate::app::{text, App, Dialog, Message, Spot};
use crate::theme::{alpha, fs};
use crate::widgets::{label, shade};
use iced::widget::{column, container, mouse_area, opaque, row, space, stack, text as para};
use iced::{Center, Color, Fill};

/// Where a menu goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hung {
    pub x: f32,
    /// Its top edge, or its bottom edge if it opens upwards.
    pub y: f32,
    pub up: bool,
    /// The point it grows out of, from 0 to 1 over its width and height.
    pub from: (f32, f32),
}

/// Hangs a menu of this size from what opened it: below a button, above it where there is no room,
/// beside it in a rail of this width at the left. Without a button it opens at the pointer.
pub fn hang(s: Spot, (w, h): (f32, f32), win: iced::Size, rail: f32) -> Hung {
    const GAP: f32 = 6.0;
    const EDGE: f32 = 8.0;
    let b = s.button.unwrap_or(iced::Size::ZERO);
    let gap = if s.button.is_some() { GAP } else { 0.0 };
    let (mid_x, mid_y) = (s.at.x + b.width / 2.0, s.at.y + b.height / 2.0);
    let beside = s.button.is_some() && s.at.x + b.width <= rail;
    let (x, y, up) = if beside {
        let up = mid_y > win.height / 2.0;
        (s.at.x + b.width + gap, if up { s.at.y + b.height } else { s.at.y }, up)
    } else {
        let (above, below) = (s.at.y - gap, s.at.y + b.height + gap);
        let up = below + h > win.height - EDGE && above > win.height - below;
        // On the right half of the window it lines up with the button's right side.
        let right = s.button.is_some() && mid_x > win.width / 2.0;
        let x = if right { s.at.x + b.width - w } else { s.at.x };
        (x, if up { above } else { below }, up)
    };
    let x = x.min(win.width - w - EDGE).max(EDGE);
    let y = if up {
        y.max(h + EDGE).min(win.height - EDGE)
    } else {
        y.min(win.height - EDGE - h).max(EDGE)
    };
    let top = if up { y - h } else { y };
    let along = |at: f32, from: f32, all: f32| ((at - from) / all.max(1.0)).clamp(0.0, 1.0);
    let from_y = if beside { along(mid_y, top, h) } else { f32::from(up) };
    Hung { x, y, up, from: (if beside { 0.0 } else { along(mid_x, x, w) }, from_y) }
}

impl Hung {
    pub fn lay<'a>(self, win: iced::Size, panel: impl Into<El<'a>>) -> El<'a> {
        let c = container(panel).width(Fill).height(Fill);
        if self.up {
            c.align_y(iced::Bottom).padding(pad(0.0, 0.0, win.height - self.y, self.x)).into()
        } else {
            c.padding(pad(self.y, 0.0, 0.0, self.x)).into()
        }
    }
}

#[derive(Debug, Clone)]
pub enum Gone {
    Menu(crate::app::Menu),
    Account(Spot),
    Dialog(Dialog),
}

pub fn view(app: &App) -> El<'_> {
    if let Some(m) = &app.menu {
        return menu(app, m, (app.size, super::faces::rail(app.size.width)), false);
    }
    if let Some(from) = app.account {
        return super::quick::account_menu(app, from, false);
    }
    if app.quick.place == Some(super::quick::Place::Palette) {
        return super::quick::palette(app);
    }
    if let Some(s) = &app.sound {
        return super::sound::view(app, s);
    }
    if app.together.open {
        let sheet = sheet(&app.look, super::together::view(app), app.look.radius(), false);
        return stack![
            catcher(
                alpha(app.look.scrim(), 0.6),
                Message::Together(super::together::T::Close),
                false
            ),
            sheet
        ]
        .width(Fill)
        .height(Fill)
        .into();
    }
    match &app.dialog {
        Some(d) => dialog(app, d, false),
        None => match &app.gone {
            Some(Gone::Menu(m)) => {
                menu(app, m, (app.size, super::faces::rail(app.size.width)), true)
            }
            Some(Gone::Account(from)) => super::quick::account_menu(app, *from, true),
            Some(Gone::Dialog(d)) => dialog(app, d, true),
            None => space().into(),
        },
    }
}

/// Catches clicks outside the menu. While it closes the page can be used again.
fn catcher<'a>(tint: Color, msg: Message, closing: bool) -> El<'a> {
    let tint = shade(tint, closing);
    if closing {
        return tint.into();
    }
    opaque(mouse_area(tint).on_press(msg.clone()).on_right_press(msg))
}

pub fn sheet<'a>(l: &Look, content: impl Into<El<'a>>, radius: f32, closing: bool) -> El<'a> {
    let content = if closing { content.into() } else { opaque(content) };
    let content =
        float::opening(l, true, content).from(0.5, 0.5).veil(l.p.paper, radius).closing(closing);
    container(content).center(Fill).into()
}

pub fn modal<'a>(app: &'a App, scrim: f32, close: Message, front: impl Into<El<'a>>) -> El<'a> {
    let l = &app.look;
    let behind: El = match &app.backdrop {
        Some(h) => iced::widget::image(h.clone())
            .width(Fill)
            .height(Fill)
            .content_fit(iced::ContentFit::Fill)
            .into(),
        None => space().into(),
    };
    // Without the blurred picture the page would show through, so cover it more.
    let tint = alpha(l.scrim(), if app.backdrop.is_some() { scrim } else { 0.72 });
    stack![behind, catcher(tint, close, false), front.into()].width(Fill).height(Fill).into()
}

/// A small, soft picture of the window. Stretched out, it looks like a blur.
pub fn soften(shot: iced::window::Screenshot) -> Option<iced::widget::image::Handle> {
    let (w, h) = (shot.size.width, shot.size.height);
    let full = image::RgbaImage::from_raw(w, h, shot.rgba.to_vec())?;
    let small = image::imageops::thumbnail(&full, (w / 4).max(1), (h / 4).max(1));
    let soft = image::imageops::fast_blur(&small, 3.2 * shot.scale_factor.max(1.0));
    Some(iced::widget::image::Handle::from_rgba(soft.width(), soft.height(), soft.into_raw()))
}

fn menu<'a>(
    app: &'a App,
    m: &'a crate::app::Menu,
    (win, rail): (iced::Size, f32),
    closing: bool,
) -> El<'a> {
    let l = &app.look;
    let rows = float::menu_rows(l, &m.items);
    let all = m.items.len() as f32 * float::row_h() + float::menu_pad();
    let h = all.min(win.height - 24.0);
    let rows: El = if all > h {
        super::frame::vscroll(l, "menu", rows).into()
    } else {
        // The lines of some frames are thicker than others, but there is as much room above as below.
        container(rows).height(Fill).align_y(Center).into()
    };
    // A list of choices is as wide as its button.
    let w = match m.from.button {
        Some(b) if b.width > 110.0 => b.width.max(float::menu_w() * 0.8),
        _ => float::menu_w(),
    };
    let hung = hang(m.from, (w, h), win, rail);
    let panel = float::frame(l, false, rows).width(w).height(h);
    let panel: El = if closing { panel.into() } else { opaque(panel) };
    let panel = float::opening(l, false, panel).from(hung.from.0, hung.from.1).closing(closing);
    stack![catcher(Color::TRANSPARENT, Message::CloseOverlay, closing), hung.lay(win, panel)]
        .width(Fill)
        .height(Fill)
        .into()
}

fn dialog<'a>(app: &'a App, d: &'a Dialog, closing: bool) -> El<'a> {
    let l = &app.look;
    let title = |s: &'a str| float::title(l, s);
    let small = |s: &'a str| para(s).size(fs::SM).color(l.ink_muted()).width(Fill);
    let actions = |go: &'static str, on: bool| {
        row![
            space::horizontal(),
            btn(l, None, "Cancel", false, Message::CloseOverlay),
            btn(l, None, go, true, if on { Message::DialogSubmit } else { Message::Noop }),
        ]
        .spacing(8)
    };
    let name_box = |value: &'a str| {
        typed(
            l,
            container(field(
                l,
                "dialog",
                "Playlist name",
                value,
                fs::MD,
                Message::DialogText,
                Message::DialogSubmit,
            ))
            .padding([0, 8])
            .height(40)
            .align_y(Center)
            .style(plate(l.p.paper, l.line(), l.radius())),
        )
    };
    let body: El = match d {
        Dialog::Keys => super::keycaps::view(app),
        Dialog::News => super::welcome::news_view(app),
        Dialog::Channels => super::settings::page::channels(app),
        Dialog::Card => super::card::view(app),
        Dialog::Shortcuts => super::shortcuts::dialog(app),
        Dialog::EditPlaylist { name, public, device, .. } => {
            let mut col = column![title("Edit playlist"), name_box(name)].spacing(12);
            if !device {
                let (t, accent) = (l.t.clone(), l.accent);
                let desc = iced::widget::text_editor(&app.desc)
                    .placeholder("Description")
                    .on_action(Message::EditDesc)
                    .height(96)
                    .padding([8, 8]);
                let desc = desc.size(fs::MD).font(crate::theme::ui()).style(move |_, _| {
                    iced::widget::text_editor::Style {
                        background: t.p.paper_lift.into(),
                        border: border(t.line(), 1.0, t.radius()),
                        placeholder: t.ink_faint(),
                        value: t.p.ink,
                        selection: alpha(accent, 0.35),
                    }
                });
                let who = label(if *public { "Public" } else { "Private" })
                    .size(fs::MD)
                    .color(l.p.ink_dim);
                col = col.push(desc).push(
                    row![toggle(l, *public, Message::EditPublic(!public)), who]
                        .spacing(12)
                        .align_y(Center),
                );
            }
            col.push(actions("Save", !name.trim().is_empty())).into()
        }
        Dialog::NewPlaylist { name, .. } => column![
            title("New playlist"),
            name_box(name),
            actions("Create", !name.trim().is_empty())
        ]
        .spacing(12)
        .into(),
        Dialog::DeletePlaylist { .. } => column![
            title("Delete this playlist?"),
            small("This removes it from your account. It can't be undone."),
            actions("Delete", true)
        ]
        .spacing(12)
        .into(),
        Dialog::Tidy => column![
            title("Clean up extra files?"),
            small(
                "The cover and lyrics files beside your songs go to the trash. A file that isn't \
                 the same as what is inside the song stays where it is."
            ),
            actions("Clean up", true)
        ]
        .spacing(12)
        .into(),
        Dialog::Forget => column![
            title("Forget what you played?"),
            small(
                "Recap, On Repeat and Recently Played start from nothing. Your playlists, likes \
                 and downloads stay. This can't be undone."
            ),
            actions("Forget", true)
        ]
        .spacing(12)
        .into(),
        Dialog::AddTo { songs } => {
            let head = float::head(l, "Add to playlist", Message::CloseOverlay);
            let new = Message::OpenDialog(Dialog::NewPlaylist {
                name: String::new(),
                songs: songs.clone(),
            });
            let targets: Vec<_> =
                app.playlists.iter().filter(|p| can_add_to(text(p, "id"))).collect();
            let mut col =
                column![head, wide_btn(l, Some("add"), "New playlist", false, new)].spacing(12);
            if targets.is_empty() {
                col = col.push(small(
                    "No playlists yet. Create one above and these songs will be added immediately.",
                ));
            } else {
                let h = (targets.len() as f32 * 44.0).min(320.0);
                let rows = targets.into_iter().map(|p| {
                    let r = row![
                        artwork(app, text(p, "thumbnail"), 36.0, l.radius(), "playlist"),
                        label(text(p, "title")).size(fs::MD).color(l.p.ink).fill()
                    ]
                    .spacing(8)
                    .align_y(Center);
                    row_btn(
                        l,
                        container(r).padding([0, 8]),
                        44.0,
                        None,
                        None,
                        Message::AddTo(p.clone()),
                    )
                });
                col = col.push(
                    container(super::frame::vscroll(l, "dialog-list", column(rows))).height(h),
                );
            }
            col.into()
        }
    };
    let wide = match d {
        Dialog::Keys => super::keycaps::width(app),
        Dialog::Shortcuts => 480.0,
        Dialog::News => super::welcome::NEWS_W.min(app.size.width - 48.0),
        Dialog::Card => super::card::SHEET_W.min(app.size.width - 48.0),
        Dialog::EditPlaylist { .. } => 400.0,
        Dialog::Channels => 460f32.min(app.size.width - 48.0),
        _ => 360.0,
    };
    // The bar of a window reaches almost to its edge.
    let around = if crate::face::now() == crate::face::Face::Desktop { 8.0 } else { 24.0 };
    let body = float::frame(l, true, container(body).padding(around)).width(wide);
    stack![
        catcher(alpha(l.scrim(), 0.6), Message::CloseOverlay, closing),
        sheet(l, body, float::corner(l, true), closing)
    ]
    .width(Fill)
    .height(Fill)
    .into()
}

pub fn menu_only(app: &App, win: iced::Size) -> El<'_> {
    match (&app.menu, &app.gone) {
        (Some(m), _) => menu(app, m, (win, 0.0), false),
        (_, Some(Gone::Menu(m))) => menu(app, m, (win, 0.0), true),
        _ => space().into(),
    }
}

pub fn can_add_to(id: &str) -> bool {
    !crate::ids::is_smart_playlist(id) && id != "VLLM"
}

#[cfg(test)]
mod tests {
    use super::*;
    fn spot(x: f32, y: f32, button: Option<(f32, f32)>) -> Spot {
        Spot { at: iced::Point::new(x, y), button: button.map(|(w, h)| iced::Size::new(w, h)) }
    }
    const WIN: iced::Size = iced::Size::new(1000.0, 700.0);

    #[test]
    fn menus_stay_inside_the_window() {
        let at = |x, y, h| {
            let m = hang(spot(x, y, None), (224.0, h), WIN, 0.0);
            (m.x, if m.up { m.y - h } else { m.y })
        };
        assert_eq!(at(100.0, 100.0, 200.0), (100.0, 100.0));
        assert_eq!(at(990.0, 100.0, 200.0).0, 1000.0 - 224.0 - 8.0);
        assert_eq!(at(100.0, 650.0, 200.0).1, 450.0, "flips above the pointer");
        assert_eq!(at(100.0, 690.0, 684.0).1, 8.0);
    }
    #[test]
    fn a_menu_touches_the_button_that_opened_it() {
        let size = (248.0, 300.0);
        for rail in [0.0, 112.0] {
            for x in (0..24).map(|i| i as f32 * 42.0) {
                for y in (0..17).map(|i| i as f32 * 41.0) {
                    let m = hang(spot(x, y, Some((40.0, 40.0))), size, WIN, rail);
                    let top = if m.up { m.y - size.1 } else { m.y };
                    assert!(m.x >= 8.0 && m.x + size.0 <= 992.0, "{x} {y}: {m:?}");
                    assert!(top >= 8.0 && top + size.1 <= 692.0, "{x} {y}: {m:?}");
                    if x + 40.0 <= rail {
                        assert_eq!(m.x, x + 46.0, "beside the rail");
                        assert!(top <= y + 40.0 && top + size.1 >= y, "{x} {y}: {m:?}");
                    } else if m.up {
                        assert_eq!(m.y, y - 6.0);
                    } else {
                        assert_eq!(m.y, y + 46.0);
                    }
                }
            }
        }
    }
}
