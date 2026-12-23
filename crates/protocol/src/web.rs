//! What the daemon and its browser (`duskytunes-web`) say to each other: a JSON object a line, over
//! the browser's stdin and stdout. The browser is a process of its own because the engine alone
//! costs more memory than the rest of Duskytunes, and is needed for seconds at a time.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// To the browser. Those with an `id` are answered.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Ask {
    /// Build a hidden page under `label`.
    Create { id: u64, label: String, html: String, init: String },
    /// Run a script and forget about it.
    Run { label: String, js: String },
    /// Run a script and answer with its value.
    Eval { id: u64, label: String, js: String },
    /// Take a page down.
    Drop { id: u64, label: String },
    /// Open the sign-in window; answered when it closes.
    Login { id: u64 },
}

/// From the browser.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Told {
    pub id: u64,
    #[serde(flatten)]
    pub what: What,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    Value(Value),
    /// There is no such page.
    Gone,
    Failed(String),
    /// The sign-in window was closed.
    Cancelled,
    /// YouTube's cookies after signing in.
    Cookies(Vec<(String, String)>),
}

/// Where the sign-in begins. It returns to music.youtube.com, which is how it is known to be done.
pub const LOGIN_URL: &str =
    "https://accounts.google.com/ServiceLogin?service=youtube&continue=https://music.youtube.com/";

/// The only places the sign-in window goes: Google and YouTube over https, so that a phishing
/// redirect can never keep it.
pub fn allowed_in_login(scheme: &str, host: Option<&str>) -> bool {
    let Some(host) = host else { return false };
    scheme == "https"
        && ["google.com", "youtube.com"]
            .iter()
            .any(|d| host == *d || host.strip_suffix(d).is_some_and(|h| h.ends_with('.')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wire_reads_back() {
        let ask = Ask::Eval { id: 7, label: "cipher".into(), js: "1\n+1".into() };
        let line = serde_json::to_string(&ask).unwrap();
        assert!(!line.contains('\n') && line.contains(r#""do":"eval""#));
        assert_eq!(serde_json::from_str::<Ask>(&line).unwrap(), ask);
        for what in [What::Gone, What::Value(Value::Null), What::Failed("no".into())] {
            let told = Told { id: 1, what };
            let line = serde_json::to_string(&told).unwrap();
            assert_eq!(serde_json::from_str::<Told>(&line).unwrap(), told, "{line}");
        }
    }

    #[test]
    fn sign_in_stays_with_google() {
        assert!(allowed_in_login("https", Some("accounts.google.com")));
        assert!(allowed_in_login("https", Some("youtube.com")));
        assert!(!allowed_in_login("http", Some("accounts.google.com")));
        assert!(!allowed_in_login("https", Some("notgoogle.com")));
        assert!(!allowed_in_login("https", Some("google.com.evil.example")));
        assert!(!allowed_in_login("https", None));
    }
}
