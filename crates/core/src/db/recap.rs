//! What was listened to and for how long, and the recap of a week, a month or a year made from it.
//! It never leaves this computer.

use super::{now_secs, Db};
use innertube::SongItem;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::Instant;

const TOP: usize = 10;
const WEEK: i64 = 7 * 24 * 60 * 60;
const SAVE_EVERY: f64 = 15.0;

/// Counts how long the playing song was really heard. Pauses and jumps do not count.
#[derive(Default)]
pub struct Ear {
    play: (String, String),
    last: Option<(Instant, f64)>,
    secs: f64,
    /// The row of this play, once enough was heard, and the seconds in it.
    row: Option<(i64, i64)>,
}

#[derive(Debug, PartialEq)]
pub enum Heard {
    Nothing,
    /// Enough for a play.
    Play(i64),
    /// This row has this many seconds by now.
    More(i64, i64),
}

impl Ear {
    /// Another play begins. Gives back what the last one still has to save.
    pub fn turn(&mut self, cpn: &str, song: &str) -> Heard {
        if self.play.0 == cpn && self.play.1 == song {
            return Heard::Nothing;
        }
        let left = self.rest();
        *self = Ear { play: (cpn.into(), song.into()), ..Ear::default() };
        left
    }
    pub fn hear(&mut self, now: Instant, pos: f64, speed: f64, length: f64) -> Heard {
        if let Some((then, before)) = self.last.replace((now, pos)) {
            let took = now.duration_since(then).as_secs_f64();
            let moved = (pos - before) / speed.max(0.1);
            if moved > 0.0 && took < 5.0 {
                self.secs += took.min(moved);
            }
        }
        let enough = if length > 1.0 { (length / speed.max(0.1) / 2.0).min(30.0) } else { 30.0 };
        match self.row {
            None if self.secs >= enough => Heard::Play(self.secs.round() as i64),
            Some((_, saved)) if self.secs - saved as f64 >= SAVE_EVERY => self.rest(),
            _ => Heard::Nothing,
        }
    }
    pub fn rest(&mut self) -> Heard {
        let secs = self.secs.round() as i64;
        match &mut self.row {
            Some((row, saved)) if *saved < secs => {
                *saved = secs;
                Heard::More(*row, secs)
            }
            _ => Heard::Nothing,
        }
    }
    pub fn saved_as(&mut self, row: i64, secs: i64) {
        self.row = Some((row, secs));
    }
}

/// `4:05` in seconds.
pub fn clock_secs(raw: &str) -> Option<i64> {
    raw.split(':').try_fold(0i64, |t, part| t.checked_mul(60)?.checked_add(part.parse().ok()?))
}

/// The song without what the queue or a playlist had written on it.
pub fn plain_song(s: SongItem) -> SongItem {
    SongItem {
        queued: false,
        queued_end: false,
        queued_from: None,
        queued_by: None,
        autoplay: false,
        set_video_id: None,
        added_by: None,
        added_by_avatar: None,
        ..s
    }
}

/// Makes the tables. The month of plays that On Repeat already had is the start of the recap.
pub(super) fn prepare(conn: &mut Connection) -> rusqlite::Result<()> {
    let old: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = 'listens')",
        [],
        |r| r.get(0),
    )?;
    if old {
        return Ok(());
    }
    let tx = conn.transaction()?;
    tx.execute_batch(
        "CREATE TABLE listens (
             id       INTEGER PRIMARY KEY,
             video_id TEXT NOT NULL,
             at       INTEGER NOT NULL,
             secs     INTEGER NOT NULL
         );
         CREATE INDEX listens_at ON listens(at);
         CREATE TABLE listened_songs (
             video_id  TEXT PRIMARY KEY,
             song_json TEXT NOT NULL
         ) WITHOUT ROWID;",
    )?;
    let plays: Vec<(String, i64, String)> = tx
        .prepare("SELECT video_id, played_at, song_json FROM plays ORDER BY played_at")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .flatten()
        .collect();
    for (id, at, song) in plays {
        let length = serde_json::from_str::<SongItem>(&song).ok().and_then(|s| s.duration);
        let secs = length.as_deref().and_then(clock_secs).unwrap_or(180);
        write(&tx, &id, &song, at, secs)?;
    }
    tx.commit()
}

fn write(conn: &Connection, id: &str, song: &str, at: i64, secs: i64) -> rusqlite::Result<i64> {
    conn.prepare_cached(
        "INSERT OR REPLACE INTO listened_songs(video_id, song_json) VALUES(?1, ?2)",
    )?
    .execute([id, song])?;
    conn.prepare_cached("INSERT INTO listens(video_id, at, secs) VALUES(?1, ?2, ?3)")?
        .execute(params![id, at, secs])?;
    Ok(conn.last_insert_rowid())
}

struct Listen {
    id: String,
    secs: i64,
    /// `2026-12-26`
    day: String,
    hour: usize,
}

#[derive(Default)]
struct Tally {
    plays: i64,
    secs: i64,
    /// Newest listen first in line when two are even.
    last: usize,
}

/// The piece of the date that names the period, as SQLite writes it.
fn shape(period: &str) -> &'static str {
    if period.len() == 4 {
        "%Y"
    } else {
        "%Y-%m"
    }
}

/// The month or year before this one.
fn before(period: &str) -> Option<String> {
    let year: i32 = period.get(..4)?.parse().ok()?;
    match period.get(5..) {
        None => Some(format!("{:04}", year - 1)),
        Some(m) => match m.parse::<u32>().ok()? {
            1 => Some(format!("{:04}-12", year - 1)),
            m => Some(format!("{year:04}-{:02}", m - 1)),
        },
    }
}

fn tops<K: Ord + Clone>(of: &HashMap<K, Tally>) -> Vec<(K, i64, i64)> {
    let mut all: Vec<_> = of.iter().collect();
    all.sort_by(|a, b| {
        (b.1.plays, b.1.secs, b.1.last).cmp(&(a.1.plays, a.1.secs, a.1.last)).then(a.0.cmp(b.0))
    });
    all.into_iter().take(TOP).map(|(k, t)| (k.clone(), t.plays, t.secs)).collect()
}

/// The longest run of days in a row.
fn streak(days: &BTreeSet<i64>) -> usize {
    let (mut best, mut run, mut last) = (0, 0, None);
    for d in days {
        run = if last == Some(d - 1) { run + 1 } else { 1 };
        best = best.max(run);
        last = Some(*d);
    }
    best
}

impl Db {
    /// Another play. Returns its row, which grows while the song plays on.
    pub fn add_listen(&self, song: &SongItem, at: i64, secs: i64) -> Option<i64> {
        let text = serde_json::to_string(&plain_song(song.clone())).ok()?;
        write(&self.0.lock(), &song.video_id, &text, at, secs).ok()
    }
    pub fn grow_listen(&self, row: i64, secs: i64) {
        let conn = self.0.lock();
        let _ = conn.execute("UPDATE listens SET secs = ?2 WHERE id = ?1", [row, secs]);
    }
    /// Everything ever listened to, On Repeat included.
    pub fn forget_listens(&self) -> rusqlite::Result<()> {
        let mut conn = self.0.lock();
        let tx = conn.transaction()?;
        for table in ["listens", "listened_songs", "plays"] {
            tx.execute(&format!("DELETE FROM {table}"), [])?;
        }
        tx.commit()
    }

    fn listens(&self, period: &str) -> rusqlite::Result<Vec<Listen>> {
        let conn = self.0.lock();
        let pick = "SELECT video_id, secs, strftime('%Y-%m-%d', at, 'unixepoch', 'localtime'),
                    CAST(strftime('%H', at, 'unixepoch', 'localtime') AS INTEGER) FROM listens";
        let row = |r: &rusqlite::Row<'_>| {
            Ok(Listen {
                id: r.get(0)?,
                secs: r.get(1)?,
                day: r.get(2)?,
                hour: r.get::<_, i64>(3)?.clamp(0, 23) as usize,
            })
        };
        if period == "week" {
            let mut find = conn.prepare(&format!("{pick} WHERE at >= ?1 ORDER BY at"))?;
            let rows = find.query_map([now_secs() - WEEK], row)?;
            return rows.collect();
        }
        let when = "strftime(?1, at, 'unixepoch', 'localtime') = ?2";
        let mut find = conn.prepare(&format!("{pick} WHERE {when} ORDER BY at"))?;
        let rows = find.query_map([shape(period), period], row)?;
        rows.collect()
    }

    fn listened_song(&self, id: &str) -> Option<SongItem> {
        let conn = self.0.lock();
        let sql = "SELECT song_json FROM listened_songs WHERE video_id = ?1";
        let text: String = conn.prepare_cached(sql).ok()?.query_row([id], |r| r.get(0)).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// `period` is `week`, a month like `2026-12` or a year like `2026`.
    pub fn recap(&self, period: &str) -> rusqlite::Result<Value> {
        let all = self.listens(period)?;
        let (mut songs, mut artists) = (HashMap::new(), HashMap::new());
        let mut known: HashMap<&str, Option<SongItem>> = HashMap::new();
        // By name, so an artist is the same one on YouTube and on Spotify.
        let mut faces: HashMap<String, (String, Option<String>, Option<String>)> = HashMap::new();
        let mut hours = [0i64; 24];
        let mut days: BTreeMap<&str, i64> = BTreeMap::new();
        let add = |t: &mut Tally, l: &Listen, n: usize| {
            t.plays += 1;
            t.secs += l.secs;
            t.last = n;
        };
        for (n, l) in all.iter().enumerate() {
            hours[l.hour] += l.secs;
            *days.entry(&l.day).or_default() += l.secs;
            add(songs.entry(l.id.as_str()).or_insert_with(Tally::default), l, n);
            let song = known.entry(&l.id).or_insert_with(|| self.listened_song(&l.id));
            let Some(song) = song else { continue };
            let linked = song.artist_runs.iter().filter(|r| r.id.is_some());
            let mut names: Vec<(&str, Option<String>)> =
                linked.map(|r| (r.text.trim(), r.id.clone())).collect();
            if names.is_empty() {
                names.push((song.artists.trim(), song.artist_id.clone()));
            }
            let mut told = BTreeSet::new();
            for (name, id) in names.into_iter().filter(|n| !n.0.is_empty()) {
                let key = name.to_lowercase();
                if !told.insert(key.clone()) {
                    continue;
                }
                add(artists.entry(key.clone()).or_insert_with(Tally::default), l, n);
                let face = faces.entry(key).or_insert_with(|| (name.to_string(), None, None));
                face.1 = face.1.take().or(id);
                face.2 = face.2.take().or_else(|| song.thumbnail.clone());
            }
        }
        let secs: i64 = all.iter().map(|l| l.secs).sum();
        let top_songs: Vec<Value> = tops(&songs)
            .into_iter()
            .filter_map(|(id, plays, secs)| {
                let song = known.get(id)?.as_ref()?;
                Some(json!({ "song": song, "plays": plays, "secs": secs }))
            })
            .collect();
        let top_artists: Vec<Value> = tops(&artists)
            .into_iter()
            .map(|(key, plays, secs)| {
                let (name, id, picture) = &faces[&key];
                json!({ "name": name, "id": id, "picture": picture, "plays": plays, "secs": secs })
            })
            .collect();

        let conn = self.0.lock();
        let day_no = |d: &str| {
            conn.query_row("SELECT CAST(julianday(?1) AS INTEGER)", [d], |r| r.get(0)).ok()
        };
        let run = streak(&days.keys().filter_map(|d| day_no(d)).collect());
        // New songs mean nothing in the first period there is.
        let new: Option<i64> = conn
            .query_row(
                "WITH firsts AS (SELECT MIN(at) AS at FROM listens GROUP BY video_id)
                 SELECT CASE WHEN (SELECT strftime(?1, MIN(at), 'unixepoch', 'localtime')
                                   FROM listens) < ?2 THEN COUNT(*) END
                 FROM firsts WHERE strftime(?1, at, 'unixepoch', 'localtime') = ?2",
                [shape(period), period],
                |r| r.get(0),
            )
            .unwrap_or(None);
        let past: Option<i64> = before(period).and_then(|b| {
            let sql = "SELECT SUM(secs) FROM listens
                       WHERE strftime(?1, at, 'unixepoch', 'localtime') = ?2";
            conn.query_row(sql, [shape(period), &b], |r| r.get(0)).ok().flatten()
        });
        let months: Vec<String> = conn
            .prepare(
                "SELECT DISTINCT strftime('%Y-%m', at, 'unixepoch', 'localtime') AS month
                 FROM listens ORDER BY month DESC",
            )?
            .query_map([], |r| r.get(0))?
            .flatten()
            .collect();
        let today: String = conn.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))?;
        Ok(json!({
            "period": period,
            "today": today,
            "plays": all.len(),
            "secs": secs,
            "songs": songs.len(),
            "artists": artists.len(),
            "topSongs": top_songs,
            "topArtists": top_artists,
            "hours": hours,
            "days": days.iter().map(|(d, s)| json!([d, s])).collect::<Vec<_>>(),
            "streak": run,
            "newSongs": new,
            "before": past,
            "months": months,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use innertube::models::metadata::ArtistRun;
    use std::time::Duration;

    fn db() -> Db {
        Db::open(std::path::Path::new(":memory:")).unwrap()
    }
    fn song(id: &str, artists: &[&str]) -> SongItem {
        SongItem {
            video_id: id.into(),
            title: id.to_uppercase(),
            artists: artists.join(" & "),
            artist_runs: artists
                .iter()
                .map(|a| ArtistRun { text: a.to_string(), id: Some(format!("UC{a}")) })
                .collect(),
            queued: true,
            ..SongItem::default()
        }
    }
    /// Noon in the middle of the month, so the time zone of the computer does not matter.
    fn on(db: &Db, day: &str) -> i64 {
        let sql = "SELECT CAST(strftime('%s', ?1 || ' 12:00', 'utc') AS INTEGER)";
        db.0.lock().query_row(sql, [day], |r| r.get(0)).unwrap()
    }

    #[test]
    fn only_what_was_heard_counts() {
        let start = Instant::now();
        let at = |s: f64| start + Duration::from_secs_f64(s);
        let mut ear = Ear::default();
        assert_eq!(ear.turn("a", "song"), Heard::Nothing);
        for s in 0..30 {
            assert_eq!(ear.hear(at(s as f64), s as f64, 1.0, 200.0), Heard::Nothing);
        }
        // A pause of a minute, then a jump forward.
        assert_eq!(ear.hear(at(89.0), 29.2, 1.0, 200.0), Heard::Nothing);
        assert_eq!(ear.hear(at(89.5), 150.0, 1.0, 200.0), Heard::Nothing);
        assert_eq!(ear.hear(at(90.5), 151.0, 1.0, 200.0), Heard::Play(31));
        ear.saved_as(7, 31);
        assert_eq!(ear.hear(at(92.5), 153.0, 1.0, 200.0), Heard::Nothing);
        // Going back does not take anything away.
        assert_eq!(ear.hear(at(93.0), 10.0, 1.0, 200.0), Heard::Nothing);
        assert_eq!(ear.turn("b", "song"), Heard::More(7, 33));
        assert_eq!(ear.turn("b", "song"), Heard::Nothing);
        // Twice as fast is half the time.
        for s in 0..=10 {
            ear.hear(at(100.0 + s as f64), 2.0 * s as f64, 2.0, 200.0);
        }
        assert!((ear.secs - 10.0).abs() < 0.01, "{}", ear.secs);
    }

    #[test]
    fn a_month_is_added_up() {
        let db = db();
        let (a, b) = (song("a", &["One"]), song("b", &["one", "Two"]));
        db.add_listen(&a, on(&db, "2026-10-15"), 600);
        for day in ["2026-11-14", "2026-11-15", "2026-11-16", "2026-11-20"] {
            db.add_listen(&b, on(&db, day), 100);
        }
        let row = db.add_listen(&a, on(&db, "2026-11-20"), 30).unwrap();
        db.grow_listen(row, 200);

        let r = db.recap("2026-11").unwrap();
        assert_eq!((&r["plays"], &r["secs"], &r["songs"]), (&json!(5), &json!(600), &json!(2)));
        assert_eq!(r["topSongs"][0]["song"]["video_id"], "b");
        assert_eq!(r["topSongs"][0]["song"]["queued"], false, "the queue's marks are gone");
        assert_eq!(r["topSongs"][1]["secs"], 200);
        // The same artist, however the name is written.
        assert_eq!((&r["artists"], &r["topArtists"][0]["plays"]), (&json!(2), &json!(5)));
        assert_eq!(r["hours"][12], 600);
        assert_eq!(r["days"][3], json!(["2026-11-20", 300]));
        assert_eq!((&r["streak"], &r["newSongs"]), (&json!(3), &json!(1)));
        assert_eq!(r["before"], 600);
        assert_eq!(r["months"], json!(["2026-11", "2026-10"]));

        let first = db.recap("2026-10").unwrap();
        assert_eq!((&first["newSongs"], &first["before"]), (&Value::Null, &Value::Null));
        assert_eq!(db.recap("2026").unwrap()["secs"], 1200);
        let none = db.recap("2025-01").unwrap();
        assert_eq!((&none["plays"], &none["topSongs"]), (&json!(0), &json!([])));

        db.forget_listens().unwrap();
        assert_eq!(db.recap("2026").unwrap()["months"], json!([]));
    }

    #[test]
    fn the_plays_from_before_are_kept() {
        let dir = std::env::temp_dir().join(format!("dt-recap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.db");
        {
            let db = Db::open(&path).unwrap();
            let conn = db.0.lock();
            conn.execute_batch("DROP TABLE listens; DROP TABLE listened_songs;").unwrap();
            let s = SongItem { duration: Some("3:20".into()), ..song("a", &["One"]) };
            conn.execute(
                "INSERT INTO plays(video_id, played_at, song_json) VALUES('a', ?1, ?2)",
                params![now_secs(), serde_json::to_string(&s).unwrap()],
            )
            .unwrap();
        }
        for _ in 0..2 {
            let r = Db::open(&path).unwrap().recap("week").unwrap();
            assert_eq!((&r["plays"], &r["secs"]), (&json!(1), &json!(200)));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn small_sums() {
        assert_eq!(
            (clock_secs("4:05"), clock_secs("1:00:01"), clock_secs("x")),
            (Some(245), Some(3601), None)
        );
        assert_eq!(before("2026-01").as_deref(), Some("2025-12"));
        assert_eq!(before("2026-11").as_deref(), Some("2026-10"));
        assert_eq!((before("2026").as_deref(), before("week")), (Some("2025"), None));
        assert_eq!(streak(&[1, 2, 3, 7, 8].into()), 3);
        assert_eq!(streak(&BTreeSet::new()), 0);
    }
}
