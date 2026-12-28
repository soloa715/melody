//! SQLite storage for the library, playlists, play history and settings.

use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Track {
    pub id: String,
    /// Where the track comes from: "local" for now, more sources later.
    pub source: String,
    /// File path for local tracks, URL for remote ones.
    pub uri: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: Option<String>,
    pub duration: f64,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub year: Option<i32>,
    pub genre: Option<String>,
    /// File name of cached cover art, served by the local media server.
    pub art: Option<String>,
    pub date_added: i64,
    pub play_count: i64,
    pub last_played: Option<i64>,
    pub favorite: bool,
    /// Source-specific data (radio station id, podcast feed URL, …).
    pub extra: Option<String>,
    /// ReplayGain adjustments in dB, from tags or the server.
    #[serde(default)]
    pub track_gain: Option<f64>,
    #[serde(default)]
    pub album_gain: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Album {
    pub name: String,
    pub artist: String,
    pub year: Option<i32>,
    pub track_count: i64,
    pub art: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Artist {
    pub name: String,
    pub album_count: i64,
    pub track_count: i64,
    pub art: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub track_count: i64,
    /// The cover of its first song that has one.
    #[serde(default)]
    pub art: Option<String>,
}

/// A name with a play count, for recap charts.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Count {
    pub name: String,
    pub detail: String,
    pub plays: i64,
    pub art: Option<String>,
}

/// Listening summary for a period.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Recap {
    pub plays: i64,
    pub seconds: f64,
    pub tracks: i64,
    pub artists: i64,
    pub top_tracks: Vec<(Track, i64)>,
    pub top_artists: Vec<Count>,
    pub top_albums: Vec<Count>,
    pub top_genres: Vec<Count>,
    /// Plays per hour of the day (local time is applied by the frontend via `utc_offset`).
    pub by_hour: Vec<i64>,
    pub first_play: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Stats {
    pub tracks: i64,
    pub albums: i64,
    pub artists: i64,
    pub total_duration: f64,
    pub total_plays: i64,
}

const TRACK_COLS: &str = "id, source, uri, title, artist, album, album_artist, duration, \
    track_number, disc_number, year, genre, art, date_added, play_count, last_played, favorite, extra, \
    track_gain, album_gain";

fn track_from_row(r: &Row) -> rusqlite::Result<Track> {
    Ok(Track {
        id: r.get(0)?,
        source: r.get(1)?,
        uri: r.get(2)?,
        title: r.get(3)?,
        artist: r.get(4)?,
        album: r.get(5)?,
        album_artist: r.get(6)?,
        duration: r.get(7)?,
        track_number: r.get(8)?,
        disc_number: r.get(9)?,
        year: r.get(10)?,
        genre: r.get(11)?,
        art: r.get(12)?,
        date_added: r.get(13)?,
        play_count: r.get(14)?,
        last_played: r.get(15)?,
        favorite: r.get::<_, i64>(16)? != 0,
        extra: r.get(17)?,
        track_gain: r.get(18)?,
        album_gain: r.get(19)?,
    })
}

pub struct Db {
    pub conn: Connection,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        Self::init(conn)
    }

    #[cfg(test)]
    pub fn memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;
            CREATE TABLE IF NOT EXISTS tracks (
                id TEXT PRIMARY KEY,
                source TEXT NOT NULL DEFAULT 'local',
                uri TEXT NOT NULL UNIQUE,
                title TEXT NOT NULL,
                artist TEXT NOT NULL,
                album TEXT NOT NULL,
                album_artist TEXT,
                duration REAL NOT NULL DEFAULT 0,
                track_number INTEGER,
                disc_number INTEGER,
                year INTEGER,
                genre TEXT,
                art TEXT,
                mtime INTEGER NOT NULL DEFAULT 0,
                size INTEGER NOT NULL DEFAULT 0,
                date_added INTEGER NOT NULL,
                play_count INTEGER NOT NULL DEFAULT 0,
                last_played INTEGER,
                favorite INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_tracks_artist ON tracks(artist);
            CREATE INDEX IF NOT EXISTS idx_tracks_album ON tracks(album);
            CREATE TABLE IF NOT EXISTS folders (path TEXT PRIMARY KEY);
            CREATE TABLE IF NOT EXISTS playlists (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS playlist_tracks (
                playlist_id TEXT NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
                position INTEGER NOT NULL,
                track_id TEXT NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                PRIMARY KEY (playlist_id, position)
            );
            CREATE TABLE IF NOT EXISTS plays (
                track_id TEXT NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                played_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS kv (key TEXT PRIMARY KEY, value TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS servers (
                id TEXT PRIMARY KEY,
                kind TEXT NOT NULL,
                name TEXT NOT NULL,
                url TEXT NOT NULL,
                username TEXT NOT NULL,
                token TEXT NOT NULL,
                extra TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS smart_playlists (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                rules TEXT NOT NULL
            );
            -- Changes other devices need to hear about: favourites switched on or off
            -- and deleted playlists, with when they happened.
            CREATE TABLE IF NOT EXISTS sync_marks (
                kind TEXT NOT NULL,
                key TEXT NOT NULL,
                value TEXT NOT NULL,
                at INTEGER NOT NULL,
                PRIMARY KEY (kind, key)
            );
            CREATE INDEX IF NOT EXISTS idx_plays_track ON plays(track_id, played_at);
            CREATE TABLE IF NOT EXISTS podcasts (
                feed_url TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                author TEXT NOT NULL,
                art TEXT,
                added_at INTEGER NOT NULL
            );
            "#,
        )?;
        // Columns added after the first release.
        let has = |col: &str| -> Result<bool> {
            Ok(conn
                .prepare("SELECT 1 FROM pragma_table_info('tracks') WHERE name = ?")?
                .exists([col])?)
        };
        if !has("extra")? {
            conn.execute("ALTER TABLE tracks ADD COLUMN extra TEXT", [])?;
        }
        if !has("track_gain")? {
            conn.execute_batch(
                "ALTER TABLE tracks ADD COLUMN track_gain REAL;
                 ALTER TABLE tracks ADD COLUMN album_gain REAL;
                 -- Re-read local files on the next scan to pick up ReplayGain tags.
                 UPDATE tracks SET mtime = 0 WHERE source = 'local';",
            )?;
        }
        Ok(Self { conn })
    }

    // ---------- folders ----------

    pub fn folders(&self) -> Result<Vec<String>> {
        let mut st = self
            .conn
            .prepare("SELECT path FROM folders ORDER BY path")?;
        let rows = st.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_folder(&self, path: &str) -> Result<()> {
        self.conn
            .execute("INSERT OR IGNORE INTO folders(path) VALUES (?)", [path])?;
        Ok(())
    }

    /// Removes a folder and every track that lived under it.
    pub fn remove_folder(&self, path: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM folders WHERE path = ?", [path])?;
        let prefix = format!(
            "{}{}",
            path.trim_end_matches(['/', '\\']),
            std::path::MAIN_SEPARATOR
        );
        self.conn.execute(
            "DELETE FROM tracks WHERE source = 'local' AND substr(uri, 1, length(?1)) = ?1",
            [prefix],
        )?;
        Ok(())
    }

    // ---------- tracks ----------

    /// Returns (mtime, size) for a known local file, used to skip unchanged files on rescan.
    pub fn file_stamp(&self, uri: &str) -> Result<Option<(i64, i64)>> {
        Ok(self
            .conn
            .query_row("SELECT mtime, size FROM tracks WHERE uri = ?", [uri], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?)
    }

    pub fn upsert_track(&self, t: &Track, mtime: i64, size: i64) -> Result<()> {
        self.conn.execute(
            "INSERT INTO tracks (id, source, uri, title, artist, album, album_artist, duration,
                track_number, disc_number, year, genre, art, mtime, size, date_added, extra,
                track_gain, album_gain)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19)
             ON CONFLICT(uri) DO UPDATE SET
                title=excluded.title, artist=excluded.artist, album=excluded.album,
                album_artist=excluded.album_artist, duration=excluded.duration,
                track_number=excluded.track_number, disc_number=excluded.disc_number,
                year=excluded.year, genre=excluded.genre, art=excluded.art,
                mtime=excluded.mtime, size=excluded.size, extra=excluded.extra,
                track_gain=excluded.track_gain, album_gain=excluded.album_gain",
            params![
                t.id,
                t.source,
                t.uri,
                t.title,
                t.artist,
                t.album,
                t.album_artist,
                t.duration,
                t.track_number,
                t.disc_number,
                t.year,
                t.genre,
                t.art,
                mtime,
                size,
                t.date_added,
                t.extra,
                t.track_gain,
                t.album_gain
            ],
        )?;
        Ok(())
    }

    pub fn local_uris(&self) -> Result<Vec<String>> {
        let mut st = self
            .conn
            .prepare("SELECT uri FROM tracks WHERE source = 'local'")?;
        let rows = st.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn delete_by_uri(&self, uri: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM tracks WHERE uri = ?", [uri])?;
        Ok(())
    }

    fn query_tracks<P: rusqlite::Params>(&self, sql_tail: &str, p: P) -> Result<Vec<Track>> {
        let sql = format!("SELECT {TRACK_COLS} FROM tracks {sql_tail}");
        let mut st = self.conn.prepare(&sql)?;
        let rows = st.query_map(p, track_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn tracks(&self) -> Result<Vec<Track>> {
        self.query_tracks(
            "WHERE source NOT IN ('radio', 'podcast')
             ORDER BY artist COLLATE NOCASE, album COLLATE NOCASE, disc_number, track_number, title",
            [],
        )
    }

    pub fn track(&self, id: &str) -> Result<Option<Track>> {
        Ok(self.query_tracks("WHERE id = ?", [id])?.into_iter().next())
    }

    pub fn search(&self, q: &str) -> Result<Vec<Track>> {
        let like = format!("%{}%", q.replace('%', "\\%").replace('_', "\\_"));
        self.query_tracks(
            "WHERE source NOT IN ('radio', 'podcast') AND (title LIKE ?1 ESCAPE '\\' OR artist LIKE ?1 ESCAPE '\\'
                OR album LIKE ?1 ESCAPE '\\' OR genre LIKE ?1 ESCAPE '\\')
             ORDER BY play_count DESC, title COLLATE NOCASE LIMIT 500",
            [like],
        )
    }

    /// Albums, with the same album from different sources merged (see names.rs).
    pub fn albums(&self) -> Result<Vec<Album>> {
        Ok(crate::names::albums(&self.tracks()?))
    }

    pub fn album_tracks(&self, album: &str, artist: &str) -> Result<Vec<Track>> {
        let mut t: Vec<Track> = self
            .tracks()?
            .into_iter()
            .filter(|t| crate::names::is_on(t, album, artist))
            .collect();
        t.sort_by(|a, b| {
            (a.disc_number, a.track_number)
                .cmp(&(b.disc_number, b.track_number))
                .then_with(|| a.title.cmp(&b.title))
        });
        Ok(t)
    }

    /// Artists, with the same artist from different sources merged (see names.rs).
    pub fn artists(&self) -> Result<Vec<Artist>> {
        Ok(crate::names::artists(&self.tracks()?))
    }

    pub fn artist_tracks(&self, artist: &str) -> Result<Vec<Track>> {
        let mut t: Vec<Track> = self
            .tracks()?
            .into_iter()
            .filter(|t| crate::names::is_by(t, artist))
            .collect();
        t.sort_by(|a, b| {
            a.year
                .cmp(&b.year)
                .then_with(|| a.album.to_lowercase().cmp(&b.album.to_lowercase()))
                .then((a.disc_number, a.track_number).cmp(&(b.disc_number, b.track_number)))
        });
        Ok(t)
    }

    pub fn recently_added(&self, limit: i64) -> Result<Vec<Track>> {
        self.query_tracks(
            "ORDER BY date_added DESC, album, track_number LIMIT ?",
            [limit],
        )
    }

    pub fn recently_played(&self, limit: i64) -> Result<Vec<Track>> {
        self.query_tracks(
            "WHERE last_played IS NOT NULL ORDER BY last_played DESC LIMIT ?",
            [limit],
        )
    }

    pub fn most_played(&self, limit: i64) -> Result<Vec<Track>> {
        self.query_tracks(
            "WHERE play_count > 0 ORDER BY play_count DESC, last_played DESC LIMIT ?",
            [limit],
        )
    }

    pub fn favorites(&self) -> Result<Vec<Track>> {
        self.query_tracks(
            "WHERE favorite = 1 ORDER BY artist COLLATE NOCASE, title",
            [],
        )
    }

    pub fn set_favorite(&self, id: &str, fav: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET favorite = ? WHERE id = ?",
            params![fav as i64, id],
        )?;
        if let Some(t) = self.track(id)? {
            self.set_mark(
                "fav",
                &crate::sync::track_ref(&t),
                if fav { "1" } else { "0" },
                now(),
            )?;
        }
        Ok(())
    }

    // ---------- sync marks ----------

    pub fn set_mark(&self, kind: &str, key: &str, value: &str, at: i64) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO sync_marks(kind, key, value, at) VALUES (?, ?, ?, ?)",
            params![kind, key, value, at],
        )?;
        Ok(())
    }

    /// (key, value, at) of every mark of one kind.
    pub fn marks(&self, kind: &str) -> Result<Vec<(String, String, i64)>> {
        let mut st = self
            .conn
            .prepare("SELECT key, value, at FROM sync_marks WHERE kind = ?")?;
        let rows = st.query_map([kind], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn record_play(&self, id: &str) -> Result<()> {
        let ts = now();
        self.conn.execute(
            "UPDATE tracks SET play_count = play_count + 1, last_played = ? WHERE id = ?",
            params![ts, id],
        )?;
        self.conn.execute(
            "INSERT INTO plays(track_id, played_at) SELECT id, ? FROM tracks WHERE id = ?",
            params![ts, id],
        )?;
        Ok(())
    }

    pub fn stats(&self) -> Result<Stats> {
        Ok(self.conn.query_row(
            "SELECT COUNT(*), COUNT(DISTINCT album), COUNT(DISTINCT artist),
                    COALESCE(SUM(duration), 0), (SELECT COUNT(*) FROM plays)
             FROM tracks WHERE source NOT IN ('radio', 'podcast')",
            [],
            |r| {
                Ok(Stats {
                    tracks: r.get(0)?,
                    albums: r.get(1)?,
                    artists: r.get(2)?,
                    total_duration: r.get(3)?,
                    total_plays: r.get(4)?,
                })
            },
        )?)
    }

    // ---------- playlists ----------

    pub fn playlists(&self) -> Result<Vec<Playlist>> {
        let mut st = self.conn.prepare(
            "SELECT p.id, p.name, p.created_at, p.updated_at,
                    (SELECT COUNT(*) FROM playlist_tracks pt WHERE pt.playlist_id = p.id),
                    (SELECT t.art FROM playlist_tracks pt JOIN tracks t ON t.id = pt.track_id
                     WHERE pt.playlist_id = p.id AND t.art IS NOT NULL AND t.art != ''
                     ORDER BY pt.position LIMIT 1)
             FROM playlists p ORDER BY p.name COLLATE NOCASE",
        )?;
        let rows = st.query_map([], |r| {
            Ok(Playlist {
                id: r.get(0)?,
                name: r.get(1)?,
                created_at: r.get(2)?,
                updated_at: r.get(3)?,
                track_count: r.get(4)?,
                art: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn create_playlist(&self, name: &str) -> Result<Playlist> {
        self.create_playlist_as(&uuid::Uuid::new_v4().to_string(), name)
    }

    /// Makes a playlist with an id of the caller's choice.
    pub fn create_playlist_as(&self, id: &str, name: &str) -> Result<Playlist> {
        let ts = now();
        self.conn.execute(
            "INSERT INTO playlists(id, name, created_at, updated_at) VALUES (?, ?, ?, ?)",
            params![id, name, ts, ts],
        )?;
        Ok(Playlist {
            id: id.to_string(),
            name: name.to_string(),
            created_at: ts,
            updated_at: ts,
            track_count: 0,
            art: None,
        })
    }

    pub fn rename_playlist(&self, id: &str, name: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE playlists SET name = ?, updated_at = ? WHERE id = ?",
            params![name, now(), id],
        )?;
        Ok(())
    }

    pub fn delete_playlist(&self, id: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM playlists WHERE id = ?", [id])?;
        self.set_mark("playlist-deleted", id, "", now())?;
        Ok(())
    }

    pub fn playlist_tracks(&self, id: &str) -> Result<Vec<Track>> {
        let cols = TRACK_COLS
            .split(", ")
            .map(|c| format!("t.{}", c.trim()))
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!(
            "SELECT {cols} FROM playlist_tracks pt JOIN tracks t ON t.id = pt.track_id
             WHERE pt.playlist_id = ? ORDER BY pt.position"
        );
        let mut st = self.conn.prepare(&sql)?;
        let rows = st.query_map([id], track_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Replaces a playlist's contents with the given track ids, in order.
    pub fn set_playlist_tracks(&mut self, id: &str, track_ids: &[String]) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM playlist_tracks WHERE playlist_id = ?", [id])?;
        for (i, tid) in track_ids.iter().enumerate() {
            tx.execute(
                "INSERT INTO playlist_tracks(playlist_id, position, track_id) VALUES (?, ?, ?)",
                params![id, i as i64, tid],
            )?;
        }
        tx.execute(
            "UPDATE playlists SET updated_at = ? WHERE id = ?",
            params![now(), id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn add_to_playlist(&mut self, id: &str, track_ids: &[String]) -> Result<()> {
        let mut ids: Vec<String> = self
            .playlist_tracks(id)?
            .into_iter()
            .map(|t| t.id)
            .collect();
        ids.extend(track_ids.iter().cloned());
        self.set_playlist_tracks(id, &ids)
    }

    // ---------- online tracks ----------

    /// Saves online tracks (so they can be favourited or added to playlists).
    pub fn import_tracks(&self, tracks: &[Track]) -> Result<()> {
        self.conn.execute_batch("BEGIN")?;
        for t in tracks.iter().filter(|t| t.source != "local") {
            if let Err(e) = self.upsert_track(t, 0, 0) {
                self.conn.execute_batch("ROLLBACK")?;
                return Err(e);
            }
        }
        self.conn.execute_batch("COMMIT")?;
        Ok(())
    }

    /// Ids of all favourites, for marking online results.
    pub fn favorite_ids(&self) -> Result<Vec<String>> {
        let mut st = self
            .conn
            .prepare("SELECT id FROM tracks WHERE favorite = 1")?;
        let rows = st.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn tracks_by_source(&self, source: &str) -> Result<Vec<Track>> {
        self.query_tracks("WHERE source = ? ORDER BY title COLLATE NOCASE", [source])
    }

    // ---------- recap & auto DJ ----------

    /// Listening summary between two unix times. `utc_offset` (seconds) shifts the
    /// hour-of-day chart into the user's time zone.
    pub fn recap(&self, since: i64, until: i64, utc_offset: i64) -> Result<Recap> {
        let mut r = Recap::default();
        let (plays, seconds, tracks, artists, first): (i64, f64, i64, i64, Option<i64>) =
            self.conn.query_row(
                "SELECT COUNT(*), COALESCE(SUM(t.duration), 0), COUNT(DISTINCT t.id),
                        COUNT(DISTINCT lower(t.artist)), MIN(p.played_at)
                 FROM plays p JOIN tracks t ON t.id = p.track_id
                 WHERE p.played_at >= ?1 AND p.played_at < ?2",
                params![since, until],
                |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?, x.get(3)?, x.get(4)?)),
            )?;
        r.plays = plays;
        r.seconds = seconds;
        r.tracks = tracks;
        r.artists = artists;
        r.first_play = first;

        let cols = TRACK_COLS
            .split(',')
            .map(|c| format!("t.{}", c.trim()))
            .collect::<Vec<_>>()
            .join(", ");
        let mut st = self.conn.prepare(&format!(
            "SELECT {cols}, COUNT(*) AS n FROM plays p JOIN tracks t ON t.id = p.track_id
             WHERE p.played_at >= ?1 AND p.played_at < ?2
             GROUP BY t.id ORDER BY n DESC, MAX(p.played_at) DESC LIMIT 10"
        ))?;
        r.top_tracks = st
            .query_map(params![since, until], |x| {
                Ok((track_from_row(x)?, x.get(20)?))
            })?
            .collect::<rusqlite::Result<_>>()?;

        let counts = |group: &str, detail: &str| -> Result<Vec<Count>> {
            let mut st = self.conn.prepare(&format!(
                "SELECT {group}, {detail}, COUNT(*) AS n, MAX(t.art) FROM plays p
                 JOIN tracks t ON t.id = p.track_id
                 WHERE p.played_at >= ?1 AND p.played_at < ?2 AND COALESCE({group}, '') <> ''
                 GROUP BY lower({group}) ORDER BY n DESC LIMIT 10"
            ))?;
            let rows = st.query_map(params![since, until], |x| {
                Ok(Count {
                    name: x.get(0)?,
                    detail: x.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    plays: x.get(2)?,
                    art: x.get(3)?,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        };
        r.top_artists = counts("t.artist", "''")?;
        r.top_albums = counts("t.album", "COALESCE(t.album_artist, t.artist)")?;
        r.top_genres = counts("t.genre", "''")?;

        r.by_hour = vec![0; 24];
        let mut st = self.conn.prepare(
            "SELECT ((played_at + ?3) / 3600) % 24 AS h, COUNT(*) FROM plays
             WHERE played_at >= ?1 AND played_at < ?2 GROUP BY h",
        )?;
        for row in st.query_map(params![since, until, utc_offset], |x| {
            Ok((x.get::<_, i64>(0)?, x.get::<_, i64>(1)?))
        })? {
            let (h, n) = row?;
            if (0..24).contains(&h) {
                r.by_hour[h as usize] = n;
            }
        }
        Ok(r)
    }

    /// Songs to play after `seed` when the queue runs out: the same artist, album artist
    /// or genre first, favourites and often-played songs weighted up, nothing played in
    /// the last hour and nothing in `exclude`.
    pub fn auto_dj(&self, seed: &Track, exclude: &[String], count: usize) -> Result<Vec<Track>> {
        let recent = now() - 3600;
        let all = self.query_tracks(
            "WHERE source NOT IN ('radio', 'podcast', 'youtube', 'spotify') AND COALESCE(last_played, 0) < ?",
            [recent],
        )?;
        let ex: std::collections::HashSet<&str> = exclude.iter().map(String::as_str).collect();
        let low = |s: &str| s.trim().to_lowercase();
        let artist = low(&seed.artist);
        let album_artist = low(seed.album_artist.as_deref().unwrap_or(&seed.artist));
        let genre = low(seed.genre.as_deref().unwrap_or(""));
        let decade = seed.year.map(|y| y / 10);
        let mut scored: Vec<(f64, Track)> = all
            .into_iter()
            .filter(|t| t.id != seed.id && !ex.contains(t.id.as_str()))
            .map(|t| {
                let mut s = 0.0;
                if low(&t.artist) == artist {
                    s += 3.0;
                }
                if low(t.album_artist.as_deref().unwrap_or(&t.artist)) == album_artist {
                    s += 1.5;
                }
                if !genre.is_empty() && low(t.genre.as_deref().unwrap_or("")) == genre {
                    s += 2.0;
                }
                if decade.is_some() && t.year.map(|y| y / 10) == decade {
                    s += 0.5;
                }
                if t.favorite {
                    s += 1.0;
                }
                s += (t.play_count as f64).ln_1p() * 0.3;
                // A little randomness so the same seed doesn't always give the same mix.
                s += rand::random::<f64>() * 1.5;
                (s, t)
            })
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0));
        // Avoid long runs of one artist.
        let mut out: Vec<Track> = Vec::new();
        let mut per_artist: std::collections::HashMap<String, usize> = Default::default();
        for (_, t) in scored {
            let n = per_artist.entry(low(&t.artist)).or_default();
            if *n >= 2 {
                continue;
            }
            *n += 1;
            out.push(t);
            if out.len() >= count {
                break;
            }
        }
        Ok(out)
    }

    // ---------- smart playlists ----------

    pub fn smart_playlists(&self) -> Result<Vec<crate::smart::SmartPlaylist>> {
        let mut st = self
            .conn
            .prepare("SELECT id, name, rules FROM smart_playlists ORDER BY name COLLATE NOCASE")?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, name, rules) = row?;
            if let Ok(rules) = serde_json::from_str(&rules) {
                out.push(crate::smart::SmartPlaylist { id, name, rules });
            }
        }
        Ok(out)
    }

    pub fn save_smart_playlist(&self, p: &crate::smart::SmartPlaylist) -> Result<()> {
        // Reject rules that don't build before saving them.
        crate::smart::to_sql(&p.rules, now())?;
        self.conn.execute(
            "INSERT OR REPLACE INTO smart_playlists (id, name, rules) VALUES (?, ?, ?)",
            params![p.id, p.name, serde_json::to_string(&p.rules)?],
        )?;
        Ok(())
    }

    pub fn delete_smart_playlist(&self, id: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM smart_playlists WHERE id = ?", [id])?;
        Ok(())
    }

    pub fn smart_tracks(&self, rules: &crate::smart::Rules) -> Result<Vec<Track>> {
        let (tail, p) = crate::smart::to_sql(rules, now())?;
        self.query_tracks(&tail, rusqlite::params_from_iter(p))
    }

    /// Groups of songs that look like the same recording: same title and artist
    /// (ignoring case) and lengths within two seconds.
    pub fn duplicates(&self) -> Result<Vec<Vec<Track>>> {
        let all = self.query_tracks(
            "WHERE source NOT IN ('radio', 'podcast')
             ORDER BY lower(trim(artist)), lower(trim(title)), duration",
            [],
        )?;
        let key = |t: &Track| {
            (
                t.artist.trim().to_lowercase(),
                t.title.trim().to_lowercase(),
            )
        };
        let mut groups: Vec<Vec<Track>> = Vec::new();
        let mut cur: Vec<Track> = Vec::new();
        for t in all {
            let same = cur.last().is_some_and(|p: &Track| {
                key(p) == key(&t) && (p.duration - t.duration).abs() <= 2.0
            });
            if !same {
                if cur.len() > 1 {
                    groups.push(std::mem::take(&mut cur));
                }
                cur.clear();
            }
            cur.push(t);
        }
        if cur.len() > 1 {
            groups.push(cur);
        }
        Ok(groups)
    }

    /// Removes songs from the library (files are left alone).
    pub fn remove_tracks(&mut self, ids: &[String]) -> Result<()> {
        let tx = self.conn.transaction()?;
        for id in ids {
            tx.execute("DELETE FROM playlist_tracks WHERE track_id = ?", [id])?;
            tx.execute("DELETE FROM tracks WHERE id = ?", [id])?;
        }
        tx.commit()?;
        Ok(())
    }

    // ---------- settings ----------

    pub fn kv_get(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM kv WHERE key = ?", [key], |r| r.get(0))
            .optional()?)
    }

    pub fn kv_set(&self, key: &str, value: &str) -> Result<()> {
        if value.is_empty() {
            self.conn.execute("DELETE FROM kv WHERE key = ?", [key])?;
        } else {
            self.conn.execute(
                "INSERT OR REPLACE INTO kv (key, value) VALUES (?, ?)",
                params![key, value],
            )?;
        }
        Ok(())
    }

    // ---------- servers ----------

    pub fn servers(&self) -> Result<Vec<crate::sources::Server>> {
        let mut st = self.conn.prepare(
            "SELECT id, kind, name, url, username, token, extra FROM servers ORDER BY name",
        )?;
        let rows = st.query_map([], |r| {
            Ok(crate::sources::Server {
                id: r.get(0)?,
                kind: r.get(1)?,
                name: r.get(2)?,
                url: r.get(3)?,
                username: r.get(4)?,
                token: r.get(5)?,
                extra: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn server(&self, id: &str) -> Result<Option<crate::sources::Server>> {
        Ok(self.servers()?.into_iter().find(|s| s.id == id))
    }

    pub fn save_server(&self, s: &crate::sources::Server) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO servers (id, kind, name, url, username, token, extra)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            params![s.id, s.kind, s.name, s.url, s.username, s.token, s.extra],
        )?;
        Ok(())
    }

    /// Removes a server and the songs saved from it.
    pub fn delete_server(&self, id: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM servers WHERE id = ?", [id])?;
        self.conn
            .execute("DELETE FROM tracks WHERE source = ?", [id])?;
        Ok(())
    }

    // ---------- podcasts ----------

    pub fn podcasts(&self) -> Result<Vec<crate::sources::Item>> {
        let mut st = self.conn.prepare(
            "SELECT feed_url, title, author, art FROM podcasts ORDER BY title COLLATE NOCASE",
        )?;
        let rows = st.query_map([], |r| {
            Ok(crate::sources::Item {
                id: r.get(0)?,
                kind: "podcast".into(),
                title: r.get(1)?,
                subtitle: r.get(2)?,
                art: r.get(3)?,
                source: "podcast".into(),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn subscribe(&self, p: &crate::sources::Item) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO podcasts (feed_url, title, author, art, added_at) VALUES (?, ?, ?, ?, ?)",
            params![p.id, p.title, p.subtitle, p.art, now()],
        )?;
        Ok(())
    }

    pub fn unsubscribe(&self, feed_url: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM podcasts WHERE feed_url = ?", [feed_url])?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str, uri: &str, album: &str) -> Track {
        Track {
            id: id.into(),
            source: "local".into(),
            uri: uri.into(),
            title: format!("Song {id}"),
            artist: "Artist".into(),
            album: album.into(),
            duration: 100.0,
            date_added: now(),
            ..Default::default()
        }
    }

    #[test]
    fn library_and_playlists() {
        let mut db = Db::memory().unwrap();
        let mut a = track("a", "/m/a.mp3", "X");
        a.art = Some("cover-a".into());
        db.upsert_track(&a, 1, 1).unwrap();
        db.upsert_track(&track("b", "/m/b.mp3", "X"), 1, 1).unwrap();
        db.upsert_track(&track("c", "/m/c.mp3", "Y"), 1, 1).unwrap();
        assert_eq!(db.tracks().unwrap().len(), 3);
        assert_eq!(db.albums().unwrap().len(), 2);
        assert_eq!(db.album_tracks("X", "Artist").unwrap().len(), 2);
        assert_eq!(db.search("song c").unwrap().len(), 1);

        let p = db.create_playlist("Mix").unwrap();
        db.add_to_playlist(&p.id, &["c".into(), "a".into()])
            .unwrap();
        let ids: Vec<_> = db
            .playlist_tracks(&p.id)
            .unwrap()
            .into_iter()
            .map(|t| t.id)
            .collect();
        assert_eq!(ids, vec!["c", "a"]);
        // The first song has no cover, so the second one's stands for the playlist.
        assert_eq!(db.playlists().unwrap()[0].art.as_deref(), Some("cover-a"));

        db.record_play("a").unwrap();
        assert_eq!(db.most_played(10).unwrap()[0].id, "a");
        assert_eq!(db.stats().unwrap().total_plays, 1);

        db.add_folder("/m").unwrap();
        db.remove_folder("/m").unwrap();
        assert!(db.tracks().unwrap().is_empty());
        assert!(db.playlist_tracks(&p.id).unwrap().is_empty());
    }

    #[test]
    fn smart_playlists_and_duplicates() {
        use crate::smart::{Rule, Rules, SmartPlaylist};
        let mut db = Db::memory().unwrap();
        let mut a = track("a", "/m/a.mp3", "X");
        a.genre = Some("Jazz".into());
        a.year = Some(1959);
        let mut b = track("b", "/m/b.flac", "X");
        b.title = "song a".into(); // duplicate of a (case differs), same length
        let mut c = track("c", "/m/c.mp3", "Y");
        c.genre = Some("Rock".into());
        c.year = Some(2001);
        for t in [&a, &b, &c] {
            db.upsert_track(t, 1, 1).unwrap();
        }
        let p = SmartPlaylist {
            id: "s1".into(),
            name: "Old jazz".into(),
            rules: Rules {
                mode: "all".into(),
                rules: vec![
                    Rule {
                        field: "genre".into(),
                        op: "contains".into(),
                        value: "jaz".into(),
                    },
                    Rule {
                        field: "year".into(),
                        op: "lt".into(),
                        value: "1970".into(),
                    },
                ],
                sort: "title".into(),
                limit: 0,
            },
        };
        db.save_smart_playlist(&p).unwrap();
        let saved = db.smart_playlists().unwrap();
        assert_eq!(saved[0].name, "Old jazz");
        let hits = db.smart_tracks(&saved[0].rules).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, "a");

        let dups = db.duplicates().unwrap();
        assert_eq!(dups.len(), 1);
        assert_eq!(dups[0].len(), 2);
        db.remove_tracks(&["b".into()]).unwrap();
        assert!(db.duplicates().unwrap().is_empty());
    }

    #[test]
    fn recap_and_auto_dj() {
        let db = Db::memory().unwrap();
        let mut a = track("a", "/m/a.mp3", "X");
        a.genre = Some("Jazz".into());
        let mut b = track("b", "/m/b.mp3", "X");
        b.genre = Some("Jazz".into());
        b.artist = "Other".into();
        let mut c = track("c", "/m/c.mp3", "Y");
        c.genre = Some("Metal".into());
        c.artist = "Loud".into();
        for t in [&a, &b, &c] {
            db.upsert_track(t, 1, 1).unwrap();
        }
        db.record_play("a").unwrap();
        db.record_play("a").unwrap();
        db.record_play("c").unwrap();
        let r = db.recap(0, now() + 10, 0).unwrap();
        assert_eq!(r.plays, 3);
        assert_eq!(r.tracks, 2);
        assert_eq!(r.top_tracks[0].0.id, "a");
        assert_eq!(r.top_tracks[0].1, 2);
        assert_eq!(r.top_genres[0].name, "Jazz");
        assert_eq!(r.by_hour.iter().sum::<i64>(), 3);
        // a and c were just played, so only b can come next; b shares a's genre.
        let next = db.auto_dj(&a, &[], 5).unwrap();
        assert_eq!(next.len(), 1);
        assert_eq!(next[0].id, "b");
        assert!(db.auto_dj(&a, &["b".into()], 5).unwrap().is_empty());
    }
}
