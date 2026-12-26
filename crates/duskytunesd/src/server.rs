//! Unix-socket server: one task per connection, requests dispatched concurrently, responses
//! and events multiplexed through a per-connection writer task.

use std::os::unix::fs::PermissionsExt;
use std::os::unix::io::FromRawFd;
use std::panic::AssertUnwindSafe;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use duskytunes_protocol::{ErrorBody, Incoming, Outgoing, Request, Response};
use futures_util::FutureExt;
use serde_json::Value;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};

use crate::lifecycle::Lifecycle;
use crate::sink::{Out, SocketSink};

/// The longest request. Imported playlists and the personal store are the big ones, and stay far
/// below.
const MAX_LINE: usize = 32 * 1024 * 1024;

/// Told when a large answer went out: making it left a lot of memory to hand back.
pub static BIG_ANSWER: tokio::sync::Notify = tokio::sync::Notify::const_new();

#[async_trait::async_trait]
pub trait Dispatch: Send + Sync + 'static {
    async fn call(
        &self,
        method: &str,
        params: Value,
        conn: &Connection,
    ) -> Result<Value, ErrorBody>;
}

/// What a method handler may do to the connection it arrived on.
pub struct Connection {
    pub tx: Out,
    pub sink: Arc<SocketSink>,
    lifecycle: Arc<Lifecycle>,
    /// Set once so a connection counts as at most one subscriber for the idle-exit lifecycle, and so
    /// the disconnect in [`handle`] only reports a departure for a connection that actually joined.
    subscribed: AtomicBool,
}

impl Connection {
    /// `subscribe`: from now on every event reaches this connection, and the idle-exit deadline is
    /// cancelled while it stays connected. Idempotent — a second `subscribe` on one connection is a
    /// no-op rather than a double count.
    pub fn subscribe(&self) {
        if self.subscribed.swap(true, Ordering::AcqRel) {
            return;
        }
        self.sink.subscribe(self.tx.clone());
        self.lifecycle.client_connected();
    }
}

pub struct Server {
    listener: UnixListener,
    sink: Arc<SocketSink>,
    lifecycle: Arc<Lifecycle>,
}

impl Server {
    /// Adopt the systemd socket when socket-activated, otherwise bind the path with the directory at
    /// 0700 and the socket at 0700 (a socket's base mode is 0777, so under umask 077 it lands
    /// owner-only, 0700).
    pub fn bind(
        path: &Path,
        sink: Arc<SocketSink>,
        lifecycle: Arc<Lifecycle>,
    ) -> std::io::Result<Server> {
        if let Some(listener) = systemd_listener()? {
            // systemd already created the socket and directory with the unit's SocketMode/
            // DirectoryMode; adopt its fd instead of binding a second one.
            return Ok(Server { listener, sink, lifecycle });
        }
        let dir = path.parent().expect("socket path has a parent");
        std::fs::create_dir_all(dir)?;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
        let _ = std::fs::remove_file(path);
        // Safe: umask is process-global and we restore it immediately; nothing else creates
        // files during this window (the daemon is single-threaded until `run`).
        let old = unsafe { libc::umask(0o077) };
        let listener = UnixListener::bind(path);
        unsafe { libc::umask(old) };
        Ok(Server { listener: listener?, sink, lifecycle })
    }

    pub async fn run(self, dispatch: Arc<dyn Dispatch>) {
        loop {
            match self.listener.accept().await {
                Ok((stream, _)) => {
                    tokio::spawn(handle(
                        stream,
                        dispatch.clone(),
                        self.sink.clone(),
                        self.lifecycle.clone(),
                    ));
                }
                Err(e) => {
                    tracing::warn!(error = %e, "accept failed");
                    // Out of file handles, it would fail again at once and keep a core busy.
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                }
            }
        }
    }
}

/// True when started by systemd socket activation: `LISTEN_FDS >= 1` and `LISTEN_PID` names this
/// process. Both [`Server::bind`] (to adopt the fd) and `main` (to leave the systemd-owned socket
/// file in place on exit) ask this.
pub fn socket_activated() -> bool {
    let fds = std::env::var("LISTEN_FDS").ok().and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
    let pid = std::env::var("LISTEN_PID").ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
    fds >= 1 && pid == std::process::id()
}

/// The passed-in listener at `SD_LISTEN_FDS_START` (fd 3) when socket-activated, else `None`.
fn systemd_listener() -> std::io::Result<Option<UnixListener>> {
    if !socket_activated() {
        return Ok(None);
    }
    // Safe: fd 3 is the single socket systemd created and passed for us to own.
    let std_listener = unsafe { std::os::unix::net::UnixListener::from_raw_fd(3) };
    std_listener.set_nonblocking(true)?;
    Ok(Some(UnixListener::from_std(std_listener)?))
}

/// Reads up to the next line break. `Some(false)`: the line was too long and is gone.
async fn next_line(
    rd: &mut (impl AsyncBufRead + Unpin),
    line: &mut Vec<u8>,
) -> std::io::Result<Option<bool>> {
    line.clear();
    // A long request leaves a long buffer behind.
    line.shrink_to(64 * 1024);
    let mut whole = true;
    loop {
        let part = rd.fill_buf().await?;
        if part.is_empty() {
            return Ok(None);
        }
        let end = part.iter().position(|b| *b == b'\n');
        let n = end.unwrap_or(part.len());
        whole &= line.len() + n <= MAX_LINE;
        if whole {
            line.extend_from_slice(&part[..n]);
        } else {
            line.clear();
        }
        rd.consume(end.map_or(n, |n| n + 1));
        if end.is_some() {
            return Ok(Some(whole));
        }
    }
}

async fn handle(
    stream: UnixStream,
    dispatch: Arc<dyn Dispatch>,
    sink: Arc<SocketSink>,
    lifecycle: Arc<Lifecycle>,
) {
    let (rd, mut wr) = stream.into_split();
    let (tx, mut rx) = Out::new();
    let writer = tokio::spawn({
        let tx = tx.clone();
        async move {
            while let Some(line) = rx.recv().await {
                if wr.write_all(line.as_bytes()).await.is_err() {
                    break;
                }
                tx.written(line.len());
            }
        }
    });
    let conn = Arc::new(Connection {
        tx: tx.clone(),
        sink,
        lifecycle: lifecycle.clone(),
        subscribed: AtomicBool::new(false),
    });
    let mut rd = BufReader::new(rd);
    let mut line = Vec::new();
    loop {
        let whole = tokio::select! {
            read = next_line(&mut rd, &mut line) => match read {
                Ok(Some(whole)) => whole,
                _ => break,
            },
            _ = tx.gave_up() => {
                tracing::warn!("a client stopped reading, closing its connection");
                break;
            }
        };
        let parsed = if whole {
            serde_json::from_slice::<Incoming>(&line).map_err(|e| e.to_string())
        } else {
            Err(format!("a request may have {MAX_LINE} bytes"))
        };
        let req = match parsed {
            Ok(Incoming::Request(r)) => r,
            Err(e) => {
                crate::diagnostics::record(
                    "warn",
                    "client",
                    "rpc:framing",
                    &format!("unparsable request line: {e}"),
                );
                let bad = Response::err(0, "bad_request", e);
                tx.send(Outgoing::Response(bad).to_line());
                continue;
            }
        };
        let dispatch = dispatch.clone();
        let conn = conn.clone();
        let tx = tx.clone();
        tokio::spawn(async move {
            let Request { id, method, params } = req;
            // Somebody waits for this answer, so there has to be one. The panic itself is in the log.
            let answer = AssertUnwindSafe(dispatch.call(&method, params, &conn)).catch_unwind();
            let answer = answer.await.unwrap_or_else(|_| {
                let message = "Something went wrong inside Duskytunes. The log has the details.";
                Err(ErrorBody { code: "internal".into(), message: message.into() })
            });
            let resp = match answer {
                Ok(v) => Response::ok(id, v),
                Err(e) => {
                    // The one chokepoint every RPC error passes: record it (minus codes that
                    // describe an expected state rather than a failure) so the Diagnostics page
                    // sees what actually broke, with the method name attached.
                    if !matches!(e.code.as_str(), "spotify_signed_out" | "client_side") {
                        crate::diagnostics::record(
                            "error",
                            "daemon",
                            &format!("rpc:{method}"),
                            &format!("[{}] {}", e.code, e.message),
                        );
                    }
                    Response { id, result: None, error: Some(e) }
                }
            };
            let line = Outgoing::Response(resp).to_line();
            if line.len() > 48 * 1024 {
                BIG_ANSWER.notify_one();
            }
            tx.send(line);
        });
    }
    // The client is gone: if it had subscribed, its departure may re-arm the idle-exit deadline.
    if conn.subscribed.load(Ordering::Acquire) {
        lifecycle.client_gone();
    }
    drop(tx);
    // The sink still holds this connection's sender, so the writer would idle until the next
    // event failed a write to the dead socket; abort it now so the receiver goes and every clone
    // of the sender reports closed. That is what lets `subscriber_count` see the departure
    // straight away (a `show` right after a client was killed must launch one, not emit into
    // the void).
    writer.abort();
    let _ = writer.await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use duskytunes_core::host::EventSink;
    use tokio::sync::mpsc;

    struct Echo;
    #[async_trait::async_trait]
    impl Dispatch for Echo {
        async fn call(
            &self,
            method: &str,
            params: Value,
            conn: &Connection,
        ) -> Result<Value, ErrorBody> {
            match method {
                "echo" => Ok(params),
                "panic" => panic!("on purpose"),
                "subscribe" => {
                    conn.subscribe();
                    Ok(Value::Null)
                }
                _ => Err(ErrorBody { code: "unknown_method".into(), message: method.into() }),
            }
        }
    }

    #[tokio::test]
    async fn echo_subscribe_and_event_fan_out() {
        let dir = tempfile_dir();
        let path = dir.join("duskytunesd.sock");
        let sink = Arc::new(SocketSink::default());
        let (quit_tx, _quit_rx) = mpsc::unbounded_channel();
        let lifecycle = Lifecycle::new(quit_tx);
        let server = Server::bind(&path, sink.clone(), lifecycle).unwrap();
        tokio::spawn(server.run(Arc::new(Echo)));

        let stream = UnixStream::connect(&path).await.unwrap();
        let (rd, mut wr) = stream.into_split();
        let mut lines = BufReader::new(rd).lines();

        wr.write_all(b"{\"id\":1,\"method\":\"echo\",\"params\":{\"a\":1}}\n").await.unwrap();
        assert_eq!(lines.next_line().await.unwrap().unwrap(), "{\"id\":1,\"result\":{\"a\":1}}");

        wr.write_all(b"{\"id\":2,\"method\":\"nope\"}\n").await.unwrap();
        let l = lines.next_line().await.unwrap().unwrap();
        assert!(l.contains("\"error\"") && l.contains("unknown_method"));

        assert_eq!(sink.subscriber_count(), 0);
        wr.write_all(b"{\"id\":3,\"method\":\"subscribe\"}\n").await.unwrap();
        assert_eq!(lines.next_line().await.unwrap().unwrap(), "{\"id\":3,\"result\":null}");
        assert_eq!(sink.subscriber_count(), 1);

        sink.emit("position", serde_json::json!({ "position": 2.5 }));
        assert_eq!(
            lines.next_line().await.unwrap().unwrap(),
            "{\"event\":\"position\",\"data\":{\"position\":2.5}}"
        );

        drop(wr);
        drop(lines);
        // The reader loop ends when the client goes and aborts the writer, so the sink's sender
        // reports closed and the count drops on the next read, without an emit in between.
        let mut pruned = false;
        for _ in 0..100 {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            if sink.subscriber_count() == 0 {
                pruned = true;
                break;
            }
        }
        assert!(pruned, "closed subscriber was never pruned");

        // A socket's base mode is 0777, so under umask 077 the file lands at 0700 (owner-only).
        let meta = std::fs::metadata(&path).unwrap();
        assert_eq!(meta.permissions().mode() & 0o777, 0o700);
        assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
    }

    async fn served() -> (std::path::PathBuf, Arc<SocketSink>) {
        let path = tempfile_dir().join("duskytunesd.sock");
        let sink = Arc::new(SocketSink::default());
        let (quit_tx, _quit_rx) = mpsc::unbounded_channel();
        let server = Server::bind(&path, sink.clone(), Lifecycle::new(quit_tx)).unwrap();
        tokio::spawn(server.run(Arc::new(Echo)));
        (path, sink)
    }
    async fn soon<T>(what: impl std::future::Future<Output = T>) -> T {
        tokio::time::timeout(std::time::Duration::from_secs(5), what).await.expect("in time")
    }

    #[tokio::test]
    async fn a_request_that_panics_is_answered() {
        let (path, _) = served().await;
        let (rd, mut wr) = UnixStream::connect(&path).await.unwrap().into_split();
        let mut lines = BufReader::new(rd).lines();
        wr.write_all(b"{\"id\":5,\"method\":\"panic\"}\n").await.unwrap();
        let l = soon(lines.next_line()).await.unwrap().unwrap();
        assert!(l.contains("\"id\":5") && l.contains("\"internal\""), "{l}");
        wr.write_all(b"{\"id\":6,\"method\":\"echo\",\"params\":1}\n").await.unwrap();
        assert_eq!(soon(lines.next_line()).await.unwrap().unwrap(), "{\"id\":6,\"result\":1}");
    }

    #[tokio::test]
    async fn garbage_never_ends_the_connection() {
        let (path, _) = served().await;
        let (rd, mut wr) = UnixStream::connect(&path).await.unwrap().into_split();
        let mut lines = BufReader::new(rd).lines();
        let endless = vec![b'x'; MAX_LINE + 10];
        for junk in [&b"\xff\xfe\x00"[..], b"{", b"[]", b"", &endless] {
            wr.write_all(junk).await.unwrap();
            wr.write_all(b"\n").await.unwrap();
            let l = soon(lines.next_line()).await.unwrap().unwrap();
            assert!(l.contains("bad_request"), "{l}");
        }
        wr.write_all(b"{\"id\":6,\"method\":\"echo\",\"params\":1}\n").await.unwrap();
        assert_eq!(soon(lines.next_line()).await.unwrap().unwrap(), "{\"id\":6,\"result\":1}");
    }

    #[tokio::test]
    async fn a_client_that_never_reads_is_let_go() {
        let (path, sink) = served().await;
        let mut frozen = UnixStream::connect(&path).await.unwrap();
        frozen.write_all(b"{\"id\":1,\"method\":\"subscribe\"}\n").await.unwrap();
        soon(async {
            while sink.subscriber_count() == 0 {
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            }
        })
        .await;
        let big = "x".repeat(1024 * 1024);
        for _ in 0..crate::sink::MAX_WAITING / big.len() + 4 {
            sink.emit("lyrics", big.clone().into());
        }
        assert_eq!(sink.subscriber_count(), 0, "still collecting events for it");
    }

    fn tempfile_dir() -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!(
            "duskytunesd-test-{}-{}",
            std::process::id(),
            rand_suffix()
        ));
        p
    }
    fn rand_suffix() -> u64 {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos() as u64
    }
}
