mod auth;
mod client;
mod models;
mod stream;

pub use auth::{
    Credentials, DeviceLogin, Entitlement, PkceChallenge, TidalAuth, DEVICE_AUTH_URL,
    PKCE_AUTH_URL, SCOPE, TOKEN_URL,
};
pub use client::Tidal;
pub use models::{cover_url, Album, Artist, Favourite, Page, Playlist, SearchResults, Track};
pub use stream::{Quality, Source, Stream};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("tidal request failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("tidal sent json that did not parse: {0}")]
    Json(#[from] serde_json::Error),
    #[error("tidal answered {status} for {url}")]
    Api { status: u16, url: String },
    #[error("no tidal client credentials configured for the {0} flow")]
    NoCredentials(&'static str),
    #[error("not signed in to tidal")]
    SignedOut,
    #[error("tidal returned a protected asset ({0}); this build does not play protected streams")]
    Protected(String),
    #[error("tidal returned a {0} asset instead of the full track")]
    Preview(String),
    #[error("tidal manifest could not be read: {0}")]
    Manifest(String),
    #[error("waiting for the tidal device login to be approved")]
    Pending,
    #[error("the tidal device login expired before it was approved")]
    LoginExpired,
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
