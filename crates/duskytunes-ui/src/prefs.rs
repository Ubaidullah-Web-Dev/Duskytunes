//! The client's own settings: `~/.config/duskytunes/client.json`, the same file and keys the QML
//! client used, so switching interfaces keeps every choice. Unknown keys are preserved on save.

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
        // Nor may what somebody has set decide how a test ends.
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
        // Tests change settings too, and must not leave them in somebody's own file.
        if cfg!(test) {
            return;
        }
        let p = path();
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let body =
            serde_json::to_string_pretty(&Value::Object(self.raw.clone())).unwrap_or_default();
        // Write-then-rename so a crash never leaves a half-written file behind.
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, body + "\n").is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }

    /// The interface in use, and whether it wears its own colours or the skin's.
    pub fn face(&self) -> crate::face::Face {
        let own = std::env::var("DUSKYTUNES_INTERFACE").ok().filter(|s| !s.is_empty());
        crate::face::Face::parse(&own.unwrap_or_else(|| self.str_or("interface", "lithic")))
    }
    pub fn own_colours(&self) -> bool {
        self.str_or("interfaceColours", "own") != "skin"
    }

    /// What an interface other than Lithic is dressed in. `skin` is what was resolved for the
    /// chosen skin: where the desktop is followed, that is the desktop's own where it can be.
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
    /// `system`, `light` or `dark`, for an interface in its own colours.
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
