pub mod shed;
pub mod web;
pub mod wire;

pub use wire::{ErrorBody, Event, Incoming, Outgoing, Request, Response, PROTOCOL_VERSION};

use std::path::PathBuf;

pub fn socket_path() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join(format!("duskytunes-{}", user_id())));
    dir.join("duskytunes").join("duskytunesd.sock")
}

fn user_id() -> u32 {
    // SAFETY: always succeeds and touches no memory.
    unsafe { libc::getuid() }
}
