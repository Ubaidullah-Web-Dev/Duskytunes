//! The daemon's end of its browser: `JsBridge` and `LoginFlow` over a `duskytunes-web` process that
//! is started on demand and leaves by itself when it has nothing left to do.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use duskytunes_core::host::{JsBridge, JsError, JsSession, LoginError, LoginFlow, LoginResult};
use duskytunes_protocol::web::{Ask, Told, What};
use parking_lot::Mutex;
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, oneshot};

#[derive(Clone, Default)]
pub struct Web {
    inner: Arc<Mutex<Inner>>,
}

#[derive(Default)]
struct Inner {
    /// Lines for the process there is, if one is up.
    to: Option<mpsc::UnboundedSender<String>>,
    waiting: HashMap<u64, oneshot::Sender<What>>,
    labels: HashSet<String>,
    /// Number of the current process, so a late message about an older one is ignored.
    round: u64,
}

static NEXT: AtomicU64 = AtomicU64::new(1);

/// Beside the daemon, as both are installed and built.
fn program() -> PathBuf {
    if let Some(p) = std::env::var_os("DUSKYTUNES_WEB") {
        return p.into();
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| Some(p.parent()?.join("duskytunes-web")))
        .filter(|p| p.exists())
        .unwrap_or_else(|| "duskytunes-web".into())
}

impl Web {
    /// Send one line, starting the browser if it is not there.
    fn send(&self, inner: &mut Inner, ask: &Ask) -> Result<(), String> {
        let line = serde_json::to_string(ask).map_err(|e| e.to_string())? + "\n";
        if let Some(to) = &inner.to {
            if to.send(line.clone()).is_ok() {
                return Ok(());
            }
        }
        let mut child = tokio::process::Command::new(program())
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("could not start duskytunes-web: {e}"))?;
        let (mut stdin, stdout) = child.stdin.take().zip(child.stdout.take()).ok_or("no pipes")?;
        let (to, mut lines) = mpsc::unbounded_channel::<String>();
        inner.round += 1;
        inner.labels.clear();
        let round = inner.round;
        let _ = to.send(line);
        inner.to = Some(to);
        tokio::spawn(async move {
            while let Some(line) = lines.recv().await {
                if stdin.write_all(line.as_bytes()).await.is_err() {
                    break;
                }
            }
        });
        let me = self.inner.clone();
        tokio::spawn(async move {
            let mut told = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = told.next_line().await {
                let Ok(Told { id, what }) = serde_json::from_str(&line) else { continue };
                if let Some(tx) = me.lock().waiting.remove(&id) {
                    let _ = tx.send(what);
                }
            }
            {
                let mut inner = me.lock();
                if inner.round == round {
                    inner.to = None;
                    inner.labels.clear();
                    // Dropping the sender tells everyone who is still waiting.
                    inner.waiting.clear();
                }
            }
            let _ = child.wait().await;
        });
        Ok(())
    }

    /// Ask and wait for the answer. `None` when the browser went away first.
    async fn ask(&self, ask: impl FnOnce(u64) -> Ask) -> Result<Option<What>, String> {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        {
            let mut inner = self.inner.lock();
            let ask = ask(id);
            let label = match &ask {
                Ask::Create { label, .. } => Some(label.clone()),
                _ => None,
            };
            self.send(&mut inner, &ask)?;
            inner.waiting.insert(id, tx);
            inner.labels.extend(label);
        }
        // If the caller gives up, remove its entry too.
        struct Forget<'a>(&'a Web, u64);
        impl Drop for Forget<'_> {
            fn drop(&mut self) {
                self.0.inner.lock().waiting.remove(&self.1);
            }
        }
        let _forget = Forget(self, id);
        Ok(rx.await.ok())
    }

    fn close(&self, label: &str) -> Option<oneshot::Receiver<What>> {
        let mut inner = self.inner.lock();
        inner.labels.remove(label);
        // No process, no page.
        let to = inner.to.clone()?;
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let line = serde_json::to_string(&Ask::Drop { id, label: label.to_owned() }).ok()?;
        to.send(line + "\n").ok()?;
        let (tx, rx) = oneshot::channel();
        inner.waiting.insert(id, tx);
        Some(rx)
    }
}

#[derive(Clone)]
struct Session {
    web: Web,
    label: String,
}

#[async_trait::async_trait]
impl JsBridge for Web {
    async fn create(
        &self,
        label: &str,
        harness_html: &str,
        init_script: &str,
    ) -> Result<Box<dyn JsSession>, JsError> {
        let init = format!(
            "window.__jserr=null;window.__slots={{}};\
             window.addEventListener('error',function(e){{window.__jserr=String((e&&e.message)||e);}});\
             window.onunhandledrejection=function(e){{window.__jserr=String((e.reason&&e.reason.message)||e.reason);}};\n{init_script}"
        );
        let built = |id| Ask::Create {
            id,
            label: label.to_owned(),
            html: harness_html.to_owned(),
            init: init.clone(),
        };
        // It may have been shutting down just as we asked, so try once more.
        if self.ask(built).await.map_err(JsError::Build)?.is_none()
            && self.ask(built).await.map_err(JsError::Build)?.is_none()
        {
            return Err(JsError::Build("duskytunes-web ended at once".into()));
        }
        let session = Session { web: self.clone(), label: label.to_owned() };
        let deadline = Instant::now() + Duration::from_secs(12);
        loop {
            let here = "location.protocol==='data:'".into();
            let up = session.eval_json(here, Duration::from_millis(800)).await;
            if matches!(up, Ok(Value::Bool(true))) {
                tracing::info!(label, "js bridge OK");
                return Ok(Box::new(session));
            }
            if Instant::now() >= deadline {
                session.destroy();
                return Err(JsError::Timeout(Duration::from_secs(12)));
            }
            tokio::time::sleep(Duration::from_millis(80)).await;
        }
    }

    async fn reclaim(&self, label: &str) {
        if let Some(done) = self.close(label) {
            let _ = tokio::time::timeout(Duration::from_secs(5), done).await;
        }
    }
}

#[async_trait::async_trait]
impl JsSession for Session {
    fn eval(&self, js: &str) -> Result<(), JsError> {
        let mut inner = self.web.inner.lock();
        if !inner.labels.contains(&self.label) {
            return Err(JsError::Gone(self.label.clone()));
        }
        let ask = Ask::Run { label: self.label.clone(), js: js.to_owned() };
        self.web.send(&mut inner, &ask).map_err(JsError::Eval)
    }

    async fn eval_json(&self, js: String, timeout: Duration) -> Result<Value, JsError> {
        if !self.exists() {
            return Err(JsError::Gone(self.label.clone()));
        }
        let asked = self.web.ask(|id| Ask::Eval { id, label: self.label.clone(), js });
        let told = tokio::time::timeout(timeout, asked)
            .await
            .map_err(|_| JsError::Timeout(timeout))?
            .map_err(JsError::Eval)?;
        match told {
            Some(What::Value(v)) => Ok(v),
            Some(What::Failed(e)) => Err(JsError::Eval(e)),
            _ => Err(JsError::Gone(self.label.clone())),
        }
    }

    async fn call_async(&self, expr: &str, timeout: Duration) -> Result<Value, JsError> {
        // The page stores its result, and we fetch it when it is ready.
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        self.eval(&format!(
            "(async()=>{{try{{window.__slots['{id}']={{ok:1,v:await ({expr})}};}}\
             catch(e){{window.__slots['{id}']={{ok:0,e:String((e&&e.message)||e)}};}}}})();"
        ))?;
        let deadline = Instant::now() + timeout;
        let slot = loop {
            match self
                .eval_json(format!("(window.__slots['{id}']||null)"), Duration::from_secs(3))
                .await
            {
                Ok(v) if !v.is_null() => break v,
                Err(JsError::Gone(l)) => return Err(JsError::Gone(l)),
                _ => {}
            }
            if let Ok(Value::String(msg)) =
                self.eval_json("window.__jserr||null".into(), Duration::from_secs(3)).await
            {
                return Err(JsError::BadEnvironment(msg));
            }
            if Instant::now() >= deadline {
                return Err(JsError::Timeout(timeout));
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        };
        let _ = self.eval(&format!("delete window.__slots['{id}'];"));
        if slot.get("ok").and_then(Value::as_i64) == Some(1) {
            Ok(slot.get("v").cloned().unwrap_or(Value::Null))
        } else {
            Err(JsError::Eval(
                slot.get("e").and_then(Value::as_str).unwrap_or("async call failed").to_owned(),
            ))
        }
    }

    fn exists(&self) -> bool {
        self.web.inner.lock().labels.contains(&self.label)
    }

    fn destroy(&self) {
        let _ = self.web.close(&self.label);
    }

    fn clone_session(&self) -> Box<dyn JsSession> {
        Box::new(self.clone())
    }
}

#[async_trait::async_trait]
impl LoginFlow for Web {
    async fn sign_in(&self) -> Result<LoginResult, LoginError> {
        match self.ask(|id| Ask::Login { id }).await.map_err(LoginError::Failed)? {
            Some(What::Cookies(cookies)) => Ok(LoginResult { cookies, authuser: 0 }),
            Some(What::Failed(e)) => Err(LoginError::Failed(e)),
            _ => Err(LoginError::Cancelled),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs a display and a built `duskytunes-web`, named by `DUSKYTUNES_WEB`:
    /// `cargo test -p duskytunesd -- --ignored js_round_trip`.
    #[tokio::test]
    #[ignore]
    async fn js_round_trip() {
        let web = Web::default();
        let page = "<!doctype html><html><body></body></html>";
        let s = web.create("t", page, "window.x=41;").await.unwrap();
        let brief = Duration::from_secs(3);
        assert_eq!(s.eval_json("window.x+1".into(), brief).await.unwrap(), Value::from(42));
        assert_eq!(s.call_async("Promise.resolve('ok')", brief).await.unwrap(), Value::from("ok"));
        assert!(matches!(s.eval_json("nope(".into(), brief).await, Err(JsError::Eval(_))));
        assert!(s.exists());
        s.destroy();
        assert!(!s.exists());
        assert!(matches!(s.eval_json("1".into(), brief).await, Err(JsError::Gone(_))));
        // It has quit by now and starts again when needed.
        tokio::time::sleep(Duration::from_secs(8)).await;
        assert!(web.inner.lock().to.is_none(), "still there with nothing to do");
        let s = web.create("t", page, "window.x=1;").await.unwrap();
        assert_eq!(s.eval_json("window.x".into(), brief).await.unwrap(), Value::from(1));
        web.reclaim("t").await;
        assert!(!s.exists());
    }

    #[tokio::test]
    async fn a_browser_that_is_not_there_is_an_error_not_a_wait() {
        let mut web = Web::default();
        // A process that exits at once covers every way starting it can fail.
        std::env::set_var("DUSKYTUNES_WEB", "/bin/true");
        let made = tokio::time::timeout(Duration::from_secs(5), web.create("t", "", "")).await;
        assert!(matches!(made, Ok(Err(JsError::Build(_)))), "{:?}", made.map(|m| m.err()));
        std::env::remove_var("DUSKYTUNES_WEB");
        web = Web::default();
        web.reclaim("t").await;
    }
}
