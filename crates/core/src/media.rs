use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::time::Duration;

use souvlaki::{MediaControls, MediaMetadata, MediaPlayback, PlatformConfig};
use tokio::sync::mpsc::UnboundedSender;

use crate::host::EventSink;

pub use souvlaki::{MediaControlEvent, MediaPosition, SeekDirection};

enum MediaUpdate {
    Metadata { title: String, artist: String, album: Option<String>, cover: Option<String> },
    Duration(f64),
    Playback { playing: bool, pos: f64 },
    Shutdown(Sender<()>),
}

pub struct MediaHandle {
    tx: Sender<MediaUpdate>,
}

impl MediaHandle {
    pub fn set_metadata(
        &self,
        title: &str,
        artist: &str,
        album: Option<&str>,
        cover: Option<&str>,
    ) {
        let _ = self.tx.send(MediaUpdate::Metadata {
            title: title.to_owned(),
            artist: artist.to_owned(),
            album: album.map(str::to_owned),
            cover: cover.map(str::to_owned),
        });
    }

    pub fn set_duration(&self, secs: f64) {
        let _ = self.tx.send(MediaUpdate::Duration(secs));
    }

    pub fn set_playback(&self, playing: bool, pos: f64) {
        let _ = self.tx.send(MediaUpdate::Playback { playing, pos });
    }

    pub fn shutdown(&self) {
        let (ack_tx, ack_rx) = channel();
        if self.tx.send(MediaUpdate::Shutdown(ack_tx)).is_ok() {
            let _ = ack_rx.recv_timeout(Duration::from_millis(900));
        }
    }
}

pub fn spawn(
    _sink: Arc<dyn EventSink>,
    commands: UnboundedSender<MediaControlEvent>,
) -> Option<MediaHandle> {
    let (tx, rx) = channel::<MediaUpdate>();
    let spawned =
        std::thread::Builder::new().name("media-controls".into()).spawn(move || run(commands, rx));
    match spawned {
        Ok(_) => Some(MediaHandle { tx }),
        Err(e) => {
            tracing::warn!(error = %e, "media-controls thread spawn failed");
            None
        }
    }
}

#[allow(unused_assignments)]
fn run(commands: UnboundedSender<MediaControlEvent>, rx: std::sync::mpsc::Receiver<MediaUpdate>) {
    // The core owns no window handle; on Windows the host would supply one for SMTC. Linux/MPRIS
    // ignores it.
    let hwnd = None;

    let config = PlatformConfig { dbus_name: "duskytunes", display_name: "Duskytunes", hwnd };
    let mut controls = match MediaControls::new(config) {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!(error = ?e, "OS media controls unavailable — skipping (fail-soft policy)");
            return;
        }
    };
    if let Err(e) = controls.attach(move |event| {
        let _ = commands.send(event);
    }) {
        tracing::warn!(error = ?e, "media controls attach failed");
        return;
    }
    tracing::info!("OS media controls attached");

    let mut title = String::new();
    let mut artist = String::new();
    let mut album: Option<String> = None;
    let mut cover: Option<String> = None;
    let mut duration: Option<f64> = None;

    while let Ok(update) = rx.recv() {
        match update {
            MediaUpdate::Metadata { title: t, artist: a, album: al, cover: c } => {
                title = t;
                artist = a;
                album = al;
                cover = c;
                duration = None;
                apply_metadata(&mut controls, &title, &artist, &album, &cover, duration);
            }
            MediaUpdate::Duration(secs) => {
                duration = Some(secs);
                apply_metadata(&mut controls, &title, &artist, &album, &cover, duration);
            }
            MediaUpdate::Playback { playing, pos } => {
                let progress = Some(MediaPosition(Duration::from_secs_f64(pos.max(0.0))));
                let state = if playing {
                    MediaPlayback::Playing { progress }
                } else {
                    MediaPlayback::Paused { progress }
                };
                let _ = controls.set_playback(state);
            }
            MediaUpdate::Shutdown(ack) => {
                let _ = controls.set_playback(MediaPlayback::Stopped);
                let _ = controls.set_metadata(MediaMetadata {
                    title: None,
                    artist: None,
                    album: None,
                    cover_url: None,
                    duration: None,
                });
                drop(controls);
                let _ = ack.send(());
                return;
            }
        }
    }
}

fn apply_metadata(
    controls: &mut MediaControls,
    title: &str,
    artist: &str,
    album: &Option<String>,
    cover: &Option<String>,
    duration: Option<f64>,
) {
    let _ = controls.set_metadata(MediaMetadata {
        title: Some(title),
        artist: Some(artist),
        album: album.as_deref(),
        cover_url: cover.as_deref(),
        duration: duration.map(Duration::from_secs_f64),
    });
}
