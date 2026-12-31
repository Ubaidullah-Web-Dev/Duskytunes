//! YouTube client identities, copied from Metrolist's `YouTubeClient.kt` into `clients.json`.

use std::collections::HashMap;

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YouTubeClient {
    pub client_name: String,
    pub client_version: String,
    pub client_id: String,
    pub user_agent: String,

    #[serde(default)]
    pub os_name: Option<String>,
    #[serde(default)]
    pub os_version: Option<String>,
    #[serde(default)]
    pub device_make: Option<String>,
    #[serde(default)]
    pub device_model: Option<String>,
    #[serde(default)]
    pub android_sdk_version: Option<String>,
    #[serde(default)]
    pub build_id: Option<String>,
    #[serde(default)]
    pub cronet_version: Option<String>,
    #[serde(default)]
    pub package_name: Option<String>,
    #[serde(default)]
    pub friendly_name: Option<String>,

    #[serde(default)]
    pub login_supported: bool,
    #[serde(default)]
    pub login_required: bool,
    #[serde(default)]
    pub use_signature_timestamp: bool,
    #[serde(default)]
    pub is_embedded: bool,
    #[serde(default)]
    pub use_web_po_tokens: bool,
}

const BUNDLED: &str = include_str!("../clients.json");

#[derive(Debug, Clone)]
pub struct Clients(HashMap<String, YouTubeClient>);

impl Clients {
    pub fn bundled() -> Self {
        Clients(serde_json::from_str(BUNDLED).expect("bundled clients.json is valid"))
    }

    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        Ok(Clients(serde_json::from_str(json)?))
    }

    pub fn get(&self, key: &str) -> Option<&YouTubeClient> {
        self.0.get(key)
    }
}

pub const MAIN_CLIENT: &str = "WEB_REMIX";

/// Registry keys for the stream fallback order tried after MAIN_CLIENT. Direct-URL clients — no
/// cipher, no PoToken — so they always play even when the cipher/PoToken webviews are
/// unavailable (graceful degradation).
pub const STREAM_FALLBACK_ORDER: [&str; 3] =
    ["VISIONOS", "ANDROID_VR_1_65_10", "ANDROID_VR_1_43_32"];

pub const UPLOAD_FALLBACK_ORDER: [&str; 2] = ["TVHTML5", "WEB_CREATOR"];

pub const METADATA_CLIENT: &str = "WEB_REMIX";

pub const LYRICS_TIMED_CLIENT: &str = "IOS_MUSIC";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_clients_parse() {
        let clients = Clients::bundled();
        for key in STREAM_FALLBACK_ORDER {
            assert!(clients.get(key).is_some(), "missing stream client {key}");
        }
        for key in UPLOAD_FALLBACK_ORDER {
            let client = clients.get(key).unwrap_or_else(|| panic!("missing upload client {key}"));
            assert!(client.login_supported, "upload client {key} is anonymous");
        }
        assert!(clients.get(METADATA_CLIENT).is_some());
        assert!(clients.get(LYRICS_TIMED_CLIENT).is_some());
    }

    #[test]
    fn client_numeric_ids_are_strings() {
        let c = Clients::bundled();
        assert_eq!(c.get("WEB_REMIX").unwrap().client_id, "67");
        assert_eq!(c.get("VISIONOS").unwrap().client_id, "101");
        assert_eq!(c.get("ANDROID_VR_1_43_32").unwrap().client_id, "28");
        assert_eq!(c.get("ANDROID_VR_1_65_10").unwrap().client_id, "28");
    }

    /// IOS only serves bounded-Range requests, which mpv never makes — it must never be a
    /// stream client (see STREAM_FALLBACK_ORDER).
    #[test]
    fn ios_is_not_a_stream_client() {
        assert!(!STREAM_FALLBACK_ORDER.contains(&"IOS"));
    }
}
