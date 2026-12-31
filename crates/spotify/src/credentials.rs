use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub(crate) const FILE: &str = "credentials.json";
pub(crate) const DEVICE_FILE: &str = "device.id";

static ROOT: OnceLock<PathBuf> = OnceLock::new();

pub(crate) fn set_root(dir: PathBuf) {
    let _ = ROOT.set(dir);
}

pub(crate) fn root() -> PathBuf {
    ROOT.get().cloned().unwrap_or_else(|| std::env::temp_dir().join("duskytunes-spotify"))
}

pub(crate) fn secure(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        if let Err(error) = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
            && error.kind() != std::io::ErrorKind::NotFound
        {
            log::warn!("credentials: cannot restrict {}: {error}", path.display());
        }
    }
    #[cfg(not(unix))]
    let _ = path;
}

pub(crate) fn remove(path: &Path) {
    if let Err(error) = std::fs::remove_file(path)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        log::warn!("credentials: cannot remove {}: {error}", path.display());
    }
}
