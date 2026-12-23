//! Duskytunes' interface, in Rust. The daemon (`duskytunesd`) does the music; this draws it.

mod app;
mod art;
mod clock;
mod daemon;
mod glibc_compat;
mod hypr;
mod ids;
mod keys;
mod links;
mod live;
mod personal;
mod playback;
mod prefs;
mod recommend;
mod room;
mod soloist;
mod spectrum;
mod stone;
mod theme;
mod ui;
mod widgets;

use app::App;

fn main() -> iced::Result {
    let title = std::env::var("DUSKYTUNES_WINDOW_TITLE").unwrap_or_else(|_| "Duskytunes".into());
    prefer_vulkan();
    let mut app = iced::daemon(App::new, App::update, App::view)
        .title(
            move |a: &App, id| {
                if a.is_mini(id) {
                    format!("{title} mini player")
                } else {
                    title.clone()
                }
            },
        )
        .subscription(App::subscription)
        .scale_factor(App::scale)
        .style(|a: &App, _| iced::theme::Style {
            // The mini player's corners are round; the main window paints itself whole.
            background_color: if a.mini.is_some() {
                iced::Color::TRANSPARENT
            } else {
                a.look.p.paper
            },
            text_color: a.look.p.ink,
        })
        .default_font(theme::UI);
    for f in theme::FONT_BYTES {
        app = app.font(f);
    }
    app.run()
}

/// wgpu opens every graphics driver it knows before choosing one, and the OpenGL stack (Mesa's
/// gallium, LLVM) then stays in memory unused. Where a Vulkan driver is installed, ask for Vulkan.
fn prefer_vulkan() {
    let installed = ["/usr/share/vulkan/icd.d", "/etc/vulkan/icd.d"]
        .iter()
        .any(|d| std::fs::read_dir(d).is_ok_and(|mut e| e.next().is_some()));
    if installed && std::env::var_os("WGPU_BACKEND").is_none() {
        std::env::set_var("WGPU_BACKEND", "vulkan");
    }
    // Mesa's Vulkan vsync may time the first frame after a rest up to two seconds late. The
    // compositor paces our redraws already, so hand it each frame at once; mailbox never tears.
    let vulkan = std::env::var("WGPU_BACKEND").is_ok_and(|b| b == "vulkan");
    if vulkan
        && std::env::var_os("WAYLAND_DISPLAY").is_some()
        && std::env::var_os("ICED_PRESENT_MODE").is_none()
    {
        std::env::set_var("ICED_PRESENT_MODE", "mailbox");
    }
}
