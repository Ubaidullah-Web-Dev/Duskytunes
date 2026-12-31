mod config;
mod extractor;
mod fetcher;

pub use config::PlayerConfigStore;

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::Value;
use tokio::sync::Mutex;

use crate::host::{JsBridge, JsSession};
use fetcher::PlayerJsFetcher;

const CIPHER_LABEL: &str = "duskytunes-cipher";
const CALL_TIMEOUT: Duration = Duration::from_secs(5);
const LOAD_TIMEOUT: Duration = Duration::from_secs(15);

const HARNESS: &str = "<!doctype html><html><head><meta charset=utf-8></head><body>\
<script>window._yt_player=window._yt_player||{};</script></body></html>";

const DISCOVERY_JS: &str = r#"(function(){
  var t="grut12Abc_-";
  function ok(s){return typeof s==='string'&&/^[A-Za-z0-9_-]+$/.test(s)&&s!==t;}
  window.__n_ok=false;
  window.__sig_ok=false;
  try{window.__n_ok=(typeof window._nTransformFunc==='function'&&ok(window._nTransformFunc(t)));}catch(e){}
  try{window.__sig_ok=(typeof window._cipherSigFunc==='function'&&typeof window._cipherSigFunc(t)==='string');}catch(e){}
  window.__cipher_loaded=true;
})();"#;

#[derive(Default)]
struct Inner {
    bridge: Option<Box<dyn JsSession>>,
    sts: Option<i32>,
    sts_of: (String, u64),
    built_epoch: u64,
    n_available: bool,
    sig_available: bool,
    analyzed: bool,
    last_used: Option<Instant>,
}

pub struct CipherDeobfuscator {
    js: Arc<dyn JsBridge>,
    fetcher: PlayerJsFetcher,
    config: Arc<PlayerConfigStore>,
    inner: Mutex<Inner>,
}

impl CipherDeobfuscator {
    pub fn new(js: Arc<dyn JsBridge>, app_data_dir: &Path, config: Arc<PlayerConfigStore>) -> Self {
        CipherDeobfuscator {
            fetcher: PlayerJsFetcher::new(app_data_dir),
            config,
            inner: Mutex::new(Inner::default()),
            js,
        }
    }

    pub async fn signature_timestamp(&self) -> Option<i32> {
        let hash = self.fetcher.current_hash().await.ok()?;
        let of = (hash, self.config.config_epoch());
        {
            let inner = self.inner.lock().await;
            if inner.sts.is_some() && inner.sts_of == of {
                return inner.sts;
            }
        }
        let known = self.config.get(&of.0);
        if known.is_none() {
            let config = self.config.clone();
            tokio::spawn(async move {
                config.force_refresh().await;
            });
        }
        let sts = match known.and_then(|c| c.sts) {
            Some(sts) => Some(sts),
            None => extractor::extract_sts(&self.fetcher.fetch().await.ok()?.js),
        };
        let mut inner = self.inner.lock().await;
        (inner.sts, inner.sts_of) = (sts, of);
        sts
    }

    pub async fn deobfuscate_stream_url(&self, cipher: &str, video_id: &str) -> Option<String> {
        if self.ensure_analyzed().await.is_err() {
            return None;
        }
        if !self.inner.lock().await.sig_available {
            return None;
        }
        if let Some(u) = self.try_deobfuscate(cipher).await {
            return Some(u);
        }
        tracing::warn!(video_id, "decipher failed — refetching player.js and retrying once");
        self.fetcher.invalidate();
        {
            let mut inner = self.inner.lock().await;
            inner.analyzed = false;
            if let Some(b) = inner.bridge.take() {
                b.destroy();
            }
            inner.last_used = None;
        }
        self.try_deobfuscate(cipher).await
    }

    async fn try_deobfuscate(&self, cipher: &str) -> Option<String> {
        self.ensure_analyzed().await.ok()?;
        let (s, sp, base) = parse_cipher(cipher)?;
        let bridge = self.inner.lock().await.bridge.as_ref().map(|b| b.clone_session())?;
        let js = format!(
            "(function(){{try{{return String(window._cipherSigFunc({}));}}catch(e){{return null;}}}})()",
            js_string(&s)
        );
        let sig = match bridge.eval_json(js, CALL_TIMEOUT).await.ok()? {
            Value::String(sig) if !sig.is_empty() => sig,
            _ => return None,
        };
        let sep = if base.contains('?') { '&' } else { '?' };
        Some(format!("{base}{sep}{sp}={}", urlencoding::encode(&sig)))
    }

    pub async fn transform_n_param_in_url(&self, url: &str) -> String {
        match self.try_transform_n(url).await {
            Some(u) => u,
            None => url.to_owned(),
        }
    }

    async fn try_transform_n(&self, url: &str) -> Option<String> {
        self.ensure_analyzed().await.ok()?;
        let inner = self.inner.lock().await;
        if !inner.n_available {
            return None;
        }
        let bridge = inner.bridge.as_ref().map(|b| b.clone_session())?;
        drop(inner);

        let re = regex::Regex::new(r"[?&]n=([^&]+)").ok()?;
        let enc = re.captures(url)?.get(1)?.as_str().to_owned();
        let decoded = urlencoding::decode(&enc).ok()?.into_owned();
        let js = format!(
            "(function(){{try{{return String(window._nTransformFunc({}));}}catch(e){{return null;}}}})()",
            js_string(&decoded)
        );
        match bridge.eval_json(js, CALL_TIMEOUT).await.ok()? {
            Value::String(newn) if !newn.is_empty() && newn != decoded => Some(url.replacen(
                &format!("n={enc}"),
                &format!("n={}", urlencoding::encode(&newn)),
                1,
            )),
            _ => None,
        }
    }

    pub async fn on_stream_rejected(&self) -> bool {
        let table_changed = self.config.refresh_after_stream_rejection().await;
        self.fetcher.invalidate();
        {
            let mut inner = self.inner.lock().await;
            inner.analyzed = false;
            if let Some(b) = inner.bridge.take() {
                b.destroy();
            }
            inner.last_used = None;
        }
        table_changed
    }

    pub async fn prewarm(&self) {
        if self.signature_timestamp().await.is_none() {
            tracing::warn!("cipher prewarm failed (will retry on demand)");
        }
    }

    pub async fn teardown_if_idle(&self, idle: Duration) {
        let mut inner = self.inner.lock().await;
        let expired =
            inner.bridge.is_some() && inner.last_used.is_some_and(|used| used.elapsed() >= idle);
        if expired {
            if let Some(bridge) = inner.bridge.take() {
                bridge.destroy();
            }
            inner.last_used = None;
            tracing::debug!(?idle, "cipher webview torn down (idle)");
        }
    }

    async fn ensure_analyzed(&self) -> Result<(), String> {
        let epoch = self.config.config_epoch();
        {
            let mut inner = self.inner.lock().await;
            if inner.analyzed && inner.built_epoch == epoch {
                let bridge_ok = inner.bridge.as_ref().is_some_and(|b| b.exists());
                let usable = keep_bridge(inner.sig_available, inner.n_available);
                if bridge_ok || !usable {
                    if bridge_ok {
                        inner.last_used = Some(Instant::now());
                    }
                    return Ok(());
                }
            }
        }
        let player = self.fetcher.fetch().await.map_err(|e| e.to_string())?;
        let cfg = self.config.get(&player.hash);
        if cfg.is_none() {
            let config = self.config.clone();
            tokio::spawn(async move {
                config.force_refresh().await;
            });
        }
        let sts = cfg.as_ref().and_then(|c| c.sts).or_else(|| extractor::extract_sts(&player.js));
        if cfg.is_none() {
            let mut inner = self.inner.lock().await;
            if let Some(b) = inner.bridge.take() {
                b.destroy();
            }
            inner.last_used = None;
            (inner.sts, inner.sts_of) = (sts, (player.hash.clone(), epoch));
            inner.built_epoch = epoch;
            inner.n_available = false;
            inner.sig_available = false;
            inner.analyzed = true;
            tracing::info!(
                hash = player.hash,
                ?sts,
                "cipher: no player config for this hash — skipping the webview build (KI-1)"
            );
            return Ok(());
        }
        tracing::info!(hash = player.hash, ?sts, "cipher: building webview");
        let injected = extractor::build_injection(&player.js, cfg.as_ref());

        {
            let mut inner = self.inner.lock().await;
            if let Some(b) = inner.bridge.take() {
                b.destroy();
            }
            inner.last_used = None;
        }
        let bridge = self.js.create(CIPHER_LABEL, HARNESS, "").await.map_err(|e| e.to_string())?;
        if let Err(e) = Self::load_player(&*bridge, &injected).await {
            bridge.destroy();
            return Err(e);
        }
        let n_available = matches!(
            bridge.eval_json("window.__n_ok?true:false".into(), CALL_TIMEOUT).await,
            Ok(Value::Bool(true))
        );
        let sig_available = matches!(
            bridge.eval_json("window.__sig_ok?true:false".into(), CALL_TIMEOUT).await,
            Ok(Value::Bool(true))
        );

        let mut inner = self.inner.lock().await;
        if keep_bridge(sig_available, n_available) {
            inner.bridge = Some(bridge);
            inner.last_used = Some(Instant::now());
        } else {
            tracing::info!(
                "cipher: discovery found no usable sig/n on this player — dropping the webview \
                 (KI-1; rebuilt on config-epoch change or self-heal)"
            );
            bridge.destroy();
            inner.bridge = None;
            inner.last_used = None;
        }
        (inner.sts, inner.sts_of) = (sts, (player.hash.clone(), epoch));
        inner.built_epoch = epoch;
        inner.n_available = n_available;
        inner.sig_available = sig_available;
        inner.analyzed = true;
        tracing::info!(sig_available, n_available, "cipher analysis complete");
        Ok(())
    }

    async fn load_player(bridge: &dyn JsSession, injected: &str) -> Result<(), String> {
        bridge.eval(injected).map_err(|e| e.to_string())?;
        bridge.eval(DISCOVERY_JS).map_err(|e| e.to_string())?;
        bridge
            .call_async("window.__cipher_loaded?true:new Promise(r=>{var i=setInterval(()=>{if(window.__cipher_loaded){clearInterval(i);r(true);}},50);})", LOAD_TIMEOUT)
            .await
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

fn parse_cipher(cipher: &str) -> Option<(String, String, String)> {
    let mut s = None;
    let mut sp = None;
    let mut url = None;
    for pair in cipher.split('&') {
        let (k, v) = pair.split_once('=')?;
        let v = urlencoding::decode(v).ok()?.into_owned();
        match k {
            "s" => s = Some(v),
            "sp" => sp = Some(v),
            "url" => url = Some(v),
            _ => {}
        }
    }
    Some((s?, sp.unwrap_or_else(|| "signature".into()), url?))
}

fn js_string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

fn keep_bridge(sig_available: bool, n_available: bool) -> bool {
    sig_available || n_available
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_signature_cipher() {
        let c = "s=ABC%3D%3D&sp=sig&url=https%3A%2F%2Fx.com%2Fv%3Fitag%3D251";
        let (s, sp, url) = parse_cipher(c).unwrap();
        assert_eq!(s, "ABC==");
        assert_eq!(sp, "sig");
        assert_eq!(url, "https://x.com/v?itag=251");
    }

    #[test]
    fn cipher_defaults_sp_to_signature() {
        let (_, sp, _) = parse_cipher("s=X&url=https%3A%2F%2Fx.com").unwrap();
        assert_eq!(sp, "signature");
    }

    #[test]
    fn cipher_missing_url_is_none() {
        assert!(parse_cipher("s=X&sp=sig").is_none());
    }

    #[test]
    fn js_string_escapes() {
        assert_eq!(js_string(r#"a"b\c"#), r#""a\"b\\c""#);
    }

    #[test]
    fn keep_bridge_only_when_sig_or_n_available() {
        assert!(keep_bridge(true, true));
        assert!(keep_bridge(true, false));
        assert!(keep_bridge(false, true));
        assert!(!keep_bridge(false, false));
    }
}
