//! Earlier versions saved the cover and the lyrics as files beside every song. This moves those
//! to the trash, but only what the song itself carries too.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use lofty::config::WriteOptions;
use lofty::file::{AudioFile, TaggedFile, TaggedFileExt};
use lofty::picture::{Picture, PictureType};
use lofty::tag::{ItemKey, Tag};
use serde::Serialize;

use crate::download_media::detect_image;

const MAX_IMAGE: u64 = 12 * 1024 * 1024;
const MAX_LYRICS: u64 = 1024 * 1024;

/// A song and the files beside it that have its name.
struct Song {
    audio: PathBuf,
    beside: Vec<(PathBuf, u64)>,
}

#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Extra {
    pub count: usize,
    pub size: u64,
}

#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Tidied {
    pub removed: usize,
    pub size: u64,
    /// Not in the song, or not possible to put there.
    pub kept: usize,
    pub error: Option<String>,
}

fn songs(folder: &Path) -> Vec<Song> {
    // Two formats of one song share the files, so nobody can say whose they are.
    let mut by_name: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
    duskytunes_core::saved::files(folder, &mut |file| {
        by_name.entry(file.with_extension("")).or_default().push(file.to_path_buf());
    });
    let one = by_name.into_values().filter_map(|mut all| (all.len() == 1).then(|| all.remove(0)));
    one.filter_map(|audio| {
        let beside = ["jpg", "png", "lrc", "txt"].iter().filter_map(|ext| {
            let file = audio.with_extension(ext);
            // A link is something the user made.
            let meta = std::fs::symlink_metadata(&file).ok().filter(|m| m.is_file())?;
            Some((file, meta.len()))
        });
        let beside: Vec<_> = beside.collect();
        (!beside.is_empty()).then_some(Song { audio, beside })
    })
    .collect()
}

pub fn look(folder: &Path) -> Extra {
    let sizes: Vec<u64> = songs(folder)
        .iter()
        .flat_map(|s| s.beside.iter().map(|b| b.1).collect::<Vec<_>>())
        .collect();
    Extra { count: sizes.len(), size: sizes.iter().sum() }
}

/// Reads and writes files, so not on the async threads.
pub fn tidy(folder: &Path, trash: impl Fn(&[PathBuf]) -> Result<(), String>) -> Tidied {
    let mut done = Tidied::default();
    let mut spare: Vec<(PathBuf, u64)> = Vec::new();
    for song in songs(folder) {
        let all = song.beside.len();
        let inside = inside(&song).unwrap_or_else(|error| {
            tracing::warn!(target: "downloads", "left the files beside a song: {error}");
            Vec::new()
        });
        done.kept += all - inside.len();
        spare.extend(inside);
    }
    let mut chunks = spare.chunks(100);
    for some in chunks.by_ref() {
        let files: Vec<PathBuf> = some.iter().map(|f| f.0.clone()).collect();
        let said = trash(&files);
        for (file, size) in some {
            if file.exists() {
                done.kept += 1;
            } else {
                done.removed += 1;
                done.size += size;
            }
        }
        if let Err(error) = said {
            done.error = Some(error);
            break;
        }
    }
    done.kept += chunks.map(<[_]>::len).sum::<usize>();
    done
}

/// The files whose content is in the song. Puts it there first if the song has none of its own.
fn inside(song: &Song) -> Result<Vec<(PathBuf, u64)>, String> {
    let audio = song.audio.canonicalize().map_err(|e| e.to_string())?;
    let tagged = lofty::read_from_path(&audio).map_err(|e| e.to_string())?;
    let (mut spare, mut cover, mut words) = (Vec::new(), None, None);
    for (file, size) in &song.beside {
        let picture = file.extension().is_some_and(|e| e == "jpg" || e == "png");
        if *size > if picture { MAX_IMAGE } else { MAX_LYRICS } {
            continue;
        }
        let Ok(bytes) = std::fs::read(file) else { continue };
        if picture {
            let same = pictures(&tagged).any(|p| p == bytes);
            if !same {
                let none = pictures(&tagged).next().is_none() && cover.is_none();
                if !none || detect_image(&bytes).is_none() {
                    continue;
                }
                cover = Some(bytes);
            }
        } else {
            let Ok(text) = String::from_utf8(bytes) else { continue };
            if !holds(lyrics(&tagged), &text) {
                // The times of an .lrc may be added to the same words, never to others.
                let free = lyrics(&tagged).is_none_or(|own| holds(Some(&text), own));
                if !free || words.is_some() || text.trim().is_empty() {
                    continue;
                }
                words = Some(text);
            }
        }
        spare.push((file.clone(), *size));
    }
    if cover.is_some() || words.is_some() {
        put_in(&audio, tagged.properties().duration(), cover, words)?;
    }
    Ok(spare)
}

fn pictures(t: &TaggedFile) -> impl Iterator<Item = &[u8]> {
    t.tags().iter().flat_map(|t| t.pictures()).map(|p| p.data())
}
fn lyrics(t: &TaggedFile) -> Option<&str> {
    let mut all = t.tags().iter().filter_map(|t| t.get_string(&ItemKey::Lyrics));
    all.find(|l| !l.trim().is_empty())
}

/// Whether lyrics say everything that `text` does, its times included.
fn holds(own: Option<&str>, text: &str) -> bool {
    let lines = |s: &str| -> Vec<String> {
        s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
    };
    let bare = |s: &str| -> Vec<String> {
        lines(s).iter().map(|l| without_time(l).to_string()).filter(|l| !l.is_empty()).collect()
    };
    let Some(own) = own else { return false };
    lines(own) == lines(text) || (lines(text) == bare(text) && bare(own) == lines(text))
}
/// `[01:02.34]words` without the time.
fn without_time(line: &str) -> &str {
    let Some((time, words)) = line.strip_prefix('[').and_then(|l| l.split_once(']')) else {
        return line;
    };
    let clock =
        time.contains(':') && time.bytes().all(|b| b.is_ascii_digit() || b":.".contains(&b));
    if clock {
        words.trim()
    } else {
        line
    }
}

/// Works on a copy, which takes the song's place once it was read back.
fn put_in(
    audio: &Path,
    length: Duration,
    cover: Option<Vec<u8>>,
    words: Option<String>,
) -> Result<(), String> {
    let ext = audio.extension().and_then(|e| e.to_str()).ok_or("the song has no extension")?;
    let copy = audio.with_extension(format!("rytag.{ext}"));
    if copy.exists() {
        return Err("a copy of the song is in the way".into());
    }
    let work = || -> Result<(), String> {
        let text = |e: &dyn std::fmt::Display| e.to_string();
        std::fs::copy(audio, &copy).map_err(|e| text(&e))?;
        let mut tagged = lofty::read_from_path(&copy).map_err(|e| text(&e))?;
        let kind = match (tagged.primary_tag(), tagged.first_tag()) {
            (Some(t), _) | (None, Some(t)) => t.tag_type(),
            (None, None) => {
                let kind = tagged.primary_tag_type();
                tagged.insert_tag(Tag::new(kind));
                kind
            }
        };
        let tag = tagged.tag_mut(kind).ok_or("the song takes no tags")?;
        if let Some(bytes) = &cover {
            let mime = detect_image(bytes);
            let front = PictureType::CoverFront;
            tag.push_picture(Picture::new_unchecked(front, mime, None, bytes.clone()));
        }
        if let Some(words) = &words {
            tag.insert_text(ItemKey::Lyrics, words.clone());
        }
        tagged.save_to_path(&copy, WriteOptions::default()).map_err(|e| text(&e))?;

        let back = lofty::read_from_path(&copy).map_err(|e| text(&e))?;
        let whole = back.properties().duration().abs_diff(length) < Duration::from_secs(1);
        let cover_in = cover.as_ref().is_none_or(|c| pictures(&back).any(|p| p == c));
        let words_in = words.as_ref().is_none_or(|w| holds(lyrics(&back), w));
        if !(whole && cover_in && words_in) {
            return Err("the song did not take the cover or lyrics".into());
        }
        // Saved songs are sorted by this time. One second later is enough to notice the change.
        let time = std::fs::metadata(audio).and_then(|m| m.modified()).map_err(|e| text(&e))?;
        let file = std::fs::File::options().write(true).open(&copy).map_err(|e| text(&e))?;
        file.set_modified(time + Duration::from_secs(1)).map_err(|e| text(&e))?;
        file.sync_all().map_err(|e| text(&e))?;
        std::fs::rename(&copy, audio).map_err(|e| text(&e))
    };
    work().inspect_err(|_| {
        let _ = std::fs::remove_file(&copy);
    })
}

/// The trash of the desktop. What cannot go there stays where it is.
pub fn to_trash(files: &[PathBuf]) -> Result<(), String> {
    let out = Command::new("gio").arg("trash").arg("--").args(files).stdin(Stdio::null()).output();
    match out {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => {
            let said = String::from_utf8_lossy(&out.stderr);
            tracing::warn!(target: "downloads", "gio trash failed: {}", said.trim());
            Err("Some files could not go to the trash".into())
        }
        Err(_) => Err("There is no trash here. It needs gio, which comes with GLib".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JPG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3];

    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    impl Dir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("dt-tidy-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Dir(dir)
        }
        fn put(&self, name: &str, bytes: &[u8]) -> PathBuf {
            let path = self.0.join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        }
        /// Two seconds of silence.
        fn song(&self, name: &str) -> PathBuf {
            let data = vec![0u8; 32_000];
            let mut wav = b"RIFF".to_vec();
            wav.extend((36 + data.len() as u32).to_le_bytes());
            wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
            wav.extend(8000u32.to_le_bytes());
            wav.extend(16000u32.to_le_bytes());
            wav.extend(b"\x02\0\x10\0data");
            wav.extend((data.len() as u32).to_le_bytes());
            wav.extend(data);
            self.put(name, &wav)
        }
        fn left(&self) -> Vec<String> {
            let all = std::fs::read_dir(&self.0).unwrap().flatten();
            let mut all: Vec<_> =
                all.map(|e| e.file_name().to_string_lossy().into_owned()).collect();
            all.sort();
            all
        }
    }
    fn bin(files: &[PathBuf]) -> Result<(), String> {
        files.iter().for_each(|f| std::fs::remove_file(f).unwrap());
        Ok(())
    }

    #[test]
    fn cover_and_lyrics_go_into_the_song_before_their_files_go() {
        let dir = Dir::new("in");
        let song = dir.song("One [dQw4w9WgXcQ].wav");
        let before = std::fs::metadata(&song).unwrap().modified().unwrap();
        dir.put("One [dQw4w9WgXcQ].jpg", JPG);
        dir.put("One [dQw4w9WgXcQ].lrc", b"[00:01.00]first\n[00:02.00]second\n");
        assert_eq!(look(&dir.0).count, 2);
        let done = tidy(&dir.0, bin);
        assert_eq!((done.removed, done.kept, done.error), (2, 0, None));
        assert_eq!(dir.left(), ["One [dQw4w9WgXcQ].wav"]);
        let back = lofty::read_from_path(&song).unwrap();
        assert!(pictures(&back).any(|p| p == JPG));
        assert_eq!(lyrics(&back).unwrap().lines().next(), Some("[00:01.00]first"));
        let after = std::fs::metadata(&song).unwrap().modified().unwrap();
        assert_eq!(after.duration_since(before).unwrap(), Duration::from_secs(1));
    }

    #[test]
    fn whatever_is_not_in_the_song_stays() {
        let dir = Dir::new("stay");
        dir.song("One [dQw4w9WgXcQ].wav");
        dir.put("One [dQw4w9WgXcQ].jpg", JPG);
        tidy(&dir.0, bin);
        // Another picture, something that is none, the user's own files, a song of their own.
        dir.put("One [dQw4w9WgXcQ].jpg", &[0xFF, 0xD8, 0xFF, 9]);
        dir.put("One [dQw4w9WgXcQ].png", b"no picture");
        dir.put("notes.txt", b"mine");
        dir.song("Mine.wav");
        dir.put("Mine.jpg", JPG);
        // Two formats of one song.
        dir.song("Two [aaaaaaaaaaa].wav");
        dir.put("Two [aaaaaaaaaaa].mp3", b"");
        dir.put("Two [aaaaaaaaaaa].jpg", JPG);
        let all = dir.left();
        let done = tidy(&dir.0, bin);
        assert_eq!((done.removed, done.kept), (0, 2));
        assert_eq!(dir.left(), all);
    }

    #[test]
    fn a_trash_that_fails_loses_nothing() {
        let dir = Dir::new("fail");
        for id in ["aaaaaaaaaaa", "bbbbbbbbbbb"] {
            dir.song(&format!("S [{id}].wav"));
            dir.put(&format!("S [{id}].jpg"), JPG);
        }
        let done = tidy(&dir.0, |_| Err("no".into()));
        assert_eq!((done.removed, done.kept, done.error.as_deref()), (0, 2, Some("no")));
        assert_eq!(dir.left().len(), 4);
    }

    #[test]
    fn times_are_never_lost() {
        let timed = "[00:01.00]one\n[00:02.50]two\n";
        assert!(holds(Some(timed), timed) && holds(Some(timed), "one\r\ntwo"));
        assert!(!holds(Some("one\ntwo"), timed), "the song only has the words");
        assert!(!holds(Some(timed), "[00:01.00]one\n[00:03.00]two"));
        assert!(!holds(Some("other"), "one") && !holds(None, "one"));
        assert_eq!(without_time("[Chorus] la"), "[Chorus] la");
    }
}
