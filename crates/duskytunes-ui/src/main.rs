//! The Duskytunes window. The daemon (`duskytunesd`) plays the music, this draws it.

mod app;
mod art;
mod clock;
mod daemon;
mod face;
mod glibc_compat;
mod hypr;
mod ids;
mod keys;
mod links;
mod live;
mod news;
mod personal;
mod playback;
mod prefs;
mod recommend;
mod room;
mod soloist;
mod spectrum;
mod stone;
mod strand;
mod theme;
mod ui;
mod widgets;

use app::App;

fn main() -> iced::Result {
    let started = std::time::Instant::now();
    let title = std::env::var("DUSKYTUNES_WINDOW_TITLE").unwrap_or_else(|_| "Duskytunes".into());
    note_crashes();
    prefer_vulkan();
    frugal();
    art::hold_pictures_once();
    let mut app = iced::daemon(App::new, App::update, App::view)
        .executor::<Few>()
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
    // Only the font of the interface in use is loaded.
    let face = prefs::Prefs::load().face();
    face::put_on(face);
    for f in face.fonts() {
        app = app.font(*f);
    }
    let end = app.run();
    if let Err(e) = &end {
        note(&format!("the window system ended it: {e}"));
    } else if !app::left() {
        // iced does not tell a lost display from a normal quit, so leave a trace here.
        note("the connection to the display was lost");
        reopen(started.elapsed());
    }
    end
}

pub const REOPENED: &str = "DUSKYTUNES_REOPENED";

/// Starts the window again after the display was lost. Not if it had only just started: then the
/// session is probably over.
fn reopen(ran: std::time::Duration) {
    use std::os::unix::process::CommandExt;
    if ran < std::time::Duration::from_secs(15) {
        return;
    }
    if let Ok(me) = std::env::current_exe() {
        let e = std::process::Command::new(me)
            .args(std::env::args_os().skip(1))
            .env(REOPENED, "1")
            .exec();
        note(&format!("could not open again: {e}"));
    }
}

/// By default glibc keeps freed memory for every thread, which adds up with many pictures. Use two
/// arenas and give large blocks straight back.
fn frugal() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        libc::mallopt(libc::M_ARENA_MAX, 2);
        libc::mallopt(libc::M_MMAP_THRESHOLD, 96 * 1024);
        libc::mallopt(libc::M_TRIM_THRESHOLD, 128 * 1024);
    }
}

/// Gives back the memory that opening windows and pages left behind: soon after there is much of
/// it, and otherwise now and then.
pub async fn tidy() {
    use duskytunes_protocol::shed;
    /// Every so many seconds it looks how much there is.
    const LOOK: u64 = 3;
    const MUCH: usize = 6 * 1024 * 1024;
    let wait = |s| tokio::time::sleep(std::time::Duration::from_secs(s));
    wait(2).await;
    // What it needs while nothing changes. Taken one look after tidying up, because the code that
    // is in use comes back at once.
    let mut usual: Option<usize> = None;
    for turn in 0u64.. {
        let now = memory();
        let grown = usual.is_some_and(|u| now > u + MUCH);
        if grown || turn % 10 == 0 || turn == 2 {
            shed::heap();
            shed::code();
        }
        usual = if grown || turn < 3 { None } else { Some(usual.map_or(now, |u| u.min(now))) };
        if turn % 200 == 0 {
            shed::libraries();
        }
        wait(LOOK).await;
    }
}

/// What this program has in memory, in bytes.
fn memory() -> usize {
    let text = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
    text.split(' ').nth(1).and_then(|n| n.parse::<usize>().ok()).unwrap_or(0) * 4096
}

/// Two workers are enough for a socket and some pictures. The default is one per core.
struct Few(tokio::runtime::Runtime);
impl iced::Executor for Few {
    fn new() -> Result<Self, std::io::Error> {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .max_blocking_threads(4)
            .thread_keep_alive(std::time::Duration::from_secs(3))
            .thread_stack_size(1024 * 1024)
            .enable_all()
            .build()
            .map(Self)
    }
    fn spawn(&self, future: impl std::future::Future<Output = ()> + Send + 'static) {
        let _ = self.0.spawn(future);
    }
    fn block_on<T>(&self, future: impl std::future::Future<Output = T>) -> T {
        self.0.block_on(future)
    }
    fn enter<R>(&self, f: impl FnOnce() -> R) -> R {
        let _in = self.0.enter();
        f()
    }
}

/// Crash reports go to `~/.local/state/duskytunes/ui-crash.log`.
fn note(what: &str) {
    use std::io::Write;
    let dir = theme::state_home().join("duskytunes");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("ui-crash.log");
    let fresh = std::fs::metadata(&path).is_ok_and(|m| m.len() > 64 * 1024);
    let file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(!fresh)
        .truncate(fresh)
        .open(path);
    if let Ok(mut f) = file {
        let now = clock::now_ms();
        let _ = writeln!(f, "[{now}] {} {what}", env!("CARGO_PKG_VERSION"));
    }
}

/// Started from a menu there is no terminal to show a panic, so save it to a file.
fn note_crashes() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        note(&format!("{info}\n{}", std::backtrace::Backtrace::force_capture()));
        usual(info);
    }));
}

/// wgpu loads every graphics driver before it picks one, and OpenGL then stays in memory unused.
/// Ask for Vulkan directly when it is installed.
fn prefer_vulkan() {
    let installed = ["/usr/share/vulkan/icd.d", "/etc/vulkan/icd.d"]
        .iter()
        .any(|d| std::fs::read_dir(d).is_ok_and(|mut e| e.next().is_some()));
    if installed && std::env::var_os("WGPU_BACKEND").is_none() {
        std::env::set_var("WGPU_BACKEND", "vulkan");
    }
    // Mesa can delay the first frame after a pause by up to two seconds. These two show each frame
    // at once. Immediate needs one picture of the window less in memory. Only where it cannot tear
    // unless the user asks for that.
    let vulkan = std::env::var("WGPU_BACKEND").is_ok_and(|b| b == "vulkan");
    if vulkan
        && std::env::var_os("WAYLAND_DISPLAY").is_some()
        && std::env::var_os("ICED_PRESENT_MODE").is_none()
    {
        let hyprland = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some();
        let mode = if hyprland { "immediate" } else { "mailbox" };
        std::env::set_var("ICED_PRESENT_MODE", mode);
    }
}
