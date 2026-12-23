//! What floats over the window: context menus and dialogs.

use super::kit::*;
use crate::app::{text, App, Dialog, Message};
use crate::theme::{alpha, fs};
use crate::widgets::{icon, label};
use iced::widget::{column, container, mouse_area, opaque, row, space, stack, text as para};
use iced::{Center, Color, Fill};

pub const MENU_W: f32 = 216.0;

/// Menu.qml keeps a menu inside the window: slid left, or flipped above the pointer.
pub fn place(x: f32, y: f32, h: f32, win: iced::Size) -> (f32, f32) {
    let left = x.min(win.width - MENU_W - 8.0).max(8.0);
    let top = if y + h > win.height - 8.0 { (y - h).max(8.0) } else { y };
    (left, top)
}

pub fn view(app: &App) -> El<'_> {
    if let Some(m) = &app.menu {
        return menu(app, m);
    }
    if let Some(s) = &app.sound {
        return super::sound::view(app, s);
    }
    match &app.dialog {
        Some(d) => dialog(app, d),
        None => space().into(),
    }
}

/// A full-window catcher behind the floating thing.
fn catcher<'a>(tint: Color, msg: Message) -> El<'a> {
    opaque(mouse_area(container(space()).width(Fill).height(Fill).style(bg(tint))).on_press(msg.clone()).on_right_press(msg))
}

fn menu<'a>(app: &'a App, m: &'a crate::app::Menu) -> El<'a> {
    let l = &app.look;
    let rows = m.items.iter().enumerate().map(|(i, it)| {
        let (ink, tint) = if it.danger { (l.p.alert, l.p.alert) } else { (l.p.ink, l.p.ink_dim) };
        let content = row![icon(it.icon, fs::MD).color(tint), label(it.label.as_str()).size(fs::MD).color(ink).fill()]
            .spacing(8)
            .align_y(Center);
        row_btn(l, container(content).padding([0, 8]), 32.0, None, None, Message::MenuPick(i))
    });
    let h = m.items.len() as f32 * 32.0 + 8.0;
    let (x, y) = place(m.at.x, m.at.y, h, app.size);
    let panel = container(column(rows)).padding(4).width(MENU_W).style(plate(l.p.paper_lift, l.line_strong(), l.radius()));
    stack![catcher(Color::TRANSPARENT, Message::CloseOverlay), container(opaque(panel)).padding(pad(y, 0.0, 0.0, x))]
        .width(Fill)
        .height(Fill)
        .into()
}

fn dialog<'a>(app: &'a App, d: &'a Dialog) -> El<'a> {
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
        container(field(l, "dialog", "Playlist name", value, fs::MD, Message::DialogText, Message::DialogSubmit))
            .padding([0, 8])
            .height(40)
            .align_y(Center)
            .style(plate(l.p.paper, l.line(), l.radius()))
    };
    let body: El = match d {
        Dialog::NewPlaylist { name, .. } => {
            column![title("New playlist"), name_box(name), actions("Create", !name.trim().is_empty())].spacing(12).into()
        }
        Dialog::DeletePlaylist { .. } => column![
            title("Delete this playlist?"),
            small("This removes it from your account. It can't be undone."),
            actions("Delete", true)
        ]
        .spacing(12)
        .into(),
        Dialog::AddTo { songs } => {
            let head = row![title("Add to playlist"), ib("close").size(fs::MD).on(l, Some(Message::CloseOverlay))].align_y(Center);
            let new = Message::OpenDialog(Dialog::NewPlaylist { name: String::new(), songs: songs.clone() });
            let targets: Vec<_> = app.playlists.iter().filter(|p| can_add_to(text(p, "id"))).collect();
            let mut col = column![head, wide_btn(l, Some("add"), "New playlist", false, new)].spacing(12);
            if targets.is_empty() {
                col = col.push(small("No playlists yet. Create one above and these songs will be added immediately."));
            } else {
                let h = (targets.len() as f32 * 44.0).min(320.0);
                let rows = targets.into_iter().map(|p| {
                    let r = row![
                        artwork(app, text(p, "thumbnail"), 36.0, l.radius(), "playlist"),
                        label(text(p, "title")).size(fs::MD).color(l.p.ink).fill()
                    ]
                    .spacing(8)
                    .align_y(Center);
                    row_btn(l, container(r).padding([0, 8]), 44.0, None, None, Message::AddTo(p.clone()))
                });
                col = col.push(container(super::frame::vscroll(l, "dialog-list", column(rows))).height(h));
            }
            col.into()
        }
    };
    let sheet = container(body).padding(24).width(360).style(plate(l.p.paper, l.line(), l.radius()));
    stack![catcher(alpha(l.scrim(), 0.6), Message::CloseOverlay), container(opaque(sheet)).center(Fill)]
        .width(Fill)
        .height(Fill)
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
