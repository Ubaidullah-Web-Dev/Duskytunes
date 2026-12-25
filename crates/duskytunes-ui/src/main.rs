//! Duskytunes' interface, in Rust. The daemon (`duskytunesd`) does the music; this draws it.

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
    // The other interfaces bring their own type; only the one in use is read.
    let face = prefs::Prefs::load().face();
    face::put_on(face);
    for f in face.fonts() {
        app = app.font(*f);
    }
    let end = app.run();
    if let Err(e) = &end {
        note(&format!("the window system ended it: {e}"));
    } else if !app::left() {
        // iced does not tell a lost display from a wish to quit, so this is the only trace.
        note("the connection to the display was lost");
        reopen(started.elapsed());
    }
    end
}

/// Set in the window that took over from one that lost the display.
pub const REOPENED: &str = "DUSKYTUNES_REOPENED";

/// Take the place of this process. Not when it had hardly started: then the display itself is gone,
/// as at the end of a session.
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

/// glibc keeps an arena for every thread and what was freed in all of them, which for pictures that
/// come and go adds up to more than is in use. Two arenas, and large pieces go straight back.
fn frugal() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        libc::mallopt(libc::M_ARENA_MAX, 2);
        libc::mallopt(libc::M_MMAP_THRESHOLD, 96 * 1024);
        libc::mallopt(libc::M_TRIM_THRESHOLD, 128 * 1024);
    }
}

/// Now and then, hand back what opening the window and its pages has left behind.
pub async fn tidy() {
    use duskytunes_protocol::shed;
    let wait = |s| tokio::time::sleep(std::time::Duration::from_secs(s));
    // Once the first page stands, and again when its pictures are in.
    wait(2).await;
    for turn in 0u32.. {
        shed::heap();
        shed::code();
        if turn % 20 == 0 {
            shed::libraries();
        }
        wait(if turn == 0 { 5 } else { 30 }).await;
    }
}

/// Two workers are plenty for a socket and some pictures; the default is one per core.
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

/// Where a crash leaves its reason: `~/.local/state/duskytunes/ui-crash.log`.
fn note(what: &str) {
    use std::io::Write;
    let dir = theme::state_home().join("duskytunes");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("ui-crash.log");
    // Only the latest few matter.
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

/// Started from a menu there is no terminal to read a panic in, so it is kept in a file as well.
fn note_crashes() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        note(&format!("{info}\n{}", std::backtrace::Backtrace::force_capture()));
        usual(info);
    }));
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
