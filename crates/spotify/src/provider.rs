//! Adapted from nolight132/sonora `spotify/mod.rs` (GPL-3.0-or-later).

use std::path::PathBuf;

use anyhow::Result;

use crate::Client;
use crate::auth::{self, AuthConfig};
use crate::credentials;

#[derive(Clone, Debug)]
pub struct SpotifyConfig {
    pub client_id: String,
    pub redirect_uri: String,
}

impl Default for SpotifyConfig {
    fn default() -> Self {
        Self {
            client_id: auth::DEFAULT_CLIENT_ID.to_owned(),
            redirect_uri: auth::DEFAULT_REDIRECT_URI.to_owned(),
        }
    }
}

pub struct SpotifyProvider {
    auth: AuthConfig,
}

impl SpotifyProvider {
    pub fn new(data_dir: PathBuf) -> Self {
        Self::with_config(data_dir, SpotifyConfig::default())
    }

    pub fn with_config(data_dir: PathBuf, config: SpotifyConfig) -> Self {
        let cache_dir = data_dir.join("spotify");
        credentials::set_root(cache_dir.clone());
        Self {
            auth: AuthConfig {
                client_id: config.client_id,
                redirect_uri: config.redirect_uri,
                cache_dir,
            },
        }
    }

    pub fn stored(&self) -> bool {
        self.auth.file().exists()
    }

    pub async fn restore(&self) -> Result<Option<Client>> {
        match auth::restore(&self.auth).await? {
            Some((session, premium)) => Ok(Some(Client::new(session, premium)?)),
            None => Ok(None),
        }
    }

    pub async fn sign_in<F>(&self, on_url: F) -> Result<Client>
    where
        F: FnOnce(String) + Send + 'static,
    {
        let (session, premium) = auth::sign_in(&self.auth, on_url).await?;
        Client::new(session, premium)
    }

    pub fn sign_out(&self) {
        auth::forget(&self.auth);
    }
}
