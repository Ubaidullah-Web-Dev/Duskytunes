//! The downloaded songs, by the id they have everywhere else in the app. Playing one of them
//! takes the file, so it needs no internet.
//!
//! The end of a file's name says which song it is (`Title [id].opus`), so songs saved by older
//! versions count too.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use innertube::SongItem;
use parking_lot::{Mutex, RwLock};

use crate::db::{Db, SavedRow};

struct Entry {
    path: PathBuf,
    mtime: i64,
    song: SongItem,
}

pub struct Saved {
    db: Arc<Db>,
    covers: PathBuf,
    songs: RwLock<HashMap<String, Entry>>,
    /// Files the player could not read. They are streamed until the next start.
    broken: Mutex<HashSet<String>>,
}

impl Saved {
    pub fn open(db: Arc<Db>, covers: PathBuf) -> Self {
        let songs = db.saved_songs().into_iter().filter_map(|row| {
            let song = serde_json::from_str(&row.song_json).ok()?;
            Some((row.video_id, Entry { path: row.path.into(), mtime: row.mtime, song }))
        });
        let songs = RwLock::new(songs.collect());
        Saved { db, covers, songs, broken: Default::default() }
    }

    pub fn has(&self, id: &str) -> bool {
        self.songs.read().contains_key(id) && !self.broken.lock().contains(id)
    }
    /// The file to play for this song, if it is still there.
    pub fn path(&self, id: &str) -> Option<PathBuf> {
        if !self.has(id) {
            return None;
        }
        let path = self.songs.read().get(id)?.path.clone();
        path.is_file().then_some(path)
    }
    pub fn give_up_on(&self, id: &str) {
        self.broken.lock().insert(id.to_owned());
    }

    pub fn ids(&self) -> Vec<String> {
        self.songs.read().keys().cloned().collect()
    }
    /// The newest first.
    pub fn songs(&self) -> Vec<SongItem> {
        let all = self.songs.read();
        let mut list: Vec<&Entry> = all.values().collect();
        list.sort_by(|a, b| b.mtime.cmp(&a.mtime).then_with(|| a.song.title.cmp(&b.song.title)));
        list.into_iter().map(|e| e.song.clone()).collect()
    }

    /// One song that was just saved. Reads the file, so not on the async threads.
    pub fn add(&self, id: &str, path: &Path) {
        let entry = self.read(id, path, crate::local::mtime_of(path));
        self.put(vec![(id.to_owned(), entry)], Vec::new());
    }

    /// Brings the list in line with the download folder. True if anything changed. Reads files, so
    /// not on the async threads.
    pub fn sync(&self, folder: &Path) -> bool {
        let mut found: HashMap<String, PathBuf> = HashMap::new();
        crate::local::audio_files(folder, &mut |file| {
            if let Some(id) = id_in_name(file) {
                found.entry(id).or_insert_with(|| file.to_path_buf());
            }
        });
        let (mut fresh, mut gone) = (Vec::new(), Vec::new());
        {
            let songs = self.songs.read();
            for (id, path) in found {
                let mtime = crate::local::mtime_of(&path);
                // Saved twice: the one that is known already stays.
                let known = songs.get(&id).is_some_and(|e| {
                    if e.path == path {
                        e.mtime == mtime
                    } else {
                        e.path.is_file()
                    }
                });
                if !known {
                    fresh.push((id, path, mtime));
                }
            }
            // Songs from an earlier download folder stay as long as their files do.
            gone.extend(songs.iter().filter(|(_, e)| !e.path.is_file()).map(|(id, _)| id.clone()));
        }
        gone.retain(|id| !fresh.iter().any(|f| f.0 == *id));
        let changed = !fresh.is_empty() || !gone.is_empty();
        let fresh = fresh.into_iter().map(|(id, path, mtime)| {
            let entry = self.read(&id, &path, mtime);
            (id, entry)
        });
        let fresh = fresh.collect();
        self.put(fresh, gone);
        changed
    }

    fn read(&self, id: &str, path: &Path, mtime: i64) -> Entry {
        // The time is part of the name, so a song that is saved again gets its new cover.
        let song = crate::local::read_saved(path, mtime, &self.covers);
        Entry { path: path.into(), mtime, song: SongItem { video_id: id.into(), ..song } }
    }

    fn put(&self, fresh: Vec<(String, Entry)>, gone: Vec<String>) {
        if fresh.is_empty() && gone.is_empty() {
            return;
        }
        let row = |(id, e): &(String, Entry)| SavedRow {
            video_id: id.clone(),
            path: e.path.to_string_lossy().into_owned(),
            mtime: e.mtime,
            song_json: serde_json::to_string(&e.song).unwrap_or_default(),
        };
        self.db.change_saved(&fresh.iter().map(row).collect::<Vec<_>>(), &gone);
        let mut songs = self.songs.write();
        let mut old: Vec<Entry> = gone.iter().filter_map(|id| songs.remove(id)).collect();
        for (id, entry) in fresh {
            self.broken.lock().remove(&id);
            old.extend(songs.insert(id, entry));
        }
        let used: HashSet<&str> =
            songs.values().filter_map(|e| e.song.thumbnail.as_deref()).collect();
        for cover in old.iter().filter_map(|e| e.song.thumbnail.as_deref()) {
            if !used.contains(cover) && Path::new(cover).starts_with(&self.covers) {
                let _ = std::fs::remove_file(cover);
            }
        }
    }
}

/// Every song in `folder` that was downloaded.
pub fn files(folder: &Path, on_file: &mut impl FnMut(&Path)) {
    crate::local::audio_files(folder, &mut |file| {
        if id_in_name(file).is_some() {
            on_file(file);
        }
    });
}

/// `Title [dQw4w9WgXcQ].opus`, `Title [spotify_track_4uLU6h] (1).mp3` or `Title [sc_track_12].m4a`.
pub fn id_in_name(file: &Path) -> Option<String> {
    let mut name = file.file_stem()?.to_str()?;
    // A second file of the same name got a number.
    if let Some((before, n)) = name.strip_suffix(')').and_then(|n| n.rsplit_once(" (")) {
        if !n.is_empty() && n.len() <= 3 && n.bytes().all(|b| b.is_ascii_digit()) {
            name = before;
        }
    }
    let id = name.strip_suffix(']')?.rsplit_once(" [")?.1;
    let plain = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric());
    if let Some(track) = id.strip_prefix("spotify_track_").filter(|t| plain(t)) {
        return Some(format!("spotify:track:{track}"));
    }
    if let Some(track) = id.strip_prefix("sc_track_").filter(|t| plain(t)) {
        return Some(format!("sc:track:{track}"));
    }
    let youtube =
        id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    youtube.then(|| id.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_a_file_says_which_song_it_is() {
        let id = |n: &str| id_in_name(Path::new(n));
        assert_eq!(id("/m/A/Song [dQw4w9WgXcQ].opus").as_deref(), Some("dQw4w9WgXcQ"));
        assert_eq!(id("Song (Live) [dQw4w9WgXcQ] (2).mp3").as_deref(), Some("dQw4w9WgXcQ"));
        assert_eq!(id("S [spotify_track_4uLU6h].mp3").as_deref(), Some("spotify:track:4uLU6h"));
        assert_eq!(id("S [sc_track_12].m4a").as_deref(), Some("sc:track:12"));
        for no in ["Song.mp3", "Song [Remix].mp3", "[dQw4w9WgXcQ].mp3", "S [sc_track_].m4a", "S ()"]
        {
            assert_eq!(id(no), None, "{no}");
        }
    }

    #[test]
    fn follows_the_folder_and_survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let music = dir.path().join("music/Artist");
        std::fs::create_dir_all(&music).unwrap();
        let one = music.join("One [AAAAAAAAAAA].opus");
        std::fs::write(&one, b"x").unwrap();
        std::fs::write(music.join("One [AAAAAAAAAAA] (1).opus"), b"x").unwrap();
        std::fs::write(music.join("Someone - Else.mp3"), b"x").unwrap();
        let db = Arc::new(Db::open(&dir.path().join("t.sqlite")).unwrap());
        let open = || Saved::open(db.clone(), dir.path().join("covers"));
        let saved = open();
        let root = dir.path().join("music");
        assert!(saved.sync(&root) && !saved.sync(&root));
        assert_eq!(saved.ids(), ["AAAAAAAAAAA"]);

        let two = music.join("Two [BBBBBBBBBBB].opus");
        std::fs::write(&two, b"x").unwrap();
        saved.add("BBBBBBBBBBB", &two);
        let saved = open();
        assert_eq!(saved.songs().len(), 2);
        assert_eq!(saved.path("BBBBBBBBBBB"), Some(two.clone()));
        saved.give_up_on("BBBBBBBBBBB");
        assert!(!saved.has("BBBBBBBBBBB"));

        // Deleted outside the app, and another folder chosen.
        std::fs::remove_file(&two).unwrap();
        let other = dir.path().join("other");
        std::fs::create_dir_all(&other).unwrap();
        assert!(saved.sync(&other));
        assert_eq!(saved.ids(), ["AAAAAAAAAAA"]);
    }
}
