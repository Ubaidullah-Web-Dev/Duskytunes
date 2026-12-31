//! Duskytunes Spotify provider. Lifted from nolight132/sonora (`crates/music/src/spotify`,
//! GPL-3.0-or-later), commit 695242e, and rewired for Duskytunes.

pub mod credentials;
pub mod models;

mod albums;
mod artists;
mod auth;
mod client;
mod collection;
mod collection2;
mod lyrics;
mod pathfinder;
mod pb;
mod playlists;
mod profiles;
mod provider;
mod radio;
mod search;
mod stream;
mod wire;

pub use auth::{SignInFailure, SignInProblem};
pub use client::{Client, SearchResults};
pub use models::*;
pub use provider::{SpotifyConfig, SpotifyProvider};
pub use stream::{StreamEvent, StreamHandle};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKind {
    Track,
    Album,
    Artist,
    Playlist,
}

pub fn distinct_covers(tracks: &[models::Track], wanted: usize) -> Vec<String> {
    let mut covers: Vec<String> = Vec::with_capacity(wanted);
    for cover in tracks.iter().filter_map(|track| track.cover.as_deref()) {
        if covers.len() == wanted {
            break;
        }
        if !covers.iter().any(|kept| kept == cover) {
            covers.push(cover.to_owned());
        }
    }

    covers
}
