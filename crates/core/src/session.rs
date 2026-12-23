//! Applying the host's [`LoginResult`].
//!
//! The visible Google sign-in window itself lives in the host (`duskytunes-web`), because it needs
//! a real browser surface; it hands its harvested cookies back through
//! [`crate::host::LoginFlow`] and this module applies them through the same cookie path as before.

use std::sync::Arc;

use crate::host::{LoginError, LoginResult};
use crate::state::{AppState, SignInOutcome};

impl AppState {
    /// Run the host's interactive sign-in and apply the result exactly as the old login webview
    /// did: the host harvests the cookies, then they flow through the same cookie path, emitting
    /// `login-done` / `account-selection-required` / `login-error`. Sign-in completes
    /// asynchronously; the UI learns via those events.
    pub async fn sign_in(self: &Arc<Self>) {
        match self.login.sign_in().await {
            Ok(result) => self.apply_login(result).await,
            // A closed window is a silent no-op, matching the old fire-and-forget flow.
            Err(LoginError::Cancelled) => {}
            Err(e) => self.emit("login-error", e.to_string()),
        }
    }

    async fn apply_login(&self, result: LoginResult) {
        // The host hands back the `.youtube.com` jar as `name=value` pairs; rebuild the Cookie
        // header the cookie path expects (sorted, so it is byte-identical to the old flow).
        let header =
            result.cookies.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
        match self.apply_cookie(header).await {
            Ok(SignInOutcome::Complete) => self.emit("login-done", ()),
            // The authenticated cookie is saved, but the account stays deliberately unfinished
            // until the main-window picker selects a server-issued delegated identity.
            Ok(SignInOutcome::SelectionRequired) => {}
            Err(e) => self.emit("login-error", e),
        }
    }
}
