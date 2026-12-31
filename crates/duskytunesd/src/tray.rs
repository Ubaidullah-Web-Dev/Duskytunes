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

static HANDLE: OnceLock<Handle<DuskytunesTray>> = OnceLock::new();

struct DuskytunesTray {
    state: Arc<AppState>,
    quit: UnboundedSender<()>,
    sink: Arc<SocketSink>,
    playing: bool,
    tint: Option<tray_icon::Rgb>,
}

impl DuskytunesTray {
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

pub fn show(sink: &Arc<SocketSink>) {
    if sink.subscriber_count() > 0 {
        sink.emit("show", Value::Null);
        return;
    }
    // A window that is still opening connects in a moment. Launching twice must not open two.
    static OPENING: Mutex<Option<Instant>> = Mutex::new(None);
    let mut opening = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if opening.is_some_and(|since| since.elapsed() < Duration::from_secs(10)) {
        return;
    }
    match std::process::Command::new("duskytunes-ui").spawn() {
        Ok(mut child) => {
            *opening = Some(Instant::now());
            std::thread::spawn(move || {
                let _ = child.wait();
                *OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
            });
        }
        Err(e) => tracing::warn!(error = %e, "`show` could not launch duskytunes-ui"),
    }
}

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

async fn follow_palette() {
    let mut seen = tray_icon::written();
    loop {
        tokio::time::sleep(Duration::from_secs(3)).await;
        let now = tray_icon::written();
        if now == seen {
            continue;
        }
        let tint = tray_icon::colour();
        if tint.is_none() && now.iter().any(Option::is_some) {
            continue;
        }
        seen = now;
        if let Some(handle) = HANDLE.get() {
            handle.update(|t| t.tint = tint).await;
        }
    }
}

pub fn set_playing(playing: bool) {
    let Some(handle) = HANDLE.get() else { return };
    tokio::spawn(async move {
        handle.update(|t| t.playing = playing).await;
    });
}
