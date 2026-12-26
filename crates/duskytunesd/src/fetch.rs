//! Saving a song from the stream Duskytunes would play. YouTube sometimes refuses yt-dlp where
//! playing still works, and a download over a bad connection goes on where it stopped.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use futures_util::StreamExt;
use tokio::io::{AsyncSeekExt, AsyncWriteExt};
use tokio::process::Command;

use crate::downloads::DownloadFormat;

/// Google slows down one long request, so ask piece by piece.
const PIECE: u64 = 4 * 1024 * 1024;
/// Longer than any song or concert should be.
const LARGEST: u64 = 2 * 1024 * 1024 * 1024;
/// How often in a row nothing may arrive before somebody should look at the connection.
const TRIES: u32 = 2;

#[derive(Debug, PartialEq)]
pub enum Failed {
    /// The link is refused or too old. A new one may work.
    Link,
    /// The connection is gone.
    Network,
    Other(String),
}

/// What is here of a file already.
pub struct Part {
    pub path: PathBuf,
    pub have: u64,
    total: Option<u64>,
}
impl Part {
    pub fn new(path: &Path) -> Self {
        Self { path: path.into(), have: 0, total: None }
    }
}

/// Downloads the rest of `part` from `url`. `progress` hears how many bytes are there, and how
/// many there will be.
pub async fn fetch(
    url: &str,
    headers: &HashMap<String, String>,
    part: &mut Part,
    progress: impl Fn(u64, u64),
) -> Result<(), Failed> {
    let other = |e: std::io::Error| Failed::Other(format!("Could not write the download: {e}"));
    let mut open = tokio::fs::OpenOptions::new();
    let mut file =
        open.create(true).write(true).truncate(false).open(&part.path).await.map_err(other)?;
    file.set_len(part.have).await.map_err(other)?;
    file.seek(std::io::SeekFrom::End(0)).await.map_err(other)?;
    let mut misses = 0u32;
    loop {
        if part.total.is_some_and(|t| part.have >= t) {
            file.sync_data().await.map_err(other)?;
            return Ok(());
        }
        let before = part.have;
        let ended = piece(url, headers, &mut file, part, &progress).await;
        if part.have > before {
            misses = 0;
        }
        match ended {
            Ok(()) if part.have > before => continue,
            Ok(()) | Err(Failed::Network) => {}
            Err(e) => return Err(e),
        }
        misses += 1;
        if misses >= TRIES {
            return Err(Failed::Network);
        }
        tokio::time::sleep(pause(misses)).await;
    }
}

fn pause(misses: u32) -> Duration {
    Duration::from_millis(500 << misses.min(5))
}

async fn piece(
    url: &str,
    headers: &HashMap<String, String>,
    file: &mut tokio::fs::File,
    part: &mut Part,
    progress: &impl Fn(u64, u64),
) -> Result<(), Failed> {
    let Part { have, total, .. } = part;
    let last = total.map_or(*have + PIECE, |t| t.min(*have + PIECE)) - 1;
    let mut ask =
        duskytunes_core::http::client().get(url).header("Range", format!("bytes={have}-{last}"));
    for (name, value) in headers {
        ask = ask.header(name, value);
    }
    let answer = ask.send().await.map_err(|_| Failed::Network)?;
    match answer.status().as_u16() {
        206 => {
            let range = answer.headers().get("content-range").and_then(|v| v.to_str().ok());
            let (from, size) = range.and_then(content_range).ok_or(Failed::Link)?;
            // Another size means another file, and the two halves would not fit together.
            if from != *have || total.is_some_and(|t| t != size) {
                file.set_len(0).await.map_err(|e| Failed::Other(e.to_string()))?;
                file.rewind().await.map_err(|e| Failed::Other(e.to_string()))?;
                (*have, *total) = (0, None);
                return Err(Failed::Link);
            }
            *total = Some(size);
        }
        // No pieces here: it sends everything, from the start.
        200 => {
            file.set_len(0).await.map_err(|e| Failed::Other(e.to_string()))?;
            file.rewind().await.map_err(|e| Failed::Other(e.to_string()))?;
            *have = 0;
            *total = Some(answer.content_length().ok_or(Failed::Link)?);
        }
        429 | 500.. => return Err(Failed::Network),
        _ => return Err(Failed::Link),
    }
    let size = total.unwrap_or(0);
    if size == 0 || size > LARGEST {
        return Err(Failed::Link);
    }
    let mut body = answer.bytes_stream();
    while let Some(bytes) = body.next().await {
        let bytes = bytes.map_err(|_| Failed::Network)?;
        if *have + bytes.len() as u64 > size {
            return Err(Failed::Link);
        }
        file.write_all(&bytes).await.map_err(|e| Failed::Other(e.to_string()))?;
        *have += bytes.len() as u64;
        progress(*have, size);
    }
    // tokio's file writes in the background, and an error must not go unnoticed.
    file.flush().await.map_err(|e| Failed::Other(e.to_string()))
}

/// `bytes 0-99/1234` as where it starts and how large the whole file is.
fn content_range(value: &str) -> Option<(u64, u64)> {
    let (range, size) = value.strip_prefix("bytes ")?.split_once('/')?;
    Some((range.split_once('-')?.0.parse().ok()?, size.parse().ok()?))
}

/// Turns the raw stream into the file that is kept, `audio.<ext>` in the same folder.
pub async fn convert(raw: &Path, format: DownloadFormat) -> Result<PathBuf, String> {
    let codec = codec_of(raw).await?;
    let (ext, args) = recipe(&codec, format).ok_or(format!("Unknown audio format: {codec}"))?;
    let out = raw.with_file_name(format!("audio.{ext}"));
    let mut command = Command::new("ffmpeg");
    command
        .args(["-nostdin", "-v", "error", "-y", "-threads", "1", "-i"])
        .arg(raw)
        .args(["-map", "0:a:0", "-vn", "-map_metadata", "-1", "-threads", "1"])
        .args(args)
        .arg(&out);
    // Only async-signal-safe operations execute between fork and exec.
    unsafe {
        command.pre_exec(|| {
            libc::nice(10);
            Ok(())
        });
    }
    run(command).await?;
    let _ = tokio::fs::remove_file(raw).await;
    Ok(out)
}

async fn codec_of(file: &Path) -> Result<String, String> {
    let mut command = Command::new("ffprobe");
    command
        .args(["-v", "error", "-select_streams", "a:0", "-show_entries", "stream=codec_name"])
        .args(["-of", "default=nw=1:nk=1"])
        .arg(file);
    Ok(run(command).await?.trim().to_owned())
}

async fn run(mut command: Command) -> Result<String, String> {
    let done =
        command.stdin(Stdio::null()).kill_on_drop(true).output().await.map_err(|e| {
            match e.kind() {
                std::io::ErrorKind::NotFound => "Install FFmpeg to download music.".to_owned(),
                _ => format!("Could not start FFmpeg: {e}"),
            }
        })?;
    if done.status.success() {
        return Ok(String::from_utf8_lossy(&done.stdout).into_owned());
    }
    let said = String::from_utf8_lossy(&done.stderr);
    Err(format!("FFmpeg: {}", said.lines().last().unwrap_or("no reason given")))
}

/// The file's ending and what FFmpeg has to do. What is already in the wanted format is copied.
fn recipe(codec: &str, format: DownloadFormat) -> Option<(&'static str, &'static [&'static str])> {
    const COPY: &[&str] = &["-c:a", "copy"];
    Some(match (format, codec) {
        (DownloadFormat::Original | DownloadFormat::Opus, "opus") => ("opus", COPY),
        (DownloadFormat::Original, "aac") => ("m4a", COPY),
        (DownloadFormat::Original | DownloadFormat::Mp3, "mp3") => ("mp3", COPY),
        (DownloadFormat::Original, "vorbis") => ("ogg", COPY),
        (DownloadFormat::Original | DownloadFormat::Flac, "flac") => ("flac", COPY),
        (DownloadFormat::Original, _) => return None,
        (DownloadFormat::Mp3, _) => ("mp3", &["-c:a", "libmp3lame", "-b:a", "320k"]),
        (DownloadFormat::Opus, _) => ("opus", &["-c:a", "libopus", "-b:a", "160k"]),
        // The source has lost more than 24 bits could show, so they would only take up space.
        (DownloadFormat::Flac, _) => ("flac", &["-c:a", "flac", "-sample_fmt", "s16"]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;
    use tokio::io::AsyncReadExt;

    /// A server for one file. `answer` gets the number of the request and the range asked for.
    async fn server(
        answer: impl Fn(u32, u64, u64) -> Vec<u8> + Send + Sync + 'static,
    ) -> (String, Arc<AtomicU32>) {
        let door = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", door.local_addr().unwrap());
        let count = Arc::new(AtomicU32::new(0));
        let seen = count.clone();
        tokio::spawn(async move {
            loop {
                let (mut s, _) = door.accept().await.unwrap();
                let mut text = Vec::new();
                while !text.ends_with(b"\r\n\r\n") {
                    let mut b = [0u8; 1];
                    if s.read(&mut b).await.unwrap() == 0 {
                        break;
                    }
                    text.push(b[0]);
                }
                let text = String::from_utf8(text).unwrap().to_lowercase();
                let range = text.split("range: bytes=").nth(1).unwrap().lines().next().unwrap();
                let (a, b) = range.split_once('-').unwrap();
                let n = seen.fetch_add(1, Ordering::SeqCst);
                let out = answer(n, a.parse().unwrap(), b.trim().parse().unwrap());
                let _ = s.write_all(&out).await;
            }
        });
        (url, count)
    }
    fn part(song: &[u8], from: u64, sent: usize, promised: usize) -> Vec<u8> {
        let head = format!(
            "HTTP/1.1 206 Partial Content\r\nConnection: close\r\nContent-Length: {promised}\r\n\
             Content-Range: bytes {from}-{}/{}\r\n\r\n",
            from as usize + promised - 1,
            song.len()
        );
        let mut out = head.into_bytes();
        out.extend(&song[from as usize..from as usize + sent]);
        out
    }
    fn song() -> Vec<u8> {
        (0..PIECE as usize * 2 + 77).map(|i| (i * 31 % 251) as u8).collect()
    }

    #[tokio::test]
    async fn goes_on_where_a_broken_connection_stopped() {
        let bytes = song();
        let sent = bytes.clone();
        let (url, count) = server(move |n, a, b| {
            let all = (b - a + 1) as usize;
            // The first answer breaks off after 1000 bytes.
            part(&sent, a, if n == 0 { 1000 } else { all }, all)
        })
        .await;
        let dir = tempfile::tempdir().unwrap();
        let to = dir.path().join("raw");
        let heard = std::sync::Mutex::new(Vec::new());
        let hear = |have, size| heard.lock().unwrap().push((have, size));
        fetch(&url, &HashMap::new(), &mut Part::new(&to), hear).await.unwrap();
        assert!(std::fs::read(&to).unwrap() == bytes);
        assert_eq!(count.load(Ordering::SeqCst), 3);
        let heard = heard.into_inner().unwrap();
        assert!(heard.windows(2).all(|w| w[0] <= w[1]));
        let all = bytes.len() as u64;
        assert_eq!(heard.last(), Some(&(all, all)));
    }

    #[tokio::test]
    async fn a_refused_link_and_another_file_are_not_asked_again() {
        let dir = tempfile::tempdir().unwrap();
        let to = dir.path().join("raw");
        let (url, count) = server(|_, _, _| {
            b"HTTP/1.1 403 Forbidden\r\nConnection: close\r\nContent-Length: 0\r\n\r\n".to_vec()
        })
        .await;
        assert_eq!(
            fetch(&url, &HashMap::new(), &mut Part::new(&to), |_, _| ()).await,
            Err(Failed::Link)
        );
        assert_eq!(count.load(Ordering::SeqCst), 1);

        let bytes = song();
        let second = bytes[..bytes.len() - 1].to_vec();
        let (url, _) = server(move |n, a, b| {
            let song = if n == 0 { &bytes[..] } else { &bytes[..bytes.len() - 1] };
            let all = (b - a + 1) as usize;
            part(song, a, all, all)
        })
        .await;
        let mut part = Part::new(&to);
        assert_eq!(fetch(&url, &HashMap::new(), &mut part, |_, _| ()).await, Err(Failed::Link));
        // Nothing of the first file may end up in the second.
        assert_eq!((part.have, part.total), (0, None));
        fetch(&url, &HashMap::new(), &mut part, |_, _| ()).await.unwrap();
        assert!(std::fs::read(&to).unwrap() == second);
    }

    #[tokio::test]
    async fn another_link_goes_on_with_what_is_there() {
        let bytes = song();
        let mut part = Part::new(&tempfile::tempdir().unwrap().keep().join("raw"));
        // The first link dies after one piece.
        let sent = bytes.clone();
        let (url, _) = server(move |n, a, b| match n {
            0 => super::tests::part(&sent, a, (b - a + 1) as usize, (b - a + 1) as usize),
            _ => {
                b"HTTP/1.1 403 Forbidden\r\nConnection: close\r\nContent-Length: 0\r\n\r\n".to_vec()
            }
        })
        .await;
        assert_eq!(fetch(&url, &HashMap::new(), &mut part, |_, _| ()).await, Err(Failed::Link));
        assert_eq!(part.have, PIECE);
        let sent = bytes.clone();
        let (url, count) = server(move |_, a, b| {
            super::tests::part(&sent, a, (b - a + 1) as usize, (b - a + 1) as usize)
        })
        .await;
        fetch(&url, &HashMap::new(), &mut part, |_, _| ()).await.unwrap();
        assert_eq!(count.load(Ordering::SeqCst), 2, "only the rest was asked for");
        assert!(std::fs::read(&part.path).unwrap() == bytes);
        let _ = std::fs::remove_dir_all(part.path.parent().unwrap());
    }

    #[tokio::test]
    async fn a_server_without_pieces_sends_all_of_it() {
        let bytes = song();
        let sent = bytes.clone();
        let (url, _) = server(move |_, _, _| {
            let mut out = format!(
                "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                sent.len()
            )
            .into_bytes();
            out.extend(&sent);
            out
        })
        .await;
        let dir = tempfile::tempdir().unwrap();
        let to = dir.path().join("raw");
        fetch(&url, &HashMap::new(), &mut Part::new(&to), |_, _| ()).await.unwrap();
        assert!(std::fs::read(&to).unwrap() == bytes);
    }

    #[test]
    fn nothing_is_encoded_twice_without_need() {
        use DownloadFormat::*;
        let copies = |c, f| recipe(c, f).map(|(e, a)| (e, a == ["-c:a", "copy"]));
        assert_eq!(copies("opus", Original), Some(("opus", true)));
        assert_eq!(copies("aac", Original), Some(("m4a", true)));
        assert_eq!(copies("opus", Opus), Some(("opus", true)));
        assert_eq!(copies("aac", Opus), Some(("opus", false)));
        assert_eq!(copies("opus", Mp3), Some(("mp3", false)));
        assert_eq!(copies("opus", Flac), Some(("flac", false)));
        assert_eq!(copies("eac3", Original), None);
        assert_eq!(content_range("bytes 5-9/10"), Some((5, 10)));
        assert_eq!(content_range("bytes 5-9/*"), None);
    }
}
