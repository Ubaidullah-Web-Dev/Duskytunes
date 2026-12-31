use std::sync::Arc;

use crate::host::{LoginError, LoginResult};
use crate::state::{AppState, SignInOutcome};

impl AppState {
    pub async fn sign_in(self: &Arc<Self>) {
        match self.login.sign_in().await {
            Ok(result) => self.apply_login(result).await,
            Err(LoginError::Cancelled) => {}
            Err(e) => self.emit("login-error", e.to_string()),
        }
    }

    async fn apply_login(&self, result: LoginResult) {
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
