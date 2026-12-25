//! What floats over the window: context menus and dialogs.

use super::kit::*;
use crate::app::{text, App, Dialog, Message};
use crate::theme::{alpha, fs};
use crate::widgets::{icon, label, pop, shade};
use iced::widget::{column, container, mouse_area, opaque, row, space, stack, text as para};
use iced::{Center, Color, Fill};

pub const MENU_W: f32 = 216.0;

/// Menu.qml keeps a menu inside the window: slid left, or flipped above the pointer.
pub fn place(x: f32, y: f32, h: f32, win: iced::Size) -> (f32, f32) {
    let left = x.min(win.width - MENU_W - 8.0).max(8.0);
    let top = if y + h > win.height - 8.0 { (y - h).max(8.0) } else { y };
    (left, top)
}

/// What closed a moment ago, on its way out.
#[derive(Debug, Clone)]
pub enum Gone {
    Menu(crate::app::Menu),
    Account(f32),
    Dialog(Dialog),
}

pub fn view(app: &App) -> El<'_> {
    if let Some(m) = &app.menu {
        return menu(app, m, app.size, false);
    }
    if let Some(right) = app.account {
        return super::quick::account_menu(app, right, false);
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
            Some(Gone::Menu(m)) => menu(app, m, app.size, true),
            Some(Gone::Account(right)) => super::quick::account_menu(app, *right, true),
            Some(Gone::Dialog(d)) => dialog(app, d, true),
            None => space().into(),
        },
    }
}

/// A full-window catcher behind the floating thing. While that closes the page is free again.
fn catcher<'a>(tint: Color, msg: Message, closing: bool) -> El<'a> {
    let tint = shade(tint, closing);
    if closing {
        return tint.into();
    }
    opaque(mouse_area(tint).on_press(msg.clone()).on_right_press(msg))
}

/// A sheet in the middle of the window, opening or closing.
pub fn sheet<'a>(l: &Look, content: impl Into<El<'a>>, radius: f32, closing: bool) -> El<'a> {
    let content = if closing { content.into() } else { opaque(content) };
    let content = pop(content).from(0.5, 0.62).veil(l.p.paper, radius).closing(closing);
    container(content).center(Fill).into()
}

/// A full-window dialog: the window's blurred picture, a scrim that closes it, and `front`.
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
    // Without the picture the page would show through sharply: cover it more.
    let tint = alpha(l.scrim(), if app.backdrop.is_some() { scrim } else { 0.72 });
    stack![behind, catcher(tint, close, false), front.into()].width(Fill).height(Fill).into()
}

/// The window's picture, small and soft: drawn stretched, it is the blur behind a dialog.
pub fn soften(shot: iced::window::Screenshot) -> Option<iced::widget::image::Handle> {
    let (w, h) = (shot.size.width, shot.size.height);
    let full = image::RgbaImage::from_raw(w, h, shot.rgba.to_vec())?;
    let small = image::imageops::thumbnail(&full, (w / 4).max(1), (h / 4).max(1));
    let soft = image::imageops::fast_blur(&small, 3.2 * shot.scale_factor.max(1.0));
    Some(iced::widget::image::Handle::from_rgba(soft.width(), soft.height(), soft.into_raw()))
}

fn menu<'a>(app: &'a App, m: &'a crate::app::Menu, win: iced::Size, closing: bool) -> El<'a> {
    let l = &app.look;
    let rows = m.items.iter().enumerate().map(|(i, it)| {
        let (ink, tint) = if it.danger { (l.p.alert, l.p.alert) } else { (l.p.ink, l.p.ink_dim) };
        let content = row![
            icon(it.icon, fs::MD).color(tint),
            label(it.label.as_str()).size(fs::MD).color(ink).fill()
        ]
        .spacing(8)
        .align_y(Center);
        row_btn(l, container(content).padding([0, 8]), 32.0, None, None, Message::MenuPick(i))
    });
    let h = m.items.len() as f32 * 32.0 + 8.0;
    let (x, y) = place(m.at.x, m.at.y, h, win);
    let panel = container(column(rows)).padding(4).width(MENU_W).style(plate(
        l.p.paper_lift,
        l.line_strong(),
        l.radius(),
    ));
    let panel: El = if closing { panel.into() } else { opaque(panel) };
    // Out of the pointer, whichever way it had to be put.
    let from = (((m.at.x - x) / MENU_W).clamp(0.0, 1.0), if y < m.at.y { 1.0 } else { 0.0 });
    let panel = pop(panel)
        .from(from.0, from.1)
        .small(0.82)
        .veil(l.p.paper_lift, l.radius())
        .closing(closing);
    stack![
        catcher(Color::TRANSPARENT, Message::CloseOverlay, closing),
        container(panel).padding(pad(y, 0.0, 0.0, x))
    ]
    .width(Fill)
    .height(Fill)
    .into()
}

fn dialog<'a>(app: &'a App, d: &'a Dialog, closing: bool) -> El<'a> {
    let l = &app.look;
    let title = |s: &'a str| label(s).size(fs::LG).color(l.p.ink).fill();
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
        Dialog::Keys => keys(app),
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
        Dialog::AddTo { songs } => {
            let head = row![
                title("Add to playlist"),
                ib("close").size(fs::MD).on(l, Some(Message::CloseOverlay))
            ]
            .align_y(Center);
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
        Dialog::Keys => 720.0f32.min(app.size.width - 48.0),
        Dialog::Shortcuts => 480.0,
        Dialog::Card => super::card::SHEET_W.min(app.size.width - 48.0),
        Dialog::EditPlaylist { .. } => 400.0,
        _ => 360.0,
    };
    let body =
        container(body).padding(24).width(wide).style(plate(l.p.paper, l.line(), l.radius()));
    stack![
        catcher(alpha(l.scrim(), 0.6), Message::CloseOverlay, closing),
        sheet(l, body, l.radius(), closing)
    ]
    .width(Fill)
    .height(Fill)
    .into()
}

/// The playing track's menu inside the mini player.
pub fn menu_only(app: &App, win: iced::Size) -> El<'_> {
    match (&app.menu, &app.gone) {
        (Some(m), _) => menu(app, m, win, false),
        (_, Some(Gone::Menu(m))) => menu(app, m, win, true),
        _ => space().into(),
    }
}

fn keys(app: &App) -> El<'_> {
    let l = &app.look;
    let group =
        |(name, rows): &(&'static str, &'static [(&'static str, &'static str)])| -> El<'static> {
            let mut c = column![eyebrow(name, l.ink_faint())].spacing(9).width(Fill);
            for (k, what) in rows.iter().filter(|r| crate::keys::listed(r.1)) {
                let caps =
                    container(label(*k).font(crate::theme::mono()).size(fs::XS).color(l.p.ink))
                        .padding([3, 7])
                        .style(plate(l.p.paper_lift, l.line(), -4.0));
                c = c.push(
                    row![
                        container(caps).width(112),
                        para(*what).size(fs::SM).color(l.ink_muted()).width(Fill)
                    ]
                    .spacing(8)
                    .align_y(Center),
                );
            }
            c.into()
        };
    let s = crate::keys::SHEET;
    let head = row![
        label("Keyboard").size(fs::LG).color(l.p.ink).fill(),
        ib("close").size(fs::MD).on(l, Some(Message::CloseOverlay))
    ]
    .align_y(Center);
    column![
        head,
        row![group(&s[0]), column![group(&s[1]), group(&s[2])].spacing(20).width(Fill)].spacing(28)
    ]
    .spacing(16)
    .into()
}

/// Smart playlists and Liked Music fill themselves.
pub fn can_add_to(id: &str) -> bool {
    !crate::ids::is_smart_playlist(id) && id != "VLLM"
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn menus_stay_inside_the_window() {
        let win = iced::Size::new(1000.0, 700.0);
        assert_eq!(place(100.0, 100.0, 200.0, win), (100.0, 100.0));
        assert_eq!(place(990.0, 100.0, 200.0, win).0, 1000.0 - MENU_W - 8.0);
        assert_eq!(place(100.0, 650.0, 200.0, win).1, 450.0, "flips above the pointer");
        assert_eq!(place(100.0, 690.0, 900.0, win).1, 8.0);
    }
}
