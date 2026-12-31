use std::path::PathBuf;
use std::time::Duration;

use serde_json::Value;

pub trait EventSink: Send + Sync + 'static {
    fn emit(&self, event: &'static str, payload: Value);
}

#[derive(Debug, thiserror::Error)]
pub enum JsError {
    #[error("js session '{0}' does not exist")]
    Gone(String),
    #[error("js eval failed: {0}")]
    Eval(String),
    #[error("timed out after {0:?}")]
    Timeout(Duration),
    #[error("js environment reported an error: {0}")]
    BadEnvironment(String),
    #[error("js environment build failed: {0}")]
    Build(String),
}

#[async_trait::async_trait]
pub trait JsBridge: Send + Sync + 'static {
    async fn create(
        &self,
        label: &str,
        harness_html: &str,
        init_script: &str,
    ) -> Result<Box<dyn JsSession>, JsError>;

    async fn reclaim(&self, label: &str);
}

#[async_trait::async_trait]
pub trait JsSession: Send + Sync {
    fn eval(&self, js: &str) -> Result<(), JsError>;
    async fn eval_json(&self, js: String, timeout: Duration) -> Result<Value, JsError>;
    async fn call_async(&self, expr: &str, timeout: Duration) -> Result<Value, JsError>;
    fn exists(&self) -> bool;
    fn destroy(&self);
    fn clone_session(&self) -> Box<dyn JsSession>;
}

#[derive(Debug, Clone)]
pub struct LoginResult {
    pub cookies: Vec<(String, String)>,
    pub authuser: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum LoginError {
    #[error("sign-in was cancelled")]
    Cancelled,
    #[error("sign-in failed: {0}")]
    Failed(String),
}

#[async_trait::async_trait]
pub trait LoginFlow: Send + Sync + 'static {
    async fn sign_in(&self) -> Result<LoginResult, LoginError>;
}

#[derive(Debug, Clone)]
pub struct Paths {
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
}

impl Paths {
    pub fn covers_dir(&self) -> PathBuf {
        self.data_dir.join("covers")
    }
    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("duskytunes.db")
    }
}

#[cfg(test)]
pub mod test_support {
    use super::*;
    use parking_lot::Mutex;

    #[derive(Default)]
    pub struct RecordingSink {
        pub events: Mutex<Vec<(&'static str, Value)>>,
    }

    impl EventSink for RecordingSink {
        fn emit(&self, event: &'static str, payload: Value) {
            self.events.lock().push((event, payload));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::RecordingSink;
    use super::*;

    #[test]
    fn recording_sink_keeps_order() {
        let sink = RecordingSink::default();
        sink.emit("playback-state", Value::String("playing".into()));
        sink.emit("position", serde_json::json!({ "position": 1.5 }));
        let events = sink.events.lock();
        assert_eq!(events[0].0, "playback-state");
        assert_eq!(events[1].1["position"], 1.5);
    }

    #[test]
    fn paths_derive_children() {
        let p = Paths { data_dir: "/d".into(), cache_dir: "/c".into() };
        assert_eq!(p.covers_dir(), PathBuf::from("/d/covers"));
        assert_eq!(p.db_path(), PathBuf::from("/d/duskytunes.db"));
    }
}
