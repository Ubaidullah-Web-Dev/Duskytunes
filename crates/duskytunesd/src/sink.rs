use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use duskytunes_core::host::EventSink;
use duskytunes_protocol::{Event, Outgoing};
use parking_lot::Mutex;
use serde_json::Value;
use tokio::sync::{mpsc, Notify};

pub const MAX_WAITING: usize = 48 * 1024 * 1024;

#[derive(Clone)]
pub struct Out {
    tx: mpsc::UnboundedSender<String>,
    waiting: Arc<AtomicUsize>,
    full: Arc<Notify>,
}

impl Out {
    pub fn new() -> (Self, mpsc::UnboundedReceiver<String>) {
        let (tx, rx) = mpsc::unbounded_channel();
        (Out { tx, waiting: Arc::default(), full: Arc::default() }, rx)
    }
    pub fn send(&self, line: String) {
        if self.stuck() {
            return;
        }
        let waiting = self.waiting.fetch_add(line.len(), Ordering::AcqRel) + line.len();
        if waiting > MAX_WAITING {
            self.full.notify_one();
        } else {
            let _ = self.tx.send(line);
        }
    }
    pub fn written(&self, bytes: usize) {
        self.waiting.fetch_sub(bytes, Ordering::AcqRel);
    }
    pub async fn gave_up(&self) {
        self.full.notified().await;
    }
    fn stuck(&self) -> bool {
        self.waiting.load(Ordering::Acquire) > MAX_WAITING
    }
    fn gone(&self) -> bool {
        self.tx.is_closed() || self.stuck()
    }
}

#[derive(Default)]
pub struct SocketSink {
    subscribers: Mutex<Vec<Out>>,
}

impl SocketSink {
    pub fn subscribe(&self, tx: Out) {
        self.subscribers.lock().push(tx);
    }

    /// Live subscribers, after dropping the ones whose connection has gone.
    pub fn subscriber_count(&self) -> usize {
        let mut subs = self.subscribers.lock();
        subs.retain(|tx| !tx.gone());
        subs.len()
    }
}

impl EventSink for SocketSink {
    fn emit(&self, event: &'static str, payload: Value) {
        let mut subs = self.subscribers.lock();
        subs.retain(|tx| !tx.gone());
        if subs.is_empty() {
            return;
        }
        let line = Outgoing::Event(Event { event: event.to_owned(), data: payload }).to_line();
        for tx in subs.iter() {
            tx.send(line.clone());
        }
    }
}
