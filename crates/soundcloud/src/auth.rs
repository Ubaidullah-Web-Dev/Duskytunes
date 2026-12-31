use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use serde::{Deserialize, Serialize};

pub const REFRESH_URL: &str = "https://soundcloud.com/n/api/refresh-token";

const EXPIRY_MARGIN_SECS: i64 = 60;
const UNKNOWN_LIFETIME_SECS: i64 = 3600;
const FALLBACK_CLIENT_ID: &str = "3uJIGBRwdofKn6QKzONvDxUM1Vs4bTv9";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoundcloudAuth {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub client_id: String,
    pub expires_at: i64,
    pub connect_session: Option<String>,
    #[serde(default)]
    pub username: Option<String>,
}

impl SoundcloudAuth {
    pub fn from_access_token(
        access_token: String,
        refresh_token: Option<String>,
        connect_session: Option<String>,
    ) -> Option<Self> {
        if access_token.trim().is_empty() {
            return None;
        }
        let claims = decode_jwt_claims(&access_token);
        let now = now_secs();
        let expires_at = claims.as_ref().and_then(|c| c.exp).unwrap_or(now + UNKNOWN_LIFETIME_SECS);
        let client_id = claims
            .as_ref()
            .and_then(|c| c.client_id.clone())
            .unwrap_or_else(|| FALLBACK_CLIENT_ID.to_string());
        Some(SoundcloudAuth {
            access_token,
            refresh_token,
            client_id,
            expires_at,
            connect_session,
            username: None,
        })
    }

    pub fn is_expired(&self, now: i64) -> bool {
        self.expires_at <= now + EXPIRY_MARGIN_SECS
    }

    pub fn refresh_cookie(&self) -> Option<String> {
        let session = self.connect_session.as_deref()?;
        let mut cookie = format!("connect_session={session}");
        if let Some(rt) = &self.refresh_token {
            cookie.push_str(&format!("; oauth_refresh_token={rt}"));
        }
        Some(cookie)
    }
}

#[derive(Deserialize)]
struct JwtClaims {
    exp: Option<i64>,
    #[serde(alias = "client_id", alias = "azp")]
    client_id: Option<String>,
}

fn decode_jwt_claims(token: &str) -> Option<JwtClaims> {
    let payload = token.split('.').nth(1)?;
    let bytes = base64::prelude::BASE64_URL_SAFE_NO_PAD
        .decode(payload.trim_end_matches('='))
        .or_else(|_| base64::prelude::BASE64_URL_SAFE.decode(payload))
        .ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn now_secs() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

#[derive(Deserialize)]
pub struct RefreshResponse {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_in: Option<i64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_jwt(payload: serde_json::Value) -> String {
        let enc = |bytes: &[u8]| {
            base64::prelude::BASE64_URL_SAFE_NO_PAD.encode(bytes).trim_end_matches('=').to_string()
        };
        format!("{}.{}.sig", enc(b"{\"alg\":\"none\"}"), enc(payload.to_string().as_bytes()))
    }

    #[test]
    fn reads_expiry_and_client_id_from_the_jwt() {
        let auth = SoundcloudAuth::from_access_token(
            fake_jwt(serde_json::json!({"exp": 5_000_000_i64, "client_id": "abc123"})),
            None,
            None,
        )
        .unwrap();
        assert_eq!(auth.expires_at, 5_000_000);
        assert_eq!(auth.client_id, "abc123");
        assert!(auth.is_expired(5_000_000 - 30));
        assert!(!auth.is_expired(5_000_000 - 3600));
    }

    #[test]
    fn an_unparseable_token_still_authenticates_with_a_fallback_lifetime() {
        let now = now_secs();
        let auth = SoundcloudAuth::from_access_token("not-a-jwt".into(), None, Some("sess".into()))
            .unwrap();
        assert!(auth.expires_at > now);
        assert_eq!(auth.client_id, FALLBACK_CLIENT_ID);
        assert_eq!(
            auth.refresh_cookie().as_deref(),
            Some("connect_session=sess"),
            "the refresh call authenticates with the session cookie"
        );
    }

    #[test]
    fn an_empty_token_is_no_auth() {
        assert!(SoundcloudAuth::from_access_token("  ".into(), None, None).is_none());
    }

    #[test]
    fn a_blob_without_a_username_round_trips() {
        let auth =
            SoundcloudAuth::from_access_token("not-a-jwt".into(), Some("rt".into()), None).unwrap();
        let json = serde_json::to_string(&auth).unwrap();
        let back: SoundcloudAuth = serde_json::from_str(&json).unwrap();
        assert_eq!(back, auth);
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let mut obj = v.as_object().unwrap().clone();
        obj.remove("username");
        let old: SoundcloudAuth = serde_json::from_value(serde_json::Value::Object(obj)).unwrap();
        assert_eq!(old.username, None);
    }
}
