//! The duskytunesd socket: one JSON object per line in both directions (`crates/protocol`).
//!
//! [`connection`] is an iced subscription that keeps a connection open, reconnecting every two
//! seconds while the daemon is away. It reports [`Event::Connected`] with a [`Link`] the app sends
//! requests through; replies and daemon events arrive as further [`Event`]s. Request ids and what
//! to do with each reply are the app's business (see `app::Pending`).

use futures::channel::mpsc;
use futures::{SinkExt, StreamExt};
use iced::Subscription;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// Sends request lines to the connected daemon.
#[derive(Debug, Clone)]
pub struct Link(mpsc::UnboundedSender<String>);

impl Link {
    #[cfg(test)]
    pub fn for_tests(tx: mpsc::UnboundedSender<String>) -> Self {
        Link(tx)
    }
    pub fn send(&self, id: u64, method: &str, params: Value) -> bool {
        let line = json!({ "id": id, "method": method, "params": params }).to_string();
        self.0.unbounded_send(line).is_ok()
    }
}

#[derive(Debug, Clone)]
pub enum Event {
    Connected(Link),
    Disconnected,
    /// A pushed daemon event: `{ "event": name, "data": ... }`.
    Push(String, Value),
    /// A reply: `{ "id", "result" }` or `{ "id", "error": { code, message } }`.
    Reply(u64, Result<Value, String>),
}

pub fn socket_path() -> std::path::PathBuf {
    duskytunes_protocol::socket_path()
}

pub fn connection() -> Subscription<Event> {
    Subscription::run(run)
}

fn run() -> impl futures::Stream<Item = Event> {
    iced::stream::channel(256, async |mut out: mpsc::Sender<Event>| loop {
        match tokio::net::UnixStream::connect(socket_path()).await {
            Ok(stream) => {
                let (rd, mut wr) = stream.into_split();
                let (tx, mut rx) = mpsc::unbounded::<String>();
                let _ = out.send(Event::Connected(Link(tx))).await;
                let mut lines = BufReader::new(rd).lines();
                loop {
                    tokio::select! {
                        line = lines.next_line() => match line {
                            Ok(Some(l)) => if let Some(ev) = parse(&l) { let _ = out.send(ev).await; },
                            _ => break,
                        },
                        req = rx.next() => match req {
                            Some(mut l) => {
                                l.push('\n');
                                if wr.write_all(l.as_bytes()).await.is_err() { break; }
                            }
                            // Every Link is gone: nobody is listening any more.
                            None => break,
                        },
                    }
                }
                let _ = out.send(Event::Disconnected).await;
            }
            Err(_) => {}
        }
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    })
}

fn parse(line: &str) -> Option<Event> {
    let v: Value = serde_json::from_str(line).ok()?;
    if let Some(name) = v.get("event").and_then(Value::as_str) {
        return Some(Event::Push(name.to_string(), v.get("data").cloned().unwrap_or(Value::Null)));
    }
    let id = v.get("id")?.as_u64()?;
    if let Some(err) = v.get("error").filter(|e| !e.is_null()) {
        let msg = err
            .get("message")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| err.to_string());
        return Some(Event::Reply(id, Err(msg)));
    }
    Some(Event::Reply(id, Ok(v.get("result").cloned().unwrap_or(Value::Null))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_events_replies_and_errors() {
        match parse(r#"{"event":"volume","data":80}"#) {
            Some(Event::Push(n, d)) => assert!(n == "volume" && d == json!(80)),
            other => panic!("{other:?}"),
        }
        match parse(r#"{"id":7,"result":{"daemon":"2.1.0"}}"#) {
            Some(Event::Reply(7, Ok(v))) => assert_eq!(v["daemon"], "2.1.0"),
            other => panic!("{other:?}"),
        }
        match parse(r#"{"id":8,"error":{"code":"x","message":"nope"}}"#) {
            Some(Event::Reply(8, Err(m))) => assert_eq!(m, "nope"),
            other => panic!("{other:?}"),
        }
        assert!(parse("not json").is_none());
    }
}
