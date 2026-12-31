//! Spotify provider state, held for the daemon.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use duskytunes_spotify::{Client, SpotifyProvider};
use tokio::sync::RwLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Youtube,
    Spotify,
    Soundcloud,
    Tidal,
}

impl Provider {
    pub fn as_str(self) -> &'static str {
        match self {
            Provider::Youtube => "youtube",
            Provider::Spotify => "spotify",
            Provider::Soundcloud => "soundcloud",
            Provider::Tidal => "tidal",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "youtube" => Some(Provider::Youtube),
            "spotify" => Some(Provider::Spotify),
            "soundcloud" => Some(Provider::Soundcloud),
            "tidal" => Some(Provider::Tidal),
            _ => None,
        }
    }
}

pub const SPOTIFY_TRACK_PREFIX: &str = "spotify:track:";

pub fn is_spotify_id(id: &str) -> bool {
    id.starts_with("spotify:")
}

pub fn spotify_track_id(id: &str) -> Option<&str> {
    id.strip_prefix(SPOTIFY_TRACK_PREFIX).filter(|s| !s.is_empty())
}

pub const SC_TRACK_PREFIX: &str = "sc:track:";
pub const SC_USER_PREFIX: &str = "sc:user:";
pub const SC_PLAYLIST_PREFIX: &str = "sc:playlist:";
pub const SC_SYSTEM_PREFIX: &str = "sc:system:";

pub fn is_sc_id(id: &str) -> bool {
    id.starts_with("sc:")
}

pub fn sc_track_id(id: &str) -> Option<u64> {
    id.strip_prefix(SC_TRACK_PREFIX)?.parse().ok()
}

pub fn sc_user_id(id: &str) -> Option<u64> {
    id.strip_prefix(SC_USER_PREFIX)?.parse().ok()
}

pub fn sc_playlist_id(id: &str) -> Option<u64> {
    id.strip_prefix(SC_PLAYLIST_PREFIX)?.parse().ok()
}

pub fn sc_system_id(id: &str) -> Option<&str> {
    id.strip_prefix(SC_SYSTEM_PREFIX).filter(|s| !s.is_empty())
}

pub const TIDAL_TRACK_PREFIX: &str = "tidal:track:";
pub const TIDAL_ARTIST_PREFIX: &str = "tidal:artist:";
pub const TIDAL_ALBUM_PREFIX: &str = "tidal:album:";
pub const TIDAL_PLAYLIST_PREFIX: &str = "tidal:playlist:";

pub fn is_tidal_id(id: &str) -> bool {
    id.starts_with("tidal:")
}

pub fn tidal_track_id(id: &str) -> Option<u64> {
    id.strip_prefix(TIDAL_TRACK_PREFIX)?.parse().ok()
}

pub fn tidal_artist_id(id: &str) -> Option<u64> {
    id.strip_prefix(TIDAL_ARTIST_PREFIX)?.parse().ok()
}

pub fn tidal_album_id(id: &str) -> Option<u64> {
    id.strip_prefix(TIDAL_ALBUM_PREFIX)?.parse().ok()
}

pub fn tidal_playlist_id(id: &str) -> Option<&str> {
    id.strip_prefix(TIDAL_PLAYLIST_PREFIX).filter(|s| !s.is_empty())
}

const RECOVERY_COOLDOWN: std::time::Duration = std::time::Duration::from_secs(2);

pub struct SpotifyState {
    provider: SpotifyProvider,
    client: RwLock<Option<Arc<Client>>>,
    last_recovery: parking_lot::Mutex<Option<std::time::Instant>>,
    refused: std::sync::atomic::AtomicBool,
    recover_lock: tokio::sync::Mutex<()>,
    selected: parking_lot::RwLock<Provider>,
    premium: std::sync::atomic::AtomicBool,
}

impl SpotifyState {
    pub fn new(data_dir: PathBuf, selected: Provider) -> Self {
        Self {
            provider: SpotifyProvider::new(data_dir),
            client: RwLock::new(None),
            last_recovery: parking_lot::Mutex::new(None),
            refused: std::sync::atomic::AtomicBool::new(false),
            recover_lock: tokio::sync::Mutex::new(()),
            selected: parking_lot::RwLock::new(selected),
            premium: std::sync::atomic::AtomicBool::new(false),
        }
    }

    pub fn selected(&self) -> Provider {
        *self.selected.read()
    }

    pub fn premium(&self) -> bool {
        self.premium.load(std::sync::atomic::Ordering::Relaxed)
    }
    pub fn pipes(&self, id: &str) -> bool {
        is_spotify_id(id) && self.premium()
    }
    async fn hold(&self, client: Client) {
        self.premium.store(client.premium(), std::sync::atomic::Ordering::Relaxed);
        *self.client.write().await = Some(Arc::new(client));
    }

    pub fn select(&self, p: Provider) {
        *self.selected.write() = p;
    }

    pub async fn browsing_spotify(&self) -> bool {
        self.selected() == Provider::Spotify && self.status().await
    }

    pub fn browsing_soundcloud(&self) -> bool {
        self.selected() == Provider::Soundcloud
    }

    pub fn browsing_tidal(&self) -> bool {
        self.selected() == Provider::Tidal
    }

    pub fn stored(&self) -> bool {
        self.provider.stored()
    }

    pub async fn status(&self) -> bool {
        self.client().await.is_some()
    }

    pub async fn client(&self) -> Option<Arc<Client>> {
        if let Some(client) = self.live_client().await {
            return Some(client);
        }
        if !self.provider.stored()
            || self.refused.load(std::sync::atomic::Ordering::Relaxed)
            || !self.may_recover()
        {
            return None;
        }
        match self.restore().await {
            Ok(true) => {
                tracing::info!("spotify: recovered the cached session on demand");
                self.live_client().await
            }
            Ok(false) => None,
            Err(e) => {
                tracing::warn!(error = %e, "spotify: on-demand session recovery failed");
                None
            }
        }
    }

    fn may_recover(&self) -> bool {
        let mut last = self.last_recovery.lock();
        if matches!(*last, Some(at) if at.elapsed() < RECOVERY_COOLDOWN) {
            return false;
        }
        *last = Some(std::time::Instant::now());
        true
    }

    async fn live_client(&self) -> Option<Arc<Client>> {
        let live = {
            let guard = self.client.read().await;
            match guard.as_ref() {
                Some(c) if c.alive() => Some(Arc::clone(c)),
                Some(_) => None,
                None => return None,
            }
        };
        if live.is_none() {
            let dead = self.client.write().await.take();
            if dead.is_some() {
                tracing::warn!("spotify: the session was invalidated; treating as signed out");
            }
        }
        live
    }

    pub async fn restore(&self) -> Result<bool> {
        let _guard = self.recover_lock.lock().await;
        self.restore_locked().await
    }

    async fn restore_locked(&self) -> Result<bool> {
        if self.live_client().await.is_some() {
            return Ok(true);
        }
        let restored = self.provider.restore().await.inspect_err(|e| {
            if retry_cannot_fix(e) {
                self.refused.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        })?;
        match restored {
            Some(client) => {
                self.hold(client).await;
                Ok(true)
            }
            None => Ok(false),
        }
    }

    pub async fn sign_in<F>(&self, on_url: F) -> Result<()>
    where
        F: FnOnce(String) + Send + 'static,
    {
        let client = self.provider.sign_in(on_url).await?;
        self.hold(client).await;
        *self.last_recovery.lock() = None;
        self.refused.store(false, std::sync::atomic::Ordering::Relaxed);
        Ok(())
    }

    pub async fn sign_out(&self) {
        self.provider.sign_out();
        *self.client.write().await = None;
        self.premium.store(false, std::sync::atomic::Ordering::Relaxed);
        *self.last_recovery.lock() = None;
        self.refused.store(false, std::sync::atomic::Ordering::Relaxed);
    }
}

fn retry_cannot_fix(e: &anyhow::Error) -> bool {
    use duskytunes_spotify::{SignInFailure, SignInProblem};
    matches!(
        e.downcast_ref::<SignInFailure>(),
        Some(SignInFailure(
            SignInProblem::Premium | SignInProblem::Region | SignInProblem::Credentials
        ))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_spent_recovery_re_arms_after_the_cooldown() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("spotify");
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(cache.join("credentials.json"), b"{").unwrap();

        let state = SpotifyState::new(dir.path().to_path_buf(), Provider::Spotify);
        assert!(state.stored());
        assert!(state.client().await.is_none());
        assert!(!state.may_recover());

        *state.last_recovery.lock() = Some(std::time::Instant::now() - RECOVERY_COOLDOWN);
        assert!(state.may_recover());
    }

    #[test]
    fn only_account_refusals_stop_recovery() {
        use duskytunes_spotify::{SignInFailure, SignInProblem};
        let refused = |p| retry_cannot_fix(&anyhow::Error::new(SignInFailure(p)));

        assert!(refused(SignInProblem::Premium));
        assert!(refused(SignInProblem::Region));
        assert!(refused(SignInProblem::Credentials));
        assert!(!refused(SignInProblem::Network));
        assert!(!refused(SignInProblem::Refused));
        assert!(!retry_cannot_fix(&anyhow::anyhow!("Connection to server closed")));
    }
}
