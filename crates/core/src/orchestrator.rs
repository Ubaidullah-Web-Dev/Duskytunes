use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use innertube::{
    find_format, rustypipe_fallback, AudioQuality, Clients, Format, InnerTube, PlayerResponse,
    MAIN_CLIENT, STREAM_FALLBACK_ORDER, UPLOAD_FALLBACK_ORDER,
};
use tokio::sync::Mutex;

use crate::cipher::CipherDeobfuscator;
use crate::potoken::PoTokenGenerator;

#[derive(Debug, Clone, serde::Serialize)]
pub struct PlaybackData {
    pub video_id: String,
    pub stream_url: String,
    pub itag: i64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mpv_options: Vec<String>,
    #[serde(skip)]
    pub headers: std::collections::HashMap<String, String>,
    pub expires_in_seconds: i64,
    pub loudness_db: Option<f64>,
    pub playback_ping: Option<PlaybackPing>,
    pub title: Option<String>,
    pub artists: Option<String>,
    pub duration: Option<String>,
    pub thumbnail: Option<String>,
    pub is_video: Option<bool>,
    pub stream_client: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PlaybackPing {
    pub url: String,
    pub client: String,
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum ResolveError {
    #[error("no client could resolve a playable stream for {0}")]
    AllClientsFailed(String),
    #[error("network unavailable while resolving {0}")]
    TransientNetwork(String),
    #[error("YouTube's bot gate rejected every playback client for {0}")]
    BotGated(String),
    #[error("this upload could not be played. Try signing in to YouTube Music again ({0})")]
    UploadUnavailable(String),
    #[error("{0}")]
    SignInRequired(String),
    #[error("this file is no longer on your disk: {0}")]
    LocalMissing(String),
}

impl ResolveError {
    pub fn is_transient_network(&self) -> bool {
        matches!(self, Self::TransientNetwork(_))
    }
}

const NEEDS_N_TRANSFORM: [&str; 4] = ["WEB", "WEB_REMIX", "WEB_CREATOR", "TVHTML5"];
const BROWSER_WAITS: Duration = Duration::from_secs(3);
const HEAL_WINDOW: Duration = Duration::from_secs(10 * 60);

struct Candidate {
    format: Format,
    url: String,
    expires: i64,
    client: String,
    ping: Option<PlaybackPing>,
}

pub struct Orchestrator {
    it: InnerTube,
    clients: Clients,
    cipher: Arc<CipherDeobfuscator>,
    potoken: Arc<PoTokenGenerator>,
    web_remix_failed: Arc<Mutex<HashSet<String>>>,
    /// When the last self-heal ran. A WEB_REMIX HEAD 403 is routine on capped videos (see the
    /// validation comment in `resolve`), so healing on every one of them threw away player.js, the
    /// cipher webview and the PoToken session per track.
    last_heal: Arc<Mutex<Option<Instant>>>,
}

impl Orchestrator {
    pub fn new(
        it: InnerTube,
        clients: Clients,
        cipher: Arc<CipherDeobfuscator>,
        potoken: Arc<PoTokenGenerator>,
    ) -> Self {
        Orchestrator {
            it,
            clients,
            cipher,
            potoken,
            web_remix_failed: Arc::new(Mutex::new(HashSet::new())),
            last_heal: Arc::new(Mutex::new(None)),
        }
    }

    pub async fn mark_web_remix_failed(&self, video_id: &str) -> bool {
        self.web_remix_failed.lock().await.insert(video_id.to_owned())
    }

    pub async fn clear_web_remix_failures(&self) {
        self.web_remix_failed.lock().await.clear();
    }

    async fn take_heal_slot(&self) -> bool {
        let mut last = self.last_heal.lock().await;
        if last.is_some_and(|t| t.elapsed() < HEAL_WINDOW) {
            return false;
        }
        *last = Some(Instant::now());
        true
    }

    pub async fn resolve(
        &self,
        video_id: &str,
        is_upload: bool,
        quality: AudioQuality,
        disabled: &HashSet<String>,
    ) -> Result<PlaybackData, ResolveError> {
        let found = self.find(video_id, is_upload, quality, disabled).await;
        let (cipher, potoken) = (self.cipher.clone(), self.potoken.clone());
        tokio::spawn(async move {
            tokio::time::sleep(BROWSER_WAITS).await;
            cipher.teardown_if_idle(BROWSER_WAITS).await;
            potoken.teardown_if_idle(BROWSER_WAITS).await;
        });
        found
    }

    async fn find(
        &self,
        video_id: &str,
        is_upload: bool,
        quality: AudioQuality,
        disabled: &HashSet<String>,
    ) -> Result<PlaybackData, ResolveError> {
        let prefer_high = matches!(quality, AudioQuality::Max | AudioQuality::Auto);
        let logged_in = self.it.is_logged_in();
        let visitor = self.it.visitor_data();
        let order: &[&str] =
            if is_upload { &UPLOAD_FALLBACK_ORDER } else { &STREAM_FALLBACK_ORDER };
        let playlist_id = is_upload.then_some("MLPT");

        let sts = self.cipher.signature_timestamp().await;

        let main_client = self.clients.get(MAIN_CLIENT);
        let pot_for = main_client
            .filter(|c| c.use_web_po_tokens && !disabled.contains(MAIN_CLIENT))
            .and(visitor.as_deref());
        let mut session_pot_owned = match pot_for {
            Some(vd) if is_upload => self.potoken.get_session_po_token(vd).await,
            Some(vd) => self.potoken.cached_session_token(vd).await,
            None => None,
        };

        let mut transient_network = false;
        let mut main_resp = match main_client {
            Some(c) if !disabled.contains(MAIN_CLIENT) => {
                match self
                    .it
                    .player(c, video_id, playlist_id, sts, session_pot_owned.as_deref())
                    .await
                {
                    Ok(response) => Some(response),
                    Err(error) => {
                        transient_network |= transient_innertube_error(&error);
                        None
                    }
                }
            }
            _ => None,
        };
        if let (Some(c), Some(vd), None, true) =
            (main_client, pot_for, &session_pot_owned, logged_in)
        {
            if main_resp.as_ref().is_some_and(|r| r.playability_status.is_bot_gate()) {
                session_pot_owned = self.potoken.get_session_po_token(vd).await;
                if let Some(pot) = session_pot_owned.as_deref() {
                    main_resp = self.it.player(c, video_id, playlist_id, sts, Some(pot)).await.ok();
                }
            }
        }
        let session_pot = session_pot_owned.as_deref();

        let mut main_key = MAIN_CLIENT;

        // If WEB_REMIX is age/login gated, retry through the authenticated WEB_CREATOR client.
        if logged_in && main_resp.as_ref().is_some_and(|r| r.playability_status.is_age_gated()) {
            if let Some(cc) = self.clients.get("WEB_CREATOR") {
                let cc_pot = if cc.use_web_po_tokens { session_pot } else { None };
                let cc_sts = if cc.use_signature_timestamp { sts } else { None };
                tracing::info!(video_id, "WEB_REMIX age/login-gated → retrying WEB_CREATOR");
                match self.it.player(cc, video_id, playlist_id, cc_sts, cc_pot).await {
                    Ok(r) => {
                        main_resp = Some(r);
                        main_key = "WEB_CREATOR";
                    }
                    Err(e) => transient_network |= transient_innertube_error(&e),
                }
            }
        }

        let main_ok = main_resp.as_ref().is_some_and(|r| r.playability_status.is_ok());
        let has_high = main_resp
            .as_ref()
            .and_then(|r| r.streaming_data.as_ref())
            .is_some_and(|s| s.adaptive_formats.iter().any(is_high));
        let mut audio_config_loudness = main_resp.as_ref().and_then(main_loudness);
        let main_ping = main_resp.as_ref().and_then(|r| playback_ping(r, main_key));

        tracing::debug!(
            main_ok,
            has_high,
            token = session_pot.is_some(),
            "the web client answered"
        );

        let mut best: Option<Candidate> = None;
        let last_idx = order.len() as isize - 1;
        let mut bot_gated = main_resp
            .as_ref()
            .is_some_and(|r| !r.playability_status.is_ok() && r.playability_status.is_bot_gate());

        // The web client's links only open with the help of a hidden browser. It goes first if it has
        // something better than the others, and last if not.
        let web_first = is_upload || (prefer_high && has_high);
        let turns = if web_first { (-1..=last_idx).collect() } else { others_first(last_idx) };
        for idx in turns {
            let (key, resp): (String, PlayerResponse) = if idx == -1 {
                if !main_ok
                    || disabled.contains(MAIN_CLIENT)
                    || (!is_upload && self.web_remix_failed.lock().await.contains(video_id))
                {
                    continue;
                }
                let Some(resp) = main_resp.clone() else { continue };
                (MAIN_CLIENT.to_owned(), resp)
            } else {
                let key = order[idx as usize];
                if disabled.contains(key) {
                    continue;
                }
                let Some(client) = self.clients.get(key) else { continue };
                if client.login_required && !logged_in {
                    continue;
                }
                let client_pot = if client.use_web_po_tokens { session_pot } else { None };
                let client_sts = if client.use_signature_timestamp { sts } else { None };
                match self.it.player(client, video_id, playlist_id, client_sts, client_pot).await {
                    Ok(r) if r.playability_status.is_ok() => (key.to_owned(), r),
                    Ok(r) => {
                        tracing::debug!(client = key, status = %r.playability_status.status, "not OK");
                        if !bot_gated && r.playability_status.is_bot_gate() {
                            bot_gated = true;
                        }
                        continue;
                    }
                    Err(e) => {
                        transient_network |= transient_innertube_error(&e);
                        tracing::warn!(client = key, error = %e, "player call failed");
                        continue;
                    }
                }
            };

            let Some(streaming) = resp.streaming_data.as_ref() else { continue };
            let Some(expires) = streaming.expires_in_seconds else { continue };
            let Some(format) = find_format(streaming, quality) else { continue };
            if audio_config_loudness.is_none() {
                audio_config_loudness = main_loudness(&resp);
            }

            let Some(mut url) = self.find_url(format, video_id).await else {
                continue;
            };

            let client = self.clients.get(&key);
            let needs_n = client.is_some_and(|c| c.use_web_po_tokens)
                || NEEDS_N_TRANSFORM.contains(&key.as_str());
            if needs_n {
                url = self.cipher.transform_n_param_in_url(&url).await;
                if client.is_some_and(|c| c.use_web_po_tokens) {
                    if let Some(vd) = &visitor {
                        if let Some(pot) = self.potoken.get_streaming_po_token(video_id, vd).await {
                            let sep = if url.contains('?') { '&' } else { '?' };
                            url = format!("{url}{sep}pot={}", urlencoding::encode(&pot));
                        }
                    }
                }
            }

            if prefer_high && !is_high(format) && has_high {
                let ua = client.map(|c| c.user_agent.as_str());
                if better(format, best.as_ref().map(|c| &c.format))
                    && (is_upload || self.opens(&url, ua).await.unwrap_or(false))
                {
                    let ping = main_ping.clone().or_else(|| playback_ping(&resp, &key));
                    best =
                        Some(Candidate { format: format.clone(), url, expires, client: key, ping });
                }
                continue;
            }

            // EVERY client is validated, including WEB_REMIX and the last one in the chain.
            let validated = if is_upload {
                true
            } else {
                match self.opens(&url, client.map(|c| c.user_agent.as_str())).await {
                    Ok(valid) => valid,
                    Err(error) => {
                        transient_network |= transient_reqwest_error(&error);
                        false
                    }
                }
            };
            if validated {
                return Ok(self.build(
                    video_id,
                    format,
                    url,
                    expires,
                    &key,
                    audio_config_loudness,
                    &main_resp,
                    main_ping.clone().or_else(|| playback_ping(&resp, &key)),
                    is_upload,
                ));
            } else if needs_n && self.take_heal_slot().await {
                let cipher = self.cipher.clone();
                let potoken = self.potoken.clone();
                let failed = self.web_remix_failed.clone();
                tokio::spawn(async move {
                    // The session PoToken now outlives the process, so a rejected web stream is
                    // the only signal left that Google stopped honouring it early. Drop it here
                    // rather than replay it for the rest of its nominal 12 hours.
                    potoken.invalidate_session_token().await;
                    if cipher.on_stream_rejected().await {
                        failed.lock().await.clear();
                    }
                });
            }
        }

        if let Some(c) = best {
            return Ok(self.build(
                video_id,
                &c.format,
                c.url,
                c.expires,
                &c.client,
                audio_config_loudness,
                &main_resp,
                c.ping,
                is_upload,
            ));
        }

        // Privately-owned uploads are visible only to authenticated clients; anonymous rustypipe
        // cannot help and would only add latency before producing a misleading generic error.
        if is_upload {
            if transient_network {
                return Err(ResolveError::TransientNetwork(video_id.to_owned()));
            }
            tracing::warn!(video_id, "no authenticated client could stream this upload");
            return Err(ResolveError::UploadUnavailable(video_id.to_owned()));
        }
        tracing::info!(video_id, "all InnerTube clients exhausted → yt-dlp");
        match self.ytdlp_playback(video_id, prefer_high).await {
            Ok(mut data) => {
                data.playback_ping = main_ping;
                return Ok(data);
            }
            Err(error) => tracing::warn!(video_id, error, "yt-dlp fallback failed"),
        }
        if transient_network {
            return Err(ResolveError::TransientNetwork(video_id.to_owned()));
        }
        let piped = match rustypipe_fallback::resolve(video_id, prefer_high).await {
            Ok(c) => match self.opens(&c.url, None).await {
                Ok(true) => Ok(c),
                Ok(false) => {
                    Err(innertube::FallbackError::Unavailable("its link is refused".into()))
                }
                Err(e) => Err(innertube::FallbackError::RustyPipe(format!("network: {e}"))),
            },
            Err(e) => Err(e),
        };
        match piped {
            Ok(c) => Ok(PlaybackData {
                video_id: video_id.to_owned(),
                stream_url: c.url,
                itag: c.itag as i64,
                mpv_options: Vec::new(),
                headers: std::collections::HashMap::new(),
                expires_in_seconds: c.expires_in_seconds as i64,
                loudness_db: c.loudness_db.map(|f| f as f64),
                playback_ping: None,
                title: c.title,
                artists: None,
                duration: c.duration_secs.map(|s| s.to_string()),
                thumbnail: None,
                is_video: None,
                stream_client: "rustypipe".to_owned(),
            }),
            Err(e) => {
                tracing::error!(video_id, error = %e, "rustypipe fallback failed");
                if transient_fallback_error(&e) {
                    return Err(ResolveError::TransientNetwork(video_id.to_owned()));
                }
                if bot_gated {
                    Err(ResolveError::BotGated(video_id.to_owned()))
                } else {
                    Err(ResolveError::AllClientsFailed(video_id.to_owned()))
                }
            }
        }
    }

    pub async fn history_ping(&self, video_id: &str) -> Option<PlaybackPing> {
        if video_id.contains(':') {
            return None;
        }
        let client = self.clients.get(MAIN_CLIENT)?;
        let answer = self.it.player(client, video_id, None, None, None).await.ok()?;
        playback_ping(&answer, MAIN_CLIENT)
    }

    pub async fn is_video(&self, video_id: &str) -> Option<bool> {
        let client = self.clients.get(MAIN_CLIENT)?;
        let answer = self.it.player(client, video_id, None, None, None).await.ok()?;
        answer.video_details?.is_music_video()
    }

    pub async fn picture(&self, video_id: &str, most: i32) -> Option<(String, Option<String>)> {
        for key in STREAM_FALLBACK_ORDER.iter().copied() {
            let Some(client) = self.clients.get(key).filter(|c| !c.login_required) else {
                continue;
            };
            if client.use_web_po_tokens || NEEDS_N_TRANSFORM.contains(&key) {
                continue;
            }
            let Ok(answer) = self.it.player(client, video_id, None, None, None).await else {
                continue;
            };
            let Some(data) = answer.streaming_data.filter(|_| answer.playability_status.is_ok())
            else {
                continue;
            };
            let Some(url) = innertube::find_video_format(&data, most).and_then(|f| f.direct_url())
            else {
                continue;
            };
            if self.opens(url, Some(&client.user_agent)).await.unwrap_or(false) {
                tracing::info!(client = key, "resolved a picture");
                return Some((url.to_owned(), Some(client.user_agent.clone())));
            }
        }
        match crate::ytdlp::picture(video_id, most).await {
            Ok(found) => Some(found),
            Err(error) => {
                tracing::warn!(video_id, error, "no picture");
                None
            }
        }
    }

    async fn find_url(&self, format: &Format, video_id: &str) -> Option<String> {
        if let Some(u) = format.direct_url() {
            return Some(u.to_owned());
        }
        let cipher = format.cipher_string()?;
        self.cipher.deobfuscate_stream_url(cipher, video_id).await
    }

    async fn opens(&self, url: &str, ua: Option<&str>) -> Result<bool, reqwest::Error> {
        let mut req = crate::http::client()
            .get(url)
            .header("Range", "bytes=0-")
            .timeout(Duration::from_secs(10));
        if let Some(ua) = ua {
            req = req.header("User-Agent", ua);
        }
        let response = req.send().await?;
        if response.status().is_server_error() || response.status().as_u16() == 429 {
            return response.error_for_status().map(|_| false);
        }
        Ok(response.status().is_success())
    }

    async fn ytdlp_playback(&self, video_id: &str, high: bool) -> Result<PlaybackData, String> {
        let cookie = self.it.cookie();
        let found = crate::ytdlp::find(video_id, high, cookie.as_deref()).await?;
        if !self.opens(&found.url, found.user_agent()).await.map_err(|e| e.to_string())? {
            return Err("yt-dlp's link was refused too".to_owned());
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        let headers = found.user_agent().map(|ua| ("User-Agent".to_owned(), ua.to_owned()));
        Ok(PlaybackData {
            video_id: video_id.to_owned(),
            itag: found.itag(),
            mpv_options: Vec::new(),
            headers: headers.into_iter().collect(),
            expires_in_seconds: found.expires_in(now),
            loudness_db: found.loudness,
            playback_ping: None,
            title: found.title,
            artists: None,
            duration: found.duration.map(|s| (s as i64).to_string()),
            thumbnail: None,
            is_video: None,
            stream_client: "yt-dlp".to_owned(),
            stream_url: found.url,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn build(
        &self,
        video_id: &str,
        format: &Format,
        url: String,
        expires: i64,
        client: &str,
        loudness: Option<f64>,
        main_resp: &Option<PlayerResponse>,
        ping: Option<PlaybackPing>,
        is_upload: bool,
    ) -> PlaybackData {
        let ua = self.clients.get(client).map(|c| c.user_agent.clone());
        let mut headers = std::collections::HashMap::new();
        if let Some(ua) = ua {
            headers.insert("User-Agent".to_owned(), ua);
        }
        if is_upload {
            if let Some(cookie) = self.it.cookie() {
                headers.insert("Cookie".to_owned(), cookie);
            }
        }
        let vd = main_resp.as_ref().and_then(|r| r.video_details.as_ref());
        tracing::info!(client, itag = format.itag, "resolved stream");
        PlaybackData {
            video_id: video_id.to_owned(),
            stream_url: url,
            itag: format.itag as i64,
            mpv_options: Vec::new(),
            headers,
            expires_in_seconds: expires,
            loudness_db: format.loudness_db.or(loudness),
            playback_ping: ping,
            title: vd.and_then(|v| v.title.clone()),
            artists: vd.and_then(|v| v.author.clone()),
            duration: vd.and_then(|v| v.length_seconds.clone()),
            thumbnail: main_resp.as_ref().and_then(best_thumbnail),
            is_video: vd.and_then(innertube::models::player::VideoDetails::is_music_video),
            stream_client: client.to_owned(),
        }
    }
}

fn others_first(last: isize) -> Vec<isize> {
    (0..=last).chain([-1]).collect()
}

fn is_high(f: &Format) -> bool {
    f.audio_quality.as_deref() == Some("AUDIO_QUALITY_HIGH")
}

fn better(a: &Format, b: Option<&Format>) -> bool {
    let Some(b) = b else { return true };
    let rank = |f: &Format| match f.audio_quality.as_deref() {
        Some("AUDIO_QUALITY_HIGH") => 3,
        Some("AUDIO_QUALITY_MEDIUM") => 2,
        Some("AUDIO_QUALITY_LOW") => 1,
        _ => 0u8,
    };
    let codec = |f: &Format| {
        if f.mime_type.contains("opus") {
            2
        } else if f.mime_type.contains("mp4a") {
            1
        } else {
            0u8
        }
    };
    (rank(a), a.audio_channels.unwrap_or(2), codec(a), a.bitrate)
        > (rank(b), b.audio_channels.unwrap_or(2), codec(b), b.bitrate)
}

fn main_loudness(resp: &PlayerResponse) -> Option<f64> {
    resp.player_config.as_ref().and_then(|c| c.audio_config.as_ref()).and_then(|a| a.loudness_db)
}

fn playback_ping(resp: &PlayerResponse, client: &str) -> Option<PlaybackPing> {
    resp.playback_tracking
        .as_ref()
        .and_then(|t| t.videostats_playback_url.as_ref())
        .and_then(|b| b.base_url.clone())
        .map(|url| PlaybackPing { url, client: client.to_owned() })
}

fn best_thumbnail(resp: &PlayerResponse) -> Option<String> {
    resp.video_details
        .as_ref()
        .and_then(|v| v.thumbnail.as_ref())
        .and_then(|t| t.thumbnails.last())
        .map(|t| t.url.clone())
}

pub(crate) fn transient_reqwest_error(error: &reqwest::Error) -> bool {
    error.is_timeout()
        || error.is_connect()
        || error.is_request()
        || error.status().is_some_and(|status| status.is_server_error() || status.as_u16() == 429)
}

fn transient_innertube_error(error: &innertube::Error) -> bool {
    matches!(error, innertube::Error::Http(error) if transient_reqwest_error(error))
}

fn transient_fallback_error(error: &innertube::FallbackError) -> bool {
    let message = error.to_string().to_ascii_lowercase();
    ["timeout", "timed out", "connection", "network", "dns", "socket"]
        .iter()
        .any(|needle| message.contains(needle))
}

#[cfg(test)]
mod tests {
    use super::ResolveError;

    #[test]
    fn transient_network_failure_is_not_treated_as_unavailable_media() {
        assert!(ResolveError::TransientNetwork("offline".into()).is_transient_network());
        assert!(!ResolveError::AllClientsFailed("unavailable track".into()).is_transient_network());
        assert!(!ResolveError::UploadUnavailable("upload".into()).is_transient_network());
    }
}
