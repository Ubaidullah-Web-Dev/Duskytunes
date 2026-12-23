//! Live feeds that are not the daemon: palette files changing, the spectrum, the dev socket.

use futures::channel::mpsc::Sender;
use futures::SinkExt;
use iced::Subscription;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};

pub const BANDS: usize = 40;

/// Yields whenever a file the theme depends on appears, changes or goes away. Four `stat`s a
/// second; the app itself only wakes on a change.
pub fn theme_changes() -> Subscription<()> {
    Subscription::run(|| {
        iced::stream::channel(4, async |mut out: Sender<()>| {
            let stamp = || -> Vec<Option<std::time::SystemTime>> {
                crate::theme::watched_files()
                    .iter()
                    .map(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
                    .collect()
            };
            let mut last = stamp();
            loop {
                tokio::time::sleep(Duration::from_secs(1)).await;
                let now = stamp();
                if now != last {
                    last = now;
                    let _ = out.send(()).await;
                }
            }
        })
    })
}

/// Spectrum.qml's cava configuration: 40 bands at 30 fps off the PipeWire monitor.
fn cava_config() -> String {
    format!(
        "[general]\nframerate = 30\nbars = {BANDS}\n\n[input]\nmethod = pipewire\nsource = auto\n\n[output]\n\
         method = raw\nraw_target = /dev/stdout\ndata_format = ascii\nascii_max_range = 100\nchannels = mono\n\
         mono_option = average\n\n[smoothing]\nnoise_reduction = 45\n"
    )
}

/// One ascii frame, `"12;40;..."`, to levels in 0..=1.
pub fn parse_bars(line: &str) -> Option<Vec<f32>> {
    let v: Vec<f32> = line
        .split(|c: char| c == ';' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .take(BANDS)
        .map(|s| s.parse::<f32>().map(|n| (n / 100.0).clamp(0.0, 1.0)).unwrap_or(0.0))
        .collect();
    (v.len() == BANDS).then_some(v)
}

/// Live levels. Subscribe only while a visualiser is on screen and music plays: dropping the
/// subscription kills cava.
pub fn spectrum() -> Subscription<Vec<f32>> {
    Subscription::run(|| {
        iced::stream::channel(2, async |mut out: Sender<Vec<f32>>| {
            let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
            let cfg = std::path::Path::new(&dir).join("duskytunes-ui-cava.conf");
            if std::fs::write(&cfg, cava_config()).is_err() {
                return;
            }
            loop {
                let child = tokio::process::Command::new("cava")
                    .arg("-p")
                    .arg(&cfg)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::null())
                    .kill_on_drop(true)
                    .spawn();
                let Ok(mut child) = child else { return }; // cava is optional
                if let Some(stdout) = child.stdout.take() {
                    let mut lines = BufReader::new(stdout).lines();
                    while let Ok(Some(l)) = lines.next_line().await {
                        if let Some(v) = parse_bars(&l) {
                            let _ = out.send(v).await;
                        }
                    }
                }
                tokio::time::sleep(Duration::from_millis(1200)).await;
            }
        })
    })
}

/// `$DUSKYTUNES_CTL`: a socket that takes `nav home`, `sidebar on`... for screenshot tests, as
/// the QML client's did.
pub fn ctl() -> Subscription<String> {
    if std::env::var_os("DUSKYTUNES_CTL").is_none() {
        return Subscription::none();
    }
    Subscription::run(|| {
        iced::stream::channel(16, async |mut out: Sender<String>| {
            let path = std::env::var("DUSKYTUNES_CTL").unwrap_or_default();
            let _ = std::fs::remove_file(&path);
            let Ok(listener) = tokio::net::UnixListener::bind(&path) else { return };
            while let Ok((stream, _)) = listener.accept().await {
                let mut lines = BufReader::new(stream).lines();
                while let Ok(Some(l)) = lines.next_line().await {
                    let _ = out.send(l).await;
                }
            }
        })
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn cava_frames_parse() {
        let line = (0..40).map(|i| (i * 3).to_string()).collect::<Vec<_>>().join(";") + ";";
        let v = super::parse_bars(&line).unwrap();
        assert_eq!(v.len(), 40);
        assert_eq!(v[1], 0.03);
        assert_eq!(v[39], 1.0, "clamped");
        assert!(super::parse_bars("1;2;3").is_none());
    }
}
