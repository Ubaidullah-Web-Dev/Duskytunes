//! ListenTogether.qml: join or host a room, then see who is in it. The daemon keeps the room.

use super::kit::*;
use crate::app::{text, App, Message, Pending};
use crate::playback::ToastKind;
use crate::theme::{self, fs};
use crate::widgets::label;
use base64::{engine::general_purpose::STANDARD, Engine};
use iced::widget::{column, container, row, space, text as para};
use iced::{Center, Fill, Task};
use serde_json::{json, Value};

#[derive(Default)]
pub struct Together {
    pub open: bool,
    host: bool,
    name: String,
    server: String,
    invite: String,
    pub busy: bool,
}

#[derive(Debug, Clone)]
pub enum T {
    Open,
    Close,
    Host(bool),
    Name(String),
    Server(String),
    Invite(String),
    Go,
    Copy,
}

fn make_invite(server: &str, code: &str) -> String {
    format!("DUSKY~{}", STANDARD.encode(format!("{server}|{code}")))
}

/// The server (empty when only a bare room code was given) and the code.
fn parse_invite(raw: &str) -> Option<(String, String)> {
    let s = raw.trim();
    // Ryotunes makes the same invites under its own name.
    let Some(b64) = s.strip_prefix("DUSKY~").or_else(|| s.strip_prefix("RYO~")) else {
        return (!s.is_empty()).then(|| (String::new(), s.to_uppercase()));
    };
    let plain = String::from_utf8(STANDARD.decode(b64).ok()?).ok()?;
    let (server, code) = plain.split_once('|')?;
    (!code.is_empty()).then(|| (server.to_string(), code.to_uppercase()))
}

fn is_ws(u: &str) -> bool {
    let u = u.to_ascii_lowercase();
    u.starts_with("ws://") || u.starts_with("wss://")
}

pub fn in_room(lt: &Value) -> bool {
    !matches!(text(lt, "role"), "" | "none")
}

impl App {
    pub fn together(&mut self, m: T) -> Task<Message> {
        let t = &mut self.together;
        match m {
            T::Open => {
                *t = Together {
                    open: true,
                    name: text(&self.pb.auth, "name").trim().into(),
                    server: text(&self.pb.lt, "serverUrl").into(),
                    ..Together::default()
                };
                return iced::widget::operation::focus("lt-first");
            }
            T::Close => t.open = false,
            T::Host(h) => t.host = h,
            T::Name(s) => t.name = s,
            T::Server(s) => t.server = s,
            T::Invite(s) => t.invite = s,
            T::Go => {
                if t.busy {
                    return Task::none();
                }
                return match self.lt_request() {
                    Ok(()) => Task::none(),
                    Err(e) => self.say(e, ToastKind::Error),
                };
            }
            T::Copy => {
                let code =
                    make_invite(text(&self.pb.lt, "serverUrl"), text(&self.pb.lt, "roomCode"));
                return Task::batch([
                    iced::clipboard::write(code),
                    self.say("Invite copied, send it to a friend", ToastKind::Success),
                ]);
            }
        }
        Task::none()
    }

    fn lt_request(&mut self) -> Result<(), &'static str> {
        let known = text(&self.pb.lt, "serverUrl").to_string();
        let t = &mut self.together;
        let name = t.name.trim();
        if name.is_empty() {
            return Err("Enter a name first");
        }
        let (server, then) = if t.host {
            let u = t.server.trim();
            if u.is_empty() {
                return Err("Enter your sync server URL");
            }
            if !is_ws(u) {
                return Err("Use a ws:// or wss:// sync server address");
            }
            (u.to_string(), ("lt_create_room", json!({ "username": name })))
        } else {
            let (server, code) =
                parse_invite(&t.invite).ok_or("Paste the invite code your friend sent")?;
            let server = if server.is_empty() { known.clone() } else { server };
            if server.is_empty() {
                return Err("Paste the full invite from the host, it carries the server address");
            }
            if !is_ws(&server) {
                return Err("The invite does not contain a valid sync server");
            }
            (server, ("lt_join_room", json!({ "code": code, "username": name })))
        };
        t.busy = true;
        if server == known {
            self.request(then.0, then.1, Pending::Room(None));
        } else {
            self.request("lt_set_server_url", json!({ "url": server }), Pending::Room(Some(then)));
        }
        Ok(())
    }
}

pub fn view(app: &App) -> El<'_> {
    let l = &app.look;
    let (t, lt) = (&app.together, &app.pb.lt);
    let status = text(lt, "status");
    let mono = |s: String, c| label(s).font(theme::MONO).size(fs::XS).tracking(1.4).color(c);
    let note = |s: &'static str| para(s).size(fs::SM).color(l.ink_muted()).width(Fill);
    let send = |m: &'static str, p: Value| Some(Message::Call(m, p));
    let rows = |k: &str| lt.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let host = text(lt, "role") == "host";
    let head = container(
        row![
            column![
                row![
                    label("力").size(fs::SM).color(l.ink_muted()),
                    mono("SESSION / SYNC \u{b7} LT-01".into(), l.ink_muted())
                ]
                .spacing(8)
                .align_y(Center),
                label("Listen Together").font(theme::DISPLAY).size(fs::LG).color(l.p.ink),
            ]
            .spacing(1)
            .width(Fill),
            ib("close").size(fs::MD).dia(28.0).on(l, Some(Message::Together(T::Close)))
        ]
        .align_y(Center),
    )
    .padding([0, 16])
    .height(64)
    .align_y(Center);

    let mut col = column![].spacing(12).width(Fill);
    if lt.get("requesting").and_then(Value::as_bool).unwrap_or(false) && !in_room(lt) {
        let what = if status == "connecting" {
            "Connecting to the sync transport."
        } else {
            "Waiting for host approval."
        };
        col = col
            .push(mono("// SESSION / HANDSHAKE".into(), l.ink_faint()))
            .push(label(what).size(fs::MD).color(l.p.ink))
            .push(note("The music engine stays local until the session is accepted."))
            .push(pill(l, None, "Cancel request", false, send("lt_leave", json!({}))));
    } else if !in_room(lt) {
        type On = fn(String) -> Message;
        let entry = |id: &'static str,
                     name: &'static str,
                     what: &'static str,
                     hint: &'static str,
                     value: &str,
                     on: On|
         -> El<'_> {
            let b = typed(
                l,
                container(field(l, id, hint, value, fs::MD, on, Message::Together(T::Go)))
                    .padding([0, 12])
                    .height(36)
                    .align_y(Center)
                    .style(plate(l.p.paper, l.line(), l.radius())),
            );
            column![
                mono(name.into(), l.ink_muted()),
                para(what).size(fs::SM).color(l.ink_faint()),
                b
            ]
            .spacing(5)
            .into()
        };
        col = col.push(
            row![
                chip(l, "01 JOIN", !t.host, Message::Together(T::Host(false))),
                chip(l, "02 HOST", t.host, Message::Together(T::Host(true)))
            ]
            .spacing(8),
        );
        let who = |s| {
            entry("lt-name", "NAME", s, "Your name", &t.name, |s| Message::Together(T::Name(s)))
        };
        let go = |idle: &str, busy: &str| {
            pill(
                l,
                Some("group"),
                if t.busy { busy } else { idle },
                true,
                (!t.busy).then_some(Message::Together(T::Go)),
            )
        };
        col = if t.host {
            col.push(entry(
                "lt-first",
                "SYNC SERVER",
                "Your self-hosted WebSocket endpoint. It is remembered on this machine.",
                "wss://relay.example.org/ws",
                &t.server,
                |s| Message::Together(T::Server(s)),
            ))
            .push(who("The host identity other listeners will see."))
            .push(go("Start session", "Starting\u{2026}"))
        } else {
            col.push(entry(
                "lt-first",
                "INVITE",
                "Paste the code your friend sent. It already carries the server address.",
                "DUSKY~\u{2026}",
                &t.invite,
                |s| Message::Together(T::Invite(s)),
            ))
            .push(who("Shown to the other listeners in this room."))
            .push(go("Join session", "Connecting\u{2026}"))
        };
    } else {
        let now =
            format!("{} \u{b7} {}", if host { "HOST" } else { "GUEST" }, status.to_uppercase());
        let code = make_invite(text(lt, "serverUrl"), text(lt, "roomCode"));
        let code = container(
            row![label(code).font(theme::MONO).size(fs::SM).color(l.p.ink_dim).fill()]
                .align_y(Center),
        )
        .padding([0, 12])
        .height(36)
        .align_y(Center)
        .width(Fill)
        .style(plate(l.p.paper, l.line(), l.radius()));
        col = col
            .push(row![
                mono("// LIVE SESSION".into(), l.ink_faint()),
                space::horizontal(),
                mono(now, l.ink_muted())
            ])
            .push(
                row![
                    code,
                    pill(l, Some("link"), "Copy invite", false, Some(Message::Together(T::Copy)))
                ]
                .spacing(8)
                .align_y(Center),
            );
        if let Some(n) = lt.get("currentTrack").filter(|n| !n.is_null()) {
            let words = column![
                mono("NOW PLAYING".into(), l.ink_faint()),
                label(text(n, "title")).size(fs::MD).color(l.p.ink).fill(),
                label(text(n, "artist")).size(fs::SM).color(l.ink_muted()).fill()
            ];
            col = col.push(
                row![
                    artwork(app, text(n, "thumbnail"), 48.0, l.radius(), "music"),
                    words.width(Fill)
                ]
                .spacing(8)
                .align_y(Center),
            );
        }
        let small = |name| ib(name).size(fs::MD).dia(28.0);
        let title = |s: &str, n: usize| mono(format!("// {s} \u{b7} {n}"), l.ink_faint());
        let joins = rows("pendingJoins");
        if host && !joins.is_empty() {
            col = col.push(title("JOIN REQUESTS", joins.len()));
            for j in joins {
                let id = json!({ "userId": text(j, "userId") });
                col = col.push(
                    row![
                        label("?").font(theme::MONO).size(fs::MD).color(l.p.sun),
                        label(text(j, "username")).size(fs::MD).color(l.p.ink).fill(),
                        small("check-circle")
                            .tip("Let them in")
                            .on(l, send("lt_approve_join", id.clone())),
                        small("close").tip("Refuse").on(l, send("lt_reject_join", id)),
                    ]
                    .spacing(8)
                    .align_y(Center),
                );
            }
        }
        let users = rows("users");
        col = col.push(title("LISTENERS", users.len()));
        for u in users {
            let yes = |k: &str| u.get(k).and_then(Value::as_bool).unwrap_or(false);
            let me = !text(lt, "myId").is_empty() && text(u, "user_id") == text(lt, "myId");
            let here = yes("is_connected");
            let id = json!({ "userId": text(u, "user_id") });
            let name = format!("{}{}", text(u, "username"), if me { " \u{b7} YOU" } else { "" });
            let mut r = row![
                label(if here { "\u{25cf}" } else { "\u{25cb}" }).size(fs::SM).color(if here {
                    l.p.sun
                } else {
                    l.ink_faint()
                }),
                label(name).size(fs::MD).color(if here { l.p.ink } else { l.ink_faint() }).fill(),
                mono(if yes("is_host") { "HOST" } else { "LISTENER" }.into(), l.ink_faint())
            ]
            .spacing(8)
            .height(28)
            .align_y(Center);
            if host && !me {
                r = r
                    .push(
                        ib("account")
                            .size(fs::SM)
                            .dia(28.0)
                            .tip("Make host")
                            .on(l, send("lt_transfer_host", id.clone())),
                    )
                    .push(
                        ib("close").size(fs::SM).dia(28.0).tip("Remove").on(l, send("lt_kick", id)),
                    );
            }
            col = col.push(r);
        }
        let asks = rows("suggestions");
        if host && !asks.is_empty() {
            col = col.push(title("SUGGESTIONS", asks.len()));
            for s in asks {
                let (n, id) =
                    (s.get("track").unwrap_or(&Value::Null), json!({ "id": s.get("id") }));
                let by = format!("{} \u{b7} from {}", text(n, "artist"), text(s, "from_username"));
                let words = column![
                    label(text(n, "title")).size(fs::MD).color(l.p.ink).fill(),
                    label(by).size(fs::SM).color(l.ink_muted()).fill()
                ];
                col = col.push(
                    row![
                        words.width(Fill),
                        small("check-circle")
                            .tip("Play it")
                            .on(l, send("lt_approve_suggestion", id.clone())),
                        small("close").tip("No thanks").on(l, send("lt_reject_suggestion", id)),
                    ]
                    .spacing(8)
                    .align_y(Center),
                );
            }
        }
        let mut end = row![
            mono(format!("SYNC \u{b7} {}", status.to_uppercase()), l.ink_faint()),
            space::horizontal()
        ]
        .spacing(8)
        .align_y(Center);
        if !host {
            end = end.push(pill(
                l,
                Some("on-repeat"),
                "Re-sync",
                false,
                send("lt_request_sync", json!({})),
            ));
        }
        col = col.push(end.push(pill(l, None, "Leave", false, send("lt_leave", json!({})))));
    }
    let w = 680f32.min(app.size.width - 48.0);
    let body = container(
        super::frame::vscroll(l, "together", container(col).padding(16))
            .height(iced::Length::Shrink),
    )
    .max_height((app.size.height - 160.0).max(160.0));
    let sheet = column![head, hline(l.line()), body].width(w);
    container(sheet).style(plate(l.p.paper_lift, l.line_strong(), l.radius())).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invites_go_round() {
        let s = make_invite("wss://a.b/ws", "abc123");
        assert_eq!(parse_invite(&format!(" {s} ")), Some(("wss://a.b/ws".into(), "ABC123".into())));
        assert_eq!(parse_invite(&s.replace("DUSKY~", "RYO~")).unwrap().1, "ABC123");
        assert_eq!(parse_invite("xy9"), Some(("".into(), "XY9".into())));
        assert_eq!(
            (parse_invite(""), parse_invite("DUSKY~%%"), parse_invite("DUSKY~YQ==")),
            (None, None, None)
        );
        assert!(is_ws("WSS://x") && !is_ws("https://x"));
    }
}
