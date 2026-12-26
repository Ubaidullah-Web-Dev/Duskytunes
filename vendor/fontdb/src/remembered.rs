//! Duskytunes: what a look through all installed fonts found, kept in a file. A desktop can have
//! thousands of fonts, and opening each one takes seconds when they are not in memory yet. The next
//! start only checks that no font folder and no setting of fontconfig has changed since.

use crate::{Database, FaceInfo, Language, Source, Stretch, Style, Weight, ID};
use std::convert::TryFrom;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const HEAD: &str = "duskytunes fonts 1";
const END: &str = "end";
const STRETCHES: [Stretch; 9] = [
    Stretch::UltraCondensed,
    Stretch::ExtraCondensed,
    Stretch::Condensed,
    Stretch::SemiCondensed,
    Stretch::Normal,
    Stretch::SemiExpanded,
    Stretch::Expanded,
    Stretch::ExtraExpanded,
    Stretch::UltraExpanded,
];

/// A place that was looked at, and when it last changed. Empty when it is not there.
pub(crate) type Watched = (PathBuf, String);

pub(crate) fn watch(path: &Path) -> Watched {
    let changed = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let since = changed.and_then(|t| t.duration_since(UNIX_EPOCH).ok());
    (path.into(), since.map_or_else(String::new, |d| d.as_nanos().to_string()))
}

/// Where fontconfig keeps its settings. `None` when they were redirected for this run only.
pub(crate) fn settings() -> Option<Vec<Watched>> {
    if std::env::var_os("FONTCONFIG_FILE").is_some() {
        return None;
    }
    let mut all: Vec<PathBuf> = [
        "/etc/fonts/fonts.conf",
        "/etc/fonts/local.conf",
        "/etc/fonts/conf.d",
        "/usr/share/fontconfig/conf.avail",
    ]
    .map(PathBuf::from)
    .to_vec();
    let own = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
    let own = own.or_else(|| Some(Path::new(&std::env::var_os("HOME")?).join(".config")));
    if let Some(own) = own {
        all.push(own.join("fontconfig/fonts.conf"));
        all.push(own.join("fontconfig/conf.d"));
    }
    Some(all.iter().map(|p| watch(p)).collect())
}

pub(crate) fn file() -> Option<PathBuf> {
    let cache = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    let cache = cache.or_else(|| Some(Path::new(&std::env::var_os("HOME")?).join(".cache")))?;
    Some(cache.join("duskytunes/fonts"))
}

impl Database {
    /// `false` when there is nothing to go by, or something has changed.
    pub(crate) fn recall(&mut self, file: &Path) -> bool {
        std::fs::read_to_string(file).ok().and_then(|text| self.read(&text)).is_some()
    }

    fn read(&mut self, text: &str) -> Option<()> {
        let mut lines = text.lines();
        if lines.next()? != HEAD || lines.next_back()? != END {
            return None;
        }
        let mut faces = Vec::new();
        let mut names = None;
        for line in lines {
            let mut part = line.split('\t');
            match part.next()? {
                "w" => {
                    let (changed, path) = (part.next()?, part.next()?);
                    if watch(Path::new(path)).1 != changed {
                        return None;
                    }
                }
                "n" => {
                    let all: Vec<String> = part.map(str::to_string).collect();
                    names = <[String; 5]>::try_from(all).ok();
                }
                "f" => {
                    let index = part.next()?.parse().ok()?;
                    let weight = Weight(part.next()?.parse().ok()?);
                    let stretch = *STRETCHES.get(part.next()?.parse::<usize>().ok()?)?;
                    let style = match part.next()? {
                        "0" => Style::Normal,
                        "1" => Style::Italic,
                        _ => Style::Oblique,
                    };
                    let monospaced = part.next()? == "1";
                    let post_script_name = part.next()?.to_string();
                    let source = Source::File(part.next()?.into());
                    let english = |name: &str| (name.to_string(), Language::English_UnitedStates);
                    let families: Vec<_> = part.map(english).collect();
                    if families.is_empty() {
                        return None;
                    }
                    faces.push(FaceInfo {
                        id: ID::dummy(),
                        source,
                        index,
                        families,
                        post_script_name,
                        style,
                        weight,
                        stretch,
                        monospaced,
                    });
                }
                _ => return None,
            }
        }
        let [serif, sans, cursive, fantasy, mono] = names?;
        self.set_serif_family(serif);
        self.set_sans_serif_family(sans);
        self.set_cursive_family(cursive);
        self.set_fantasy_family(fantasy);
        self.set_monospace_family(mono);
        for face in faces {
            self.push_face_info(face);
        }
        Some(())
    }

    /// Failing is fine, the next start then looks through the fonts again.
    pub(crate) fn remember(&self, file: &Path, watched: &[Watched]) {
        // Something that changes right now could change again without a new time.
        let lately = SystemTime::now().checked_sub(Duration::from_secs(2));
        let lately = lately.and_then(|t| t.duration_since(UNIX_EPOCH).ok());
        let lately = lately.map_or(0, |d| d.as_nanos());
        if watched.iter().any(|w| w.1.parse().is_ok_and(|t: u128| t > lately)) {
            return;
        }
        let Some(text) = self.write(watched) else { return };
        let Some(folder) = file.parent() else { return };
        let part = file.with_extension(std::process::id().to_string());
        let done = std::fs::create_dir_all(folder)
            .and_then(|()| std::fs::write(&part, text))
            .and_then(|()| std::fs::rename(&part, file));
        if done.is_err() {
            let _ = std::fs::remove_file(&part);
        }
    }

    fn write(&self, watched: &[Watched]) -> Option<String> {
        use std::fmt::Write;
        let path =
            |p: &Path| p.to_str().filter(|s| !s.contains(['\t', '\n', '\r'])).map(str::to_string);
        let name = |s: &str| s.replace(char::is_control, " ");
        let mut out = format!("{HEAD}\n");
        for (at, changed) in watched {
            writeln!(out, "w\t{changed}\t{}", path(at)?).ok()?;
        }
        let families = [
            &self.family_serif,
            &self.family_sans_serif,
            &self.family_cursive,
            &self.family_fantasy,
            &self.family_monospace,
        ];
        writeln!(out, "n\t{}", families.map(|n| name(n)).join("\t")).ok()?;
        for face in self.faces() {
            let Source::File(at) = &face.source else { continue };
            let stretch = STRETCHES.iter().position(|s| *s == face.stretch)?;
            let style = match face.style {
                Style::Normal => 0,
                Style::Italic => 1,
                Style::Oblique => 2,
            };
            let names: Vec<String> = face.families.iter().map(|f| name(&f.0)).collect();
            writeln!(
                out,
                "f\t{}\t{}\t{stretch}\t{style}\t{}\t{}\t{}\t{}",
                face.index,
                face.weight.0,
                face.monospaced as u8,
                name(&face.post_script_name),
                path(at)?,
                names.join("\t"),
            )
            .ok()?;
        }
        out.push_str(END);
        out.push('\n');
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(db: &Database) -> Vec<String> {
        let one = |f: &FaceInfo| {
            let names: Vec<_> = f.families.iter().map(|n| &n.0).collect();
            format!(
                "{names:?} {:?} {} {} {:?} {:?} {:?} {}",
                f.source, f.index, f.post_script_name, f.style, f.weight, f.stretch, f.monospaced
            )
        };
        db.faces().map(one).collect()
    }

    #[test]
    fn it_finds_the_same_again_until_a_folder_changes() {
        let dir = std::env::temp_dir().join(format!("duskytunes-fonts-{}", std::process::id()));
        let fonts = dir.join("installed");
        std::fs::create_dir_all(&fonts).unwrap();
        let kept = dir.join("cache/fonts");
        let mut found = Database::new();
        found.set_serif_family("Some\tSerif");
        for (i, stretch) in STRETCHES.iter().copied().enumerate() {
            found.push_face_info(FaceInfo {
                id: ID::dummy(),
                source: Source::File(fonts.join(format!("{i} \u{1F3B5}.ttf"))),
                index: i as u32,
                families: vec![
                    (format!("Family {i}"), Language::English_UnitedStates),
                    ("書体".into(), Language::English_UnitedStates),
                ],
                post_script_name: format!("Family-{i}"),
                style: [Style::Normal, Style::Italic, Style::Oblique][i % 3],
                weight: Weight(100 * i as u16),
                stretch,
                monospaced: i % 2 == 0,
            });
        }
        let missing = dir.join("not there");
        let now = || [watch(&fonts), watch(&missing)];
        found.remember(&kept, &now());
        assert!(!kept.exists(), "the folder changed a moment ago");
        let old = SystemTime::now() - Duration::from_secs(60);
        std::fs::File::open(&fonts).unwrap().set_modified(old).unwrap();
        found.remember(&kept, &now());

        let mut again = Database::new();
        assert!(again.recall(&kept));
        assert_eq!(all(&again), all(&found));
        assert_eq!(again.family_serif, "Some Serif");

        // Cut short, as after a power cut.
        let text = std::fs::read_to_string(&kept).unwrap();
        for cut in [0, 10, text.len() / 2, text.len() - 5] {
            let cut = (0..=cut).rev().find(|c| text.is_char_boundary(*c)).unwrap();
            let mut db = Database::new();
            assert!(db.read(&text[..cut]).is_none());
            assert!(db.is_empty(), "half a list is not used");
        }

        std::fs::create_dir(&missing).unwrap();
        assert!(!Database::new().recall(&kept), "a new font folder");
        std::fs::remove_dir(&missing).unwrap();
        assert!(Database::new().recall(&kept));
        std::fs::write(fonts.join("new.ttf"), "").unwrap();
        assert!(!Database::new().recall(&kept), "a new font");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
