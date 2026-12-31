use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Ask {
    Create { id: u64, label: String, html: String, init: String },
    Run { label: String, js: String },
    Eval { id: u64, label: String, js: String },
    Drop { id: u64, label: String },
    Login { id: u64 },
}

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
    Gone,
    Failed(String),
    Cancelled,
    Cookies(Vec<(String, String)>),
}

pub const LOGIN_URL: &str =
    "https://accounts.google.com/ServiceLogin?service=youtube&continue=https://music.youtube.com/";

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
