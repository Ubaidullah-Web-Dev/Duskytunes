//! Duskytunes playback core. Everything that is not a window lives here; the host (Tauri today, the
//! daemon tomorrow) supplies the three traits in [`host`].
pub mod host;

mod align;
pub mod cipher;
pub mod db;
pub mod discord;
pub mod files;
pub mod http;
pub mod lastfm;
pub mod listentogether;
pub mod local;
pub mod lyrics;
pub mod media;
pub mod orchestrator;
pub mod potoken;
pub mod radio;
pub mod romanize;
pub mod saved;
pub mod session;
pub mod soloist;
pub mod soundcloud_bridge;
pub mod sponsorblock;
pub mod spotify;
pub mod spotify_bridge;
pub mod state;
pub mod tidal_bridge;
pub mod update;
pub mod video;
mod ytdlp;
