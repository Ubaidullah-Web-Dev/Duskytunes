//! System tray: app icon + menu (Show / Play-Pause / Next / Previous / Quit), a straight port of
//! the Linux backend in `src-tauri/src/tray.rs`. `ksni` speaks StatusNotifierItem directly, so a
//! left-click reaches [`DuskytunesTray::activate`] (libappindicator never delivers one). Menu actions
//! route into the same [`AppState`] methods the OS media keys use, so the tray can never behave
//! differently from MPRIS. Show goes through [`show`], the daemon's single "come back" path.

use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use duskytunes_core::host::EventSink;
use duskytunes_core::state::AppState;
use ksni::menu::{MenuItem, StandardItem};
use ksni::{Handle, Tray, TrayMethods};
use serde_json::Value;
use tokio::sync::mpsc::UnboundedSender;

use crate::sink::SocketSink;
use crate::tray_icon;

/// The `Handle` isn't `Clone` and lives for the process, so it sits in a `OnceLock` the same way
/// the Tauri backend keeps it out of managed state — that also lets [`set_playing`] update the
/// label without borrowing across an await.
static HANDLE: OnceLock<Handle<DuskytunesTray>> = OnceLock::new();

struct DuskytunesTray {
    state: Arc<AppState>,
    quit: UnboundedSender<()>,
    sink: Arc<SocketSink>,
    playing: bool,
    /// The wallpaper's text colour, on Dusky.
    tint: Option<tray_icon::Rgb>,
}

impl DuskytunesTray {
    /// Menu ids are the contract with [`menu`](DuskytunesTray::menu); Show/Quit are handled inline and
    /// the transport actions spawn onto the runtime like the Tauri backend's `handle_menu`.
    fn handle_menu(&self, id: &str) {
        match id {
            "show" => show(&self.sink),
            "quit" => {
                let _ = self.quit.send(());
            }
            other => {
                let state = self.state.clone();
                let id = other.to_string();
                tokio::spawn(async move {
                    match id.as_str() {
                        "play_pause" => state.resume_or_toggle().await,
                        "next" => state.next_in_queue().await,
                        "prev" => state.prev_in_queue().await,
                        _ => {}
                    }
                });
            }
        }
    }
}

impl Tray for DuskytunesTray {
    fn id(&self) -> String {
        "duskytunes".into()
    }

    fn title(&self) -> String {
        "Duskytunes".into()
    }

    /// The packaged `duskytunes` hicolor icon (installed by the PKGBUILD), unless there is a colour
    /// to draw the mark in: a name would be preferred to the picture.
    fn icon_name(&self) -> String {
        if self.tint.is_some() {
            String::new()
        } else {
            "duskytunes".into()
        }
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        self.tint.map(tray_icon::draw).unwrap_or_default()
    }

    /// The entire reason this backend exists: the desktop dispatches a left-click here.
    fn activate(&mut self, _x: i32, _y: i32) {
        show(&self.sink);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let item = |label: &str, id: &'static str| {
            MenuItem::from(StandardItem {
                label: label.into(),
                activate: Box::new(move |t: &mut Self| t.handle_menu(id)),
                ..Default::default()
            })
        };
        vec![
            item("Show Duskytunes", "show"),
            MenuItem::Separator,
            item(if self.playing { "Pause" } else { "Play" }, "play_pause"),
            item("Next", "next"),
            item("Previous", "prev"),
            MenuItem::Separator,
            item("Quit", "quit"),
        ]
    }
}

/// The daemon's "come back" path, shared by the tray (Show / left-click) and the `show` socket
/// method (the launcher, or a second `duskytunesd`). A subscribed client is told to raise its
/// window; with no client listening the native client (`duskytunes-ui`) is spawned detached.
pub fn show(sink: &Arc<SocketSink>) {
    if sink.subscriber_count() > 0 {
        sink.emit("show", Value::Null);
        return;
    }
    // A window that is still opening connects in a moment. Launching twice must not open two.
    static OPENING: Mutex<Option<Instant>> = Mutex::new(None);
    let mut opening = OPENING.lock().unwrap_or_else(|e| e.into_inner());
    if opening.is_some_and(|since| since.elapsed() < Duration::from_secs(10)) {
        return;
    }
    match std::process::Command::new("duskytunes-ui").spawn() {
        Ok(mut child) => {
            *opening = Some(Instant::now());
            // Wait for it, so a closed window does not stay behind as a zombie process.
            std::thread::spawn(move || {
                let _ = child.wait();
                *OPENING.lock().unwrap_or_else(|e| e.into_inner()) = None;
            });
        }
        Err(e) => tracing::warn!(error = %e, "`show` could not launch duskytunes-ui"),
    }
}

/// Register the tray. A desktop without one, or whose bar starts later, is no error: the icon
/// appears once there is a tray. Anything else costs the tray, not the daemon, so it is only logged.
pub fn spawn(state: Arc<AppState>, quit: UnboundedSender<()>, sink: Arc<SocketSink>) {
    let tint = tray_icon::colour();
    let tray = DuskytunesTray { state, quit, sink, playing: false, tint };
    tokio::spawn(async move {
        match tray.assume_sni_available(true).spawn().await {
            Ok(handle) => {
                let _ = HANDLE.set(handle);
                tokio::spawn(follow_palette());
            }
            Err(e) => tracing::error!("tray: StatusNotifierItem registration failed: {e}"),
        }
    });
}

/// Redraws the tray icon when the wallpaper colours change.
async fn follow_palette() {
    let mut seen = tray_icon::written();
    loop {
        tokio::time::sleep(Duration::from_secs(3)).await;
        let now = tray_icon::written();
        if now == seen {
            continue;
        }
        let tint = tray_icon::colour();
        // A half-written file looks empty, so check again before giving up on the colour.
        if tint.is_none() && now.iter().any(Option::is_some) {
            continue;
        }
        seen = now;
        if let Some(handle) = HANDLE.get() {
            handle.update(|t| t.tint = tint).await;
        }
    }
}

/// Flip the Play/Pause label to match playback, driven from the event pump's `Playing` arm.
pub fn set_playing(playing: bool) {
    let Some(handle) = HANDLE.get() else { return };
    tokio::spawn(async move {
        handle.update(|t| t.playing = playing).await;
    });
}
