//! SettingsPage.qml, DownloadSettings.qml and DiagnosticsPage.qml: what they hold and what they do.
//! The daemon's settings live in `app.pb.settings`; the client's own in `app.prefs`.

use super::frame::vscroll;
use super::kit::*;
use super::sound::Snd;
use crate::app::{text, App, Lab, Message, Page, Pending};
use crate::face::{self, Face};
use crate::playback::ToastKind;
use crate::theme::{self, fs, Palette, SkinFile};
use crate::widgets::{button, icon, label};
use iced::widget::{button as looks, column, container, row, space, text as para};
use iced::{Center, Color, Fill, Shadow, Task};
use serde_json::{json, Value};
use std::time::Duration;

const REPO: &str = "https://github.com/Ubaidullah-Web-Dev/Duskytunes";
const LATEST: &str = "https://api.github.com/repos/Ubaidullah-Web-Dev/Duskytunes/releases/latest";
const INSTALLER: &str =
    "https://raw.githubusercontent.com/Ubaidullah-Web-Dev/Duskytunes/main/install.sh";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const DEFAULT_NAME: &str = "Duskytunes";

const SECTIONS: [(&str, &str); 10] = [
    ("general", "General"),
    ("playback", "Playback"),
    ("audiophile", "Audiophile"),
    ("downloads", "Downloads"),
    ("data", "Data & storage"),
    ("account", "Account"),
    ("local", "Local music"),
    ("playlists", "Playlists"),
    ("diagnostics", "Diagnostics"),
    ("about", "About"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    MusicFolder,
    DownloadFolder,
    Import,
    Export,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Update {
    #[default]
    Idle,
    Checking,
    Installing,
    Installed,
    Failed,
}

#[derive(Debug, Clone)]
pub enum Set {
    Section(&'static str),
    /// A daemon setting.
    Put(&'static str, String),
    /// One of the client's own settings.
    Pref(&'static str, Value),
    /// The same while a slider is dragged: applied, not yet saved.
    Drag(&'static str, Value),
    SavePrefs,
    Autostart(bool),
    Quality(&'static str),
    Discord(bool),
    DiscordName(String),
    DiscordSave,
    DiscordReset,
    Fork,
    ForkName(String),
    ForkCreate,
    OpenSkins,
    Proxy(String),
    ProxySave,
    ClearCaches,
    Client(String),
    UseAccount(String),
    Browse(Pick),
    Picked(Pick, Option<String>),
    Rescan,
    RemoveFolder(String),
    Form(&'static str, Value),
    FormSave,
    CheckUpdate,
    Checked(Result<Value, String>),
    Install,
    InstallTick,
    Restart,
    Quit,
    Notes,
    LogLevel(&'static str),
    LogSource(&'static str),
    LogQuery(String),
    LogRefresh,
    LogCopy,
}

/// Replies this page waits for.
#[derive(Debug, Clone)]
pub enum Got {
    Values,
    Clients,
    Discord,
    DiscordName(String),
    Autostart(String),
    Quality,
    Proxy,
    Caches,
    Identities,
    Switched,
    Folders,
    Transfer,
    Exported,
    Form,
    FormSaved,
    Logs,
    Update,
}

#[derive(Default)]
pub struct Settings {
    pub section: &'static str,
    pub loaded: bool,
    clients: Vec<String>,
    discord: String,
    discord_name: String,
    proxy: String,
    skins: Vec<SkinFile>,
    skin_error: String,
    fork: Option<String>,
    folders: Vec<String>,
    identities: Vec<Value>,
    clearing: bool,
    importing: bool,
    exporting: bool,
    /// Download preferences as edited, and as saved.
    form: Value,
    form_saved: Value,
    form_busy: bool,
    form_error: String,
    pub update: Update,
    update_info: Option<Value>,
    update_error: String,
    target: String,
    ticks: u32,
    notes: bool,
    log: Value,
    log_loading: bool,
    log_error: String,
    log_level: &'static str,
    log_source: &'static str,
    log_query: String,
}

fn version_parts(v: &str) -> Option<[u64; 3]> {
    let v = v.trim();
    let mut it = v.strip_prefix('v').unwrap_or(v).split('.').map(|p| p.parse::<u64>().ok());
    let out = [it.next()??, it.next()??, it.next().unwrap_or(Some(0))?];
    it.next().is_none().then_some(out)
}
fn is_newer(candidate: &str, current: &str) -> bool {
    match (version_parts(candidate), version_parts(current)) {
        (Some(a), Some(b)) => a > b,
        (Some(_), None) => true,
        _ => false,
    }
}

/// "My Skin!" -> "my-skin".
fn kebab(s: &str) -> String {
    let words = s.to_lowercase();
    words
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// Add or remove a name in a comma-separated list.
fn toggled(list: &str, name: &str) -> String {
    let mut v: Vec<&str> = list.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
    match v.iter().position(|s| *s == name) {
        Some(i) => {
            v.remove(i);
        }
        None => v.push(name),
    }
    v.join(",")
}

fn fmt_bytes(n: u64) -> String {
    match n {
        0..=1023 => format!("{n} B"),
        1024..=1_048_575 => format!("{} KB", (n as f64 / 1024.0).round()),
        _ => format!("{:.1} MB", n as f64 / 1_048_576.0),
    }
}

/// The version on disk now: newer than the running one once an update has been installed.
fn installed_version() -> String {
    std::fs::read_to_string(theme::share_dir().join("version"))
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

/// Start something that outlives this window.
fn detach(cmd: &str, args: &[&str]) {
    if let Ok(mut child) = std::process::Command::new(cmd).args(args).spawn() {
        // Reap it, so a closed file manager does not stay behind as a zombie.
        std::thread::spawn(move || child.wait());
    }
}

/// The end of a long path says more than its start.
pub fn shorten(s: &str, most: usize) -> String {
    let n = s.chars().count();
    if n <= most {
        s.into()
    } else {
        format!("\u{2026}{}", s.chars().skip(n + 1 - most).collect::<String>())
    }
}

/// zenity's answer, or nothing when it was cancelled.
async fn pick(what: Pick) -> Option<String> {
    let args: &[&str] = match what {
        Pick::MusicFolder => &["--directory", "--title=Choose a music folder"],
        Pick::DownloadFolder => &["--directory", "--title=Choose a download folder"],
        Pick::Import => &["--title=Import a playlist file"],
        Pick::Export => &[
            "--save",
            "--confirm-overwrite",
            "--title=Export the queue",
            "--filename=duskytunes-queue.json",
        ],
    };
    let out = tokio::process::Command::new("zenity")
        .arg("--file-selection")
        .args(args)
        .output()
        .await
        .ok()?;
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !path.is_empty()).then_some(path)
}

/// GitHub's latest release, as the page shows it.
async fn latest_release() -> Result<Value, String> {
    let req = crate::art::client().get(LATEST).header("Accept", "application/vnd.github+json");
    let resp = req.send().await.map_err(|e| e.to_string())?;
    if resp.status().as_u16() == 404 {
        return Ok(json!({ "latestVersion": VERSION, "available": false }));
    }
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let body = resp.text().await.map_err(|e| e.to_string())?;
    let rel: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let tag = text(&rel, "tag_name").trim_start_matches('v');
    let newer = is_newer(tag, VERSION);
    Ok(json!({ "latestVersion": tag, "available": newer, "canInstall": newer,
        "releaseUrl": text(&rel, "html_url"), "notes": text(&rel, "body") }))
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default()
}

impl App {
    /// A daemon setting, "" when it was never set.
    pub fn setting(&self, k: &str) -> &str {
        text(&self.pb.settings, k)
    }
    fn apply_setting(&mut self, k: &str, v: &str) {
        if !self.pb.settings.is_object() {
            self.pb.settings = json!({});
        }
        self.pb.settings[k] = json!(v);
    }
    fn put(&mut self, k: &str, v: &str, then: Pending) {
        self.apply_setting(k, v);
        self.request("set_setting", json!({ "key": k, "value": v }), then);
    }
    fn ask(&mut self, method: &str, params: Value, got: Got) {
        self.request(method, params, Pending::Set(got));
    }

    /// The page was opened, perhaps at a section.
    pub fn open_settings(&mut self) {
        let want = text(&self.route().params, "section").to_string();
        let section = SECTIONS.iter().find(|s| s.0 == want).map_or("general", |s| s.0);
        self.scan_skins();
        self.ask("get_settings", json!({}), Got::Values);
        self.ask("get_stream_clients", json!({}), Got::Clients);
        self.enter(section);
    }
    pub fn scan_skins(&mut self) {
        (self.settings.skins, self.settings.skin_error) = theme::scan_skins();
    }
    fn enter(&mut self, section: &'static str) {
        self.settings.section = section;
        if section == "playback" {
            self.ask_playing();
        }
        match section {
            "general" => self.ask("discord_status", json!({}), Got::Discord),
            "account" => self.ask("get_account_identities", json!({}), Got::Identities),
            "local" => self.ask("get_local_library", json!({}), Got::Folders),
            "downloads" => self.ask("get_download_settings", json!({}), Got::Form),
            "diagnostics" => self.read_log(),
            _ => {}
        }
    }
    fn read_log(&mut self) {
        let s = &mut self.settings;
        s.log_loading = true;
        s.log_error.clear();
        let level = if s.log_level.is_empty() { "warn" } else { s.log_level };
        let source = if s.log_source.is_empty() { "all" } else { s.log_source };
        let p = json!({ "level": level, "source": source, "query": s.log_query, "limit": 500 });
        self.ask("get_logs", p, Got::Logs);
    }

    pub fn set(&mut self, m: Set) -> Task<Message> {
        let s = &mut self.settings;
        match m {
            Set::Section(k) => {
                self.enter(k);
                let top = iced::widget::scrollable::AbsoluteOffset { x: 0.0, y: 0.0 };
                return iced::widget::operation::scroll_to("page", top);
            }
            Set::Put(k, v) => self.put(k, &v, Pending::Report),
            Set::Pref(k, v) => {
                self.prefs.set(k, v);
                self.prefs.save();
                if k == "videoHeight" {
                    return self.film_again();
                }
                self.retheme();
            }
            Set::Drag(k, v) => self.prefs.set(k, v),
            Set::SavePrefs => self.prefs.save(),
            Set::Autostart(on) => {
                let before = self.setting("autostart").to_string();
                self.put(
                    "autostart",
                    if on { "true" } else { "false" },
                    Pending::Set(Got::Autostart(before)),
                );
            }
            Set::Quality(q) => self.put("quality", q, Pending::Set(Got::Quality)),
            Set::Discord(on) => {
                self.put("discord_rpc", if on { "true" } else { "false" }, Pending::Report);
                self.ask("discord_status", json!({}), Got::Discord);
            }
            Set::DiscordName(n) => s.discord_name = n.chars().take(128).collect(),
            Set::DiscordReset => {
                s.discord_name = DEFAULT_NAME.into();
                return self.set(Set::DiscordSave);
            }
            Set::DiscordSave => {
                let name = match s.discord_name.trim() {
                    "" => DEFAULT_NAME.to_string(),
                    n => n.to_string(),
                };
                if name.chars().count() < 2 {
                    return self.say(
                        "Discord presence title must be between 2 and 128 characters",
                        ToastKind::Error,
                    );
                }
                s.discord_name = name.clone();
                self.put(
                    "discord_presence_name",
                    &name,
                    Pending::Set(Got::DiscordName(name.clone())),
                );
            }
            Set::Fork => {
                s.fork = if s.fork.is_some() { None } else { Some(String::new()) };
                if s.fork.is_some() {
                    return iced::widget::operation::focus("fork");
                }
            }
            Set::ForkName(n) => s.fork = Some(n),
            Set::ForkCreate => {
                let id = kebab(s.fork.as_deref().unwrap_or_default());
                if id.is_empty() {
                    return self.say("Name the new skin first", ToastKind::Error);
                }
                match theme::fork(&self.look.t, &id) {
                    Ok(file) => {
                        self.settings.fork = None;
                        self.prefs.set("skin", id.as_str());
                        self.prefs.save();
                        self.retheme();
                        detach("xdg-open", &[&file.to_string_lossy()]);
                        let done = format!(
                            "Created skin \u{201c}{id}\u{201d} \u{2014} opening it to edit"
                        );
                        return self.say(done, ToastKind::Success);
                    }
                    Err(e) => return self.say(e, ToastKind::Error),
                }
            }
            Set::OpenSkins => {
                let dir = theme::skins_dir();
                let _ = std::fs::create_dir_all(&dir);
                detach("xdg-open", &[&dir.to_string_lossy()]);
            }
            Set::Proxy(p) => s.proxy = p,
            Set::ProxySave => {
                let p = s.proxy.trim().to_string();
                s.proxy = p.clone();
                self.put("proxy", &p, Pending::Set(Got::Proxy));
            }
            Set::ClearCaches => {
                s.clearing = true;
                self.ask("clear_caches", json!({}), Got::Caches);
            }
            Set::Client(name) => {
                let next = toggled(self.setting("disabled_stream_clients"), &name);
                self.put("disabled_stream_clients", &next, Pending::Report);
            }
            Set::UseAccount(key) => {
                self.ask("switch_account", json!({ "selectionKey": key }), Got::Switched)
            }
            Set::Browse(what) => {
                return Task::perform(pick(what), move |p| Message::Set(Set::Picked(what, p)))
            }
            Set::Picked(_, None) => {}
            Set::Picked(Pick::MusicFolder, Some(p)) => {
                self.ask("add_local_folder", json!({ "path": p }), Got::Folders)
            }
            Set::Picked(Pick::DownloadFolder, Some(p)) => s.form["path"] = json!(p),
            Set::Picked(Pick::Import, Some(p)) => {
                s.importing = true;
                self.ask("import_playlist_file", json!({ "path": p }), Got::Transfer);
            }
            Set::Picked(Pick::Export, Some(p)) => {
                if self.pb.queue_items.is_empty() {
                    return Task::none();
                }
                s.exporting = true;
                let title = if self.pb.source_name.is_empty() {
                    "Duskytunes Queue"
                } else {
                    &self.pb.source_name
                };
                let p = json!({ "title": title, "items": self.pb.queue_items, "path": p });
                self.ask("export_playlist_file", p, Got::Exported);
            }
            Set::Rescan => self.ask("get_local_library", json!({}), Got::Folders),
            Set::RemoveFolder(p) => {
                self.ask("remove_local_folder", json!({ "path": p }), Got::Folders)
            }
            Set::Form(k, v) => s.form[k] = v,
            Set::FormSave => {
                if s.form_busy || s.form == s.form_saved {
                    return Task::none();
                }
                s.form["path"] = json!(text(&s.form, "path").trim());
                s.form_busy = true;
                s.form_error.clear();
                let p = json!({ "settings": s.form });
                self.ask("set_download_settings", p, Got::FormSaved);
            }
            Set::CheckUpdate => {
                if matches!(s.update, Update::Checking | Update::Installing) {
                    return Task::none();
                }
                s.update = Update::Checking;
                s.update_error.clear();
                s.notes = false;
                return Task::perform(latest_release(), |r| Message::Set(Set::Checked(r)));
            }
            Set::Checked(Ok(info)) => {
                s.update_info = Some(info);
                s.update = Update::Idle;
            }
            // GitHub's API was out of reach: the daemon knows another way.
            Set::Checked(Err(_)) => self.ask("check_for_updates", json!({}), Got::Update),
            Set::Install => {
                if s.update == Update::Installing {
                    return Task::none();
                }
                s.update = Update::Installing;
                s.update_error.clear();
                s.ticks = 0;
                s.target = s
                    .update_info
                    .as_ref()
                    .map(|i| text(i, "latestVersion").to_string())
                    .unwrap_or_default();
                detach("sh", &["-c", "curl -fsSL \"$1\" | bash", "duskytunes-update", INSTALLER]);
                return self.say("Opening the Duskytunes installer\u{2026}", ToastKind::Info);
            }
            Set::InstallTick => {
                s.ticks += 1;
                if !s.target.is_empty() && installed_version() == s.target {
                    s.update = Update::Installed;
                } else if s.ticks >= 450 {
                    s.update_error =
                        format!("the installer did not finish. Run it in a terminal: curl -fsSL {INSTALLER} | bash");
                    s.update = Update::Failed;
                }
            }
            Set::Restart => {
                // The new client starts once the old daemon has let go of its lock.
                let run = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
                let lock = format!("{run}/duskytunes/duskytunesd.sock.lock");
                let script = "flock -w 60 \"$1\" -c true 2>/dev/null; exec duskytunes";
                detach("sh", &["-c", script, "duskytunes-update-restart", &lock]);
                self.request("quit", json!({}), Pending::Quiet);
                let wait = async { tokio::time::sleep(Duration::from_millis(400)).await };
                return Task::perform(wait, |_| Message::Set(Set::Quit));
            }
            Set::Quit => return crate::app::leave_app(),
            Set::Notes => s.notes = !s.notes,
            Set::LogLevel(k) => {
                s.log_level = k;
                self.read_log();
            }
            Set::LogSource(k) => {
                s.log_source = k;
                self.read_log();
            }
            Set::LogQuery(q) => s.log_query = q,
            Set::LogRefresh => self.read_log(),
            Set::LogCopy => {
                let lines: Vec<String> = entries(&s.log).iter().map(log_line).collect();
                let done = format!("{} log lines copied", lines.len());
                return Task::batch([
                    iced::clipboard::write(lines.join("\n")),
                    self.say(done, ToastKind::Success),
                ]);
            }
        }
        Task::none()
    }

    pub fn settings_reply(&mut self, got: Got, res: Result<Value, String>) -> Task<Message> {
        let s = &mut self.settings;
        let v = match res {
            Ok(v) => v,
            Err(e) => {
                match got {
                    Got::Values => s.loaded = true,
                    Got::Clients | Got::Discord => {}
                    Got::Identities => s.identities.clear(),
                    Got::Autostart(before) => {
                        self.apply_setting("autostart", &before);
                        return self.say(e, ToastKind::Error);
                    }
                    Got::Form | Got::FormSaved => {
                        s.form_busy = false;
                        s.form_error = e;
                    }
                    Got::Logs => {
                        s.log_loading = false;
                        s.log_error = e;
                    }
                    Got::Update => {
                        s.update = Update::Failed;
                        s.update_error = e;
                    }
                    _ => {
                        s.clearing = false;
                        s.importing = false;
                        s.exporting = false;
                        return self.say(e, ToastKind::Error);
                    }
                }
                return Task::none();
            }
        };
        let done = match got {
            Got::Values => {
                s.loaded = true;
                s.proxy = text(&v, "proxy").into();
                s.discord_name = match text(&v, "discord_presence_name").trim() {
                    "" => DEFAULT_NAME.into(),
                    n => n.into(),
                };
                self.pb.settings = v;
                return Task::none();
            }
            Got::Clients => {
                s.clients = strings(&v);
                return Task::none();
            }
            Got::Discord => {
                s.discord = text(&v, "status").into();
                return Task::none();
            }
            Got::Autostart(_) => return Task::none(),
            Got::DiscordName(n) => format!("Discord now shows \u{201c}Listening to {n}\u{201d}"),
            Got::Quality => {
                self.request("clear_caches", json!({ "rotate": false }), Pending::Quiet);
                "Audio quality updated".into()
            }
            Got::Proxy => "Proxy saved \u{2014} restart to apply".into(),
            Got::Caches => {
                s.clearing = false;
                if v.get("visitorDataRefreshed") == Some(&json!(false)) {
                    let m = "Caches cleared \u{2014} offline, playback ID will retry on next play";
                    return self.say(m, ToastKind::Info);
                }
                "Playback caches cleared".into()
            }
            Got::Identities => {
                s.identities = v.as_array().cloned().unwrap_or_default();
                return Task::none();
            }
            Got::Switched => {
                self.ask("get_account_identities", json!({}), Got::Identities);
                "Account switched".into()
            }
            Got::Folders => {
                s.folders = v.get("folders").map(strings).unwrap_or_default();
                if self.page() == crate::app::Page::Library && self.library_tab() == "local" {
                    self.route_mut().media.data = Some(super::library::as_collection(v));
                }
                return Task::none();
            }
            Got::Transfer => {
                s.importing = false;
                let songs = v.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
                if songs.is_empty() {
                    return self.say("That playlist file has no tracks.", ToastKind::Error);
                }
                let title = text(&v, "title").to_string();
                self.request(
                    "create_playlist",
                    json!({ "title": title }),
                    Pending::Created(title, songs),
                );
                return Task::none();
            }
            Got::Exported => {
                s.exporting = false;
                "Queue exported".into()
            }
            Got::Form | Got::FormSaved => {
                s.form_busy = false;
                s.form_error.clear();
                s.form = v.clone();
                s.form_saved = v.clone();
                self.downloads.settings = v;
                if !matches!(got, Got::FormSaved) {
                    return Task::none();
                }
                "Download preferences saved".into()
            }
            Got::Logs => {
                s.log_loading = false;
                s.log = v;
                return Task::none();
            }
            Got::Update => return self.set(Set::Checked(Ok(v))),
        };
        self.say(done, ToastKind::Success)
    }
}

fn entries(log: &Value) -> &[Value] {
    log.get("entries").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
}
fn log_line(e: &Value) -> String {
    let at = crate::clock::stamp(e.get("ts").and_then(Value::as_f64).unwrap_or(0.0));
    format!(
        "{at} [{}] {} {}: {}",
        text(e, "level"),
        text(e, "source"),
        text(e, "target"),
        text(e, "message")
    )
}

// --- the page ----------------------------------------------------------------------------------

fn prose<'a>(s: impl Into<String>, size: f32, c: Color) -> El<'a> {
    para(s.into())
        .size(size)
        .line_height(theme::natural_line(theme::ui()))
        .color(c)
        .width(Fill)
        .into()
}
fn small<'a>(l: &Look, s: impl Into<String>) -> El<'a> {
    prose(s, fs::SM, l.ink_muted())
}
fn faint<'a>(l: &Look, s: impl Into<String>) -> El<'a> {
    prose(s, fs::SM, l.ink_faint())
}
fn title<'a>(l: &Look, s: impl Into<String>) -> El<'a> {
    prose(s, fs::MD, l.p.ink)
}
fn below<'a>(top: f32, e: impl Into<El<'a>>) -> El<'a> {
    container(e).width(Fill).padding(pad(top, 0.0, 0.0, 0.0)).into()
}

/// A name and what it does, with its control on the right.
fn item<'a>(l: &Look, name: &str, desc: &str, control: El<'a>) -> El<'a> {
    let mut words = column![title(l, name)].spacing(1).width(Fill);
    if !desc.is_empty() {
        words = words.push(small(l, desc));
    }
    row![words, control].spacing(16).align_y(Center).into()
}
fn flip<'a>(l: &Look, name: &str, desc: &str, on: bool, msg: Set) -> El<'a> {
    item(l, name, desc, toggle(l, on, Message::Set(msg)))
}
fn wrapped<'a>(items: Vec<El<'a>>, gap: f32) -> El<'a> {
    row(items).spacing(gap).wrap().vertical_spacing(gap).into()
}
fn boxed<'a>(l: &Look, f: El<'a>) -> container::Container<'a, Message> {
    container(f).padding([0, 8]).height(36).align_y(Center).style(plate(
        l.p.paper_lift,
        l.line(),
        l.radius(),
    ))
}
fn link<'a>(l: &Look, name: &str, url: &str) -> El<'a> {
    btn(l, Some("link"), name, false, Message::Call("open_external", json!({ "url": url })))
}
/// Signed in to Spotify without Premium.
pub fn free(spotify: &Value) -> bool {
    spotify.get("premium").and_then(Value::as_bool) == Some(false)
}
fn tf(on: bool) -> String {
    if on {
        "true".into()
    } else {
        "false".into()
    }
}

pub fn view(app: &App) -> El<'_> {
    let l = &app.look;
    let s = &app.settings;
    let mut rail = column![
        label("Settings").font(theme::display()).size(fs::XL + 6.0).color(l.p.ink),
        space().height(4)
    ]
    .spacing(4)
    .padding(12)
    .width(Fill);
    for (k, name) in SECTIONS {
        rail = rail.push(rail_item(l, name, s.section == k, Message::Set(Set::Section(k))));
    }
    let rail = row![
        container(vscroll(l, "settings-rail", rail)).width(if app.size.width < 820.0 {
            140.0
        } else {
            183.0
        }),
        vline(l.line(), Fill)
    ];
    let body: El = if s.loaded {
        let content = match s.section {
            "playback" => playback(app),
            "audiophile" => audiophile(app),
            "downloads" => downloads(app),
            "data" => data(app),
            "account" => account(app),
            "local" => local(app),
            "playlists" => playlists(app),
            "diagnostics" => diagnostics(app),
            "about" => about(app),
            _ => general(app),
        };
        // A name and its switch stay within one glance of each other.
        let content = container(content).max_width(920).padding(pad(16.0, 24.0, 64.0, 24.0));
        vscroll(l, "page", container(content).center_x(Fill)).into()
    } else {
        container(label("Loading\u{2026}").size(fs::MD).color(l.ink_muted())).center(Fill).into()
    };
    row![rail, body].height(Fill).into()
}

fn rail_item<'a>(l: &Look, name: &str, on: bool, msg: Message) -> El<'a> {
    let t = l.t.clone();
    let accent = l.accent;
    let c = if on { l.on_accent(accent) } else { l.p.ink_dim };
    let r = label(name).size(fs::MD).color(c).fill();
    button(container(r).height(Fill).align_y(Center))
        .padding([0, 10])
        .width(Fill)
        .height(36)
        .on_press(msg)
        .style(move |_, st| looks::Style {
            background: match (on, st) {
                (true, _) => Some(accent.into()),
                (_, looks::Status::Hovered | looks::Status::Pressed) => Some(t.tint10().into()),
                _ => None,
            },
            text_color: c,
            border: border(Color::TRANSPARENT, 0.0, t.radius()),
            shadow: Shadow::default(),
            snap: true,
        })
        .into()
}

/// SkinCard.qml.
fn skin_card<'a>(
    l: &Look,
    name: &str,
    author: &str,
    p: &Palette,
    badge: &str,
    on: bool,
    msg: Message,
) -> El<'a> {
    let (t, accent) = (l.t.clone(), l.accent);
    let strip = row([p.paper, p.paper_lift, p.ink, p.sun, p.bone]
        .map(|c| container(space()).width(Fill).height(36).style(bg(c)).into()));
    let mut head = row![label(name).size(fs::MD).color(l.p.ink).fill()].spacing(8).align_y(Center);
    if on {
        head = head.push(icon("check-circle", fs::MD).color(l.accent));
    }
    let mut by =
        row![label(author).font(theme::mono()).size(fs::MICRO).color(l.ink_faint()).fill()]
            .spacing(8)
            .align_y(Center);
    if !badge.is_empty() {
        let hot = badge == "Generated";
        let word = eyebrow(badge, if hot { l.accent } else { l.ink_faint() });
        let line = if hot { l.accent } else { l.line() };
        by = by.push(container(word).padding([0, 6]).center_y(16).style(plate(
            Color::TRANSPARENT,
            line,
            -4.0,
        )));
    }
    button(column![strip, head, container(by).height(16).align_y(Center)].spacing(8))
        .padding(12)
        .width(200)
        .on_press(msg)
        .style(move |_, st| {
            let hovered = matches!(st, looks::Status::Hovered | looks::Status::Pressed);
            looks::Style {
                background: (on || hovered).then(|| t.tint5().into()),
                text_color: t.p.ink,
                border: border(
                    if on {
                        accent
                    } else if hovered {
                        t.line_strong()
                    } else {
                        t.line()
                    },
                    1.0,
                    t.radius(),
                ),
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into()
}

/// An interface as a card, with a small picture of what makes it one.
fn face_card<'a>(app: &App, f: Face, on: bool) -> El<'a> {
    let l = &app.look;
    let (t, accent) = (l.t.clone(), l.accent);
    let dark = f.drawn_dark();
    let p = f.colours(dark).unwrap_or(theme::Palette::paper_dark());
    let name = label(f.name()).size(fs::LG).color(l.p.ink).font(theme::bold()).fill();
    let mut head = row![name].spacing(8).align_y(Center);
    if on {
        head = head.push(icon("check-circle", fs::MD).color(l.accent));
    }
    let words = container(para(f.words()).size(fs::SM).color(l.ink_muted())).height(36);
    let pic = container(super::faces::preview(f, &p)).width(Fill).height(112).clip(true);
    let b = button(column![pic.style(bg(p.paper)), head, words].spacing(8))
        .padding(12)
        .width(232)
        .on_press(Message::Interface(f));
    b.style(move |_, st| {
        let hovered = matches!(st, looks::Status::Hovered | looks::Status::Pressed);
        let line = match (on, hovered) {
            (true, _) => accent,
            (_, true) => t.line_strong(),
            _ => t.line(),
        };
        looks::Style {
            background: (on || hovered).then(|| t.tint5().into()),
            text_color: t.p.ink,
            border: border(line, 1.0, t.radius()),
            ..looks::Style::default()
        }
    })
    .into()
}

const VIDEO: [(&str, &str); 4] =
    [("360", "360p"), ("480", "480p"), ("720", "720p"), ("1080", "1080p")];

fn chips<'a>(
    l: &Look,
    all: &[(&'static str, &str)],
    now: &str,
    msg: impl Fn(&'static str) -> Set,
) -> El<'a> {
    row(all.iter().map(|(k, name)| chip(l, name, now == *k, Message::Set(msg(k)))))
        .spacing(8)
        .into()
}

fn general(app: &App) -> El<'_> {
    let l = &app.look;
    let s = &app.settings;
    let skin = app.prefs.skin();
    let on = |k: &str| app.setting(k) == "true";
    let not_off = |k: &str| app.setting(k) != "false";

    let choose = |id: &str| Message::Set(Set::Pref("skin", json!(id)));
    let mut cards = vec![skin_card(
        l,
        "System",
        "Follow the Dusky desktop",
        &l.p,
        "",
        skin == "system",
        choose("system"),
    )];
    for f in &s.skins {
        let author = match text(&f.manifest, "author") {
            "" => "unknown",
            a => a,
        };
        let made = f
            .manifest
            .get("generated")
            .is_some_and(|g| !matches!(g, Value::Null | Value::Bool(false)));
        let badge = if made { "Generated".to_string() } else { sentence(&f.source.to_uppercase()) };
        cards.push(skin_card(
            l,
            &f.name,
            author,
            &f.palette(),
            &badge,
            skin == f.id,
            choose(&f.id),
        ));
    }
    let own = app.prefs.own_colours();
    let worn_face = face::now();
    let previews = Face::ALL.map(|f| face_card(app, f, f == worn_face)).into();
    let mut faces = column![
        title(l, "Interface"),
        small(l, "How the whole window is laid out: its pages, type, player and mini player. Each has a picture of the sound of its own; press V to swap it for one of the twelve styles."),
        below(8.0, wrapped(previews, 12.0)),
    ]
    .spacing(4);
    if worn_face != Face::Lithic {
        let colours = [("own", "Its own colours"), ("skin", "My skin")];
        let now = if own { "own" } else { "skin" };
        faces = faces.push(below(
            10.0,
            chips(l, &colours, now, |k| Set::Pref("interfaceColours", json!(k))),
        ));
        if own {
            let tones = [("system", "Follow the desktop"), ("light", "Light"), ("dark", "Dark")];
            let tone = app.prefs.interface_tone();
            faces = faces.push(below(
                4.0,
                chips(l, &tones, &tone, |k| Set::Pref("interfaceTone", json!(k))),
            ));
            faces = faces.push(below(
                4.0,
                faint(l, "The skin below is not in use while the interface wears its own colours."),
            ));
        }
    }
    let mut look = column![
        faces,
        space().height(22),
        title(l, "Skin"),
        small(l, "The palette Duskytunes wears. System follows your Dusky desktop; install more skins or drop a folder in ~/.config/duskytunes/skins to add your own."),
        below(8.0, wrapped(cards, 12.0)),
    ]
    .spacing(4);
    let mode = app.prefs.theme_mode();
    let current = s.skins.iter().find(|f| f.id == skin);
    if skin != "system" && current.is_none() {
        look = look.push(below(
            4.0,
            prose(
                format!("Skin \u{201c}{skin}\u{201d} is not installed; showing Paper."),
                fs::SM,
                l.p.alert,
            ),
        ));
    } else if !s.skin_error.is_empty() {
        look = look.push(below(4.0, prose(s.skin_error.clone(), fs::SM, l.p.alert)));
    } else if mode != "system" && current.is_some_and(|f| !f.has_mode(&mode)) {
        let other = if mode == "dark" { "light" } else { "dark" };
        look = look.push(below(
            4.0,
            faint(l, format!("This skin has no {mode} mode; showing its {other}.")),
        ));
    }
    look = look.push(below(
        8.0,
        wrapped(
            vec![
                btn(l, Some("library"), "Open skins folder", false, Message::Set(Set::OpenSkins)),
                btn(l, Some("add"), "New skin from current", false, Message::Set(Set::Fork)),
                btn(l, Some("repeat"), "Reload", false, Message::ThemeChanged),
                link(l, "Skins guide", &format!("{REPO}/blob/main/docs/SKINS.md")),
            ],
            8.0,
        ),
    ));
    if let Some(name) = &s.fork {
        let f = field(
            l,
            "fork",
            "my-skin-name",
            name,
            fs::MD,
            |n| Message::Set(Set::ForkName(n)),
            Message::Set(Set::ForkCreate),
        );
        let r = row![
            typed(l, boxed(l, f).max_width(320)),
            btn(l, None, "Create", true, Message::Set(Set::ForkCreate))
        ]
        .spacing(8);
        look = look.push(below(4.0, r));
    }
    let worn = app.prefs.get("albumColors").and_then(Value::as_bool).unwrap_or(false);
    look = look.push(below(
        12.0,
        flip(l, "Colours from the album cover", "The whole window takes on the colours of what plays and goes back to your theme when nothing does.",
            worn, Set::Pref("albumColors", json!(!worn))),
    ));
    let choice = app.statue_choice();
    let mut figures = vec![("", "By itself"), ("each", "One for each song")];
    figures.extend(crate::stone::FIGURES.iter().map(|f| (f.key, f.name)));
    let figures = figures
        .into_iter()
        .map(|(k, name)| chip(l, name, choice == k, Message::StatueIs(k)))
        .collect();
    let statues = below(
        12.0,
        column![
            title(l, "Statue"),
            small(l, "Who stands on Home. By itself, it is Terpsichore in the dark and the goddess where it is light."),
            wrapped(figures, 8.0)
        ]
        .spacing(6),
    );
    if crate::face::now() == crate::face::Face::Lithic {
        look = look.push(statues);
    }
    let modes = [("system", "System"), ("light", "Light"), ("dark", "Dark")];
    let history = if app.signed_in() {
        "Register completed plays in your YouTube Music history."
    } else {
        "Sign in to register completed plays in your YouTube Music history."
    };
    let scale = if app.setting("ui_scale").is_empty() { "110" } else { app.setting("ui_scale") };
    let scales = ["80", "90", "100", "110", "120", "130", "140"].map(|n| {
        chip(l, &format!("{n}%"), scale == n, Message::Set(Set::Put("ui_scale", n.into())))
    });

    let factor = app.prefs.scroll_factor();
    let round = |v: f64| json!((v * 10.0).round() / 10.0);
    let mono = |t: &str| label(t).font(theme::mono()).size(fs::XS).color(l.ink_muted());
    let speed = track(
        l,
        4.5,
        factor as f64 - 0.5,
        move |v| Message::Set(Set::Drag("scrollFactor", round(v + 0.5))),
        Message::Set(Set::SavePrefs),
    );
    let presets = [
        ("Gentle (1.0x)", 1.0),
        ("Standard (1.8x)", 1.8),
        ("Fast (2.5x)", 2.5),
        ("Turbo (4.0x)", 4.0),
    ]
    .map(|(n, v)| {
        chip(
            l,
            n,
            (factor - v as f32).abs() < 0.15,
            Message::Set(Set::Pref("scrollFactor", json!(v))),
        )
    });
    let scroll = column![
        row![
            column![title(l, "Scroll factor"), small(l, "Adjust scroll speed multiplier for mouse wheel and trackpad across all surfaces.")].spacing(1),
            label(format!("{factor:.1}x")).font(theme::bold()).size(fs::MD).color(l.accent)
        ]
        .spacing(8)
        .align_y(Center),
        row![mono("0.5x"), speed, mono("5.0x")].spacing(12).align_y(Center),
        wrapped(presets.into(), 8.0)
    ]
    .spacing(8);

    let state = match s.discord.as_str() {
        "connected" => "Connected",
        "connecting" => "Connecting\u{2026}",
        "unavailable" => "Discord not running / unavailable",
        _ => "Disabled",
    };
    let discord_on = on("discord_rpc");
    let discord = row![
        column![
            title(l, "Discord rich presence"),
            small(l, "Show what you're listening to on your Discord profile through the local Discord client."),
            label(format!("Status: {state}")).font(theme::mono()).size(fs::XS).color(l.ink_faint())
        ]
        .spacing(1)
        .width(Fill),
        toggle(l, discord_on, Message::Set(Set::Discord(!discord_on)))
    ]
    .spacing(16)
    .align_y(Center);
    let name = field(
        l,
        "discord-name",
        DEFAULT_NAME,
        &s.discord_name,
        fs::MD,
        |n| Message::Set(Set::DiscordName(n)),
        Message::Set(Set::DiscordSave),
    );
    let shown = if s.discord_name.trim().is_empty() { DEFAULT_NAME } else { s.discord_name.trim() };
    let presence = column![
        title(l, "Discord presence title"),
        small(l, "The text Discord renders as \u{201c}Listening to \u{2026}\u{201d}."),
        below(
            4.0,
            row![
                typed(l, boxed(l, name).width(280)),
                pill(
                    l,
                    None,
                    "Save",
                    false,
                    (!s.discord_name.trim().is_empty()).then_some(Message::Set(Set::DiscordSave))
                ),
                pill(
                    l,
                    None,
                    "Reset",
                    false,
                    (s.discord_name != DEFAULT_NAME).then_some(Message::Set(Set::DiscordReset))
                )
            ]
            .spacing(8)
            .align_y(Center)
        ),
        faint(l, format!("Preview: Listening to {shown}"))
    ]
    .spacing(4);

    column![
        heading(l, None, "Appearance"),
        look,
        below(8.0, item(l, "Theme", "Follow the desktop automatically, or pin Duskytunes to the skin's light or dark mode.",
            chips(l, &modes, &mode, |m| Set::Pref("themeMode", json!(m))))),
        below(12.0, heading(l, None, "Session")),
        flip(l, "Watch history", history, not_off("enable_history"), Set::Put("enable_history", tf(!not_off("enable_history")))),
        flip(l, "Close to tray", "Closing the window keeps music playing in the background.", not_off("close_to_tray"),
            Set::Put("close_to_tray", tf(!not_off("close_to_tray")))),
        flip(l, "Low resource mode", "Disable speculative stream warming and reduce automatic Home/network work and decorative motion.",
            on("low_resource_mode"), Set::Put("low_resource_mode", tf(!on("low_resource_mode")))),
        flip(l, "Start on login", "Launch Duskytunes automatically when you log in.", on("autostart"), Set::Autostart(!on("autostart"))),
        column![title(l, "Interface scale"), small(l, "Preferred renderer scale, persisted for every Duskytunes client on this account."),
            below(4.0, wrapped(scales.into(), 8.0))].spacing(4),
        below(8.0, scroll),
        below(12.0, heading(l, None, "Discord")),
        discord,
        presence,
    ]
    .spacing(12)
    .into()
}

fn playback(app: &App) -> El<'_> {
    let l = &app.look;
    let on = |k: &str| app.setting(k) == "true";
    let not_off = |k: &str| app.setting(k) != "false";
    let quality = if app.setting("quality").is_empty() { "MAX" } else { app.setting("quality") };
    let fade = if app.setting("crossfade").is_empty() { "0" } else { app.setting("crossfade") };
    let qualities = [("AUTO", "Auto"), ("MAX", "Max"), ("HIGH", "High"), ("LOW", "Low")];
    let now =
        app.stream_words().map_or("Nothing is playing.".into(), |w| format!("Playing now: {w}"));
    let mut col = column![
        heading(l, None, "Sound"),
        item(l, "Sound", "The equalizer with its ready-made curves and your own, bass, width, headphone blend, tempo, pitch and reverb.",
            btn(l, Some("sound"), "Open", false, Message::Sound(Snd::Open))),
        below(12.0, heading(l, None, "Engine")),
        item(l, "Audio quality", "Max takes the best stream your account is offered: 256 kbps with YouTube Premium, about 160 without. High stops at 160, Low saves data.",
            chips(l, &qualities, quality, Set::Quality)),
        small(l, &now),
        flip(l, "Play videos as official audio", "When a music video comes up, play the song's own recording instead: no intros or talking, and usually a better master.",
            on("official_audio"), Set::Put("official_audio", tf(!on("official_audio")))),
        flip(l, "Skip parts without music", "Jump over intros, outros and talking in music videos. Asks sponsor.ajay.app with only the start of a scrambled video id, so it cannot tell which video it is.",
            on("sponsorblock"), Set::Put("sponsorblock", tf(!on("sponsorblock")))),
        item(l, "Video quality", "How sharp music videos are at most. Lower needs less internet and memory; sound always comes from the song.",
            chips(l, &VIDEO, &app.film_height().to_string(),
                |s| Set::Pref("videoHeight", json!(s.parse::<i64>().unwrap_or(720))))),
        item(l, "Crossfade", "Let the end of one song run into the start of the next. Songs of one album played in order keep their own transitions.",
            chips(l, &[("0", "Off"), ("2", "2 s"), ("4", "4 s"), ("6", "6 s"), ("8", "8 s"), ("12", "12 s")], fade,
                |s| Set::Put("crossfade", s.into()))),
        flip(l, "Autoplay", "Keep the music going with similar songs when your queue ends.", not_off("autoplay"),
            Set::Put("autoplay", tf(!not_off("autoplay")))),
        flip(l, "Download what you like", "A song you give a heart is also kept on this computer.",
            on("download_liked"), Set::Put("download_liked", tf(!on("download_liked")))),
        flip(l, "Prevent duplicate tracks in queue", "Adding a track already queued moves it instead of adding a second copy.",
            on("prevent_duplicates"), Set::Put("prevent_duplicates", tf(!on("prevent_duplicates")))),
        flip(l, "Word-by-word lyrics", "Ask lyrics-api.boidu.dev, and Kugou where it has none, when each word is sung. Turning this off keeps your listening off those services; line-by-line lyrics still work.",
            not_off("lyrics_boidu"), Set::Put("lyrics_boidu", tf(!not_off("lyrics_boidu")))),
        flip(l, "Romanized lyrics", "Shows a Latin reading under Japanese, Korean, Chinese, Cyrillic, Hindi and Punjabi lyrics. Worked out on this device.",
            on("lyrics_romanize"), Set::Put("lyrics_romanize", tf(!on("lyrics_romanize")))),
        below(12.0, heading(l, None, "Stream clients")),
        small(l, "Advanced \u{2014} turn a client off to skip it when resolving streams."),
    ]
    .spacing(12);
    let off: Vec<&str> = app.setting("disabled_stream_clients").split(',').map(str::trim).collect();
    for c in &app.settings.clients {
        let name = label(c.as_str()).font(theme::mono()).size(fs::SM).color(l.p.ink_dim).fill();
        let t = toggle(l, !off.contains(&c.as_str()), Message::Set(Set::Client(c.clone())));
        col = col.push(row![name, t].spacing(16).align_y(Center));
    }
    col.into()
}

fn audiophile(app: &App) -> El<'_> {
    let l = &app.look;
    let on = app.prefs.audiophile_mode();
    let mut col = column![
        heading(l, None, "Audiophile Mode"),
        small(l, "A deeper listening workspace, without turning the everyday music player into a control room."),
        flip(l, "Enable Audiophile Mode", "Unlock the advanced visualisers and listening tools. Hidden analysers stay idle when their view is closed.",
            on, Set::Pref("audiophileMode", json!(!on))),
        faint(l, "This is a workspace switch, not an audio bypass. Your EQ curve and enabled state are preserved independently."),
    ]
    .spacing(16);
    if on {
        col = col
            .push(below(12.0, heading(l, None, "Instruments")))
            .push(item(l, "Spectrum analyser", "Real 40-band spectrum, with Bars and Curve views. Available throughout Duskytunes.",
                pill(l, None, "Show Audio Lab", false, Some(Message::LabMode(Lab::Spectrum)))))
            .push(item(l, "20-band parametric EQ", "Frequency, gain and Q, with the saved curve controlled in Sound. EQ playback is independent of this mode.",
                pill(l, None, "Open Sound", false, Some(Message::Sound(Snd::Open)))))
            .push(item(l, "Stereo instruments", "Oscilloscope and vectorscope from real stereo samples, available on any page.",
                pill(l, None, "Show Audio Lab", false, Some(Message::LabMode(Lab::Oscilloscope)))));
    }
    col.into()
}

fn downloads(app: &App) -> El<'_> {
    let l = &app.look;
    let s = &app.settings;
    let online = app.connected();
    let mut col = column![
        heading(l, None, "Downloads"),
        prose("Save a track with the arrow beside its heart. Downloads continue when you close the window.", fs::MD, l.ink_muted()),
        row![
            btn(l, Some("download"), "Queue & history", false, Message::Nav(Page::Downloads, json!({}))),
            maybe_btn(l, None, "Open download folder", online.then(|| Message::Call("open_download_folder", json!({}))))
        ]
        .spacing(8)
    ]
    .spacing(16);
    if !online {
        col = col.push(small(l, "Reconnect to Duskytunes to change download preferences."));
    } else if !s.form_error.is_empty() {
        col = col.push(prose(s.form_error.clone(), fs::SM, l.p.alert));
    }
    if !s.form.is_object() {
        return col.push(small(l, "Loading download preferences\u{2026}")).into();
    }
    let form = |k: &'static str, v: Value| Message::Set(Set::Form(k, v));
    let path = field(
        l,
        "folder",
        "~/Music/Duskytunes",
        text(&s.form, "path"),
        fs::MD,
        move |p| form("path", json!(p)),
        Message::Set(Set::FormSave),
    );
    let format = text(&s.form, "format");
    let about = match format {
        "mp3" => "MP3 for broad compatibility. Conversion targets 320 kbps but cannot improve the source quality.",
        "flac" => "FLAC for players and libraries that expect FLAC files. No further lossy compression is applied, but the audio is only as good as the lossy source, and files are several times larger.",
        "opus" => "Opus for compact, efficient audio. Conversion targets 160 kbps; existing Opus audio is kept without re-encoding.",
        _ => "Best available source audio without lossy conversion. Fastest and lightest.",
    };
    let formats = [("original", "Original"), ("mp3", "MP3"), ("opus", "Opus"), ("flac", "FLAC")];
    let workers = s.form.get("workers").and_then(Value::as_u64).unwrap_or(1);
    let count =
        (1..=4u64).map(|n| chip(l, &n.to_string(), workers == n, form("workers", json!(n))));
    let is = |k: &str| s.form.get(k).and_then(Value::as_bool).unwrap_or(false);
    let dirty = s.form != s.form_saved;
    let can_save = (dirty && !s.form_busy && online).then_some(Message::Set(Set::FormSave));
    col.push(
        column![
            title(l, "Download folder"),
            small(l, "An absolute path, or ~/ for your home folder. Missing folders are created when needed."),
            row![typed(l, boxed(l, path).width(Fill)), btn(l, None, "Browse\u{2026}", false, Message::Set(Set::Browse(Pick::DownloadFolder)))].spacing(8)
        ]
        .spacing(6),
    )
    .push(column![title(l, "Audio format"), chips(l, &formats, format, |f| Set::Form("format", json!(f))), small(l, about)].spacing(6))
    .push(
        column![
            title(l, "Simultaneous downloads"),
            row(count).spacing(8),
            small(l, "1 recommended for quieter listening. At most 4 workers; extra tracks wait in the queue. Lowering the limit lets running downloads finish.")
        ]
        .spacing(6),
    )
    .push(flip(l, "Artist subfolders", "Keep each artist\u{2019}s downloads together inside your download folder.", is("organizeByArtist"),
        Set::Form("organizeByArtist", json!(!is("organizeByArtist")))))
    .push(flip(l, "Embed cover art & lyrics", "Write track info, cover art and lyrics into the audio file, and save matching cover and lyrics files next to it. Artwork and lyrics not already in the download are fetched from free providers on a best-effort basis.",
        is("embedMetadata"), Set::Form("embedMetadata", json!(!is("embedMetadata")))))
    .push(
        row![
            maybe_primary(l, None, if s.form_busy { "Saving\u{2026}" } else { "Save preferences" }, can_save),
            small(l, if dirty { "Unsaved changes" } else { "Saved \u{b7} file preferences apply to new downloads" })
        ]
        .spacing(12)
        .align_y(Center),
    )
    .push(hline(l.line()))
    .push(faint(l, "YouTube and SoundCloud tracks download from their source. Spotify tracks use a YouTube search match, which may be a different version. Local files are already on disk; live radio cannot be downloaded. Protected or unavailable tracks show an error. Cover and lyrics lookups send track details, including name and artist, to external providers. Requires yt-dlp and FFmpeg. Only download music you have permission to save."))
    .into()
}

fn data(app: &App) -> El<'_> {
    let l = &app.look;
    let s = &app.settings;
    let proxy = field(
        l,
        "proxy",
        "http://host:port (blank = none)",
        &s.proxy,
        fs::MD,
        |p| Message::Set(Set::Proxy(p)),
        Message::Set(Set::ProxySave),
    );
    let clear = if s.clearing { "Clearing\u{2026}" } else { "Force clear caches" };
    column![
        heading(l, None, "Network"),
        column![
            title(l, "Proxy"),
            small(l, "HTTP or HTTPS proxy for all YouTube traffic. Takes effect on restart."),
            below(4.0, row![typed(l, boxed(l, proxy).max_width(480)), pill(l, None, "Save", false, Some(Message::Set(Set::ProxySave)))].spacing(8).align_y(Center))
        ]
        .spacing(4),
        below(12.0, heading(l, None, "Storage")),
        item(l, "Cache", "Clear cached stream URLs and downloaded audio bytes, and reset the YouTube playback identity. Fixes tracks that fail with \u{201c}its stream link was refused\u{201d}.",
            pill(l, Some("close"), clear, false, (!s.clearing).then_some(Message::Set(Set::ClearCaches)))),
    ]
    .spacing(12)
    .into()
}

/// One service's sign-in row.
struct Service<'a> {
    glyph: El<'a>,
    icon: &'static str,
    name: String,
    state: String,
    alarmed: bool,
    signed_in: bool,
    sign_in: &'static str,
    methods: (&'static str, &'static str),
}
fn service<'a>(l: &Look, s: Service<'a>) -> El<'a> {
    let words = column![
        title(l, s.name),
        prose(s.state, fs::SM, if s.alarmed { l.accent } else { l.ink_muted() })
    ]
    .spacing(1)
    .width(Fill);
    let b = if s.signed_in {
        pill(l, Some("close"), "Sign out", false, Some(Message::Call(s.methods.1, json!({}))))
    } else {
        pill(l, Some(s.icon), s.sign_in, true, Some(Message::Call(s.methods.0, json!({}))))
    };
    row![s.glyph, words, b].spacing(12).align_y(Center).into()
}

fn account(app: &App) -> El<'_> {
    let l = &app.look;
    let pb = &app.pb;
    let is = |v: &Value| v.get("signedIn").and_then(Value::as_bool).unwrap_or(false);
    let glyph = |name: &'static str, lit: bool| {
        icon(name, fs::HERO).color(if lit { theme::provider_color(name) } else { l.ink_muted() })
    };
    let named = |v: &Value, guest: &str| match (is(v), text(v, "name")) {
        (true, "") => "Signed in".to_string(),
        (true, n) => n.to_string(),
        _ => guest.to_string(),
    };
    let avatar = text(&pb.auth, "avatar");
    let (yt, sp, sc, td) = (is(&pb.auth), is(&pb.spotify), is(&pb.soundcloud), is(&pb.tidal));
    let err = |v: &Value| text(v, "error").to_string();
    let bridge = app.prefs.soloist_bridge();
    let mut col = column![
        heading(l, None, "Account"),
        service(l, Service {
            glyph: if avatar.is_empty() {
                icon("account", fs::HERO).color(l.ink_muted()).into()
            } else {
                artwork(app, avatar, 48.0, 24.0, "account")
            },
            icon: "account",
            name: named(&pb.auth, "Not signed in"),
            state: if yt { "YouTube Music" } else { "Sign in to sync your library" }.into(),
            alarmed: false,
            signed_in: yt,
            sign_in: "Sign in with Google",
            methods: ("sign_in", "sign_out"),
        }),
        below(12.0, heading(l, None, "Spotify")),
        service(l, Service {
            glyph: glyph("spotify", sp).into(),
            icon: "spotify",
            name: named(&pb.spotify, "Not signed in"),
            state: match (sp, err(&pb.spotify), text(&pb.spotify, "flow")) {
                (true, ..) if free(&pb.spotify) => "Connected \u{b7} Free account, played from YouTube Music".into(),
                (true, ..) => "Connected \u{b7} Premium".into(),
                (_, e, _) if !e.is_empty() => e,
                (_, _, "browser") => "Waiting for your browser\u{2026}".into(),
                _ => "Not connected \u{b7} Works with Premium and with free accounts.".into(),
            },
            alarmed: false,
            signed_in: sp,
            sign_in: "Sign in to Spotify",
            methods: ("spotify_sign_in", "spotify_sign_out"),
        }),
        flip(l, "Play Spotify through Spotify Soloist", "Off: Spotify plays in Duskytunes itself. On: while Spotify is the selected catalogue, play, pause, skip and the queue drive a Spotify Soloist app that is already running on this computer.",
            bridge, Set::Pref("soloistBridge", json!(!bridge))),
        below(12.0, heading(l, None, "SoundCloud")),
        service(l, Service {
            glyph: glyph("soundcloud", pb.provider == "soundcloud").into(),
            icon: "soundcloud",
            name: named(&pb.soundcloud, "Listening as a guest"),
            state: match (sc, err(&pb.soundcloud)) {
                (true, _) => "Connected \u{b7} your playlists and likes join Home".into(),
                (_, e) if !e.is_empty() => e,
                _ => "No account needed \u{b7} SoundCloud's public catalogue plays for everyone.".into(),
            },
            alarmed: !sc && !err(&pb.soundcloud).is_empty(),
            signed_in: sc,
            sign_in: "Sign in to SoundCloud",
            methods: ("soundcloud_sign_in", "soundcloud_sign_out"),
        }),
        below(12.0, heading(l, None, "TIDAL")),
        service(l, Service {
            glyph: glyph("tidal", pb.provider == "tidal").into(),
            icon: "tidal",
            name: named(&pb.tidal, "Not signed in"),
            state: match (text(&pb.tidal, "code"), td, err(&pb.tidal)) {
                (code, ..) if !code.is_empty() => {
                    let url = text(&pb.tidal, "url");
                    format!("Enter {code} at {}", if url.is_empty() { "link.tidal.com" } else { url })
                }
                (_, true, _) => {
                    let q = text(&pb.tidal, "quality");
                    format!("Connected \u{b7} best reachable quality {}", if q.is_empty() { "unknown" } else { q })
                }
                (_, _, e) if !e.is_empty() => e,
                _ => "TIDAL has no guest catalogue \u{b7} sign in to browse and play.".into(),
            },
            alarmed: !td && !err(&pb.tidal).is_empty(),
            signed_in: td,
            sign_in: "Sign in to TIDAL",
            methods: ("tidal_sign_in", "tidal_sign_out"),
        }),
    ]
    .spacing(12);
    let ids = &app.settings.identities;
    if ids.is_empty() {
        let words = if yt {
            "This account has a single channel."
        } else {
            "Sign in to see the channels on this account."
        };
        return col.push(faint(l, words)).into();
    }
    col = col
        .push(below(12.0, heading(l, None, "Channels")))
        .push(small(l, "Pick which YouTube channel or brand account this session acts as."));
    for id in ids {
        let on = id.get("selected").and_then(Value::as_bool).unwrap_or(false);
        let name = format!("{}{}", text(id, "name"), if on { "  \u{b7}  Current" } else { "" });
        let mut words = column![title(l, name)].width(Fill);
        if !text(id, "handle").is_empty() {
            words = words.push(
                label(text(id, "handle")).font(theme::mono()).size(fs::XS).color(l.ink_muted()),
            );
        }
        let go = (!on).then(|| Message::Set(Set::UseAccount(text(id, "selectionKey").into())));
        let r = row![
            artwork(app, text(id, "thumbnail"), 32.0, 16.0, "account"),
            words,
            pill(l, None, "Use", false, go)
        ];
        col = col.push(r.spacing(8).align_y(Center));
    }
    col.into()
}

fn local(app: &App) -> El<'_> {
    let l = &app.look;
    let folders = &app.settings.folders;
    let mut col = column![
        heading(l, None, "Watched folders"),
        small(
            l,
            "Folders Duskytunes watches for files on disk. The daemon rescans them on demand."
        ),
        below(
            4.0,
            row![
                pill(
                    l,
                    Some("add"),
                    "Add folder",
                    true,
                    Some(Message::Set(Set::Browse(Pick::MusicFolder)))
                ),
                pill(l, Some("on-repeat"), "Rescan", false, Some(Message::Set(Set::Rescan)))
            ]
            .spacing(8)
        ),
    ]
    .spacing(12);
    if folders.is_empty() {
        col = col.push(below(4.0, small(l, "No folders yet. Add the one your music sits in.")));
    }
    for f in folders {
        let r = row![
            icon("music", fs::SM).color(l.ink_muted()),
            label(f.as_str()).font(theme::mono()).size(fs::SM).color(l.p.ink_dim).fill(),
            ib("close")
                .size(fs::SM)
                .dia(28.0)
                .tip("Stop watching this folder")
                .on(l, Some(Message::Set(Set::RemoveFolder(f.clone()))))
        ]
        .spacing(8)
        .align_y(Center);
        col = col.push(
            container(r)
                .padding(pad(0.0, 4.0, 0.0, 10.0))
                .height(36)
                .align_y(Center)
                .width(Fill)
                .style(plate(l.p.paper_lift, l.line(), l.radius())),
        );
    }
    col.into()
}

fn playlists(app: &App) -> El<'_> {
    let l = &app.look;
    let s = &app.settings;
    let import = if s.importing { "Importing\u{2026}" } else { "Import from file" };
    let export = if s.exporting { "Exporting\u{2026}" } else { "Export to file" };
    let can_import =
        (!s.importing && app.signed_in()).then_some(Message::Set(Set::Browse(Pick::Import)));
    let can_export = (!s.exporting && !app.pb.queue_items.is_empty())
        .then_some(Message::Set(Set::Browse(Pick::Export)));
    column![
        heading(l, None, "Import a playlist"),
        column![
            small(l, "Choose a Duskytunes playlist file; its tracks land in a new library playlist. Sign in first."),
            below(4.0, pill(l, Some("add"), import, false, can_import))
        ]
        .spacing(4),
        below(12.0, heading(l, None, "Export the current queue")),
        column![
            small(l, "Write the tracks now in your queue to a portable .json file."),
            below(4.0, pill(l, Some("playlist"), export, false, can_export))
        ]
        .spacing(4),
    ]
    .spacing(12)
    .into()
}

fn diagnostics(app: &App) -> El<'_> {
    let l = &app.look;
    let s = &app.settings;
    let all = entries(&s.log);
    let n = |k: &str| s.log.get(k).and_then(Value::as_u64).unwrap_or(0);
    let counts = if s.log.is_object() {
        format!("{} errors \u{b7} {} warnings recorded", n("errors"), n("warnings"))
    } else {
        "\u{2014}".into()
    };
    let file = match text(&s.log, "path") {
        "" => "Log file not available".to_string(),
        p => format!("File: {p} ({})", fmt_bytes(n("fileBytes"))),
    };
    let head = row![
        column![
            title(l, counts),
            label(file).font(theme::mono()).size(fs::XS).color(l.ink_faint()).fill()
        ]
        .spacing(1)
        .width(Fill),
        pill(
            l,
            Some("folder"),
            "Open folder",
            false,
            Some(Message::Call("open_logs_folder", json!({})))
        ),
        pill(
            l,
            Some("link"),
            "Copy all",
            false,
            (!all.is_empty()).then_some(Message::Set(Set::LogCopy))
        ),
        pill(
            l,
            Some("loading"),
            if s.log_loading { "Refreshing\u{2026}" } else { "Refresh" },
            false,
            (!s.log_loading).then_some(Message::Set(Set::LogRefresh))
        )
    ]
    .spacing(8)
    .align_y(Center);
    let level = if s.log_level.is_empty() { "warn" } else { s.log_level };
    let source = if s.log_source.is_empty() { "all" } else { s.log_source };
    let query = field(
        l,
        "log-search",
        "Search messages\u{2026}",
        &s.log_query,
        fs::SM,
        |q| Message::Set(Set::LogQuery(q)),
        Message::Set(Set::LogRefresh),
    );
    let filters = wrapped(
        vec![
            chips(
                l,
                &[("all", "Everything"), ("warn", "Warnings +"), ("error", "Errors")],
                level,
                Set::LogLevel,
            ),
            chips(
                l,
                &[("all", "Both"), ("daemon", "Daemon"), ("client", "App")],
                source,
                Set::LogSource,
            ),
            typed(l, boxed(l, query).width(240)),
        ],
        12.0,
    );
    let mut col = column![
        column![
            label("Diagnostics").font(theme::display()).size(fs::LG).color(l.p.ink),
            small(l, "Everything Duskytunes and its background service got wrong, newest first \u{2014} including failures from before this session. Use it when something \"works for everyone else but me\".")
        ]
        .spacing(4),
        head,
        filters
    ]
    .spacing(12);
    if !s.log_error.is_empty() {
        col = col.push(prose(s.log_error.clone(), fs::SM, l.p.alert));
    } else if !s.log_loading && all.is_empty() {
        col = col.push(small(l, "Nothing here. No failures have been recorded with these filters \u{2014} that is good news."));
    }
    let mono = |t: String, c: Color| label(t).font(theme::mono()).size(fs::XS).color(c);
    let rows = all.iter().take(200).map(|e| {
        let c = if text(e, "level") == "error" { l.p.alert } else { l.p.sun };
        let dot = container(container(space()).width(8).height(8).style(plate_bare(c, 4.0)))
            .padding(pad(4.0, 0.0, 0.0, 0.0));
        let at = crate::clock::stamp(e.get("ts").and_then(Value::as_f64).unwrap_or(0.0));
        let from = format!("{} {}", text(e, "source"), text(e, "target"));
        let message =
            para(text(e, "message")).font(theme::mono()).size(fs::XS).color(l.p.ink).width(Fill);
        row![
            dot,
            mono(at, l.ink_faint()),
            container(mono(from, l.p.ink_dim)).max_width(184),
            message
        ]
        .spacing(8)
        .into()
    });
    col = col.push(column(rows).spacing(4));
    if all.len() > 200 {
        col = col.push(faint(l, format!("Showing the newest 200 of {} matching lines \u{2014} narrow with the filters or open the file.", all.len())));
    }
    col.into()
}

/// What the update buttons amount to, in words.
fn update_message(s: &Settings) -> String {
    let info = s.update_info.as_ref();
    match (s.update, info) {
        (Update::Checking, _) => "Checking for a new version\u{2026}".into(),
        (Update::Installing, _) => {
            "The installer opened in a terminal window: enter your password there.".into()
        }
        (Update::Installed, _) => {
            format!("Duskytunes {} installed. Restart to start using it.", s.target)
        }
        (Update::Failed, _) => format!("Update failed: {}", s.update_error),
        (_, None) => String::new(),
        (_, Some(i)) => {
            let latest = text(i, "latestVersion");
            let is = |k: &str| i.get(k).and_then(Value::as_bool).unwrap_or(false);
            if latest.is_empty() {
                "No release has been published yet.".into()
            } else if is("available") && is("restartPending") {
                format!("Duskytunes {latest} is already installed. Restart Duskytunes to start using it.")
            } else if is("available") {
                format!("Version {latest} is available. {}", text(i, "unsupportedReason"))
                    .trim_end()
                    .into()
            } else {
                "You're on the latest version.".into()
            }
        }
    }
}

fn about(app: &App) -> El<'_> {
    let l = &app.look;
    let s = &app.settings;
    let fact = |k: &str, v: &str| -> El<'_> {
        row![
            container(label(k).font(theme::mono()).size(fs::XS).color(l.ink_faint())).width(64),
            label(v).size(fs::SM).color(l.p.ink_dim)
        ]
        .align_y(Center)
        .into()
    };
    let info = s.update_info.as_ref();
    let is = |k: &str| info.and_then(|i| i.get(k)).and_then(Value::as_bool).unwrap_or(false);
    let idle = !matches!(s.update, Update::Checking | Update::Installing | Update::Installed);
    let checking =
        if s.update == Update::Checking { "Checking\u{2026}" } else { "Check for new version" };
    let releases = info
        .map(|i| text(i, "releaseUrl"))
        .filter(|u| !u.is_empty())
        .map_or(format!("{REPO}/releases"), str::to_string);
    let mut buttons = vec![
        maybe_btn(l, Some("repeat"), checking, idle.then_some(Message::Set(Set::CheckUpdate))),
        link(l, "View changelog", &releases),
    ];
    if s.update == Update::Installed || (is("available") && is("restartPending")) {
        buttons.push(btn(l, Some("repeat"), "Restart now", true, Message::Set(Set::Restart)));
    } else if is("available") && is("canInstall") {
        let latest = info.map(|i| text(i, "latestVersion")).unwrap_or_default();
        let word = if s.update == Update::Installing {
            "Installing\u{2026}".into()
        } else {
            format!("Update to {latest}")
        };
        buttons.push(maybe_primary(
            l,
            Some("download"),
            &word,
            idle.then_some(Message::Set(Set::Install)),
        ));
    }
    let mut col = column![
        heading(l, None, "About"),
        small(l, "A focused Dusky desktop music player: your YouTube Music library, local media, queue, lyrics and playback engine in one paper-and-ink surface."),
        below(8.0, column![fact("App", VERSION), fact("Daemon", &app.daemon_version), fact("Engine", "Rust + mpv"), fact("Client", "Rust / iced")].spacing(4)),
        below(12.0, heading(l, None, "Software updates")),
        small(l, format!("You're on {VERSION}. Duskytunes checks GitHub only when you ask \u{2014} nothing runs in the background.")),
        below(4.0, wrapped(buttons, 8.0)),
    ]
    .spacing(8);
    let words = update_message(s);
    if !words.is_empty() {
        let c = match s.update {
            Update::Failed => l.p.alert,
            Update::Idle if is("available") => l.p.sun,
            _ => l.ink_muted(),
        };
        col = col.push(below(4.0, prose(words, fs::SM, c)));
    }
    let notes = info.map(|i| text(i, "notes")).unwrap_or_default();
    if !notes.is_empty() {
        let word = if s.notes { "Hide release notes" } else { "Show release notes" };
        col = col.push(below(4.0, btn(l, None, word, false, Message::Set(Set::Notes))));
        if s.notes {
            col = col.push(container(small(l, notes)).padding(8).width(Fill).style(plate(
                Color::TRANSPARENT,
                l.line(),
                l.radius(),
            )));
        }
    }
    col.push(below(12.0, heading(l, None, "Made by")))
        .push(small(l, "Duskytunes is created & maintained by Ubaid. Open the GitHub profile:"))
        .push(below(4.0, row![link(l, "Ubaidullah", "https://github.com/Ubaidullah-Web-Dev"), link(l, "Duskytunes Repository", REPO)].spacing(8)))
        .push(below(12.0, heading(l, None, "Open source")))
        .push(small(l, "Duskytunes is an open-source desktop music player for Dusky and Linux, based on Duskytunes/LiMusic, released under the GNU General Public License v3.0 or later."))
        .push(below(4.0, row![link(l, "GitHub", REPO), link(l, "GPL-3.0-or-later", "https://www.gnu.org/licenses/gpl-3.0.html")].spacing(8)))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_compare_as_numbers() {
        assert!(
            is_newer("2.10.0", "2.9.9") && is_newer("v2.1", "2.0.9") && is_newer("2.1.0", "dev")
        );
        assert!(
            !is_newer("2.1.0", "2.1.0")
                && !is_newer("nightly", "2.1.0")
                && !is_newer("2.1.0.1", "2.0.0")
        );
    }
    #[test]
    fn names_and_lists() {
        assert_eq!(kebab("  My Skin, v2! "), "my-skin-v2");
        assert_eq!(kebab("../../etc"), "etc");
        assert_eq!(toggled("A, B", "B"), "A");
        assert_eq!(toggled("", "B"), "B");
        assert_eq!((fmt_bytes(900).as_str(), fmt_bytes(107336).as_str()), ("900 B", "105 KB"));
    }
    #[test]
    fn every_section_draws() {
        let (mut a, _) = App::new();
        a.settings.loaded = true;
        a.settings.form = json!({ "path": "/m", "format": "mp3", "workers": 2 });
        a.settings.identities = vec![json!({ "name": "N", "handle": "@n" })];
        a.settings.log = json!({ "entries": [{ "ts": 1, "level": "error", "message": "m" }] });
        a.settings.update_info = Some(
            json!({ "available": true, "canInstall": true, "latestVersion": "9.0.0", "notes": "n" }),
        );
        for (k, ..) in SECTIONS {
            a.settings.section = k;
            let _ = view(&a);
        }
        assert_eq!(update_message(&a.settings), "Version 9.0.0 is available.");
    }
}
