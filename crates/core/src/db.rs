use std::path::{Path, PathBuf};
use std::time::Duration;

use parking_lot::Mutex;

use rusqlite::Connection;

pub mod recap;

pub struct Db(Mutex<Connection>);

pub fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub struct CachedStream {
    pub url: String,
    pub itag: i64,
    pub expires_at: i64,
    pub loudness_db: Option<f64>,
    pub is_video: Option<bool>,
    pub ping_url: Option<String>,
    pub ping_client: Option<String>,
}

fn broken(e: &rusqlite::Error) -> bool {
    use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
    matches!(e.sqlite_error_code(), Some(DatabaseCorrupt | NotADatabase))
}

fn beside(path: &Path, end: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(end);
    path.with_file_name(name)
}

fn whole(conn: &Connection) -> rusqlite::Result<bool> {
    conn.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0)).map(|s| s == "ok")
}

const COPY: &str = ".bak";
const COPY_EVERY: Duration = Duration::from_secs(24 * 3600);

pub fn keep_copy(path: &Path) -> anyhow::Result<bool> {
    use std::os::unix::fs::OpenOptionsExt;
    let copy = beside(path, COPY);
    let age = std::fs::metadata(&copy).and_then(|m| m.modified()).ok();
    if age.and_then(|t| t.elapsed().ok()).is_some_and(|a| a < COPY_EVERY) {
        return Ok(false);
    }
    let conn = Connection::open(path)?;
    anyhow::ensure!(whole(&conn)?, "the database is damaged, the older copy stays");
    let tmp = beside(path, ".bak.tmp");
    let _ = std::fs::remove_file(&tmp);
    // It holds the sign-ins, so nobody else may read it, not even while it is written. SQLite
    // takes an empty file as the place to write to.
    std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
    conn.execute("VACUUM INTO ?1", [tmp.to_string_lossy()])?;
    std::fs::rename(&tmp, &copy)?;
    Ok(true)
}

fn logged<T>(change: rusqlite::Result<T>) {
    if let Err(error) = change {
        tracing::warn!(%error, "the database did not take a change");
    }
}

impl Db {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        match Self::try_open(path) {
            Err(e) if broken(&e) => {
                tracing::error!(error = %e, "the database is damaged, going back to the last copy");
            }
            other => return other,
        }
        for end in ["", "-wal", "-shm"] {
            let _ = std::fs::rename(beside(path, end), beside(path, &format!(".broken{end}")));
        }
        if std::fs::copy(beside(path, COPY), path).is_ok() {
            match Self::try_open(path) {
                Err(e) if broken(&e) => {
                    tracing::error!(error = %e, "the copy is damaged too, starting empty");
                    let _ = std::fs::remove_file(path);
                }
                other => return other,
            }
        }
        Self::try_open(path)
    }

    fn try_open(path: &Path) -> rusqlite::Result<Self> {
        let mut conn = Connection::open(path)?;
        if !whole(&conn)? {
            return Err(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CORRUPT),
                Some("quick_check found damage".into()),
            ));
        }
        // This file is a cache plus a little UI state, and it is written on every volume nudge, pause,
        // track change and queue edit.
        let _ = conn.query_row("PRAGMA journal_mode=WAL", [], |r| r.get::<_, String>(0));
        let _ = conn.pragma_update(None, "synchronous", "NORMAL");
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS settings (
                key   TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS stream_url_cache (
                video_id    TEXT PRIMARY KEY,
                url         TEXT NOT NULL,
                itag        INTEGER NOT NULL,
                expires_at  INTEGER NOT NULL,
                loudness_db REAL,
                is_video    INTEGER,
                ping_url    TEXT,
                ping_client TEXT
            );
            CREATE TABLE IF NOT EXISTS lyrics_cache (
                video_id   TEXT PRIMARY KEY,
                lyrics     TEXT,
                fetched_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS plays (
                id        INTEGER PRIMARY KEY,
                video_id  TEXT NOT NULL,
                played_at INTEGER NOT NULL,
                song_json TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS plays_played_at ON plays(played_at);
            CREATE TABLE IF NOT EXISTS local_tracks (
                path          TEXT PRIMARY KEY,
                title         TEXT NOT NULL,
                artist        TEXT NOT NULL,
                album         TEXT NOT NULL,
                album_key     TEXT NOT NULL,
                disc_no       INTEGER NOT NULL DEFAULT 0,
                track_no      INTEGER NOT NULL,
                duration_secs INTEGER NOT NULL,
                cover         TEXT,
                mtime         INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS local_tracks_album ON local_tracks(album_key);
            CREATE TABLE IF NOT EXISTS saved_songs (
                video_id  TEXT PRIMARY KEY,
                path      TEXT NOT NULL,
                mtime     INTEGER NOT NULL,
                song_json TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS playlist_track (
                playlist_id TEXT NOT NULL,
                video_id    TEXT NOT NULL,
                PRIMARY KEY (playlist_id, video_id)
            ) WITHOUT ROWID;
            CREATE INDEX IF NOT EXISTS playlist_track_video ON playlist_track(video_id);

            -- Signed-out/persistent device playlists. These are deliberately separate from the
            -- YouTube membership index above: signing out or switching accounts must never erase
            -- a playlist the user created on this machine.
            CREATE TABLE IF NOT EXISTS local_playlists (
                id         TEXT PRIMARY KEY,
                title      TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS local_playlist_tracks (
                playlist_id TEXT NOT NULL,
                video_id    TEXT NOT NULL,
                position    INTEGER NOT NULL,
                song_json   TEXT NOT NULL,
                PRIMARY KEY (playlist_id, video_id)
            ) WITHOUT ROWID;
            CREATE INDEX IF NOT EXISTS local_playlist_tracks_order
                ON local_playlist_tracks(playlist_id, position);
            CREATE TABLE IF NOT EXISTS radio_station_cache (
                station_id   TEXT PRIMARY KEY,
                station_json TEXT NOT NULL,
                updated_at   INTEGER NOT NULL
            );
            "#,
        )?;
        let _ = conn.execute("ALTER TABLE stream_url_cache ADD COLUMN loudness_db REAL", []);
        if conn.execute("ALTER TABLE stream_url_cache ADD COLUMN is_video INTEGER", []).is_ok() {
            logged(conn.execute("DELETE FROM stream_url_cache", []));
        }
        let _ = conn.execute("ALTER TABLE stream_url_cache ADD COLUMN ping_url TEXT", []);
        let _ = conn.execute("ALTER TABLE stream_url_cache ADD COLUMN ping_client TEXT", []);
        // Multi-disc albums restart track numbers on every disc, so the disc has to sort first.
        // Rows from before this column read as disc 0 until the next scan (SCAN_VERSION=6)
        // reparses them.
        let _ = conn
            .execute("ALTER TABLE local_tracks ADD COLUMN disc_no INTEGER NOT NULL DEFAULT 0", []);
        logged(conn.execute("DELETE FROM plays WHERE video_id LIKE 'LOCAL:%'", []));
        logged(conn.execute("DELETE FROM stream_url_cache WHERE expires_at <= ?1", [now_secs()]));
        recap::prepare(&mut conn)?;
        Ok(Db(Mutex::new(conn)))
    }

    pub fn get_setting(&self, key: &str) -> Option<String> {
        let conn = self.0.lock();
        conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).ok()
    }

    pub fn set_setting(&self, key: &str, value: &str) {
        let conn = self.0.lock();
        let saved = conn.execute(
            "INSERT INTO settings(key, value) VALUES(?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [key, value],
        );
        if let Err(error) = saved {
            tracing::warn!(key, %error, "a setting was not saved");
        }
    }

    pub fn delete_setting(&self, key: &str) {
        let conn = self.0.lock();
        logged(conn.execute("DELETE FROM settings WHERE key = ?1", [key]));
    }

    pub fn set_auth_identity(
        &self,
        session_cookie: &str,
        selected_json: &str,
        data_sync_id: Option<&str>,
        account_json: &str,
    ) -> rusqlite::Result<()> {
        let mut conn = self.0.lock();
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO settings(key, value) VALUES('session_cookie', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [session_cookie],
        )?;
        tx.execute(
            "INSERT INTO settings(key, value) VALUES('selected_identity_json', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [selected_json],
        )?;
        if let Some(id) = data_sync_id {
            tx.execute(
                "INSERT INTO settings(key, value) VALUES('data_sync_id', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [id],
            )?;
        } else {
            tx.execute("DELETE FROM settings WHERE key = 'data_sync_id'", [])?;
        }
        tx.execute(
            "INSERT INTO settings(key, value) VALUES('account_json', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [account_json],
        )?;
        tx.execute("DELETE FROM settings WHERE key = 'account_selection_pending'", [])?;
        tx.commit()
    }

    pub fn set_pending_auth_selection(&self, session_cookie: &str) -> rusqlite::Result<()> {
        let mut conn = self.0.lock();
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO settings(key, value) VALUES('session_cookie', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [session_cookie],
        )?;
        for key in ["selected_identity_json", "data_sync_id", "account_json"] {
            tx.execute("DELETE FROM settings WHERE key = ?1", [key])?;
        }
        tx.execute(
            "INSERT INTO settings(key, value) VALUES('account_selection_pending', 'true')
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [],
        )?;
        tx.commit()
    }

    pub fn clear_auth_identity(&self) -> rusqlite::Result<()> {
        let mut conn = self.0.lock();
        let tx = conn.transaction()?;
        for key in
            ["selected_identity_json", "data_sync_id", "account_json", "account_selection_pending"]
        {
            tx.execute("DELETE FROM settings WHERE key = ?1", [key])?;
        }
        tx.commit()
    }

    pub fn all_settings(&self) -> Vec<(String, String)> {
        let conn = self.0.lock();
        let mut out = Vec::new();
        if let Ok(mut stmt) = conn.prepare("SELECT key, value FROM settings") {
            if let Ok(rows) = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))) {
                out.extend(rows.flatten());
            }
        }
        out
    }

    pub fn put_radio_station(&self, station_id: &str, station_json: &str) {
        let conn = self.0.lock();
        logged(conn.execute(
            "INSERT INTO radio_station_cache(station_id, station_json, updated_at)
             VALUES(?1, ?2, ?3)
             ON CONFLICT(station_id) DO UPDATE SET
                station_json = excluded.station_json,
                updated_at = excluded.updated_at",
            rusqlite::params![station_id, station_json, now_secs()],
        ));
        logged(conn.execute(
            "DELETE FROM radio_station_cache
             WHERE station_id NOT IN (
                SELECT station_id FROM radio_station_cache ORDER BY updated_at DESC LIMIT 64
             )",
            [],
        ));
    }

    pub fn get_radio_station(&self, station_id: &str) -> Option<String> {
        let conn = self.0.lock();
        conn.query_row(
            "SELECT station_json FROM radio_station_cache WHERE station_id = ?1",
            [station_id],
            |r| r.get(0),
        )
        .ok()
    }

    pub fn get_stream(&self, video_id: &str, now: i64) -> Option<CachedStream> {
        let conn = self.0.lock();
        conn.query_row(
            "SELECT url, itag, expires_at, loudness_db, is_video, ping_url, ping_client FROM stream_url_cache WHERE video_id = ?1 AND expires_at > ?2",
            rusqlite::params![video_id, now],
            |r| {
                Ok(CachedStream {
                    url: r.get(0)?,
                    itag: r.get(1)?,
                    expires_at: r.get(2)?,
                    loudness_db: r.get(3)?,
                    is_video: r.get(4)?,
                    ping_url: r.get(5)?,
                    ping_client: r.get(6)?,
                })
            },
        )
        .ok()
    }

    pub fn evict_stream(&self, video_id: &str) {
        let conn = self.0.lock();
        logged(conn.execute("DELETE FROM stream_url_cache WHERE video_id = ?1", [video_id]));
    }

    pub fn put_stream(&self, video_id: &str, row: &CachedStream, now: i64) {
        let conn = self.0.lock();
        logged(conn.execute(
            "INSERT INTO stream_url_cache(video_id, url, itag, expires_at, loudness_db, is_video, ping_url, ping_client) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(video_id) DO UPDATE SET url = excluded.url, itag = excluded.itag, expires_at = excluded.expires_at, loudness_db = excluded.loudness_db, is_video = excluded.is_video, ping_url = excluded.ping_url, ping_client = excluded.ping_client",
            rusqlite::params![video_id, row.url, row.itag, row.expires_at, row.loudness_db, row.is_video, row.ping_url, row.ping_client],
        ));
        logged(conn.execute("DELETE FROM stream_url_cache WHERE expires_at <= ?1", [now]));
    }

    pub fn clear_stream_cache(&self) {
        let conn = self.0.lock();
        logged(conn.execute("DELETE FROM stream_url_cache", []));
        logged(conn.execute("DELETE FROM lyrics_cache", []));
    }

    pub fn clear_lyrics_cache(&self) {
        let conn = self.0.lock();
        logged(conn.execute("DELETE FROM lyrics_cache", []));
    }

    pub fn get_lyrics(&self, video_id: &str, now: i64, miss_ttl: i64) -> Option<Option<String>> {
        let conn = self.0.lock();
        let (lyrics, fetched_at): (Option<String>, i64) = conn
            .query_row(
                "SELECT lyrics, fetched_at FROM lyrics_cache WHERE video_id = ?1",
                [video_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok()?;
        if lyrics.is_none() && now - fetched_at > miss_ttl {
            return None;
        }
        Some(lyrics)
    }

    pub fn put_lyrics(&self, video_id: &str, lyrics: Option<&str>, now: i64) {
        let conn = self.0.lock();
        logged(conn.execute(
            "INSERT INTO lyrics_cache(video_id, lyrics, fetched_at) VALUES(?1, ?2, ?3)
             ON CONFLICT(video_id) DO UPDATE SET lyrics = excluded.lyrics, fetched_at = excluded.fetched_at",
            rusqlite::params![video_id, lyrics, now],
        ));
    }

    pub fn record_play(&self, video_id: &str, song_json: &str, now: i64, window: i64) {
        let conn = self.0.lock();
        logged(conn.execute(
            "INSERT INTO plays(video_id, played_at, song_json) VALUES(?1, ?2, ?3)",
            rusqlite::params![video_id, now, song_json],
        ));
        logged(conn.execute("DELETE FROM plays WHERE played_at < ?1", [now - window]));
    }

    pub fn top_plays(&self, since: i64, limit: usize) -> Vec<(String, i64)> {
        let conn = self.0.lock();
        let mut out = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT song_json, COUNT(*) AS plays, MAX(played_at) AS last FROM plays
             WHERE played_at >= ?1
             GROUP BY video_id
             ORDER BY plays DESC, last DESC
             LIMIT ?2",
        ) {
            if let Ok(rows) = stmt
                .query_map(rusqlite::params![since, limit as i64], |r| Ok((r.get(0)?, r.get(1)?)))
            {
                out.extend(rows.flatten());
            }
        }
        out
    }

    pub fn recent_unique_plays(&self, since: i64, limit: usize) -> Vec<String> {
        let conn = self.0.lock();
        let mut out = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT p.song_json FROM plays p
             JOIN (SELECT video_id, MAX(played_at) AS last FROM plays WHERE played_at >= ?1 GROUP BY video_id) x
               ON x.video_id = p.video_id AND x.last = p.played_at
             GROUP BY p.video_id
             ORDER BY x.last DESC
             LIMIT ?2",
        ) {
            if let Ok(rows) = stmt.query_map(rusqlite::params![since, limit as i64], |r| r.get(0)) {
                out.extend(rows.flatten());
            }
        }
        out
    }

    pub fn rediscover_plays(&self, newer_than: i64, older_than: i64, limit: usize) -> Vec<String> {
        let conn = self.0.lock();
        let mut out = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT p.song_json FROM plays p
             JOIN (SELECT video_id, MAX(played_at) AS last FROM plays GROUP BY video_id) x
               ON x.video_id = p.video_id AND x.last = p.played_at
             WHERE x.last >= ?1 AND x.last <= ?2
             GROUP BY p.video_id
             ORDER BY x.last ASC
             LIMIT ?3",
        ) {
            if let Ok(rows) = stmt
                .query_map(rusqlite::params![newer_than, older_than, limit as i64], |r| r.get(0))
            {
                out.extend(rows.flatten());
            }
        }
        out
    }

    pub fn play_counts(&self, since: i64) -> Vec<(String, i64)> {
        let conn = self.0.lock();
        let mut out = Vec::new();
        if let Ok(mut stmt) = conn
            .prepare("SELECT video_id, COUNT(*) FROM plays WHERE played_at >= ?1 GROUP BY video_id")
        {
            if let Ok(rows) = stmt.query_map([since], |r| Ok((r.get(0)?, r.get(1)?))) {
                out.extend(rows.flatten());
            }
        }
        out
    }

    pub fn set_playlist_tracks(&self, playlist_id: &str, video_ids: &[String]) {
        let mut conn = self.0.lock();
        let Ok(tx) = conn.transaction() else { return };
        logged(tx.execute("DELETE FROM playlist_track WHERE playlist_id = ?1", [playlist_id]));
        for video_id in video_ids {
            logged(tx.execute(
                "INSERT OR IGNORE INTO playlist_track(playlist_id, video_id) VALUES(?1, ?2)",
                [playlist_id, video_id.as_str()],
            ));
        }
        logged(tx.commit());
    }

    pub fn add_playlist_track(&self, playlist_id: &str, video_id: &str) {
        let conn = self.0.lock();
        logged(conn.execute(
            "INSERT OR IGNORE INTO playlist_track(playlist_id, video_id) VALUES(?1, ?2)",
            [playlist_id, video_id],
        ));
    }

    pub fn remove_playlist_track(&self, playlist_id: &str, video_id: &str) {
        let conn = self.0.lock();
        logged(conn.execute(
            "DELETE FROM playlist_track WHERE playlist_id = ?1 AND video_id = ?2",
            [playlist_id, video_id],
        ));
    }

    pub fn forget_playlist(&self, playlist_id: &str) {
        let conn = self.0.lock();
        logged(conn.execute("DELETE FROM playlist_track WHERE playlist_id = ?1", [playlist_id]));
    }

    pub fn retain_playlists(&self, keep: &[String]) {
        let conn = self.0.lock();
        if keep.is_empty() {
            logged(conn.execute("DELETE FROM playlist_track", []));
            return;
        }
        let holes = vec!["?"; keep.len()].join(",");
        let params = rusqlite::params_from_iter(keep.iter());
        logged(conn.execute(
            &format!("DELETE FROM playlist_track WHERE playlist_id NOT IN ({holes})"),
            params,
        ));
    }

    pub fn playlist_memberships(&self) -> std::collections::HashMap<String, Vec<String>> {
        let conn = self.0.lock();
        let mut out: std::collections::HashMap<String, Vec<String>> =
            std::collections::HashMap::new();
        if let Ok(mut stmt) = conn.prepare("SELECT video_id, playlist_id FROM playlist_track") {
            if let Ok(rows) =
                stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            {
                for (video_id, playlist_id) in rows.flatten() {
                    out.entry(video_id).or_default().push(playlist_id);
                }
            }
        }
        drop(conn);
        for (video_id, playlist_ids) in self.local_playlist_memberships() {
            out.entry(video_id).or_default().extend(playlist_ids);
        }
        out
    }

    pub fn clear_playlist_index(&self) {
        let conn = self.0.lock();
        logged(conn.execute("DELETE FROM playlist_track", []));
    }

    pub fn local_playlists(&self) -> Vec<LocalPlaylist> {
        let conn = self.0.lock();
        let mut out = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT p.id, p.title, p.created_at, p.updated_at,
                    (SELECT COUNT(*) FROM local_playlist_tracks t WHERE t.playlist_id = p.id)
             FROM local_playlists p
             ORDER BY p.updated_at DESC, p.created_at DESC",
        ) {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok(LocalPlaylist {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    created_at: r.get(2)?,
                    updated_at: r.get(3)?,
                    track_count: r.get(4)?,
                })
            }) {
                out.extend(rows.flatten());
            }
        }
        out
    }

    pub fn local_playlist(&self, id: &str) -> Option<LocalPlaylist> {
        let conn = self.0.lock();
        conn.query_row(
            "SELECT p.id, p.title, p.created_at, p.updated_at,
                    (SELECT COUNT(*) FROM local_playlist_tracks t WHERE t.playlist_id = p.id)
             FROM local_playlists p WHERE p.id = ?1",
            [id],
            |r| {
                Ok(LocalPlaylist {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    created_at: r.get(2)?,
                    updated_at: r.get(3)?,
                    track_count: r.get(4)?,
                })
            },
        )
        .ok()
    }

    pub fn create_local_playlist(&self, id: &str, title: &str) -> rusqlite::Result<()> {
        let conn = self.0.lock();
        let now = now_secs();
        conn.execute(
            "INSERT INTO local_playlists(id, title, created_at, updated_at) VALUES(?1, ?2, ?3, ?3)",
            rusqlite::params![id, title, now],
        )?;
        Ok(())
    }

    pub fn rename_local_playlist(&self, id: &str, title: &str) -> rusqlite::Result<()> {
        let conn = self.0.lock();
        let changed = conn.execute(
            "UPDATE local_playlists SET title = ?2, updated_at = ?3 WHERE id = ?1",
            rusqlite::params![id, title, now_secs()],
        )?;
        if changed == 0 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        Ok(())
    }

    pub fn delete_local_playlist(&self, id: &str) -> rusqlite::Result<()> {
        let mut conn = self.0.lock();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM local_playlist_tracks WHERE playlist_id = ?1", [id])?;
        let changed = tx.execute("DELETE FROM local_playlists WHERE id = ?1", [id])?;
        if changed == 0 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        tx.commit()
    }

    pub fn add_local_playlist_track(
        &self,
        playlist_id: &str,
        video_id: &str,
        song_json: &str,
        at: Option<usize>,
    ) -> rusqlite::Result<bool> {
        let mut conn = self.0.lock();
        let tx = conn.transaction()?;
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM local_playlists WHERE id = ?1)",
            [playlist_id],
            |r| r.get(0),
        )?;
        if !exists {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        let has: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM local_playlist_tracks
                           WHERE playlist_id = ?1 AND video_id = ?2)",
            [playlist_id, video_id],
            |r| r.get(0),
        )?;
        if has {
            return Ok(false);
        }
        let there: Option<i64> = at.and_then(|at| {
            let sql = "SELECT position FROM local_playlist_tracks
                       WHERE playlist_id = ?1 ORDER BY position LIMIT 1 OFFSET ?2";
            tx.query_row(sql, rusqlite::params![playlist_id, at as i64], |r| r.get(0)).ok()
        });
        let position: i64 = match there {
            Some(p) => {
                tx.execute(
                    "UPDATE local_playlist_tracks SET position = position + 1
                     WHERE playlist_id = ?1 AND position >= ?2",
                    rusqlite::params![playlist_id, p],
                )?;
                p
            }
            None => tx.query_row(
                "SELECT COALESCE(MAX(position) + 1, 0) FROM local_playlist_tracks WHERE playlist_id = ?1",
                [playlist_id],
                |r| r.get(0),
            )?,
        };
        let changed = tx.execute(
            "INSERT OR IGNORE INTO local_playlist_tracks(playlist_id, video_id, position, song_json)
             VALUES(?1, ?2, ?3, ?4)",
            rusqlite::params![playlist_id, video_id, position, song_json],
        )?;
        if changed > 0 {
            tx.execute(
                "UPDATE local_playlists SET updated_at = ?2 WHERE id = ?1",
                rusqlite::params![playlist_id, now_secs()],
            )?;
        }
        tx.commit()?;
        Ok(changed > 0)
    }

    pub fn remove_local_playlist_track(
        &self,
        playlist_id: &str,
        video_id: &str,
    ) -> rusqlite::Result<()> {
        let mut conn = self.0.lock();
        let tx = conn.transaction()?;
        let changed = tx.execute(
            "DELETE FROM local_playlist_tracks WHERE playlist_id = ?1 AND video_id = ?2",
            [playlist_id, video_id],
        )?;
        if changed > 0 {
            tx.execute(
                "UPDATE local_playlists SET updated_at = ?2 WHERE id = ?1",
                rusqlite::params![playlist_id, now_secs()],
            )?;
        }
        tx.commit()
    }

    pub fn local_playlist_track_json(&self, playlist_id: &str) -> Vec<String> {
        let conn = self.0.lock();
        let mut out = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT song_json FROM local_playlist_tracks
             WHERE playlist_id = ?1 ORDER BY position ASC",
        ) {
            if let Ok(rows) = stmt.query_map([playlist_id], |r| r.get(0)) {
                out.extend(rows.flatten());
            }
        }
        out
    }

    pub fn local_playlist_track_thumbnails(&self, playlist_id: &str) -> Vec<String> {
        let conn = self.0.lock();
        let mut out = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT trim(json_extract(song_json, '$.thumbnail')) AS thumbnail
             FROM local_playlist_tracks
             WHERE playlist_id = ?1 AND json_type(song_json, '$.thumbnail') = 'text'
               AND length(trim(json_extract(song_json, '$.thumbnail'))) > 0
             GROUP BY thumbnail ORDER BY MIN(position) ASC LIMIT 4",
        ) {
            if let Ok(rows) = stmt.query_map([playlist_id], |r| r.get::<_, Option<String>>(0)) {
                out.extend(rows.flatten().flatten());
            }
        }
        out
    }

    fn local_playlist_memberships(&self) -> std::collections::HashMap<String, Vec<String>> {
        let conn = self.0.lock();
        let mut out: std::collections::HashMap<String, Vec<String>> =
            std::collections::HashMap::new();
        if let Ok(mut stmt) =
            conn.prepare("SELECT video_id, playlist_id FROM local_playlist_tracks")
        {
            if let Ok(rows) =
                stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            {
                for (video_id, playlist_id) in rows.flatten() {
                    out.entry(video_id).or_default().push(playlist_id);
                }
            }
        }
        out
    }

    pub fn saved_songs(&self) -> Vec<SavedRow> {
        let conn = self.0.lock();
        let sql = "SELECT video_id, path, mtime, song_json FROM saved_songs";
        let Ok(mut stmt) = conn.prepare(sql) else { return Vec::new() };
        let rows = stmt.query_map([], |r| {
            Ok(SavedRow {
                video_id: r.get(0)?,
                path: r.get(1)?,
                mtime: r.get(2)?,
                song_json: r.get(3)?,
            })
        });
        rows.map(|rows| rows.flatten().collect()).unwrap_or_default()
    }

    pub fn change_saved(&self, put: &[SavedRow], gone: &[String]) {
        let mut conn = self.0.lock();
        let Ok(tx) = conn.transaction() else { return };
        for id in gone {
            logged(tx.execute("DELETE FROM saved_songs WHERE video_id = ?1", [id]));
        }
        for s in put {
            logged(tx.execute(
                "INSERT OR REPLACE INTO saved_songs(video_id, path, mtime, song_json)
                 VALUES(?1, ?2, ?3, ?4)",
                rusqlite::params![s.video_id, s.path, s.mtime, s.song_json],
            ));
        }
        logged(tx.commit());
    }

    pub fn local_mtimes(&self) -> std::collections::HashMap<String, i64> {
        let conn = self.0.lock();
        let mut out = std::collections::HashMap::new();
        if let Ok(mut stmt) = conn.prepare("SELECT path, mtime FROM local_tracks") {
            if let Ok(rows) = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))) {
                out.extend(rows.flatten());
            }
        }
        out
    }

    pub fn put_local_tracks(&self, tracks: &[LocalTrack]) {
        if tracks.is_empty() {
            return;
        }
        let mut conn = self.0.lock();
        let Ok(tx) = conn.transaction() else { return };
        for t in tracks {
            logged(tx.execute(
                LOCAL_TRACK_UPSERT,
                rusqlite::params![
                    t.path,
                    t.title,
                    t.artist,
                    t.album,
                    t.album_key,
                    t.disc_no,
                    t.track_no,
                    t.duration_secs,
                    t.cover,
                    t.mtime
                ],
            ));
        }
        logged(tx.commit());
    }

    pub fn delete_local_tracks(&self, paths: &[String]) {
        if paths.is_empty() {
            return;
        }
        let mut conn = self.0.lock();
        let Ok(tx) = conn.transaction() else { return };
        for p in paths {
            logged(tx.execute("DELETE FROM local_tracks WHERE path = ?1", [p]));
        }
        logged(tx.commit());
    }

    pub fn has_local_track(&self, path: &str) -> bool {
        let conn = self.0.lock();
        conn.query_row("SELECT EXISTS(SELECT 1 FROM local_tracks WHERE path = ?1)", [path], |row| {
            row.get::<_, bool>(0)
        })
        .unwrap_or(false)
    }

    pub fn local_tracks(&self, album_key: Option<&str>) -> Vec<LocalTrack> {
        let conn = self.0.lock();
        let sql =
            "SELECT path, title, artist, album, album_key, disc_no, track_no, duration_secs, cover, mtime
                   FROM local_tracks {WHERE} ORDER BY album, disc_no, track_no, title";
        let sql =
            sql.replace("{WHERE}", if album_key.is_some() { "WHERE album_key = ?1" } else { "" });
        let mut out = Vec::new();
        let row = |r: &rusqlite::Row| {
            Ok(LocalTrack {
                path: r.get(0)?,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                album_key: r.get(4)?,
                disc_no: r.get(5)?,
                track_no: r.get(6)?,
                duration_secs: r.get(7)?,
                cover: r.get(8)?,
                mtime: r.get(9)?,
            })
        };
        if let Ok(mut stmt) = conn.prepare(&sql) {
            let rows = match album_key {
                Some(k) => stmt.query_map([k], row),
                None => stmt.query_map([], row),
            };
            if let Ok(rows) = rows {
                out.extend(rows.flatten());
            }
        }
        out
    }
}

pub struct SavedRow {
    pub video_id: String,
    pub path: String,
    pub mtime: i64,
    pub song_json: String,
}

const LOCAL_TRACK_UPSERT: &str =
    "INSERT INTO local_tracks(path, title, artist, album, album_key, disc_no, track_no, duration_secs, cover, mtime)
     VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
     ON CONFLICT(path) DO UPDATE SET title = excluded.title, artist = excluded.artist,
        album = excluded.album, album_key = excluded.album_key, disc_no = excluded.disc_no,
        track_no = excluded.track_no,
        duration_secs = excluded.duration_secs, cover = excluded.cover, mtime = excluded.mtime";

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalPlaylist {
    pub id: String,
    pub title: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub track_count: i64,
}

#[derive(Debug, Clone)]
pub struct LocalTrack {
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_key: String,
    pub disc_no: i64,
    pub track_no: i64,
    pub duration_secs: i64,
    pub cover: Option<String>,
    pub mtime: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Db {
        Db::open(std::path::Path::new(":memory:")).unwrap()
    }

    #[test]
    fn a_damaged_database_comes_back_from_the_copy() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("duskytunes-broken-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("d.sqlite");
        let many =
            |d: &Db| (0..400).for_each(|i| d.set_setting(&format!("k{i}"), &"v".repeat(200)));
        let ruin = || {
            let mut b = std::fs::read(&path).unwrap();
            let n = b.len();
            b[4096..n].fill(0x5a);
            std::fs::write(&path, b).unwrap();
        };
        {
            let d = Db::open(&path).unwrap();
            many(&d);
            d.set_setting("name", "kept");
        }
        assert!(keep_copy(&path).unwrap());
        assert!(!keep_copy(&path).unwrap(), "once a day is enough");
        let mode = std::fs::metadata(dir.join("d.sqlite.bak")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        ruin();
        assert_eq!(Db::open(&path).unwrap().get_setting("name").as_deref(), Some("kept"));
        assert!(dir.join("d.sqlite.broken").exists());

        std::fs::write(dir.join("d.sqlite.bak"), "nothing").unwrap();
        ruin();
        let d = Db::open(&path).unwrap();
        assert_eq!(d.get_setting("name"), None);
        d.set_setting("name", "new");
        drop(d);
        std::fs::remove_file(dir.join("d.sqlite.bak")).unwrap();
        std::fs::write(&path, "not a database at all, just some words that are long enough")
            .unwrap();
        assert!(Db::open(&path).is_ok());
        assert!(Db::open(&dir.join("no/such/folder.sqlite")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn multi_disc_albums_list_disc_by_disc() {
        let d = db();
        let t = |path: &str, disc_no, track_no| LocalTrack {
            path: path.into(),
            title: path.into(),
            artist: "Various Artists".into(),
            album: "Two Discs".into(),
            album_key: "various-artists--two-discs".into(),
            disc_no,
            track_no,
            duration_secs: 10,
            cover: None,
            mtime: 1,
        };
        d.put_local_tracks(&[t("2-01", 2, 1), t("1-02", 1, 2), t("2-02", 2, 2), t("1-01", 1, 1)]);
        let order: Vec<String> = d
            .local_tracks(Some("various-artists--two-discs"))
            .into_iter()
            .map(|t| t.path)
            .collect();
        assert_eq!(order, ["1-01", "1-02", "2-01", "2-02"]);
    }

    #[test]
    fn top_plays_ranks_by_count_then_recency_and_carries_the_latest_metadata() {
        let d = db();
        for (id, json, at) in [
            ("old", "{\"old\":1}", 100),
            ("a", "{\"a\":1}", 1_000),
            ("a", "{\"a\":2}", 1_100),
            ("b", "{\"b\":1}", 1_000),
            ("b", "{\"b\":2}", 1_050),
            ("b", "{\"b\":3}", 1_060),
            ("c", "{\"c\":1}", 2_000),
        ] {
            d.record_play(id, json, at, 10_000);
        }

        let top = d.top_plays(900, 20);
        assert_eq!(
            top,
            vec![("{\"b\":3}".into(), 3), ("{\"a\":2}".into(), 2), ("{\"c\":1}".into(), 1),],
            "'old' is outside the window and must not appear"
        );
        assert_eq!(d.top_plays(900, 2).len(), 2, "limit applies");

        let mut counts = d.play_counts(900);
        counts.sort();
        assert_eq!(counts, vec![("a".into(), 2), ("b".into(), 3), ("c".into(), 1)]);
        assert!(
            d.play_counts(1_500) == vec![("c".into(), 1)],
            "`since` cuts the same way it does for top_plays"
        );
    }

    #[test]
    fn playlist_index_replaces_patches_and_prunes() {
        let d = db();
        d.set_playlist_tracks("VL1", &["a".into(), "b".into()]);
        d.set_playlist_tracks("VL2", &["b".into()]);

        let m = d.playlist_memberships();
        assert_eq!(m["a"], vec!["VL1"]);
        let mut b = m["b"].clone();
        b.sort();
        assert_eq!(b, vec!["VL1", "VL2"], "one track can sit in several playlists");

        d.set_playlist_tracks("VL1", &["a".into()]);
        assert_eq!(d.playlist_memberships()["b"], vec!["VL2"]);

        d.add_playlist_track("VL2", "a");
        d.add_playlist_track("VL2", "a");
        let mut a = d.playlist_memberships()["a"].clone();
        a.sort();
        assert_eq!(a, vec!["VL1", "VL2"]);
        d.remove_playlist_track("VL2", "a");
        assert_eq!(d.playlist_memberships()["a"], vec!["VL1"]);

        d.forget_playlist("VL2");
        assert!(!d.playlist_memberships().contains_key("b"), "VL2 held b alone");

        d.set_playlist_tracks("VL3", &["c".into()]);
        d.retain_playlists(&["VL3".into()]);
        assert_eq!(d.playlist_memberships().keys().collect::<Vec<_>>(), vec!["c"]);
        d.retain_playlists(&[]);
        assert!(d.playlist_memberships().is_empty());
    }

    #[test]
    fn device_playlists_survive_account_index_clears_and_keep_order() {
        let d = db();
        let id = "DUSKYTUNES_LOCAL_PLAYLIST:test";
        d.create_local_playlist(id, "Offline mix").unwrap();

        assert!(d.add_local_playlist_track(id, "a", r#"{"video_id":"a"}"#, None).unwrap());
        assert!(d.add_local_playlist_track(id, "b", r#"{"video_id":"b"}"#, None).unwrap());
        assert!(
            !d.add_local_playlist_track(id, "a", r#"{"video_id":"a"}"#, None).unwrap(),
            "device playlists refuse duplicate track ids"
        );
        assert_eq!(
            d.local_playlist_track_json(id),
            vec![r#"{"video_id":"a"}"#.to_string(), r#"{"video_id":"b"}"#.to_string()],
            "insertion order is stable"
        );

        d.remove_local_playlist_track(id, "a").unwrap();
        assert!(d.add_local_playlist_track(id, "a", r#"{"video_id":"a"}"#, Some(0)).unwrap());
        assert!(d.local_playlist_track_json(id)[0].contains("\"a\""), "back in its place");
        d.remove_local_playlist_track(id, "b").unwrap();
        assert!(d.add_local_playlist_track(id, "b", r#"{"video_id":"b"}"#, Some(9)).unwrap());
        assert!(d.local_playlist_track_json(id)[1].contains("\"b\""));

        d.set_playlist_tracks("VLACCOUNT", &["a".into()]);
        let before = d.playlist_memberships();
        assert!(before["a"].contains(&id.to_string()));
        assert!(before["a"].contains(&"VLACCOUNT".to_string()));

        d.clear_playlist_index();
        let after = d.playlist_memberships();
        assert_eq!(
            after["a"],
            vec![id.to_string()],
            "sign-out/account reset clears only the YouTube-derived index"
        );

        d.rename_local_playlist(id, "Renamed").unwrap();
        assert_eq!(d.local_playlist(id).unwrap().title, "Renamed");
        d.remove_local_playlist_track(id, "a").unwrap();
        assert_eq!(d.local_playlist_track_json(id), vec![r#"{"video_id":"b"}"#.to_string()]);
        d.delete_local_playlist(id).unwrap();
        assert!(d.local_playlist(id).is_none());
        assert!(!d.playlist_memberships().contains_key("b"));
    }

    #[test]
    fn device_playlist_thumbnails_extract_in_order_and_skip_missing() {
        let d = db();
        let id = "DUSKYTUNES_LOCAL_PLAYLIST:art";
        d.create_local_playlist(id, "Art mix").unwrap();
        d.add_local_playlist_track(
            id,
            "a",
            r#"{"video_id":"a","thumbnail":"https://img/a"}"#,
            None,
        )
        .unwrap();
        d.add_local_playlist_track(id, "b", r#"{"video_id":"b"}"#, None).unwrap();
        d.add_local_playlist_track(
            id,
            "c",
            r#"{"video_id":"c","thumbnail":"https://img/c"}"#,
            None,
        )
        .unwrap();
        assert_eq!(
            d.local_playlist_track_thumbnails(id),
            vec!["https://img/a".to_string(), "https://img/c".to_string()],
            "json_extract pulls thumbnails in playlist order and drops tracks without one"
        );
    }

    #[test]
    fn opening_the_db_clears_local_files_out_of_on_repeat() {
        let path = std::env::temp_dir().join("duskytunes-plays-purge-test.sqlite");
        std::fs::remove_file(&path).ok();
        {
            let d = Db::open(&path).unwrap();
            let mode: String =
                d.0.lock().query_row("PRAGMA journal_mode", [], |r| r.get(0)).unwrap();
            assert_eq!(mode, "wal");
            d.record_play("LOCAL:/music/a.mp3", "{\"local\":1}", 1_000, 10_000);
            d.record_play("dQw4w9WgXcQ", "{\"yt\":1}", 1_000, 10_000);
            assert_eq!(d.top_plays(0, 20).len(), 2, "both were recorded");
        }
        let d = Db::open(&path).unwrap();
        assert_eq!(
            d.top_plays(0, 20),
            vec![("{\"yt\":1}".to_string(), 1)],
            "only the YouTube play survives"
        );
        drop(d);
        std::fs::remove_file(&path).ok();
    }

    fn cached(url: &str, expires_at: i64) -> CachedStream {
        CachedStream {
            url: url.to_owned(),
            itag: 251,
            expires_at,
            loudness_db: None,
            is_video: None,
            ping_url: None,
            ping_client: None,
        }
    }

    #[test]
    fn put_stream_drops_entries_that_have_already_expired() {
        let d = db();
        d.put_stream("stale", &cached("https://x/1", 1_000), 900);
        d.put_stream("live", &cached("https://x/2", 9_000), 900);
        assert!(d.get_stream("stale", 900).is_some(), "not expired yet at t=900");

        d.put_stream("fresh", &cached("https://x/3", 8_000), 2_000);
        assert!(d.get_stream("stale", 2_000).is_none());
        assert!(d.get_stream("live", 2_000).is_some(), "unexpired rows survive the sweep");
        assert!(d.get_stream("fresh", 2_000).is_some(), "the row just written survives it");
    }

    #[test]
    fn put_stream_round_trips_metadata() {
        let d = db();
        let mut mv = cached("https://x/1", 9_000);
        mv.is_video = Some(true);
        mv.ping_url = Some("https://s.youtube.com/api/stats/playback".into());
        mv.ping_client = Some("ANDROID_VR_1_65_10".into());
        let mut song = cached("https://x/2", 9_000);
        song.is_video = Some(false);
        d.put_stream("mv", &mv, 900);
        d.put_stream("song", &song, 900);
        d.put_stream("unknown", &cached("https://x/3", 9_000), 900);
        let got = d.get_stream("mv", 900).unwrap();
        assert_eq!(got.is_video, Some(true));
        assert_eq!(got.ping_client.as_deref(), Some("ANDROID_VR_1_65_10"));
        assert!(got.ping_url.is_some());
        assert_eq!(d.get_stream("song", 900).unwrap().is_video, Some(false));
        assert_eq!(d.get_stream("unknown", 900).unwrap().is_video, None);
    }

    #[test]
    fn record_play_prunes_outside_the_window() {
        let d = db();
        d.record_play("stale", "{}", 1_000, 60);
        d.record_play("fresh", "{}", 5_000, 60);
        assert_eq!(d.top_plays(0, 20), vec![("{}".to_string(), 1)]);
    }

    #[test]
    fn auth_identity_projections_are_updated_and_cleared_together() {
        let d = db();
        d.set_auth_identity(
            "SAPISID=cookie-a",
            r#"{"data_sync_id":"channel-a"}"#,
            Some("channel-a"),
            r#"{"name":"Channel A"}"#,
        )
        .unwrap();
        assert_eq!(d.get_setting("data_sync_id").as_deref(), Some("channel-a"));
        assert_eq!(
            d.get_setting("selected_identity_json").as_deref(),
            Some(r#"{"data_sync_id":"channel-a"}"#)
        );
        assert_eq!(d.get_setting("account_json").as_deref(), Some(r#"{"name":"Channel A"}"#));
        assert_eq!(d.get_setting("session_cookie").as_deref(), Some("SAPISID=cookie-a"));

        d.set_pending_auth_selection("SAPISID=cookie-b").unwrap();
        assert_eq!(d.get_setting("session_cookie").as_deref(), Some("SAPISID=cookie-b"));
        assert_eq!(d.get_setting("selected_identity_json"), None);
        assert_eq!(d.get_setting("data_sync_id"), None);
        assert_eq!(d.get_setting("account_json"), None);
        assert_eq!(d.get_setting("account_selection_pending").as_deref(), Some("true"));

        d.set_auth_identity(
            "SAPISID=cookie-b",
            r#"{"data_sync_id":null}"#,
            None,
            r#"{"name":"Single channel"}"#,
        )
        .unwrap();
        assert_eq!(d.get_setting("data_sync_id"), None, "a stale delegated id must be deleted");
        assert_eq!(d.get_setting("account_selection_pending"), None);

        d.clear_auth_identity().unwrap();
        assert_eq!(d.get_setting("selected_identity_json"), None);
        assert_eq!(d.get_setting("data_sync_id"), None);
        assert_eq!(d.get_setting("account_json"), None);
    }
}
