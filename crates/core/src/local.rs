use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use innertube::{AlbumPage, BrowseItem, SongItem};
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::tag::{Accessor, ItemKey};

use crate::db::{Db, LocalTrack};
use crate::host::Paths;

pub const SONG_PREFIX: &str = "LOCAL:";
pub const ALBUM_PREFIX: &str = "LOCALALBUM:";
pub const ARTIST_PREFIX: &str = "LOCALARTIST:";
const FOLDERS_SETTING: &str = "local_folders";
const SCAN_VERSION: &str = "6";
const SCAN_VERSION_SETTING: &str = "local_scan_version";

const AUDIO_EXT: [&str; 15] = [
    "mp3", "flac", "m4a", "m4b", "aac", "ogg", "oga", "opus", "wav", "wma", "aiff", "aif", "ape",
    "wv", "mka",
];
const COVER_FILES: [&str; 6] =
    ["cover.jpg", "cover.png", "folder.jpg", "folder.png", "front.jpg", "album.jpg"];
const MAX_COVER_BYTES: u64 = 16 * 1024 * 1024;

pub const UNKNOWN_ARTIST: &str = "Unknown artist";

const MAX_DEPTH: usize = 10;

pub fn is_local_song(video_id: &str) -> bool {
    video_id.starts_with(SONG_PREFIX)
}

pub fn song_path(video_id: &str) -> Option<&str> {
    video_id.strip_prefix(SONG_PREFIX)
}

#[derive(Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalLibrary {
    pub folders: Vec<String>,
    pub albums: Vec<BrowseItem>,
    pub artists: Vec<BrowseItem>,
    pub songs: Vec<SongItem>,
    pub removed: Vec<String>,
}

pub fn folders(db: &Db) -> Vec<String> {
    db.get_setting(FOLDERS_SETTING)
        .and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok())
        .unwrap_or_default()
}

fn set_folders(db: &Db, folders: &[String]) {
    db.set_setting(
        FOLDERS_SETTING,
        &serde_json::to_string(folders).unwrap_or_else(|_| "[]".into()),
    );
}

pub fn add_folder(db: &Db, path: String) {
    let mut list = folders(db);
    let new = Path::new(&path).to_path_buf();
    if list.iter().any(|f| new.starts_with(f)) {
        return;
    }
    list.retain(|f| !Path::new(f).starts_with(&new));
    list.push(path);
    set_folders(db, &list);
}

pub fn remove_folder(db: &Db, path: &str) {
    let mut list = folders(db);
    list.retain(|f| f != path);
    set_folders(db, &list);
}

pub fn scan(db: &Db, covers_dir: &Path) -> LocalLibrary {
    let before: HashSet<String> = card_ids_of(&db.local_tracks(None));
    let known = db.local_mtimes();
    let reparse = db.get_setting(SCAN_VERSION_SETTING).as_deref() != Some(SCAN_VERSION);
    let mut found: HashSet<String> = HashSet::new();
    let mut fresh: Vec<LocalTrack> = Vec::new();

    let mut seen_dirs: HashSet<PathBuf> = HashSet::new();
    for folder in folders(db) {
        walk(Path::new(&folder), 0, &mut seen_dirs, &mut |file| {
            let path = file.to_string_lossy().to_string();
            let mtime = mtime_of(file);
            found.insert(path.clone());
            if !reparse && known.get(&path) == Some(&mtime) {
                return;
            }
            fresh.push(read_track(file, &path, mtime, covers_dir));
        });
    }
    // One transaction for the whole scan: a per-file INSERT is a per-file fsync, which turns a
    // first scan of a few thousand tracks into minutes of waiting.
    db.put_local_tracks(&fresh);
    if reparse {
        db.set_setting(SCAN_VERSION_SETTING, SCAN_VERSION);
    }

    let gone: Vec<String> = known.keys().filter(|p| !found.contains(*p)).cloned().collect();
    if !gone.is_empty() {
        tracing::info!(count = gone.len(), "local files disappeared — dropped from the library");
        db.delete_local_tracks(&gone);
    }

    let tracks = db.local_tracks(None);
    let after: HashSet<String> = card_ids_of(&tracks);
    let mut removed: Vec<String> = gone.into_iter().map(|p| format!("{SONG_PREFIX}{p}")).collect();
    removed.extend(before.difference(&after).cloned());

    LocalLibrary {
        folders: folders(db),
        albums: albums_of(&tracks),
        artists: artists_of(&tracks),
        songs: songs_of(&tracks),
        removed,
    }
}

pub(crate) fn audio_files(dir: &Path, on_file: &mut impl FnMut(&Path)) {
    walk(dir, 0, &mut HashSet::new(), on_file);
}

pub(crate) fn read_saved(file: &Path, mtime: i64, covers_dir: &Path) -> SongItem {
    let path = file.to_string_lossy();
    let tagged = lofty::probe::Probe::open(file).ok().and_then(|p| p.read().ok());
    let tag = tagged.as_ref().and_then(|t| t.primary_tag().or_else(|| t.first_tag()));
    let clean = |s: Option<std::borrow::Cow<'_, str>>| {
        s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    };
    let stem = file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let (by, name) = split_filename(stem.rsplit_once(" [").map_or(&stem, |s| s.0));
    let secs = tagged.as_ref().map_or(0, |t| t.properties().duration().as_secs() as i64);
    SongItem {
        title: clean(tag.and_then(Accessor::title)).unwrap_or(name),
        artists: clean(tag.and_then(Accessor::artist))
            .or(by)
            .unwrap_or_else(|| UNKNOWN_ARTIST.into()),
        album: clean(tag.and_then(Accessor::album)),
        duration: (secs > 0).then(|| fmt_duration(secs)),
        thumbnail: embedded_cover(
            &format!("saved-{}-{mtime}", short_digest(&path)),
            tag,
            covers_dir,
        ),
        ..Default::default()
    }
}

fn walk(dir: &Path, depth: usize, seen: &mut HashSet<PathBuf>, on_file: &mut impl FnMut(&Path)) {
    if depth > MAX_DEPTH || !seen.insert(dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf())) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::metadata(&path) else { continue };
        if meta.is_dir() {
            walk(&path, depth + 1, seen, on_file);
        } else if meta.is_file() && is_audio(&path) {
            on_file(&path);
        }
    }
}

fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| AUDIO_EXT.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

pub(crate) fn mtime_of(path: &Path) -> i64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn read_track(file: &Path, path: &str, mtime: i64, covers_dir: &Path) -> LocalTrack {
    let tagged = lofty::probe::Probe::open(file).ok().and_then(|p| p.read().ok());
    let duration_secs =
        tagged.as_ref().map(|t| t.properties().duration().as_secs() as i64).unwrap_or(0);
    let tag = tagged.as_ref().and_then(|t| t.primary_tag().or_else(|| t.first_tag()));
    let str_tag = |get: fn(&lofty::tag::Tag) -> Option<std::borrow::Cow<'_, str>>| {
        tag.and_then(get).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    };

    let title = str_tag(Accessor::title);
    let artist = str_tag(Accessor::artist);
    let album = str_tag(Accessor::album);
    let album_artist = tag
        .and_then(|t| t.get_string(&ItemKey::AlbumArtist).map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty());

    let dir = file.parent();
    let stem = file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let (from_name_artist, from_name_title) = split_filename(&stem);
    let title = title.unwrap_or(from_name_title);
    let artist = artist.or(from_name_artist).unwrap_or_else(|| UNKNOWN_ARTIST.into());

    let tagged_album = album.is_some();
    let (album, album_key) = match album {
        Some(a) => {
            let key = album_key(album_artist.as_ref().unwrap_or(&artist), &a);
            (a, key)
        }
        None => {
            let name = dir
                .and_then(|d| d.file_name())
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "Local music".into());
            let key = folder_key(dir, &name);
            (name, key)
        }
    };
    let cover = if tagged_album {
        cover_for(&album_key, tag, dir, covers_dir)
    } else {
        embedded_cover(&format!("file-{}", short_digest(path)), tag, covers_dir)
    };

    LocalTrack {
        path: path.to_owned(),
        title,
        artist,
        album,
        album_key,
        disc_no: tag.and_then(Accessor::disk).unwrap_or(0) as i64,
        track_no: tag.and_then(Accessor::track).unwrap_or(0) as i64,
        duration_secs,
        cover,
        mtime,
    }
}

fn split_filename(stem: &str) -> (Option<String>, String) {
    match stem.split_once(" - ") {
        Some((artist, title)) if !artist.trim().is_empty() && !title.trim().is_empty() => {
            (Some(artist.trim().to_string()), title.trim().to_string())
        }
        _ => (None, stem.to_string()),
    }
}

pub fn forget_missing(db: &Db, path: &str) -> Vec<String> {
    let all = db.local_tracks(None);
    db.delete_local_tracks(&[path.to_owned()]);
    let mut ids = vec![format!("{SONG_PREFIX}{path}")];
    let Some(gone) = all.iter().find(|t| t.path == path) else { return ids };
    let others: Vec<&LocalTrack> = all.iter().filter(|t| t.path != path).collect();
    if !others.iter().any(|t| t.album_key == gone.album_key) {
        ids.push(album_id_of(gone));
    }
    if !others.iter().any(|t| t.artist == gone.artist) {
        ids.push(artist_id_of(gone));
    }
    ids
}

/// A stable, readable album id: `artist--album`, sanitized to a safe filename (it doubles as the
/// extracted cover's name). Deliberately not a hash — this id is persisted in Shortcuts, so it has
/// to survive across releases.
fn album_key(artist: &str, album: &str) -> String {
    let raw = format!("{artist}--{album}");
    let key = sanitize(&raw);
    // Long names get cut to fit a filename, and two box-set volumes can be identical for the first
    // 80 characters. A digest of the full name keeps them apart.
    if raw.chars().count() > KEY_CHARS {
        format!("{key}-{}", short_digest(&raw))
    } else {
        key
    }
}

const KEY_CHARS: usize = 80;

fn folder_key(dir: Option<&Path>, name: &str) -> String {
    let path = dir.map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
    format!("dir-{}-{}", short_digest(&path), sanitize(name))
}

fn sanitize(raw: &str) -> String {
    raw.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' { c } else { '-' })
        // `char`s, not bytes: truncating a String mid-codepoint panics.
        .take(KEY_CHARS)
        .collect()
}

fn short_digest(s: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    format!("{:012x}", h & 0xffff_ffff_ffff)
}

fn cover_for(
    album_key: &str,
    tag: Option<&lofty::tag::Tag>,
    dir: Option<&Path>,
    covers_dir: &Path,
) -> Option<String> {
    embedded_cover(album_key, tag, covers_dir)
        .or_else(|| sidecar_cover(album_key, dir?, covers_dir))
}

fn sidecar_cover(key: &str, dir: &Path, covers_dir: &Path) -> Option<String> {
    let source = COVER_FILES.iter().map(|name| dir.join(name)).find(|p| p.is_file())?;
    let meta = source.metadata().ok()?;
    if meta.len() == 0 || meta.len() > MAX_COVER_BYTES {
        return None;
    }
    let ext = source.extension().and_then(|e| e.to_str())?.to_ascii_lowercase();
    if !matches!(ext.as_str(), "jpg" | "jpeg" | "png") {
        return None;
    }
    let out = covers_dir.join(format!("{key}-sidecar.{ext}"));
    let source_newer = match (meta.modified(), out.metadata().and_then(|m| m.modified())) {
        (Ok(source_time), Ok(dest_time)) => source_time > dest_time,
        (_, Err(_)) => true,
        _ => false,
    };
    if source_newer {
        std::fs::create_dir_all(covers_dir).ok()?;
        std::fs::copy(&source, &out).ok()?;
    }
    out.is_file().then(|| out.to_string_lossy().to_string())
}

fn embedded_cover(key: &str, tag: Option<&lofty::tag::Tag>, covers_dir: &Path) -> Option<String> {
    for ext in ["jpg", "png"] {
        let cached = covers_dir.join(format!("{key}.{ext}"));
        if cached.exists() {
            return Some(cached.to_string_lossy().to_string());
        }
    }
    let pic = tag.and_then(|t| t.pictures().first())?;
    if pic.data().is_empty() || pic.data().len() as u64 > MAX_COVER_BYTES {
        return None;
    }
    let ext = match pic.mime_type() {
        Some(lofty::picture::MimeType::Png) => "png",
        _ => "jpg",
    };
    let out = covers_dir.join(format!("{key}.{ext}"));
    std::fs::create_dir_all(covers_dir).ok();
    std::fs::write(&out, pic.data()).ok().map(|_| out.to_string_lossy().to_string())
}

fn album_id_of(t: &LocalTrack) -> String {
    format!("{ALBUM_PREFIX}{}", t.album_key)
}

fn artist_id_of(t: &LocalTrack) -> String {
    format!("{ARTIST_PREFIX}{}", primary_artist(&t.artist))
}

fn card_ids_of(tracks: &[LocalTrack]) -> HashSet<String> {
    tracks.iter().flat_map(|t| [album_id_of(t), artist_id_of(t)]).collect()
}

pub fn to_song(t: &LocalTrack) -> SongItem {
    SongItem {
        video_id: format!("{SONG_PREFIX}{}", t.path),
        title: t.title.clone(),
        artists: t.artist.clone(),
        album: Some(t.album.clone()),
        album_id: None,
        duration: (t.duration_secs > 0).then(|| fmt_duration(t.duration_secs)),
        thumbnail: t.cover.clone(),
        ..Default::default()
    }
}

fn songs_of(tracks: &[LocalTrack]) -> Vec<SongItem> {
    tracks.iter().map(to_song).collect()
}

fn albums_of(tracks: &[LocalTrack]) -> Vec<BrowseItem> {
    let mut groups: HashMap<&str, Vec<&LocalTrack>> = HashMap::new();
    for t in tracks {
        groups.entry(t.album_key.as_str()).or_default().push(t);
    }
    let mut albums: Vec<BrowseItem> = groups
        .values()
        .map(|ts| {
            let n = ts.len();
            let face = ts.iter().find(|t| t.cover.is_some()).unwrap_or(&ts[0]);
            BrowseItem {
                kind: "album",
                id: album_id_of(face),
                title: face.album.clone(),
                subtitle: Some(format!(
                    "{} • {} song{}",
                    album_artist(ts),
                    n,
                    if n == 1 { "" } else { "s" }
                )),
                thumbnail: face.cover.clone(),
                duration: None,
                artist_runs: Vec::new(),
                play_count: None,
                is_video: false,
                is_upload: false,
                explicit: false,
            }
        })
        .collect();
    albums.sort_by_key(|a| a.title.to_lowercase());
    albums
}

fn primary_artist(artist: &str) -> &str {
    let mut cut = artist.find(';').unwrap_or(artist.len());
    let lower = artist.to_lowercase();
    for marker in [" feat.", " feat ", " ft.", " ft ", " featuring "] {
        if let Some(i) = lower.find(marker) {
            cut = cut.min(i);
        }
    }
    artist.get(..cut).unwrap_or(artist).trim()
}

fn artists_of(tracks: &[LocalTrack]) -> Vec<BrowseItem> {
    let mut groups: HashMap<&str, Vec<&LocalTrack>> = HashMap::new();
    for t in tracks {
        groups.entry(primary_artist(&t.artist)).or_default().push(t);
    }
    let mut artists: Vec<BrowseItem> = groups
        .iter()
        .map(|(name, ts)| {
            let n = ts.len();
            BrowseItem {
                kind: "artist",
                id: format!("{ARTIST_PREFIX}{name}"),
                title: (*name).to_string(),
                subtitle: Some(format!("{} song{}", n, if n == 1 { "" } else { "s" })),
                thumbnail: ts.iter().find_map(|t| t.cover.clone()),
                duration: None,
                artist_runs: Vec::new(),
                play_count: None,
                is_video: false,
                is_upload: false,
                explicit: false,
            }
        })
        .collect();
    artists.sort_by_key(|a| a.title.to_lowercase());
    artists
}

fn album_artist(tracks: &[&LocalTrack]) -> String {
    let first = tracks.first().map(|t| t.artist.as_str()).unwrap_or(UNKNOWN_ARTIST);
    if tracks.iter().all(|t| t.artist == first) {
        first.to_string()
    } else {
        "Various artists".to_string()
    }
}

pub fn album_page(db: &Db, album_key: &str) -> AlbumPage {
    let tracks = db.local_tracks(Some(album_key));
    let title = tracks.first().map(|t| t.album.clone());
    let artist = (!tracks.is_empty()).then(|| album_artist(&tracks.iter().collect::<Vec<_>>()));
    page_of(title, artist, &tracks)
}

pub fn artist_page(db: &Db, name: &str) -> AlbumPage {
    let tracks: Vec<LocalTrack> =
        db.local_tracks(None).into_iter().filter(|t| primary_artist(&t.artist) == name).collect();
    page_of(Some(name.to_owned()), None, &tracks)
}

fn page_of(title: Option<String>, artist: Option<String>, tracks: &[LocalTrack]) -> AlbumPage {
    let total: i64 = tracks.iter().map(|t| t.duration_secs).sum();
    AlbumPage {
        title,
        artist,
        artist_id: None,
        artist_runs: Vec::new(),
        artist_thumbnail: None,
        subtitle: Some("On this device".into()),
        second_subtitle: Some(format!(
            "{} song{} • {}",
            tracks.len(),
            if tracks.len() == 1 { "" } else { "s" },
            fmt_duration(total)
        )),
        description: None,
        thumbnail: tracks.iter().find_map(|t| t.cover.clone()),
        items: songs_of(tracks),
        continuation: None,
        explicit: false,
        playlist_id: None,
        in_library: false,
        sections: Vec::new(),
    }
}

fn fmt_duration(secs: i64) -> String {
    let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

pub fn playback_data(video_id: &str, path: &str) -> Option<crate::orchestrator::PlaybackData> {
    if !Path::new(path).is_file() {
        return None;
    }
    Some(crate::orchestrator::PlaybackData {
        video_id: video_id.to_owned(),
        stream_url: path.to_owned(),
        itag: 0,
        mpv_options: Vec::new(),
        headers: HashMap::new(),
        expires_in_seconds: i64::MAX / 2,
        loudness_db: None,
        playback_ping: None,
        title: None,
        artists: None,
        duration: None,
        is_video: None,
        thumbnail: None,
        stream_client: "local".to_owned(),
    })
}

/// The covers directory: alongside the SQLite file (not inside the audio cache — "Clear caches"
/// must not wipe artwork that only a full re-tag would regenerate).
pub fn covers_dir(paths: &Paths) -> PathBuf {
    paths.covers_dir()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(path: &str, artist: &str, album: &str, key: &str) -> LocalTrack {
        LocalTrack {
            path: path.into(),
            title: path.into(),
            artist: artist.into(),
            album: album.into(),
            album_key: key.into(),
            disc_no: 0,
            track_no: 1,
            duration_secs: 10,
            cover: None,
            mtime: 1,
        }
    }

    #[test]
    fn album_key_is_stable_and_filename_safe() {
        let k = album_key("Daft Punk", "Discovery / Deluxe");
        assert_eq!(k, "daft-punk--discovery---deluxe");
        assert_eq!(album_key("Daft Punk", "Discovery / Deluxe"), k, "same album, same key");
        assert!(!k.contains('/'), "the key doubles as the cover's filename");

        let a = album_key("米津玄師", "アルバムA");
        let b = album_key("米津玄師", "アルバムB");
        assert_ne!(a, b, "two Japanese albums are two albums");
        let long = album_key("x", &"あ".repeat(200));
        assert!(long.chars().count() <= KEY_CHARS + 16, "keys stay filename-sized");
        assert_ne!(
            album_key("x", &format!("{} one", "long ".repeat(30))),
            album_key("x", &format!("{} two", "long ".repeat(30)))
        );

        assert_ne!(
            folder_key(Some(Path::new("/a/Downloads")), "Downloads"),
            folder_key(Some(Path::new("/b/Downloads")), "Downloads")
        );
    }

    #[test]
    fn a_local_song_offers_no_album_to_go_to() {
        let s = to_song(&track("/m/x/a.mp3", "Drake", "Views", "drake--views"));
        assert_eq!(s.album.as_deref(), Some("Views"), "the name still travels (scrobbles, lyrics)");
        assert_eq!(s.album_id, None, "but nothing for the ⋯ menu to navigate to");
    }

    #[test]
    fn a_folder_of_loose_files_is_one_album_by_various_artists() {
        let (_, key_a) = (0, folder_key(Some(Path::new("/m/My music")), "My music"));
        let tracks = vec![
            track("/m/My music/a.mp3", "Drake", "My music", &key_a),
            track("/m/My music/b.mp3", "PARTYNEXTDOOR", "My music", &key_a),
        ];
        let albums = albums_of(&tracks);
        assert_eq!(albums.len(), 1, "one folder, one album");
        assert_eq!(albums[0].subtitle.as_deref(), Some("Various artists • 2 songs"));

        let same = vec![track("/m/x/a.mp3", "Drake", "Views", "drake--views")];
        assert_eq!(albums_of(&same)[0].subtitle.as_deref(), Some("Drake • 1 song"));
    }

    #[test]
    fn a_collaboration_counts_under_the_first_artist() {
        let tracks = vec![
            track("/m/a.mp3", "Drake", "Views", "drake--views"),
            track("/m/b.mp3", "Drake", "Views", "drake--views"),
            track("/m/c.mp3", "Drake; 21 Savage", "Views", "drake--views"),
            track("/m/d.mp3", "Drake Feat. Future", "Views", "drake--views"),
            track("/m/e.mp3", "Tyler, The Creator", "Igor", "tyler--igor"),
        ];
        let artists = artists_of(&tracks);
        assert_eq!(artists.len(), 2, "Drake and Tyler — no 21 Savage, no Future");
        assert_eq!(artists[0].kind, "artist", "which is what draws it as a circle");
        assert_eq!(artists[0].title, "Drake");
        assert_eq!(artists[0].subtitle.as_deref(), Some("4 songs"));
        assert_eq!(artists[1].title, "Tyler, The Creator");

        let db = Db::open(Path::new(":memory:")).unwrap();
        db.put_local_tracks(&tracks);
        let page = artist_page(&db, artists[0].id.strip_prefix(ARTIST_PREFIX).unwrap());
        assert_eq!(page.title.as_deref(), Some("Drake"));
        assert_eq!(page.items.len(), 4, "the page picks up the collaborations too");
        assert_eq!(page.playlist_id, None, "nothing YouTube-shaped on a page built from disk");
    }

    #[test]
    fn untagged_filenames_give_up_an_artist_and_title() {
        assert_eq!(
            split_filename("PARTYNEXTDOOR, Drake - CN TOWER"),
            (Some("PARTYNEXTDOOR, Drake".into()), "CN TOWER".into())
        );
        assert_eq!(
            split_filename("Artist - Song - Live"),
            (Some("Artist".into()), "Song - Live".into())
        );
        assert_eq!(split_filename("CN TOWER"), (None, "CN TOWER".into()));
        assert_eq!(split_filename(" - CN TOWER"), (None, " - CN TOWER".into()));
        assert_eq!(split_filename("Jay-Z"), (None, "Jay-Z".into()));
    }

    #[test]
    fn a_file_with_no_album_never_borrows_artwork() {
        let dir = std::env::temp_dir().join("duskytunes-cover-test");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("cover.jpg"), b"not really a jpeg").unwrap();
        let covers = dir.join("covers");

        assert!(cover_for("band--album", None, Some(dir.as_path()), &covers).is_some());
        assert_eq!(embedded_cover("file-deadbeef", None, &covers), None);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn durations_format_like_the_rest_of_the_app() {
        assert_eq!(fmt_duration(227), "3:47");
        assert_eq!(fmt_duration(4100), "1:08:20");
        assert_eq!(fmt_duration(5), "0:05");
    }

    #[test]
    fn folders_ignore_nesting_in_both_directions() {
        let db = Db::open(std::path::Path::new(":memory:")).unwrap();
        add_folder(&db, "/music".into());
        add_folder(&db, "/music/rock".into());
        assert_eq!(folders(&db), vec!["/music".to_string()]);
        add_folder(&db, "/other/jazz".into());
        add_folder(&db, "/other".into());
        assert_eq!(folders(&db), vec!["/music".to_string(), "/other".to_string()]);
        remove_folder(&db, "/music");
        assert_eq!(folders(&db), vec!["/other".to_string()]);
    }

    #[test]
    fn a_scan_reports_what_left_the_disk() {
        let db = Db::open(std::path::Path::new(":memory:")).unwrap();
        let dir = std::env::temp_dir().join("duskytunes-local-scan-test");
        std::fs::create_dir_all(&dir).unwrap();
        add_folder(&db, dir.to_string_lossy().to_string());
        for (n, key) in [("a", "band--one"), ("b", "band--two")] {
            let path = dir.join(format!("{n}.mp3")).to_string_lossy().to_string();
            db.put_local_tracks(&[track(&path, "Band", n, key)]);
        }

        let lib = scan(&db, &dir.join("covers"));
        assert!(
            lib.songs.is_empty() && lib.albums.is_empty(),
            "the rows are gone from the library"
        );
        assert_eq!(lib.removed.len(), 5, "two songs, two albums and the one artist are removed");
        assert!(lib.removed.contains(&format!("{ARTIST_PREFIX}Band")), "the artist's circle too");
        assert!(lib.removed.iter().any(|id| id.ends_with("a.mp3")), "the song id the UI knows");
        assert!(
            lib.removed.contains(&format!("{ALBUM_PREFIX}band--one")),
            "and the album id, so its Shortcuts tile can go too"
        );
        assert!(scan(&db, &dir.join("covers")).removed.is_empty(), "a second scan reports nothing");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn forgetting_one_file_only_reports_the_album_when_it_empties() {
        let db = Db::open(std::path::Path::new(":memory:")).unwrap();
        db.put_local_tracks(&[
            track("/m/a.mp3", "Band", "Album", "band--album"),
            track("/m/b.mp3", "Band", "Album", "band--album"),
        ]);

        assert_eq!(
            forget_missing(&db, "/m/a.mp3"),
            vec!["LOCAL:/m/a.mp3".to_string()],
            "the album still has a track, so only the song id is reported"
        );
        assert_eq!(
            forget_missing(&db, "/m/b.mp3"),
            vec![
                "LOCAL:/m/b.mp3".to_string(),
                "LOCALALBUM:band--album".to_string(),
                "LOCALARTIST:Band".to_string()
            ],
            "the last track takes the album and the artist with it"
        );
        assert!(db.local_tracks(None).is_empty(), "and both rows are gone");
        assert!(forget_missing(&db, "/m/a.mp3").len() == 1, "forgetting twice is harmless");
    }

    #[test]
    fn a_missing_file_is_not_playable() {
        assert!(playback_data("LOCAL:/nope/gone.mp3", "/nope/gone.mp3").is_none());
    }
}
