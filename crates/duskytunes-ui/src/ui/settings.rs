//! The settings page. The daemon's settings are in `app.pb.settings`, the window's own in
//! `app.prefs`.

use super::frame::scroll_bare;
use super::kit::*;
use super::sound::Snd;
use crate::app::{text, App, Dialog, Lab, Message, Page, Pending};
use crate::face::{self, Face};
use crate::playback::ToastKind;
use crate::theme::{self, fs, Palette, SkinFile};
use crate::widgets::{button, icon, label};
use iced::widget::{button as looks, column, container, row, space, text as para};
use iced::{Center, Color, Fill, Shadow, Task};
use serde_json::{json, Value};
use std::time::Duration;

pub mod page;
pub use page::{service_rows, view};

const REPO: &str = "https://github.com/Ubaidullah-Web-Dev/Duskytunes";
const LATEST: &str = "https://api.github.com/repos/Ubaidullah-Web-Dev/Duskytunes/releases/latest";
const INSTALLER: &str =
    "https://raw.githubusercontent.com/Ubaidullah-Web-Dev/Duskytunes/main/install.sh";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const DEFAULT_NAME: &str = "Duskytunes";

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
    /// The next key pressed is for this place in the list of shortcuts.
    Hear(&'static str),
    /// Back to the usual key, or all of them.
    UsualKey(Option<&'static str>),
    Find(String),
    AllSkins,
    Animations(bool),
    Put(&'static str, String),
    Pref(&'static str, Value),
    /// Used while a slider is dragged: applied, but not saved yet.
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
    Tidy,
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
    Extra,
    Tidied,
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
    /// Which shortcut is getting a new key.
    pub hearing: Option<&'static str>,
    pub loaded: bool,
    find: String,
    all_skins: bool,
    clients: Vec<String>,
    discord: String,
    discord_name: String,
    proxy: String,
    skins: Vec<SkinFile>,
    /// The colours of the wallpaper, whatever the window wears right now.
    desk: Option<theme::Palette>,
    skin_error: String,
    fork: Option<String>,
    folders: Vec<String>,
    pub(super) identities: Vec<Value>,
    /// Still asking for them, or why they did not come.
    pub(super) identities_wait: bool,
    pub(super) identities_error: String,
    /// The one just clicked.
    pub(super) switching: String,
    clearing: bool,
    /// How many covers and lyrics lie beside the songs, and their size.
    extra: (u64, u64),
    tidying: bool,
    importing: bool,
    exporting: bool,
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

fn kebab(s: &str) -> String {
    let words = s.to_lowercase();
    words
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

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

/// The version on disk. It is newer than the running one after an update.
fn installed_version() -> String {
    std::fs::read_to_string(theme::share_dir().join("version"))
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn detach(cmd: &str, args: &[&str]) {
    if let Ok(mut child) = std::process::Command::new(cmd).args(args).spawn() {
        // Wait for it to end, or a closed file manager stays behind as a zombie process.
        std::thread::spawn(move || child.wait());
    }
}

pub fn shorten(s: &str, most: usize) -> String {
    let n = s.chars().count();
    if n <= most {
        s.into()
    } else {
        format!("\u{2026}{}", s.chars().skip(n + 1 - most).collect::<String>())
    }
}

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

impl Settings {
    pub fn skins(&self) -> &[SkinFile] {
        &self.skins
    }
}

impl App {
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

    fn ask_channels(&mut self) {
        self.settings.identities_wait = true;
        self.settings.identities_error.clear();
        self.ask("get_account_identities", json!({}), Got::Identities);
    }
    /// A Google account can have several YouTube channels, each with a library of its own.
    pub fn ask_channel(&mut self) {
        self.account = None;
        self.settings.switching.clear();
        self.ask_channels();
        self.dialog = Some(Dialog::Channels);
    }

    pub fn open_settings(&mut self) {
        let want = text(&self.route().params, "section").to_string();
        let section = page::section(&want);
        self.settings.find.clear();
        self.scan_skins();
        self.ask("get_settings", json!({}), Got::Values);
        self.ask("get_stream_clients", json!({}), Got::Clients);
        self.enter(section);
    }
    /// Brings the open section into view where the sections are a row.
    pub fn show_section(&self) -> Task<Message> {
        if self.page() != Page::Settings {
            return Task::none();
        }
        page::show_place(self.settings.section)
    }
    pub fn scan_skins(&mut self) {
        (self.settings.skins, self.settings.skin_error) = theme::scan_skins();
        self.settings.desk = Some(theme::resolve("system", &self.prefs.theme_mode()).p);
    }
    fn enter(&mut self, section: &'static str) {
        self.settings.section = section;
        self.fetch(section);
    }
    fn fetch(&mut self, section: &str) {
        match section {
            "sound" => self.ask_playing(),
            "desktop" => self.ask("discord_status", json!({}), Got::Discord),
            "accounts" => self.ask_channels(),
            "library" => {
                self.ask("get_local_library", json!({}), Got::Folders);
                self.ask("get_extra_files", json!({}), Got::Extra);
                // Keep what was typed but not saved yet.
                if self.settings.form == self.settings.form_saved {
                    self.ask("get_download_settings", json!({}), Got::Form);
                }
            }
            "advanced" => self.read_log(),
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
            Set::Find(q) => {
                // The search shows items of every section, so they all need their values.
                let first = s.find.is_empty() && !q.is_empty();
                s.find = q;
                if first {
                    for (k, ..) in page::SECTIONS {
                        self.fetch(k);
                    }
                }
            }
            Set::AllSkins => s.all_skins = !s.all_skins,
            Set::Hear(place) => s.hearing = (s.hearing != Some(place)).then_some(place),
            Set::UsualKey(place) => {
                s.hearing = None;
                return self.usual_key(place);
            }
            Set::Animations(on) => {
                self.prefs.set("animations", on);
                self.prefs.save();
                if on && self.setting("low_resource_mode") == "true" {
                    self.put("low_resource_mode", "false", Pending::Report);
                }
            }
            Set::Section(k) => {
                s.find.clear();
                self.enter(k);
                let top = iced::widget::scrollable::AbsoluteOffset { x: 0.0, y: 0.0 };
                return Task::batch([
                    iced::widget::operation::scroll_to("page", top),
                    page::show_place(k),
                ]);
            }
            Set::Put(k, v) => self.put(k, &v, Pending::Report),
            Set::Pref(k, v) => {
                self.prefs.set(k, v);
                self.prefs.save();
                if k == "videoHeight" {
                    return self.film_again();
                }
                let picked = matches!(k, "skin" | "interfaceColours" | "lithicColours");
                let album = self.prefs.get("albumColors").and_then(Value::as_bool) == Some(true);
                if picked && album {
                    // They cover every skin, so nobody would see what was picked.
                    self.prefs.set("albumColors", false);
                    self.prefs.save();
                    self.sync_wear();
                    self.retheme();
                    return self.say("Colours from the album cover are off now", ToastKind::Info);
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
            Set::Tidy => {
                s.tidying = true;
                self.ask("tidy_downloads", json!({}), Got::Tidied);
            }
            Set::ClearCaches => {
                s.clearing = true;
                self.ask("clear_caches", json!({}), Got::Caches);
            }
            Set::Client(name) => {
                let next = toggled(self.setting("disabled_stream_clients"), &name);
                self.put("disabled_stream_clients", &next, Pending::Report);
            }
            Set::UseAccount(_) if !s.switching.is_empty() => {}
            Set::UseAccount(key) => {
                s.switching = key.clone();
                s.identities_error.clear();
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
            // GitHub's API could not be reached. The daemon knows another way.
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
                // The old daemon has to let go of its lock before the new window can start.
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
                    Got::Clients | Got::Discord | Got::Extra => {}
                    Got::Identities => {
                        s.identities.clear();
                        s.identities_wait = false;
                        s.identities_error = e;
                    }
                    Got::Switched => {
                        s.switching.clear();
                        s.identities_error = e.clone();
                        return self.say(e, ToastKind::Error);
                    }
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
                        s.tidying = false;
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
            Got::Extra => {
                s.extra = (num(&v, "count"), num(&v, "size"));
                return Task::none();
            }
            Got::Tidied => {
                s.tidying = false;
                let (removed, kept) = (num(&v, "removed"), num(&v, "kept"));
                let said = tidied(removed, kept, num(&v, "size"));
                let error = text(&v, "error").to_string();
                self.ask("get_extra_files", json!({}), Got::Extra);
                if !error.is_empty() {
                    return self.say(error, ToastKind::Error);
                }
                if removed == 0 {
                    return self.say(said, ToastKind::Info);
                }
                said
            }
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
                s.identities_wait = false;
                return Task::none();
            }
            Got::Switched => {
                s.switching.clear();
                if matches!(self.dialog, Some(Dialog::Channels)) {
                    self.dialog = None;
                }
                self.ask_channels();
                match text(&self.pb.auth, "name") {
                    "" => "Channel switched".into(),
                    name => format!("Signed in as {name}"),
                }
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
fn wrapped<'a>(items: Vec<El<'a>>, gap: f32) -> El<'a> {
    row(items).spacing(gap).wrap().vertical_spacing(gap).into()
}
pub fn link<'a>(l: &Look, name: &str, url: &str) -> El<'a> {
    btn(l, Some("link"), name, false, Message::Call("open_external", json!({ "url": url })))
}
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

/// A small window in the colours of a skin: a cover, a title, who sings it, and what plays.
fn swatch<'a>(p: &Palette, round: f32) -> El<'a> {
    let block = |w: iced::Length, h: f32, c: Color, r: f32| {
        container(space()).width(w).height(h).style(plate(c, Color::TRANSPARENT, r))
    };
    let line = |part: u16, h: f32, c: Color| {
        let rest = 10 - part;
        row![
            block(iced::Length::FillPortion(part), h, c, h / 2.0),
            space().width(iced::Length::FillPortion(rest))
        ]
    };
    let cover = container(block(12.0.into(), 12.0, p.sun, 6.0))
        .center_x(38)
        .center_y(38)
        .style(plate(p.bone, Color::TRANSPARENT, (round * 0.5).min(8.0)));
    let words = column![line(8, 6.0, p.ink), line(5, 4.0, p.ink_dim)].spacing(6).width(Fill);
    let song = row![
        block(iced::Length::FillPortion(6), 3.0, p.sun, 1.5),
        block(iced::Length::FillPortion(4), 3.0, theme::alpha(p.ink, 0.22), 1.5)
    ];
    let bar = container(song).padding([8, 8]).width(Fill).style(plate(
        p.paper_lift,
        Color::TRANSPARENT,
        (round * 0.5).min(7.0),
    ));
    container(column![row![cover, words].spacing(9).align_y(Center), bar].spacing(8))
        .padding(9)
        .width(Fill)
        .style(bg(p.paper))
        .into()
}

/// `p`: its colours, by night and by day if it has both.
fn skin_card<'a>(
    l: &Look,
    name: &str,
    about: &'a str,
    p: &[Palette],
    round: f32,
    badge: &str,
    on: bool,
    msg: Message,
) -> El<'a> {
    let (t, accent) = (l.t.clone(), l.accent);
    let halves = row(p.iter().map(|p| swatch(p, round)));
    let mut head = row![label(name).size(fs::MD).font(theme::bold()).color(l.p.ink).fill()]
        .spacing(8)
        .align_y(Center);
    if !badge.is_empty() {
        let hot = badge == "Generated";
        head = head.push(eyebrow(badge, if hot { l.accent } else { l.ink_faint() }));
    }
    if on {
        head = head.push(icon("check-circle", fs::MD).color(l.accent));
    }
    let words = container(para(about).size(fs::XS).color(l.ink_muted())).height(33).clip(true);
    let halves = container(halves).width(Fill).clip(true);
    button(column![halves, head, words].spacing(8))
        .padding(10)
        .width(Fill)
        .on_press(msg)
        .style(move |_, st| {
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
                shadow: Shadow::default(),
                snap: true,
            }
        })
        .into()
}

/// Wide letters need another line.
fn card_room() -> f32 {
    if face::now() == Face::Blueprint {
        54.0
    } else {
        36.0
    }
}
/// How much of a card is not its picture.
fn card_words() -> f32 {
    2.0 * 12.0 + 2.0 * 8.0 + (fs::LG * 1.3).round() + card_room()
}
/// `low`: only the picture and the name, for where there is little room.
/// `tall`: how high the picture is. Below 100 there are no words under the name.
pub fn face_card<'a>(app: &App, f: Face, on: bool, tall: f32) -> El<'a> {
    let l = &app.look;
    let (t, accent) = (l.t.clone(), l.accent);
    let dark = f.drawn_dark();
    let p = f.colours(dark).unwrap_or(theme::Palette::paper_dark());
    let name = label(f.name()).size(fs::LG).color(l.p.ink).font(theme::bold()).fill();
    let mut head = row![name].spacing(8).align_y(Center);
    if on {
        head = head.push(icon("check-circle", fs::MD).color(l.accent));
    }
    let words = container(para(f.words()).size(fs::SM).color(l.ink_muted())).height(card_room());
    let below = if tall >= 100.0 { card_words() - 12.0 } else { 46.0 };
    let around = iced::Padding { top: 12.0, right: 12.0, bottom: below, left: 12.0 };
    let pic = container(super::faces::preview(f, &p, dark, around)).width(Fill).clip(true);
    let pic = pic.height(tall);
    let mut all = column![pic.style(bg(p.paper)), head].spacing(8);
    if tall >= 100.0 {
        all = all.push(words);
    }
    let b = button(all).padding(12).width(Fill).on_press(Message::Interface(f));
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

fn num(v: &Value, k: &str) -> u64 {
    v.get(k).and_then(Value::as_u64).unwrap_or(0)
}
fn tidied(removed: u64, kept: u64, size: u64) -> String {
    let files = |n: u64| if n == 1 { "1 file".to_string() } else { format!("{n} files") };
    let why = format!("{} stayed, not the same as in the song", files(kept));
    match (removed, kept) {
        (0, 0) => "Nothing to clean up".into(),
        (0, _) => why,
        (_, 0) => format!(
            "{} moved to the trash, {} free once it is empty",
            files(removed),
            fmt_bytes(size)
        ),
        _ => format!("{} moved to the trash. {why}", files(removed)),
    }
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
        for (k, ..) in page::SECTIONS {
            a.settings.section = k;
            let _ = view(&a);
        }
        assert_eq!(update_message(&a.settings), "Version 9.0.0 is available.");
    }
}
