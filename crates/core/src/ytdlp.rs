//! yt-dlp as the last resort for a YouTube stream.
//!
//! It follows YouTube's changes faster than any client table of ours, and it is installed anyway:
//! downloads run on it. It takes seconds, so it is asked only once every direct client has failed.

use std::collections::HashMap;
use std::io::Write as _;
use std::process::Stdio;
use std::time::Duration;

use serde::Deserialize;
use tokio::process::Command;
use tokio::sync::Semaphore;

/// Starting Python and loading YouTube's pages is slow on small machines.
const TIMEOUT: Duration = Duration::from_secs(45);
/// Only for the current and the next song, so there are never many Pythons at once.
static RUNNING: Semaphore = Semaphore::const_new(2);

#[derive(Debug, Deserialize)]
pub struct Found {
    pub url: String,
    #[serde(default)]
    format_id: String,
    #[serde(default)]
    http_headers: Option<HashMap<String, String>>,
    pub title: Option<String>,
    pub duration: Option<f64>,
    pub loudness: Option<f64>,
}

impl Found {
    pub fn itag(&self) -> i64 {
        // `251-drc` is itag 251 in another cut.
        self.format_id.split('-').next().and_then(|n| n.parse().ok()).unwrap_or(0)
    }

    pub fn user_agent(&self) -> Option<&str> {
        self.http_headers.as_ref()?.get("User-Agent").map(String::as_str)
    }

    /// Seconds this link is good for, by its own `expire=`.
    pub fn expires_in(&self, now: i64) -> i64 {
        reqwest::Url::parse(&self.url)
            .ok()
            .and_then(|u| u.query_pairs().find(|(k, _)| k == "expire")?.1.parse::<i64>().ok())
            .map_or(0, |at| (at - now).max(0))
    }
}

/// Ask yt-dlp for the audio of `video_id`: signed out first, and with the account's `cookie` only
/// where YouTube asks to sign in.
pub async fn find(video_id: &str, high: bool, cookie: Option<&str>) -> Result<Found, String> {
    let _turn = RUNNING.acquire().await.map_err(|e| e.to_string())?;
    let error = match run(video_id, high, None).await {
        Ok(found) => return Ok(found),
        Err(e) => e,
    };
    let Some(jar) = cookie.filter(|_| wants_sign_in(&error)).and_then(cookie_file) else {
        return Err(error);
    };
    run(video_id, high, Some(jar.path())).await
}

async fn run(
    video_id: &str,
    high: bool,
    cookies: Option<&std::path::Path>,
) -> Result<Found, String> {
    let mut command = Command::new("yt-dlp");
    command.args(args(video_id, high));
    if let Some(path) = cookies {
        command.arg("--cookies").arg(path);
    }
    let output = command.stdin(Stdio::null()).kill_on_drop(true).output();
    let output = tokio::time::timeout(TIMEOUT, output)
        .await
        .map_err(|_| "yt-dlp took too long".to_owned())?
        .map_err(|e| format!("yt-dlp could not start: {e}"))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        let line = said.lines().rev().find(|l| l.starts_with("ERROR")).unwrap_or("no reason given");
        return Err(format!("yt-dlp: {line}"));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| format!("yt-dlp answered oddly: {e}"))
}

fn args(video_id: &str, high: bool) -> Vec<String> {
    let format = if high { "bestaudio/best" } else { "bestaudio[abr<=128]/worstaudio/best" };
    [
        "--ignore-config",
        "--no-plugin-dirs",
        "--no-playlist",
        "--no-warnings",
        "--socket-timeout",
        "10",
        "-f",
        format,
        "--print",
        "%(.{url,format_id,http_headers,title,duration,loudness})j",
        // YouTube Music's page also plays songs that youtube.com calls unavailable.
        &format!("https://music.youtube.com/watch?v={video_id}"),
    ]
    .map(str::to_owned)
    .to_vec()
}

/// The picture alone of a video, up to `most` pixels high.
pub async fn picture(video_id: &str, most: i32) -> Result<(String, Option<String>), String> {
    let _turn = RUNNING.acquire().await.map_err(|e| e.to_string())?;
    let mut args = args(video_id, true);
    if let Some(f) = args.iter_mut().find(|a| *a == "bestaudio/best") {
        *f = format!("bv*[height<={most}][vcodec^=vp9]/bv*[height<={most}]");
    }
    let output = Command::new("yt-dlp").args(args).stdin(Stdio::null()).kill_on_drop(true).output();
    let output = tokio::time::timeout(TIMEOUT, output)
        .await
        .map_err(|_| "yt-dlp took too long".to_owned())?
        .map_err(|e| format!("yt-dlp could not start: {e}"))?;
    let found: Found =
        serde_json::from_slice(&output.stdout).map_err(|_| "yt-dlp found no picture".to_owned())?;
    let agent = found.user_agent().map(str::to_owned);
    Ok((found.url, agent))
}

fn wants_sign_in(error: &str) -> bool {
    error.contains("Sign in") || error.contains("cookies")
}

/// The account's cookies in the form yt-dlp reads: private to this user, gone when dropped.
fn cookie_file(header: &str) -> Option<tempfile::NamedTempFile> {
    let lines = cookie_lines(header);
    if lines.is_empty() {
        return None;
    }
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map_or_else(std::env::temp_dir, std::path::PathBuf::from);
    // tempfile creates it 0600.
    let mut file = tempfile::Builder::new().prefix("duskytunes-ytdlp-").tempfile_in(dir).ok()?;
    file.write_all(b"# Netscape HTTP Cookie File\n").ok()?;
    file.write_all(lines.as_bytes()).ok()?;
    file.flush().ok()?;
    Some(file)
}

fn cookie_lines(header: &str) -> String {
    header
        .split(';')
        .filter_map(|part| part.trim().split_once('='))
        .filter(|(name, value)| {
            !name.is_empty() && !format!("{name}{value}").contains(char::is_control)
        })
        .map(|(name, value)| format!(".youtube.com\tTRUE\t/\tTRUE\t0\t{name}\t{value}\n"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_yt_dlp_prints() {
        let found: Found = serde_json::from_str(
            r#"{"url":"https://r1.googlevideo.com/videoplayback?expire=1000&itag=251",
                "format_id":"251-drc","http_headers":{"User-Agent":"Mozilla/5.0"},
                "title":"Song","duration":213,"loudness":null}"#,
        )
        .unwrap();
        assert_eq!(found.itag(), 251);
        assert_eq!(found.user_agent(), Some("Mozilla/5.0"));
        assert_eq!((found.expires_in(400), found.expires_in(2000)), (600, 0));
        assert_eq!(found.duration, Some(213.0));
    }

    #[test]
    fn the_account_is_used_only_where_youtube_asks_for_it() {
        assert!(wants_sign_in("yt-dlp: ERROR: [youtube] x: Sign in to confirm you’re not a bot."));
        assert!(!wants_sign_in("yt-dlp: ERROR: [youtube] x: Video unavailable"));
    }

    #[test]
    fn cookies_become_one_line_each_and_the_file_is_private() {
        let lines = cookie_lines("SAPISID=a/b; =nothing; bad=a\tb; PREF=f1=5");
        assert_eq!(
            lines,
            ".youtube.com\tTRUE\t/\tTRUE\t0\tSAPISID\ta/b\n\
             .youtube.com\tTRUE\t/\tTRUE\t0\tPREF\tf1=5\n"
        );
        let file = cookie_file("SAPISID=a").unwrap();
        let path = file.path().to_owned();
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        drop(file);
        assert!(!path.exists());
        assert!(cookie_file("").is_none());
    }
}
