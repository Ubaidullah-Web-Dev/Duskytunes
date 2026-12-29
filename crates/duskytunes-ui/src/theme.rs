//! Colours, fonts and sizes. Everything comes from the chosen skin, and for the `system` and
//! `matugen` skins from Dusky's wallpaper colours (`~/.cache/dusky/colors.json`, then
//! `~/.config/matugen/generated/dusky.json`).

use crate::face;
use iced::font::Weight;
use iced::{Color, Font};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub const UI: Font = Font::with_name("Geologica");
pub fn ui() -> Font {
    face::now().text().unwrap_or(UI)
}
pub fn mono() -> Font {
    ui()
}
pub fn bold() -> Font {
    face::now().strong().unwrap_or(Font { weight: Weight::Semibold, ..UI })
}
const GOTHIC: Font = Font { weight: Weight::Semibold, ..Font::with_name("Grenze Gotisch") };
const CARVED: Font = Font::with_name("Forum");

static LIGHT: AtomicBool = AtomicBool::new(false);

pub fn display() -> Font {
    if let Some(f) = face::now().title() {
        f
    } else if LIGHT.load(Ordering::Relaxed) {
        CARVED
    } else {
        GOTHIC
    }
}
pub fn set_ground(light: bool) {
    LIGHT.store(light, Ordering::Relaxed);
}

/// The size of a heading. Handwriting has small letters and is set larger.
pub fn head(size: f32) -> f32 {
    match face::now() {
        face::Face::Scrapbook => size * 1.7,
        // Tall, but very narrow.
        face::Face::Cinema => size * 1.35,
        _ => size,
    }
}

pub fn natural_line(f: Font) -> f32 {
    if f.family == GOTHIC.family {
        1.22
    } else if f.family == CARVED.family {
        1.13
    } else if f.family == face::PRESS.family {
        1.4
    } else if f.family == face::BANG.family {
        1.08
    } else if f.family == face::SIGNS.family {
        1.27
    } else if f.family == face::ORBIT.family {
        1.445
    } else if f.family == face::PEN.family {
        1.0
    } else if f.family == face::DECO.family {
        1.1
    } else if f.family == face::WALL.family {
        1.1
    } else if f.family == face::SWIM.family || f.family == face::LANE.family {
        1.445
    } else if f.family == face::FLAP.family || f.family == face::GATE.family {
        1.2
    } else if f.family == face::PEAK.family {
        1.025
    } else if f.family == face::TRAIL.family {
        1.323
    } else if f.family == face::GRAND.family {
        1.177
    } else if f.family == face::SCORE.family {
        1.32
    } else if f.family == face::CHROME.family {
        1.2
    } else if f.family == face::GRAIN.family {
        1.3
    } else if f.family == face::SHADE.family {
        1.22
    } else if f.family == face::PLAN.family || f.family == face::PLAN_BOLD.family {
        1.183
    } else if f.family == face::CARD.family {
        1.2
    } else if f.family == face::TABLE.family {
        1.282
    } else if f.family == face::TITLE.family || f.family == face::RACE.family {
        1.2
    } else if f.family == face::DIAL.family {
        1.254
    } else if f.family == face::MARQUEE.family {
        1.217
    } else if f.family == face::TYPED.family {
        1.08
    } else if f.family == face::ROUND.family || f.family == face::MINCHO.family {
        1.3
    } else {
        1.25
    }
}
pub fn letter(f: Font) -> f32 {
    if f.family == GOTHIC.family {
        0.42
    } else if f.family == face::PRESS.family {
        1.0
    } else if f.family == face::BANG.family {
        0.42
    } else if f.family == face::TIGHT.family || f.family == face::DIDONE_LARGE.family {
        0.46
    } else if f.family == face::PEN.family {
        0.33
    } else if f.family == face::TYPED.family {
        0.57
    } else if f.family == face::TITLE.family {
        0.35
    } else if f.family == face::WALL.family {
        0.45
    } else if f.family == face::LABEL.family {
        0.46
    } else if f.family == face::SWIM.family {
        0.44
    } else if f.family == face::LANE.family {
        0.46
    } else if f.family == face::FLAP.family {
        0.375
    } else if f.family == face::GATE.family {
        0.365
    } else if f.family == face::PEAK.family {
        0.521
    } else if f.family == face::TRAIL.family {
        if f.weight == face::TRAIL.weight {
            0.464
        } else {
            0.485
        }
    } else if f.family == face::GRAND.family {
        0.479
    } else if f.family == face::SCORE.family {
        if f.weight == face::SCORE.weight {
            0.463
        } else {
            0.48
        }
    } else if f.family == face::CHROME.family {
        if f.weight == face::CHROME.weight {
            0.74
        } else {
            0.54
        }
    } else if f.family == face::GRAIN.family {
        0.375
    } else if f.family == face::SHADE.family {
        0.49
    } else if f.family == face::PLAN.family || f.family == face::PLAN_BOLD.family {
        0.51
    } else if f.family == face::CARD.family || f.family == face::TABLE.family {
        0.455
    } else if f.family == face::RACE.family {
        0.375
    } else if f.family == face::DIAL.family {
        0.465
    } else if f.family == face::MARQUEE.family {
        0.59
    } else {
        0.5
    }
}

pub const FONT_BYTES: [&[u8]; 4] = [
    include_bytes!("../../../fonts/Geologica-Regular.ttf"),
    include_bytes!("../../../fonts/Geologica-SemiBold.ttf"),
    include_bytes!("../../../fonts/GrenzeGotisch-SemiBold.ttf"),
    include_bytes!("../../../fonts/Forum-Regular.ttf"),
];

/// The eight colours a skin or the wallpaper provides. All others are worked out from them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub paper: Color,
    pub paper_lift: Color,
    pub ink: Color,
    pub ink_dim: Color,
    pub bone: Color,
    pub ink_on_bone: Color,
    pub sun: Color,
    pub alert: Color,
}

impl Palette {
    pub fn paper_dark() -> Self {
        Self {
            paper: hex("#050505"),
            paper_lift: hex("#0d0d0c"),
            ink: hex("#d7cfc6"),
            ink_dim: hex("#b6aea5"),
            bone: hex("#d7cfc6"),
            ink_on_bone: hex("#090807"),
            sun: hex("#e2342a"),
            alert: hex("#d33b32"),
        }
    }
    pub fn paper_light() -> Self {
        Self {
            paper: hex("#c8c4bc"),
            paper_lift: hex("#d5d0c7"),
            ink: hex("#211f1c"),
            ink_dim: hex("#403b35"),
            bone: hex("#292620"),
            ink_on_bone: hex("#eee8de"),
            sun: hex("#e2342a"),
            alert: hex("#d33b32"),
        }
    }

    /// These colours tinted like a cover. Each keeps its brightness, so text stays readable.
    pub fn worn(&self, c: Color) -> Palette {
        let (h, s, _) = to_hsl(c);
        let dark = luma(self.paper) < 0.5;
        let k = (s / 0.55).clamp(0.45, 1.0);
        let tone = |c: Color, sat: f32| from_hsl(h, sat * k, to_hsl(c).2);
        Palette {
            paper: tone(self.paper, if dark { 0.4 } else { 0.3 }),
            paper_lift: tone(self.paper_lift, if dark { 0.34 } else { 0.3 }),
            ink: tone(self.ink, 0.3),
            ink_dim: tone(self.ink_dim, 0.18),
            bone: tone(self.bone, 0.3),
            ink_on_bone: tone(self.ink_on_bone, 0.3),
            sun: from_hsl(h, (s * 1.35).clamp(0.6, 0.9), if dark { 0.7 } else { 0.38 }),
            alert: self.alert,
        }
    }
    pub fn toward(&self, to: &Palette, t: f32) -> Palette {
        let f = |a, b| mix(a, b, t);
        Palette {
            paper: f(self.paper, to.paper),
            paper_lift: f(self.paper_lift, to.paper_lift),
            ink: f(self.ink, to.ink),
            ink_dim: f(self.ink_dim, to.ink_dim),
            bone: f(self.bone, to.bone),
            ink_on_bone: f(self.ink_on_bone, to.ink_on_bone),
            sun: f(self.sun, to.sun),
            alert: f(self.alert, to.alert),
        }
    }

    /// Reads one mode of a skin file. Missing colours are taken from `base`.
    fn from_mode(obj: &Value, base: Palette) -> Palette {
        let get =
            |k: &str, d: Color| obj.get(k).and_then(Value::as_str).and_then(parse_hex).unwrap_or(d);
        Palette {
            paper: get("paper", base.paper),
            paper_lift: get("paperLift", base.paper_lift),
            ink: get("ink", base.ink),
            ink_dim: get("inkDim", base.ink_dim),
            bone: get("bone", base.bone),
            ink_on_bone: get("inkOnBone", base.ink_on_bone),
            sun: get("sun", base.sun),
            alert: get("alert", base.alert),
        }
    }

    fn from_dusky(d: &Value) -> Option<Palette> {
        let s = |k: &str| d.get(k).and_then(Value::as_str).and_then(parse_hex);
        if let Some(surface) = s("surface").filter(|_| d.get("onSurface").is_some()) {
            let primary = s("primary")?;
            return Some(Palette {
                paper: surface,
                paper_lift: s("surfaceContainerLow").unwrap_or(surface),
                ink: s("onSurface")?,
                ink_dim: s("onSurfaceVariant").or(s("onSurface"))?,
                bone: s("inverseSurface").unwrap_or(primary),
                ink_on_bone: s("inverseOnSurface").unwrap_or(surface),
                sun: primary,
                alert: hex("#d33b32"),
            });
        }
        let bg = s("bg")?;
        let fg = s("fg")?;
        let primary = s("primary")?;
        Some(Palette {
            paper: bg,
            paper_lift: s("card_bg").unwrap_or(bg),
            ink: fg,
            ink_dim: s("fg_muted").unwrap_or(fg),
            bone: primary,
            ink_on_bone: s("accent_fg").unwrap_or(bg),
            sun: primary,
            alert: hex("#d33b32"),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    pub radius: f32,
    pub radius_card: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AccentPolicy {
    Artwork,
    Provider,
    Sun,
    Fixed(Color),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub skin_id: String,
    pub p: Palette,
    pub shape: Shape,
    pub accent_policy: AccentPolicy,
    pub wash: f32,
    pub wallpaper_theme: bool,
    pub ui_scale: f32,
    /// The other colours while the window follows a cover, and how far it has got.
    pub tones: Option<(crate::face::Tones, f32)>,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            skin_id: "system".into(),
            p: Palette::paper_dark(),
            shape: Shape { radius: 8.0, radius_card: 12.0 },
            accent_policy: AccentPolicy::Sun,
            wash: 1.0,
            wallpaper_theme: true,
            ui_scale: 1.0,
            tones: None,
        }
    }
}

impl Theme {
    pub fn ink_muted(&self) -> Color {
        alpha(self.p.ink_dim, 0.88)
    }
    pub fn ink_faint(&self) -> Color {
        alpha(self.p.ink_dim, 0.68)
    }
    pub fn line(&self) -> Color {
        alpha(self.p.ink, 0.26)
    }
    pub fn line_soft(&self) -> Color {
        alpha(self.p.ink, 0.13)
    }
    pub fn line_strong(&self) -> Color {
        alpha(self.p.ink, 0.42)
    }
    fn tint(&self, k: f32, a: f32) -> Color {
        let (i, s) = (self.p.ink, self.p.sun);
        Color::from_rgba(
            (1.0 - k) * i.r + k * s.r,
            (1.0 - k) * i.g + k * s.g,
            (1.0 - k) * i.b + k * s.b,
            a,
        )
    }
    pub fn tint5(&self) -> Color {
        self.tint(0.3, 0.07)
    }
    pub fn tint10(&self) -> Color {
        self.tint(0.4, 0.12)
    }
    pub fn tint16(&self) -> Color {
        self.tint(0.5, 0.18)
    }
    pub fn paper_dark(&self) -> bool {
        (self.p.paper.r + self.p.paper.g + self.p.paper.b) / 3.0 < 0.5
    }
    pub fn scrim(&self) -> Color {
        Color::from_rgb(self.p.paper.r * 0.3, self.p.paper.g * 0.3, self.p.paper.b * 0.3)
    }

    pub fn accent(&self, provider: &str, art: Option<Color>, playing: bool) -> Color {
        let own = self.usual_accent(provider, art, playing);
        self.tones.map_or(own, |(_, k)| mix(own, self.p.sun, k))
    }
    fn usual_accent(&self, provider: &str, art: Option<Color>, playing: bool) -> Color {
        if self.wallpaper_theme {
            return self.p.sun;
        }
        match &self.accent_policy {
            AccentPolicy::Provider => provider_color(provider),
            AccentPolicy::Sun => self.p.sun,
            AccentPolicy::Fixed(c) => *c,
            AccentPolicy::Artwork => match art.filter(|_| playing) {
                None => provider_color(provider),
                Some(c) => {
                    let (h, s, _) = to_hsl(c);
                    from_hsl(h, s.clamp(0.6, 0.85), if self.paper_dark() { 0.72 } else { 0.42 })
                }
            },
        }
    }
    pub fn accent_soft(accent: Color) -> Color {
        alpha(accent, 0.16)
    }
    pub fn room_color(&self, accent: Color, provider: &str) -> Color {
        if self.wallpaper_theme {
            accent
        } else {
            provider_color(provider)
        }
    }

    // A negative radius means the corner is cut, not rounded (see vendor/iced_wgpu).
    pub fn radius(&self) -> f32 {
        if let Some((r, _)) = face::now().corners() {
            return r;
        }
        -(self.shape.radius * 0.9 * self.ui_scale).round()
    }
    pub fn inner(&self) -> f32 {
        if let Some((r, _)) = face::now().corners() {
            return (r - 3.0).max(0.0);
        }
        (self.radius() + 2.0).min(0.0)
    }
    pub fn slab(&self) -> f32 {
        if let Some((_, r)) = face::now().corners() {
            return r;
        }
        -(self.shape.radius_card * self.ui_scale).round()
    }
    pub fn on_accent(&self, accent: Color) -> Color {
        if accent == self.p.bone {
            self.p.ink_on_bone
        } else if luma(accent) > 0.5 {
            hex("#0a0908")
        } else {
            hex("#f7f3ec")
        }
    }
}

pub mod fs {
    pub const MICRO: f32 = 11.0;
    pub const XS: f32 = 11.5;
    pub const SM: f32 = 13.0;
    pub const MD: f32 = 15.0;
    pub const LG: f32 = 18.0;
    pub const XL: f32 = 24.0;
    pub const TITLE: f32 = 46.0;
    pub const HERO: f32 = 54.0;
}

pub mod size {
    pub const ROW_H: f32 = 52.0;
    pub const CTL_H: f32 = 36.0;
    pub const HERO_ART: f32 = 168.0;
    pub const CARD_W: f32 = 168.0;
    pub const SIDEBAR_W: f32 = 248.0;
    pub const RAIL_W: f32 = 88.0;
    pub const PANEL_W: f32 = 340.0;
    pub const TITLE_BAR_H: f32 = 56.0;
    pub const PLAYER_BAR_H: f32 = 88.0;
}

pub fn provider_color(p: &str) -> Color {
    match p {
        "spotify" => hex("#1db954"),
        "soundcloud" => hex("#ff5500"),
        "tidal" => hex("#4fc3dc"),
        _ => hex("#ff2d2d"),
    }
}

pub fn state_home() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".local/state"))
}
pub fn config_home() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config"))
}
pub fn data_home() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".local/share"))
}
pub fn cache_home() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".cache"))
}
pub fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/".into())
}
/// Where skins and fonts are installed: `/usr/share/duskytunes`, or a folder set for development.
pub fn share_dir() -> PathBuf {
    std::env::var_os("DUSKYTUNES_SHARE")
        .map(PathBuf::from)
        .unwrap_or_else(|| "/usr/share/duskytunes".into())
}

pub fn watched_files() -> Vec<PathBuf> {
    vec![
        cache_home().join("dusky/colors.json"),
        config_home().join("matugen/generated/dusky.json"),
        config_home().join("duskytunes/skins/matugen/skin.json"),
        config_home().join("duskytunes/client.json"),
    ]
}

fn read_json(p: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()
}

#[derive(Debug, Clone)]
pub struct SkinFile {
    pub id: String,
    pub name: String,
    pub source: &'static str,
    pub manifest: Value,
}

/// If two skins share a name the first folder wins: development, user, store, built in.
pub fn list_skins() -> Vec<SkinFile> {
    scan_skins().0
}

pub fn scan_skins() -> (Vec<SkinFile>, String) {
    let mut bad = String::new();
    let mut dirs: Vec<(PathBuf, &'static str)> = std::env::var("DUSKYTUNES_SKIN_DIRS")
        .unwrap_or_default()
        .split(':')
        .filter(|d| !d.is_empty())
        .map(|d| (PathBuf::from(d), "dev"))
        .collect();
    dirs.push((config_home().join("duskytunes/skins"), "user"));
    dirs.push((data_home().join("dusky/duskytunes-skins"), "store"));
    dirs.push((share_dir().join("skins"), "shipped"));
    let mut out: Vec<SkinFile> = Vec::new();
    for (dir, source) in dirs {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut entries: Vec<_> = rd.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let folder = e.file_name().to_string_lossy().to_string();
            let file = e.path().join("skin.json");
            let Ok(text) = std::fs::read_to_string(&file) else { continue };
            let m: Value = match serde_json::from_str(&text) {
                Ok(m) => m,
                Err(e) => {
                    bad = format!("{}: {e}", file.display());
                    continue;
                }
            };
            if m.get("modes").is_none() {
                bad = format!("{}: not a skin (no modes)", file.display());
                continue;
            }
            let id = m.get("id").and_then(Value::as_str).unwrap_or(&folder).to_string();
            if id != folder {
                bad = format!(
                    "{}: id \"{id}\" does not match its folder \"{folder}\"",
                    file.display()
                );
                continue;
            }
            if out.iter().any(|s| s.id == id) {
                continue;
            }
            let name = m.get("name").and_then(Value::as_str).unwrap_or(&id).to_string();
            out.push(SkinFile { id, name, source, manifest: m });
        }
    }
    (with_live(out, live_palette()), bad)
}

fn css(c: Color) -> String {
    let [r, g, b, _] = c.into_rgba8();
    format!("#{r:02x}{g:02x}{b:02x}")
}
fn mode_json(p: &Palette) -> Value {
    serde_json::json!({
        "paper": css(p.paper), "paperLift": css(p.paper_lift), "ink": css(p.ink), "inkDim": css(p.ink_dim),
        "bone": css(p.bone), "inkOnBone": css(p.ink_on_bone), "sun": css(p.sun), "alert": css(p.alert),
    })
}

/// The Matugen skin uses the wallpaper's colours and exists even if no template has written its
/// file.
fn with_live(mut skins: Vec<SkinFile>, live: Option<Palette>) -> Vec<SkinFile> {
    let Some(p) = live else { return skins };
    let (mode, other) = if luma(p.paper) > 0.5 { ("light", "dark") } else { ("dark", "light") };
    let at = skins.iter().position(|s| s.id == "matugen");
    let mut m = at.map(|i| skins[i].manifest.clone()).unwrap_or_else(|| {
        serde_json::json!({ "format": 1, "id": "matugen", "name": "Matugen", "author": "matugen",
            "shape": { "radius": 8, "radiusCard": 12 }, "accent": "sun", "wash": 1.0 })
    });
    let mut modes = serde_json::json!({});
    modes[mode] = mode_json(&p);
    // The other mode in the file may still be from an older wallpaper. Only use it if the main
    // colour matches.
    let old = m.get("modes").cloned().unwrap_or(Value::Null);
    let sun = old.get(mode).and_then(|o| o.get("sun")).and_then(Value::as_str).unwrap_or_default();
    if sun.eq_ignore_ascii_case(&css(p.sun)) {
        if let Some(o) = old.get(other) {
            modes[other] = o.clone();
        }
    }
    if modes.get(other).is_none() {
        // A wallpaper is only read as light or dark. The other mode is made from its hue.
        let base = if other == "light" { Palette::paper_light() } else { Palette::paper_dark() };
        let mut made = base.worn(p.sun);
        if other == "light" {
            let h = to_hsl(p.sun).0;
            (made.paper, made.paper_lift) = (from_hsl(h, 0.42, 0.925), from_hsl(h, 0.5, 0.965));
        }
        modes[other] = mode_json(&made);
    }
    m["modes"] = modes;
    m["default"] = mode.into();
    m["generated"] = "matugen".into();
    match at {
        Some(i) => skins[i].manifest = m,
        None => skins.insert(
            0,
            SkinFile { id: "matugen".into(), name: "Matugen".into(), source: "user", manifest: m },
        ),
    }
    skins
}

/// Light, plain and dark metal of this colour. A dark colour gets brighter first, as white alone
/// would turn it grey.
pub fn metal(c: Color) -> [Color; 3] {
    let dark = mix(c, Color::BLACK, 0.3);
    let most = c.r.max(c.g).max(c.b);
    if luma(c) >= 0.5 || most <= 0.05 {
        return [mix(c, Color::WHITE, 0.45), c, dark];
    }
    let k = 0.86 / most;
    let bright = Color { r: c.r * k, g: c.g * k, b: c.b * k, a: c.a };
    [mix(bright, Color::WHITE, 0.3), c, dark]
}
pub fn luma(c: Color) -> f32 {
    0.299 * c.r + 0.587 * c.g + 0.114 * c.b
}

impl SkinFile {
    /// By night and by day, or the one there is.
    pub fn palettes(&self) -> Vec<Palette> {
        ["dark", "light"]
            .into_iter()
            .filter(|m| self.has_mode(m))
            .map(|m| manifest_palette(&self.manifest, m))
            .collect()
    }
    pub fn round(&self) -> f32 {
        self.manifest["shape"]["radius"].as_f64().unwrap_or(8.0) as f32
    }
    pub fn has_mode(&self, mode: &str) -> bool {
        self.manifest.get("modes").and_then(|m| m.get(mode)).is_some()
    }
}

pub fn skins_dir() -> PathBuf {
    config_home().join("duskytunes/skins")
}

/// Copies `t` into a new skin in the user's folder. Never overwrites one.
pub fn fork(t: &Theme, id: &str) -> Result<PathBuf, String> {
    let dir = skins_dir().join(id);
    if dir.exists() {
        return Err(format!("A skin called \u{201c}{id}\u{201d} already exists"));
    }
    let from = if t.skin_id == "system" { "matugen" } else { &t.skin_id };
    let skins = list_skins();
    let base = skins.iter().find(|s| s.id == from).or(skins.iter().find(|s| s.id == "paper"));
    let mut m =
        base.map(|s| s.manifest.clone()).filter(Value::is_object).unwrap_or(serde_json::json!({}));
    let mode = if t.paper_dark() { "dark" } else { "light" };
    let o = m.as_object_mut().expect("an object");
    o.remove("generated");
    o.remove("$schema");
    let name = base.map_or("Paper", |s| s.name.as_str());
    let set = serde_json::json!({
        "format": 1, "id": id, "name": id, "version": "0.1.0", "default": mode,
        "author": std::env::var("USER").unwrap_or_default(),
        "description": format!("Forked from {}", if t.skin_id == "system" { "the desktop theme" } else { name }),
        "shape": { "radius": t.shape.radius, "radiusCard": t.shape.radius_card },
    });
    o.extend(set.as_object().cloned().unwrap_or_default());
    let modes = o.entry("modes").or_insert(serde_json::json!({}));
    modes[mode] = mode_json(&t.p);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join("skin.json");
    std::fs::write(&file, serde_json::to_string_pretty(&m).unwrap_or_default() + "\n")
        .map_err(|e| e.to_string())?;
    Ok(file)
}

fn live_palette() -> Option<Palette> {
    if let Some(p) =
        read_json(&cache_home().join("dusky/colors.json")).and_then(|d| Palette::from_dusky(&d))
    {
        return Some(p);
    }
    if let Some(p) = read_json(&config_home().join("matugen/generated/dusky.json"))
        .and_then(|d| Palette::from_dusky(&d))
    {
        return Some(p);
    }
    None
}

/// Looks for colors.json first, then dusky.json, then the generated matugen skin.
pub fn wallpaper_palette(light_pref: bool) -> Option<Palette> {
    if let Some(p) = live_palette() {
        return Some(p);
    }
    let m = read_json(&config_home().join("duskytunes/skins/matugen/skin.json"))?;
    let modes = m.get("modes")?;
    let mode = if light_pref {
        modes.get("light").or(modes.get("dark"))
    } else {
        modes.get("dark").or(modes.get("light"))
    }?;
    Some(Palette::from_mode(mode, Palette::paper_dark()))
}

/// The colour, only as light as white words on it can bear, and not paler for that.
pub fn deep(c: Color, least: f32) -> Color {
    let c = Color { a: 1.0, ..c };
    if contrast(c, Color::WHITE) >= least {
        return c;
    }
    let grey = luma(c);
    let more = |v: f32| (grey + (v - grey) * 1.5).clamp(0.0, 1.0);
    let c = Color::from_rgb(more(c.r), more(c.g), more(c.b));
    let steps = (0..=20).map(|i| mix(c, Color::BLACK, i as f32 / 20.0));
    steps.into_iter().find(|c| contrast(*c, Color::WHITE) >= least).unwrap_or(Color::BLACK)
}

pub fn contrast(a: Color, b: Color) -> f32 {
    let light = |c: Color| {
        let f = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b) + 0.05
    };
    let (a, b) = (light(a), light(b));
    a.max(b) / a.min(b)
}

pub fn resolve(skin: &str, mode: &str) -> Theme {
    let skin =
        std::env::var("DUSKYTUNES_SKIN").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| {
            if skin.is_empty() {
                "system".into()
            } else {
                skin.to_string()
            }
        });
    let mode = std::env::var("DUSKYTUNES_SKIN_MODE")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or(mode.to_string());
    let skins = list_skins();
    let follow_system = skin == "system";
    let manifest = if follow_system {
        skins.iter().find(|s| s.id == "matugen").or(skins.iter().find(|s| s.id == "paper"))
    } else {
        skins.iter().find(|s| s.id == skin).or(skins.iter().find(|s| s.id == "paper"))
    }
    .map(|s| s.manifest.clone())
    .unwrap_or(Value::Null);

    let pick = |section: &str, key: &str| {
        manifest.get(section).and_then(|s| s.get(key)).and_then(Value::as_f64)
    };
    let shape = Shape {
        radius: pick("shape", "radius").unwrap_or(8.0) as f32,
        radius_card: pick("shape", "radiusCard").unwrap_or(12.0) as f32,
    };
    let wash = manifest
        .get("wash")
        .and_then(Value::as_f64)
        .map(|w| w.clamp(0.0, 2.0) as f32)
        .unwrap_or(1.0);
    let accent_policy = match manifest.get("accent").and_then(Value::as_str).unwrap_or("artwork") {
        "provider" => AccentPolicy::Provider,
        "sun" => AccentPolicy::Sun,
        s if s.starts_with('#') => {
            parse_hex(s).map(AccentPolicy::Fixed).unwrap_or(AccentPolicy::Artwork)
        }
        _ => AccentPolicy::Artwork,
    };

    let light_pref = mode == "light";
    let p = if follow_system || skin == "matugen" {
        // Wallpaper colours win. If light or dark is fixed, that part of the skin is used.
        match (mode.as_str(), wallpaper_palette(light_pref)) {
            ("system", Some(p)) => p,
            (_, Some(p)) if skin == "matugen" || follow_system => {
                let live_light = luma(p.paper) > 0.5;
                if (mode == "light") == live_light || mode == "system" {
                    p
                } else {
                    manifest_palette(&manifest, &mode)
                }
            }
            _ => manifest_palette(&manifest, if mode == "system" { "dark" } else { &mode }),
        }
    } else {
        let default_mode = manifest.get("default").and_then(Value::as_str).unwrap_or("dark");
        manifest_palette(&manifest, if mode == "system" { default_mode } else { &mode })
    };

    Theme {
        tones: None,
        skin_id: skin.clone(),
        p,
        shape,
        accent_policy,
        wash,
        wallpaper_theme: follow_system || skin == "matugen",
        ui_scale: std::env::var("DUSKYTUNES_UI_SCALE")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(1.0),
    }
}

fn manifest_palette(manifest: &Value, mode: &str) -> Palette {
    let base = if mode == "light" { Palette::paper_light() } else { Palette::paper_dark() };
    let modes = manifest.get("modes");
    let obj = modes
        .and_then(|m| m.get(mode))
        .or_else(|| modes.and_then(|m| m.get(if mode == "dark" { "light" } else { "dark" })));
    match obj {
        Some(o) => Palette::from_mode(o, base),
        None => base,
    }
}

pub fn hex(s: &str) -> Color {
    parse_hex(s).unwrap_or(Color::BLACK)
}

/// Skins and Dusky write `#rrggbb` or `#rrggbbaa`. Qt files write `#aarrggbb`.
pub fn parse_hex(s: &str) -> Option<Color> {
    let h = s.strip_prefix('#')?;
    let byte = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    match h.len() {
        6 => Some(Color::from_rgb8(byte(0)?, byte(2)?, byte(4)?)),
        8 => Some(Color::from_rgba8(byte(0)?, byte(2)?, byte(4)?, byte(6)? as f32 / 255.0)),
        _ => None,
    }
}

pub fn alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::from_rgba(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

pub fn to_hsl(c: Color) -> (f32, f32, f32) {
    let max = c.r.max(c.g).max(c.b);
    let min = c.r.min(c.g).min(c.b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < f32::EPSILON {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let h = if max == c.r {
        (c.g - c.b) / d + if c.g < c.b { 6.0 } else { 0.0 }
    } else if max == c.g {
        (c.b - c.r) / d + 2.0
    } else {
        (c.r - c.g) / d + 4.0
    } / 6.0;
    (h, s, l)
}

pub fn from_hsl(h: f32, s: f32, l: f32) -> Color {
    if s <= 0.0 {
        return Color::from_rgb(l, l, l);
    }
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let f = |mut t: f32| {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    Color::from_rgb(f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dusky_json_maps_like_tokens() {
        let d: Value = serde_json::json!({"bg":"#060f14","card_bg":"#0a151a","fg":"#d9e4eb",
            "fg_muted":"#bdc8cf","primary":"#6dd2ff","accent_fg":"#003547"});
        let p = Palette::from_dusky(&d).unwrap();
        assert_eq!(p.paper, hex("#060f14"));
        assert_eq!(p.paper_lift, hex("#0a151a"));
        assert_eq!(p.bone, hex("#6dd2ff"));
        assert_eq!(p.ink_on_bone, hex("#003547"));
        assert_eq!(p.sun, hex("#6dd2ff"));
    }

    #[test]
    fn matugen_exists_wherever_a_wallpaper_palette_does() {
        let p = Palette { sun: hex("#6dd2ff"), ..Palette::paper_dark() };
        assert!(with_live(Vec::new(), None).is_empty());
        let made = with_live(Vec::new(), Some(p));
        assert_eq!((made[0].id.as_str(), made[0].palettes()[0]), ("matugen", p));
        // A dark wallpaper also gives a light version, readable and in the same hue.
        let day = manifest_palette(&made[0].manifest, "light");
        assert!(luma(day.paper) > 0.6 && luma(day.ink) < 0.25, "{day:?}");
        assert!((to_hsl(day.sun).0 - to_hsl(p.sun).0).abs() < 0.02);
        // A template from an older wallpaper keeps its shape but not its colours.
        let old = SkinFile {
            id: "matugen".into(),
            name: "Matugen".into(),
            source: "user",
            manifest: serde_json::json!({
            "shape": { "radius": 3 }, "modes": { "dark": { "sun": "#ff0000" }, "light": { "sun": "#00ff00" } } }),
        };
        let s = &with_live(vec![old], Some(p))[0];
        assert_eq!(
            (s.manifest["shape"]["radius"].as_i64(), s.has_mode("light"), s.palettes()[0]),
            (Some(3), true, p)
        );
        assert_eq!(s.manifest["modes"]["light"], made[0].manifest["modes"]["light"]);
    }

    #[test]
    fn a_cover_changes_the_hue_and_not_the_contrast() {
        for base in [Palette::paper_dark(), Palette::paper_light()] {
            for cover in ["#d02040", "#20a060", "#3050e0", "#808a80"] {
                let p = base.worn(hex(cover));
                let gap = |p: &Palette| (luma(p.ink) - luma(p.paper)).abs();
                assert!(gap(&p) > gap(&base) - 0.14, "{cover}: {} {}", gap(&p), gap(&base));
                assert!((luma(p.sun) - luma(p.paper)).abs() > 0.2, "{cover}");
            }
            let to = base.worn(hex("#3050e0"));
            assert_eq!((base.toward(&to, 0.0), base.toward(&to, 1.0)), (base, to));
        }
    }

    #[test]
    fn hsl_round_trips() {
        let c = hex("#6dd2ff");
        let (h, s, l) = to_hsl(c);
        let back = from_hsl(h, s, l);
        assert!(
            (back.r - c.r).abs() < 1e-4
                && (back.g - c.g).abs() < 1e-4
                && (back.b - c.b).abs() < 1e-4
        );
    }
}
