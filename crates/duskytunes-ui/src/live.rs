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

/// One picture of the sound for the oscilloscope and vectorscope, 25 a second.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scope {
    pub wave: Vec<f32>,
    /// Left and right, sample by sample.
    pub xy: Vec<(f32, f32)>,
    pub rms: f32,
}

const RATE: usize = 48000;
const FRAMES: usize = RATE / 25;
const TRACE: usize = 180;
const DOTS: usize = 240;

/// tools/audio_scope_bridge.py analyse(): scaled so a quiet master still shows, and started at a
/// rising zero crossing so a steady tone stands still.
pub fn analyse(audio: &[(f32, f32)], scale: &mut f32) -> Scope {
    let n = audio.len();
    let peak = audio.iter().fold(0f32, |m, (l, r)| m.max(l.abs()).max(r.abs()));
    let power: f64 = audio.iter().map(|(l, r)| (*l as f64).powi(2) + (*r as f64).powi(2)).sum();
    let rms = (power / (2 * n.max(1)) as f64).sqrt() as f32;
    *scale = 0.75 * *scale + 0.25 * (0.85 / peak.max(0.04)).min(18.0);
    if rms < 0.0001 || n < 2 {
        return Scope::default();
    }
    let k = *scale;
    let mono = |i: usize| (audio[i].0 + audio[i].1) * 0.5;
    let start = (12..n.saturating_sub(1000).clamp(12, 650)).find(|j| mono(*j) <= 0.0 && mono(*j + 1) > 0.0).unwrap_or(0);
    let window = (n - start).min(1000);
    let fit = |v: f32| (v * k).clamp(-1.0, 1.0);
    Scope {
        wave: (0..TRACE).map(|i| fit(mono(start + i * (window - 1) / (TRACE - 1)))).collect(),
        xy: (0..DOTS).map(|i| audio[i * (n - 1) / (DOTS - 1)]).map(|(l, r)| (fit(l), fit(r))).collect(),
        rms,
    }
}

/// The default output's own sound, as PipeWire plays it. Nothing is written anywhere.
pub fn scope() -> Subscription<Result<Scope, String>> {
    Subscription::run(|| {
        iced::stream::channel(2, async |mut out: Sender<Result<Scope, String>>| {
            use tokio::io::AsyncReadExt;
            let mut scale = 1.0;
            // Older pw-record has no --raw; there "-" is raw already.
            let mut raw = true;
            loop {
                let mut cmd = tokio::process::Command::new("pw-record");
                cmd.args(["-P", "{ stream.capture.sink = true, node.name = duskytunes-scope }"]);
                cmd.args(["--latency", "40ms", "--format", "f32", "--rate", "48000", "--channels", "2"]);
                if raw {
                    cmd.arg("--raw");
                }
                let child = cmd
                    .arg("-")
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::null())
                    .kill_on_drop(true)
                    .spawn();
                let Ok(mut child) = child else {
                    let _ = out.send(Err("PW-RECORD (PIPEWIRE) IS NOT INSTALLED".into())).await;
                    return;
                };
                let mut got = false;
                if let Some(mut stdout) = child.stdout.take() {
                    let mut buf = vec![0u8; FRAMES * 8];
                    while stdout.read_exact(&mut buf).await.is_ok() {
                        got = true;
                        let f = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
                        let audio: Vec<_> = buf.chunks_exact(8).map(|c| (f(&c[..4]), f(&c[4..]))).collect();
                        let _ = out.send(Ok(analyse(&audio, &mut scale))).await;
                    }
                }
                if !got {
                    raw = !raw;
                }
                tokio::time::sleep(Duration::from_millis(1400)).await;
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
    fn scope_frames_hold_the_real_samples() {
        let tone = |r: fn(f32, f32) -> f32| -> Vec<(f32, f32)> {
            (0..super::FRAMES)
                .map(|i| {
                    let t = i as f32 * std::f32::consts::TAU * 440.0 / super::RATE as f32;
                    (0.12 * t.sin(), r(0.12 * t.sin(), t))
                })
                .collect()
        };
        let mut k = 1.0;
        let same = super::analyse(&tone(|l, _| l), &mut k);
        assert_eq!((same.wave.len(), same.xy.len()), (super::TRACE, super::DOTS));
        assert!(same.xy.iter().all(|(l, r)| l == r) && same.wave.iter().all(|v| v.abs() <= 1.0));
        assert!(same.wave[0].abs() < 0.05 && same.wave[3] > same.wave[0], "starts on a rising crossing");
        assert!(k > 1.0, "quiet sound is scaled up");
        let flipped = super::analyse(&tone(|l, _| -l), &mut k);
        assert!(flipped.xy.iter().all(|(l, r)| *l == -*r));
        assert_eq!(super::analyse(&[(0.0, 0.0); 1920], &mut k), super::Scope::default());
        assert_eq!(super::analyse(&[], &mut k), super::Scope::default());
    }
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
