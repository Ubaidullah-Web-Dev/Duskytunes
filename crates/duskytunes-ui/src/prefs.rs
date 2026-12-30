//! The window's own settings, in `~/.config/duskytunes/client.json`. Keys we do not know are kept
//! when saving.

use serde_json::{Map, Value};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Prefs {
    raw: Map<String, Value>,
}

impl Default for Prefs {
    fn default() -> Self {
        Self { raw: Map::new() }
    }
}

pub fn path() -> PathBuf {
    crate::theme::config_home().join("duskytunes/client.json")
}

impl Prefs {
    pub fn load() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        let raw = std::fs::read_to_string(path())
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        Self { raw }
    }

    pub fn save(&self) {
        // Tests change settings too, and must not touch the real file.
        if cfg!(test) {
            return;
        }
        let p = path();
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let body =
            serde_json::to_string_pretty(&Value::Object(self.raw.clone())).unwrap_or_default();
        // Write a new file and rename it, so a crash never leaves half a file.
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, body + "\n").is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }

    pub fn face(&self) -> crate::face::Face {
        let own = std::env::var("DUSKYTUNES_INTERFACE").ok().filter(|s| !s.is_empty());
        crate::face::Face::parse(&own.unwrap_or_else(|| self.str_or("interface", "lithic")))
    }
    pub fn own_colours(&self) -> bool {
        // Lithic always wore the skin, so its own colours are something to ask for.
        let lithic = crate::face::now() == crate::face::Face::Lithic;
        self.str_or(self.colours_key(), if lithic { "skin" } else { "own" }) != "skin"
    }
    pub fn colours_key(&self) -> &'static str {
        if crate::face::now() == crate::face::Face::Lithic {
            "lithicColours"
        } else {
            "interfaceColours"
        }
    }
    pub fn film_switch(&self) -> crate::ui::film::Shown {
        crate::ui::film::Shown::parse(&self.str_or("videoSwitch", ""))
    }
    pub fn animations(&self) -> bool {
        self.bool_or("animations", true)
    }

    pub fn wear(&self, skin: &crate::theme::Theme) -> crate::face::Wear {
        use crate::face::Wear;
        if !self.own_colours() {
            return Wear::Skin;
        }
        let dark = match self.interface_tone().as_str() {
            "light" => false,
            "dark" => true,
            _ if self.skin() == "system" => skin.paper_dark(),
            _ => crate::theme::resolve("system", "system").paper_dark(),
        };
        Wear::Own { dark }
    }
    /// How much later than usual the lyrics of this song should show, in ms.
    pub fn offset(&self, id: &str) -> i64 {
        self.raw.get("lyricOffsets").and_then(|o| o.get(id)).and_then(Value::as_i64).unwrap_or(0)
    }
    pub fn keep_offset(&mut self, id: &str, ms: i64) {
        const MOST: usize = 400;
        let all = self.raw.entry("lyricOffsets").or_insert_with(|| Value::Object(Map::new()));
        let Some(all) = all.as_object_mut().filter(|_| !id.is_empty()) else { return };
        all.remove(id);
        if ms != 0 {
            while all.len() >= MOST {
                let Some(first) = all.keys().next().cloned() else { break };
                all.remove(&first);
            }
            all.insert(id.into(), ms.into());
        }
    }
    /// The shortcuts the user changed.
    pub fn keys(&self) -> Value {
        self.get("keys").cloned().unwrap_or_default()
    }
    /// `Some(false)` while the welcome is open.
    pub fn welcomed(&self) -> Option<bool> {
        self.get("welcomed").and_then(Value::as_bool)
    }
    /// The newest release whose news were shown.
    pub fn news_seen(&self) -> String {
        self.str_or("newsSeen", "")
    }
    pub fn interface_tone(&self) -> String {
        self.str_or("interfaceTone", "system")
    }

    fn str_or(&self, k: &str, d: &str) -> String {
        self.raw.get(k).and_then(Value::as_str).unwrap_or(d).to_string()
    }
    fn bool_or(&self, k: &str, d: bool) -> bool {
        self.raw.get(k).and_then(Value::as_bool).unwrap_or(d)
    }
    fn num_or(&self, k: &str, d: f64) -> f64 {
        self.raw.get(k).and_then(Value::as_f64).unwrap_or(d)
    }
    pub fn set(&mut self, k: &str, v: impl Into<Value>) {
        self.raw.insert(k.to_string(), v.into());
    }
    pub fn get(&self, k: &str) -> Option<&Value> {
        self.raw.get(k)
    }

    pub fn skin(&self) -> String {
        self.str_or("skin", "system")
    }
    pub fn theme_mode(&self) -> String {
        self.str_or("themeMode", "system")
    }
    pub fn audiophile_mode(&self) -> bool {
        self.bool_or("audiophileMode", false)
    }
    pub fn soloist_bridge(&self) -> bool {
        self.bool_or("soloistBridge", false)
    }
    pub fn scroll_factor(&self) -> f32 {
        self.num_or("scrollFactor", 2.5) as f32
    }
    pub fn mini_right(&self) -> f32 {
        self.num_or("miniRight", 24.0) as f32
    }
    pub fn mini_bottom(&self) -> f32 {
        self.num_or("miniBottom", 24.0) as f32
    }
}
