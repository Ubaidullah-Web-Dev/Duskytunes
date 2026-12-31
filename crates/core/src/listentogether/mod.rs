use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::host::EventSink;
use futures_util::{SinkExt, StreamExt};
use listen_protocol::{
    ClientMessage, Playback, PlaybackKind, RoomState, ServerMessage, Suggestion, Track, User,
};
use tokio::sync::{mpsc, Mutex};
use tokio_tungstenite::tungstenite::Message;

#[derive(Debug, Clone)]
pub enum SyncCommand {
    ApplyState(RoomState),
    ChangeTrack { track: Track, position_ms: i64, playing: bool, queue: Vec<Track> },
    Play { position_ms: i64, server_time_ms: i64 },
    Pause { position_ms: i64 },
    Seek { position_ms: i64 },
    SyncQueue { queue: Vec<Track> },
    GuestAdd { track: Track },
    HostSeed,
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Role {
    #[default]
    None,
    Host,
    Guest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    Disconnected,
    Connecting,
    Connected,
}

impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Status::Disconnected => "disconnected",
            Status::Connecting => "connecting",
            Status::Connected => "connected",
        }
    }
}

#[derive(Default)]
struct Inner {
    status_connected: bool,
    connecting: bool,
    requesting: bool,
    role: Role,
    server_url: String,
    room_code: Option<String>,
    my_id: Option<String>,
    session_token: Option<String>,
    users: Vec<User>,
    current_track: Option<Track>,
    queue: Vec<Track>,
    pending_joins: Vec<(String, String)>,
    suggestions: Vec<Suggestion>,
    outbound: Option<mpsc::UnboundedSender<ClientMessage>>,
}

impl Inner {
    fn status(&self) -> Status {
        if self.status_connected {
            Status::Connected
        } else if self.connecting {
            Status::Connecting
        } else {
            Status::Disconnected
        }
    }

    fn reset_room(&mut self) {
        self.role = Role::None;
        self.room_code = None;
        self.my_id = None;
        self.session_token = None;
        self.users.clear();
        self.current_track = None;
        self.queue.clear();
        self.pending_joins.clear();
        self.suggestions.clear();
        self.outbound = None;
        self.status_connected = false;
        self.connecting = false;
        self.requesting = false;
    }

    fn absorb(&mut self, state: &RoomState) {
        self.room_code = Some(state.room_code.clone());
        self.users = state.users.clone();
        self.current_track = state.current_track.clone();
        self.queue = state.queue.clone();
    }
}

pub struct LtSession {
    sink: Arc<dyn EventSink>,
    inner: Arc<Mutex<Inner>>,
    sync_tx: mpsc::UnboundedSender<SyncCommand>,
    gen: AtomicU64,
}

impl LtSession {
    pub fn new(
        sink: Arc<dyn EventSink>,
        server_url: String,
    ) -> (Arc<Self>, mpsc::UnboundedReceiver<SyncCommand>) {
        // rustls needs a process-wide crypto provider before the first `wss://` handshake.
        let _ = rustls::crypto::ring::default_provider().install_default();
        let (sync_tx, sync_rx) = mpsc::unbounded_channel();
        let inner = Inner { server_url, ..Inner::default() };
        let s = Arc::new(LtSession {
            sink,
            inner: Arc::new(Mutex::new(inner)),
            sync_tx,
            gen: AtomicU64::new(0),
        });
        (s, sync_rx)
    }

    pub async fn set_server_url(&self, url: String) {
        self.inner.lock().await.server_url = url;
        self.emit_state().await;
    }

    pub async fn is_guest(&self) -> bool {
        self.inner.lock().await.role == Role::Guest
    }

    pub async fn is_host(&self) -> bool {
        self.inner.lock().await.role == Role::Host
    }

    pub async fn my_username(&self) -> Option<String> {
        let inner = self.inner.lock().await;
        let me = inner.my_id.as_deref()?;
        inner.users.iter().find(|u| u.user_id == me).map(|u| u.username.clone())
    }

    pub async fn broadcast_playback(&self, p: Playback) {
        let inner = self.inner.lock().await;
        if inner.role != Role::Host {
            return;
        }
        if let Some(tx) = &inner.outbound {
            let _ = tx.send(ClientMessage::Playback(p));
        }
    }

    async fn send(&self, msg: ClientMessage) {
        if let Some(tx) = &self.inner.lock().await.outbound {
            let _ = tx.send(msg);
        }
    }

    pub async fn create_room(self: &Arc<Self>, username: String) {
        self.start(ClientMessage::CreateRoom { username }).await;
    }

    pub async fn join_room(self: &Arc<Self>, code: String, username: String) {
        self.start(ClientMessage::JoinRoom { room_code: code, username }).await;
    }

    pub async fn approve_join(&self, user_id: String) {
        self.send(ClientMessage::ApproveJoin { user_id }).await;
    }
    pub async fn reject_join(&self, user_id: String) {
        {
            let mut inner = self.inner.lock().await;
            inner.pending_joins.retain(|(id, _)| id != &user_id);
        }
        self.send(ClientMessage::RejectJoin { user_id }).await;
        self.emit_state().await;
    }
    pub async fn kick(&self, user_id: String) {
        self.send(ClientMessage::KickUser { user_id }).await;
    }
    pub async fn transfer_host(&self, user_id: String) {
        self.send(ClientMessage::TransferHost { user_id }).await;
    }
    pub async fn suggest(&self, track: Track) {
        self.send(ClientMessage::Suggest { track }).await;
    }
    pub async fn approve_suggestion(&self, id: String) -> Option<Track> {
        let track = {
            let mut inner = self.inner.lock().await;
            let idx = inner.suggestions.iter().position(|s| s.id == id);
            idx.map(|i| inner.suggestions.remove(i).track)
        };
        self.send(ClientMessage::ApproveSuggestion { id }).await;
        self.emit_state().await;
        track
    }
    pub async fn reject_suggestion(&self, id: String) {
        {
            let mut inner = self.inner.lock().await;
            inner.suggestions.retain(|s| s.id != id);
        }
        self.send(ClientMessage::RejectSuggestion { id }).await;
        self.emit_state().await;
    }
    pub async fn request_sync(&self) {
        self.send(ClientMessage::RequestSync).await;
    }

    pub async fn leave(&self) {
        self.send(ClientMessage::LeaveRoom).await;
        self.gen.fetch_add(1, Ordering::SeqCst);
        self.inner.lock().await.reset_room();
        let _ = self.sync_tx.send(SyncCommand::Release);
        self.emit_state().await;
    }

    pub async fn snapshot(&self) -> serde_json::Value {
        let inner = self.inner.lock().await;
        Self::snapshot_of(&inner)
    }

    async fn start(self: &Arc<Self>, initial: ClientMessage) {
        self.gen.fetch_add(1, Ordering::SeqCst);
        {
            let mut inner = self.inner.lock().await;
            inner.reset_room();
            inner.connecting = true;
            inner.requesting = true;
        }
        self.emit_state().await;
        let gen = self.gen.load(Ordering::SeqCst);
        let me = self.clone();
        tokio::spawn(async move {
            me.run(gen, initial).await;
        });
    }

    async fn run(self: Arc<Self>, gen: u64, initial: ClientMessage) {
        let mut next_msg = initial;
        let mut attempt: u32 = 0;
        loop {
            if self.gen.load(Ordering::SeqCst) != gen {
                return;
            }
            let url = self.inner.lock().await.server_url.clone();
            if url.is_empty() {
                self.close_locally("Set a server URL first (Listen Together settings).").await;
                return;
            }
            {
                let mut inner = self.inner.lock().await;
                inner.connecting = true;
                inner.status_connected = false;
            }
            self.emit_state().await;

            match tokio_tungstenite::connect_async(&url).await {
                Ok((ws, _)) => {
                    attempt = 0;
                    let (mut sink, mut read) = ws.split();
                    let (otx, mut orx) = mpsc::unbounded_channel::<ClientMessage>();
                    {
                        let mut inner = self.inner.lock().await;
                        inner.outbound = Some(otx.clone());
                        inner.connecting = false;
                        inner.status_connected = true;
                    }
                    let _ = otx.send(next_msg.clone());
                    self.emit_state().await;

                    let writer = tokio::spawn(async move {
                        while let Some(m) = orx.recv().await {
                            if sink.send(Message::Text(m.to_json())).await.is_err() {
                                break;
                            }
                        }
                    });
                    let ping = {
                        let tx = otx.clone();
                        tokio::spawn(async move {
                            loop {
                                tokio::time::sleep(Duration::from_secs(25)).await;
                                if tx.send(ClientMessage::Ping).is_err() {
                                    break;
                                }
                            }
                        })
                    };

                    loop {
                        // Poll the cancel generation even when idle: `leave()` bumps it but the
                        // server doesn't close the socket on LeaveRoom, so we'd otherwise park here.
                        let next = tokio::select! {
                            biased;
                            next = read.next() => next,
                            _ = tokio::time::sleep(Duration::from_millis(500)) => {
                                if self.gen.load(Ordering::SeqCst) != gen {
                                    break;
                                }
                                continue;
                            }
                        };
                        if self.gen.load(Ordering::SeqCst) != gen {
                            break;
                        }
                        let Some(next) = next else { break };
                        match next {
                            Ok(Message::Text(t)) => {
                                match serde_json::from_str::<ServerMessage>(&t) {
                                    Ok(sm) => {
                                        if self.handle(sm).await {
                                            break;
                                        }
                                    }
                                    Err(e) => tracing::debug!(error = %e, "bad server message"),
                                }
                            }
                            Ok(Message::Close(_)) | Err(_) => break,
                            _ => {}
                        }
                    }
                    writer.abort();
                    ping.abort();
                    self.inner.lock().await.outbound = None;
                }
                Err(e) => {
                    tracing::warn!(error = %e, "listen-together connect failed");
                }
            }

            if self.gen.load(Ordering::SeqCst) != gen {
                return;
            }
            let token = self.inner.lock().await.session_token.clone();
            let Some(t) = token else {
                self.close_locally("Couldn't reach the Listen Together server.").await;
                return;
            };
            attempt += 1;
            if attempt > 15 {
                self.close_locally("Lost connection to the room.").await;
                return;
            }
            {
                let mut inner = self.inner.lock().await;
                inner.status_connected = false;
                inner.connecting = true;
            }
            self.emit_state().await;
            next_msg = ClientMessage::Reconnect { session_token: t };
            tokio::time::sleep(backoff_delay(attempt)).await;
        }
    }

    async fn handle(&self, sm: ServerMessage) -> bool {
        match sm {
            ServerMessage::Pong => return false,

            ServerMessage::RoomCreated { room_code: _, user_id, session_token, state } => {
                {
                    let mut inner = self.inner.lock().await;
                    inner.role = Role::Host;
                    inner.requesting = false;
                    inner.my_id = Some(user_id);
                    inner.session_token = Some(session_token);
                    inner.absorb(&state);
                }
                let _ = self.sync_tx.send(SyncCommand::HostSeed);
            }

            ServerMessage::JoinRequest { user_id, username } => {
                let is_new = {
                    let mut inner = self.inner.lock().await;
                    let new = !inner.pending_joins.iter().any(|(id, _)| id == &user_id);
                    if new {
                        inner.pending_joins.push((user_id, username.clone()));
                    }
                    new
                };
                if is_new {
                    self.emit_notice(&format!("{username} wants to join"));
                }
            }

            ServerMessage::JoinApproved { user_id, session_token, state } => {
                {
                    let mut inner = self.inner.lock().await;
                    inner.role = Role::Guest;
                    inner.requesting = false;
                    inner.my_id = Some(user_id);
                    inner.session_token = Some(session_token);
                    inner.absorb(&state);
                }
                let _ = self.sync_tx.send(SyncCommand::ApplyState(state));
            }

            ServerMessage::JoinRejected { reason } => {
                self.emit_notice(&reason);
                self.close_locally("").await;
                return true;
            }

            ServerMessage::Reconnected { user_id, is_host, state } => {
                {
                    let mut inner = self.inner.lock().await;
                    inner.role = if is_host { Role::Host } else { Role::Guest };
                    inner.requesting = false;
                    inner.my_id = Some(user_id);
                    inner.absorb(&state);
                }
                if !is_host {
                    let _ = self.sync_tx.send(SyncCommand::ApplyState(state));
                }
            }

            ServerMessage::UserJoined { user } => {
                let mut inner = self.inner.lock().await;
                inner.pending_joins.retain(|(id, _)| id != &user.user_id);
                if !inner.users.iter().any(|u| u.user_id == user.user_id) {
                    inner.users.push(user);
                }
            }
            ServerMessage::UserLeft { user_id } => {
                let mut inner = self.inner.lock().await;
                inner.users.retain(|u| u.user_id != user_id);
            }
            ServerMessage::UserDisconnected { user_id } => {
                let mut inner = self.inner.lock().await;
                if let Some(u) = inner.users.iter_mut().find(|u| u.user_id == user_id) {
                    u.is_connected = false;
                }
            }
            ServerMessage::UserReconnected { user_id } => {
                let mut inner = self.inner.lock().await;
                if let Some(u) = inner.users.iter_mut().find(|u| u.user_id == user_id) {
                    u.is_connected = true;
                }
            }

            ServerMessage::HostChanged { host_id } => {
                let became_host = {
                    let mut inner = self.inner.lock().await;
                    for u in &mut inner.users {
                        u.is_host = u.user_id == host_id;
                    }
                    let me = inner.my_id.clone();
                    let became = me.as_deref() == Some(host_id.as_str());
                    inner.role = if became { Role::Host } else { Role::Guest };
                    became
                };
                if became_host {
                    let _ = self.sync_tx.send(SyncCommand::Release);
                    self.emit_notice("You're the host now.");
                }
            }

            ServerMessage::SyncPlayback(p) => {
                if self.inner.lock().await.role == Role::Guest {
                    self.apply_playback(p).await;
                }
            }

            ServerMessage::SyncState { state } => {
                {
                    let mut inner = self.inner.lock().await;
                    inner.absorb(&state);
                }
                if self.inner.lock().await.role == Role::Guest {
                    let _ = self.sync_tx.send(SyncCommand::ApplyState(state));
                }
            }

            ServerMessage::SuggestionReceived { suggestion } => {
                let mut track = suggestion.track;
                track.queued_by = Some(suggestion.from_username.clone());
                let title = track.title.clone();
                self.send(ClientMessage::ApproveSuggestion { id: suggestion.id }).await;
                let _ = self.sync_tx.send(SyncCommand::GuestAdd { track });
                self.emit_notice(&format!("{} added {title}", suggestion.from_username));
            }
            ServerMessage::SuggestionApproved { .. } => {
                self.emit_notice("Added to the session queue.");
            }
            ServerMessage::SuggestionRejected { reason, .. } => {
                self.emit_notice(&reason);
            }

            ServerMessage::Kicked { reason } => {
                self.emit_notice(&reason);
                self.close_locally("").await;
                return true;
            }
            ServerMessage::Error { code, message } => {
                self.emit_notice(&message);
                // Any error that arrives before we're actually in a room means create/join failed:
                // close instead of leaving the UI spinning on "waiting for the host". Once in a
                // room, only a dead session is fatal (`not_host` etc. are just refusals).
                let in_room = self.inner.lock().await.role != Role::None;
                if !in_room || code == "session_expired" {
                    self.close_locally("").await;
                    return true;
                }
            }
        }
        self.emit_state().await;
        false
    }

    async fn apply_playback(&self, p: Playback) {
        {
            let mut inner = self.inner.lock().await;
            match p.kind {
                PlaybackKind::ChangeTrack => {
                    inner.current_track = p.track.clone();
                    if let Some(q) = &p.queue {
                        inner.queue = q.clone();
                    }
                }
                PlaybackKind::SyncQueue => {
                    if let Some(q) = &p.queue {
                        inner.queue = q.clone();
                    }
                }
                _ => {}
            }
        }
        let cmd = match p.kind {
            PlaybackKind::Play => Some(SyncCommand::Play {
                position_ms: p.position_ms,
                server_time_ms: p.server_time_ms,
            }),
            PlaybackKind::Pause => Some(SyncCommand::Pause { position_ms: p.position_ms }),
            PlaybackKind::Seek => Some(SyncCommand::Seek { position_ms: p.position_ms }),
            PlaybackKind::ChangeTrack => p.track.map(|track| SyncCommand::ChangeTrack {
                track,
                position_ms: p.position_ms,
                playing: p.playing,
                queue: p.queue.unwrap_or_default(),
            }),
            PlaybackKind::SyncQueue => p.queue.map(|queue| SyncCommand::SyncQueue { queue }),
            PlaybackKind::SetVolume => None,
        };
        if let Some(cmd) = cmd {
            let _ = self.sync_tx.send(cmd);
        }
    }

    async fn close_locally(&self, notice: &str) {
        if !notice.is_empty() {
            self.emit_notice(notice);
        }
        self.gen.fetch_add(1, Ordering::SeqCst);
        self.inner.lock().await.reset_room();
        let _ = self.sync_tx.send(SyncCommand::Release);
        self.emit_state().await;
    }

    fn snapshot_of(inner: &Inner) -> serde_json::Value {
        let role = match inner.role {
            Role::None => "none",
            Role::Host => "host",
            Role::Guest => "guest",
        };
        serde_json::json!({
            "status": inner.status().as_str(),
            "role": role,
            "requesting": inner.requesting,
            "roomCode": inner.room_code,
            "myId": inner.my_id,
            "serverUrl": inner.server_url,
            "users": inner.users,
            "currentTrack": inner.current_track,
            "queue": inner.queue,
            "pendingJoins": inner.pending_joins.iter()
                .map(|(id, name)| serde_json::json!({ "userId": id, "username": name }))
                .collect::<Vec<_>>(),
            "suggestions": inner.suggestions,
        })
    }

    async fn emit_state(&self) {
        let snap = { Self::snapshot_of(&*self.inner.lock().await) };
        self.sink.emit("lt-state", snap);
    }

    fn emit_notice(&self, msg: &str) {
        self.sink.emit("lt-notice", serde_json::json!(msg));
    }
}

fn backoff_delay(attempt: u32) -> Duration {
    let shift = attempt.clamp(1, 6) - 1;
    Duration::from_secs(1u64 << shift)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn emit_state_reaches_the_sink() {
        use crate::host::test_support::RecordingSink;
        let sink = std::sync::Arc::new(RecordingSink::default());
        let (session, _rx) = LtSession::new(sink.clone(), "wss://example.invalid".into());
        session.emit_state().await;
        let events = sink.events.lock();
        assert_eq!(events.last().map(|e| e.0), Some("lt-state"));
    }
}
