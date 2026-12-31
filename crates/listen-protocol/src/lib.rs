//! Wire types of Listen Together, shared by the server and the client. The design is
//! Metrolist's.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub thumbnail: Option<String>,
    #[serde(default)]
    pub duration_ms: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queued_by: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct User {
    pub user_id: String,
    pub username: String,
    pub is_host: bool,
    pub is_connected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RoomState {
    pub room_code: String,
    pub host_id: String,
    pub users: Vec<User>,
    pub current_track: Option<Track>,
    pub is_playing: bool,
    pub position_ms: i64,
    pub last_update_ms: i64,
    pub volume: f64,
    pub queue: Vec<Track>,
}

impl RoomState {
    pub fn live_position_ms(&self, now_ms: i64) -> i64 {
        let mut p = self.position_ms;
        if self.is_playing && self.last_update_ms > 0 {
            let elapsed = now_ms - self.last_update_ms;
            if elapsed > 0 {
                p += elapsed;
            }
        }
        p.max(0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Suggestion {
    pub id: String,
    pub from_user_id: String,
    pub from_username: String,
    pub track: Track,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackKind {
    Play,
    Pause,
    Seek,
    ChangeTrack,
    SyncQueue,
    SetVolume,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playback {
    pub kind: PlaybackKind,
    #[serde(default)]
    pub position_ms: i64,
    #[serde(default)]
    pub server_time_ms: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track: Option<Track>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue: Option<Vec<Track>>,
    #[serde(default)]
    pub playing: bool,
    #[serde(default)]
    pub volume: f64,
}

impl Playback {
    pub fn new(kind: PlaybackKind) -> Self {
        Playback {
            kind,
            position_ms: 0,
            server_time_ms: 0,
            track: None,
            queue: None,
            playing: false,
            volume: 0.0,
        }
    }
    pub fn at(kind: PlaybackKind, position_ms: i64) -> Self {
        Playback { position_ms, ..Playback::new(kind) }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    CreateRoom { username: String },
    JoinRoom { room_code: String, username: String },
    Reconnect { session_token: String },
    LeaveRoom,
    ApproveJoin { user_id: String },
    RejectJoin { user_id: String },
    KickUser { user_id: String },
    TransferHost { user_id: String },
    Playback(Playback),
    Suggest { track: Track },
    ApproveSuggestion { id: String },
    RejectSuggestion { id: String },
    RequestSync,
    Ping,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    RoomCreated { room_code: String, user_id: String, session_token: String, state: RoomState },
    JoinRequest { user_id: String, username: String },
    JoinApproved { user_id: String, session_token: String, state: RoomState },
    JoinRejected { reason: String },
    Reconnected { user_id: String, is_host: bool, state: RoomState },
    UserJoined { user: User },
    UserLeft { user_id: String },
    UserDisconnected { user_id: String },
    UserReconnected { user_id: String },
    HostChanged { host_id: String },
    SyncPlayback(Playback),
    SyncState { state: RoomState },
    SuggestionReceived { suggestion: Suggestion },
    SuggestionApproved { id: String },
    SuggestionRejected { id: String, reason: String },
    Kicked { reason: String },
    Error { code: String, message: String },
    Pong,
}

impl ClientMessage {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("serialize ClientMessage")
    }
}

impl ServerMessage {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("serialize ServerMessage")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_roundtrips_flat() {
        let p = Playback {
            kind: PlaybackKind::ChangeTrack,
            position_ms: 4200,
            server_time_ms: 0,
            track: Some(Track {
                id: "dQw4w9WgXcQ".into(),
                title: "x".into(),
                artist: "y".into(),
                thumbnail: None,
                duration_ms: 180_000,
                queued_by: None,
            }),
            queue: Some(vec![]),
            playing: true,
            volume: 0.0,
        };
        let msg = ClientMessage::Playback(p);
        let json = msg.to_json();
        assert!(json.contains("\"type\":\"playback\""));
        assert!(json.contains("\"kind\":\"change_track\""));
        let back: ClientMessage = serde_json::from_str(&json).unwrap();
        match back {
            ClientMessage::Playback(p) => {
                assert_eq!(p.kind, PlaybackKind::ChangeTrack);
                assert_eq!(p.position_ms, 4200);
                assert_eq!(p.track.unwrap().id, "dQw4w9WgXcQ");
            }
            _ => panic!("wrong variant"),
        }
    }

    #[test]
    fn unit_variant_roundtrips() {
        let json = ClientMessage::LeaveRoom.to_json();
        assert_eq!(json, "{\"type\":\"leave_room\"}");
        assert!(matches!(
            serde_json::from_str::<ClientMessage>(&json).unwrap(),
            ClientMessage::LeaveRoom
        ));
    }

    #[test]
    fn live_position_extrapolates_only_while_playing() {
        let mut s = RoomState { position_ms: 1000, last_update_ms: 10_000, ..Default::default() };
        assert_eq!(s.live_position_ms(15_000), 1000);
        s.is_playing = true;
        assert_eq!(s.live_position_ms(15_000), 6000);
        assert_eq!(s.live_position_ms(5_000), 1000);
    }
}
