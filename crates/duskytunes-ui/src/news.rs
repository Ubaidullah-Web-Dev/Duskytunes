//! What changed, for the window that opens once after an update. The words are in `news.md`.

use crate::prefs::Prefs;
use std::sync::OnceLock;

const FILE: &str = include_str!("../news.md");
pub const UNRELEASED: &str = "Next";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Go {
    Look,
    Keys,
    Lyrics,
    Settings,
    Welcome,
}
#[derive(Debug)]
pub struct Item {
    pub icon: &'static str,
    pub title: &'static str,
    pub text: &'static str,
    pub go: Option<Go>,
}
#[derive(Debug)]
pub struct Release {
    pub name: &'static str,
    pub items: Vec<Item>,
}

fn go(s: &str) -> Option<Go> {
    Some(match s {
        "look" => Go::Look,
        "keys" => Go::Keys,
        "lyrics" => Go::Lyrics,
        "settings" => Go::Settings,
        "welcome" => Go::Welcome,
        _ => return None,
    })
}

fn read(file: &'static str) -> Vec<Release> {
    let mut out: Vec<Release> = Vec::new();
    for line in file.lines() {
        if let Some(name) = line.strip_prefix("## ") {
            out.push(Release { name: name.trim(), items: Vec::new() });
        } else if let (Some(line), Some(r)) = (line.strip_prefix("- "), out.last_mut()) {
            let mut part = line.split('|').map(str::trim);
            let (Some(icon), Some(title), Some(text)) = (part.next(), part.next(), part.next())
            else {
                continue;
            };
            r.items.push(Item { icon, title, text, go: part.next().and_then(go) });
        }
    }
    out
}

pub fn all() -> &'static [Release] {
    static ALL: OnceLock<Vec<Release>> = OnceLock::new();
    ALL.get_or_init(|| read(FILE))
}
pub fn latest() -> &'static str {
    all().first().map_or("", |r| r.name)
}
/// Everything newer than what was seen last. Only the newest if that is not known.
pub fn since(seen: &str) -> &'static [Release] {
    newer(all(), seen)
}
fn newer<'a>(all: &'a [Release], seen: &str) -> &'a [Release] {
    let n = all.iter().position(|r| r.name == seen).unwrap_or(all.len().min(1));
    &all[..n]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    Welcome,
    /// The same tour for people who know Duskytunes from before it had one.
    Tour,
    News,
    Nothing,
}

/// What to show when the window opens. `used`: Duskytunes was used here before.
pub fn start(prefs: &Prefs, used: bool) -> Start {
    match prefs.welcomed() {
        // It was closed in the middle of the welcome.
        Some(false) => Start::Welcome,
        None if used => Start::Tour,
        None => Start::Welcome,
        _ if since(&prefs.news_seen()).is_empty() => Start::Nothing,
        _ => Start::News,
    }
}

/// The settings file may be missing although the app was used, when nothing was ever changed. The
/// library then is older than a few minutes; the background service creates it on its first start.
pub fn used_before() -> bool {
    let old = std::fs::metadata(crate::theme::data_home().join(LIBRARY))
        .and_then(|m| m.created())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age.as_secs() > 600);
    old || crate::prefs::path().exists()
}
/// Where the background service keeps the library.
const LIBRARY: &str = "dev.dusky.duskytunes/duskytunes.sqlite";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_complete() {
        assert!(!all().is_empty());
        for r in all() {
            assert!(!r.items.is_empty(), "{} says nothing", r.name);
            for i in &r.items {
                let icon = format!("{}/assets/icons/{}.svg", env!("CARGO_MANIFEST_DIR"), i.icon);
                assert!(std::path::Path::new(&icon).exists(), "no icon {}", i.icon);
                assert!(!i.title.is_empty() && i.text.len() < 170, "{}", i.title);
            }
        }
        let lines = FILE.lines().filter(|l| l.starts_with("- "));
        let buttons = lines.clone().filter(|l| l.matches('|').count() == 3).count();
        let items = || all().iter().flat_map(|r| &r.items);
        assert_eq!(items().count(), lines.count(), "a line was not understood");
        assert_eq!(items().filter(|i| i.go.is_some()).count(), buttons, "a button is unknown");
    }
    #[test]
    fn the_library_is_looked_for_where_the_service_keeps_it() {
        let service = include_str!("../../duskytunesd/src/app.rs");
        let folder = LIBRARY.split('/').next().unwrap_or_default();
        assert!(service.contains(&format!("const APP_ID: &str = \"{folder}\"")));
        assert!(service.contains("\"duskytunes.sqlite\""));
    }
    #[test]
    fn skipped_versions_are_told_too() {
        let all = read("## 3\n- a | b | c\n## 2\n- a | b | c\n## 1\n- a | b | c\n");
        let names = |seen| newer(&all, seen).iter().map(|r| r.name).collect::<Vec<_>>();
        assert_eq!(names("1"), ["3", "2"]);
        assert_eq!(names("3"), [""; 0]);
        assert_eq!(names(""), ["3"], "coming from a version that did not keep this");
    }
    #[test]
    fn everyone_gets_the_tour_once_and_then_only_the_news() {
        let mut p = Prefs::default();
        assert_eq!(start(&p, false), Start::Welcome);
        assert_eq!(start(&p, true), Start::Tour, "3.0.1 and older never wrote this down");
        p.set("interface", "ink");
        assert_eq!(start(&p, true), Start::Tour, "also when closed half way");
        p.set("welcomed", false);
        assert_eq!(start(&p, true), Start::Welcome, "a new user who closed it half way");
        p.set("welcomed", true);
        assert_eq!(start(&p, true), Start::News);
        p.set("newsSeen", latest());
        assert_eq!(start(&p, true), Start::Nothing);
        p.set("newsSeen", "0.0.1");
        assert_eq!(start(&p, true), Start::News, "the next update");
    }
}
