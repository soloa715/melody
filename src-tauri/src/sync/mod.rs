//! Keeps Melody on several devices in step: playlists, liked songs, saved online songs
//! and play history, plus what each device is playing (for handing playback over).
//!
//! Every device builds a [`Doc`] of its library and merges the docs of the others.
//! Merging is safe to repeat and needs no server: the newest change wins for playlists
//! and likes, deletions are remembered, and plays are joined.
//!
//! Two ways to move docs between devices:
//! * [`lan`]: devices on the same Wi-Fi find each other, pair once with a code, and
//!   swap docs directly. This also carries "play on my phone" and remote control.
//! * [`drive`]: each device keeps its doc in a hidden app folder in the user's Google
//!   Drive, so changes sync from anywhere.

pub mod drive;
pub mod lan;

use crate::db::{now, Db, Track};
use anyhow::Result;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// A random string of letters and digits.
pub fn lan_random(n: usize) -> String {
    use rand::Rng;
    rand::thread_rng()
        .sample_iter(&rand::distributions::Alphanumeric)
        .take(n)
        .map(char::from)
        .collect()
}

/// The running sync services.
pub struct Hub {
    pub lan: std::sync::Arc<lan::Lan>,
    pub drive: std::sync::Arc<drive::Drive>,
}

static HUB: std::sync::OnceLock<Hub> = std::sync::OnceLock::new();

pub fn hub() -> Option<&'static Hub> {
    HUB.get()
}

#[cfg(test)]
pub fn set_test_hub(lan: std::sync::Arc<lan::Lan>, db: std::sync::Arc<std::sync::Mutex<Db>>) {
    let drive = drive::Drive::new(db, None, reqwest::Client::new(), lan.clone());
    let _ = HUB.set(Hub { lan, drive });
}

/// Starts syncing over Wi-Fi and Google Drive.
pub fn start(
    db: std::sync::Arc<std::sync::Mutex<Db>>,
    app: tauri::AppHandle,
    http: reqwest::Client,
) {
    let lan = lan::Lan::new(db.clone(), Some(app.clone()), http.clone());
    let drive = drive::Drive::new(db, Some(app), http, lan.clone());
    let _ = HUB.set(Hub {
        lan: lan.clone(),
        drive: drive.clone(),
    });
    tauri::async_runtime::spawn(async move {
        if let Err(e) = lan::start(lan).await {
            log::warn!("Wi-Fi sync off: {e}");
        }
    });
    drive::start(drive);
}

/// Tells other devices about a change made here, soon.
pub fn changed() {
    if let Some(h) = hub() {
        h.lan.sync_soon();
        h.drive.sync_soon();
    }
}

/// Plays older than this aren't sent (they've had plenty of time to sync).
const PLAY_WINDOW: i64 = 60 * 24 * 3600;

/// Songs of the main device's own files, on a device that plays from it (see `lan`).
/// They go by title and artist like files here, and never travel on to other devices.
pub const MAIN: &str = "main";

fn is_file(source: &str) -> bool {
    source == "local" || source == MAIN
}

/// How a track is named between devices. Online songs share their id on every device
/// (it comes from their address); files on disk are matched by title and artist, since
/// each device keeps them in a different folder.
pub fn track_ref(t: &Track) -> String {
    if is_file(&t.source) {
        local_ref(&t.title, &t.artist)
    } else {
        format!("id:{}", t.id)
    }
}

fn local_ref(title: &str, artist: &str) -> String {
    format!(
        "file:{}|{}",
        crate::lyrics::norm(title),
        crate::lyrics::norm(artist)
    )
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct SyncPlaylist {
    pub id: String,
    pub name: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Mark {
    pub key: String,
    pub on: bool,
    pub at: i64,
}

/// How a playlist looks, by its id.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Look {
    pub key: String,
    pub value: String,
    pub at: i64,
}

/// What a device is playing, so another device can take over or control it.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NowPlaying {
    pub queue: Vec<Track>,
    pub index: usize,
    pub position: f64,
    pub playing: bool,
    /// Unix seconds when this was last updated.
    #[serde(default)]
    pub at: i64,
    /// Where `queue` starts in the device's whole queue (long queues travel in part).
    #[serde(default)]
    pub start: usize,
    /// Length of the song as the player knows it, 0 when unknown.
    #[serde(default)]
    pub duration: f64,
    /// 0 to 1. Missing from versions that can't be fully controlled from elsewhere.
    #[serde(default)]
    pub volume: Option<f64>,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub shuffle: bool,
    /// "off", "all" or "one".
    #[serde(default)]
    pub repeat: String,
    #[serde(default)]
    pub buffering: bool,
    /// The song was picked on its own, so songs like it follow by themselves.
    #[serde(default)]
    pub alone: bool,
}

impl NowPlaying {
    /// The same moment, `by` later: a playing song has moved on.
    pub fn later(mut self, by: std::time::Duration) -> Self {
        if self.playing && !self.buffering {
            self.position += by.as_secs_f64();
            if self.duration > 0.0 {
                self.position = self.position.min(self.duration);
            }
        }
        self
    }

    fn queue_ids(&self) -> impl Iterator<Item = &str> {
        self.queue.iter().map(|t| t.id.as_str())
    }

    /// A fingerprint of the queue, to leave it out when the other side has it.
    pub fn queue_key(&self) -> String {
        let mut h = blake3::Hasher::new();
        for id in self.queue_ids() {
            h.update(id.as_bytes());
            h.update(b"\n");
        }
        h.finalize().to_hex()[..20].to_string()
    }

    /// Whether other devices need to hear about `next` right away: anything but the
    /// song simply playing on.
    pub fn differs(&self, next: &NowPlaying) -> bool {
        (self.position - next.position).abs() > 1.5
            || self.index != next.index
            || self.start != next.start
            || self.playing != next.playing
            || self.buffering != next.buffering
            || (self.duration - next.duration).abs() > 0.5
            || self.volume != next.volume
            || self.muted != next.muted
            || self.shuffle != next.shuffle
            || self.repeat != next.repeat
            || !self.queue_ids().eq(next.queue_ids())
    }
}

/// Makes another device's queue playable here. Files on its disk aren't on this one, so
/// they become this device's own copy of the song or, without one, a search for it.
pub fn localize(db: &Db, queue: &mut [Track]) {
    if !queue.iter().any(|t| is_file(&t.source)) {
        return;
    }
    let mine: HashMap<String, Track> = db
        .tracks()
        .unwrap_or_default()
        .into_iter()
        .filter(|t| is_file(&t.source))
        .map(|t| (track_ref(&t), t))
        .collect();
    for t in queue.iter_mut().filter(|t| is_file(&t.source)) {
        *t = match mine.get(&track_ref(t)) {
            Some(m) => m.clone(),
            None => {
                let mut s = crate::sources::catalog::song(
                    crate::sources::catalog::Wanted {
                        title: t.title.clone(),
                        artist: t.artist.clone(),
                        album: t.album.clone(),
                        duration: t.duration,
                        deezer: None,
                    },
                    None,
                );
                s.favorite = t.favorite;
                s
            }
        };
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Doc {
    pub device: String,
    pub name: String,
    pub at: i64,
    /// Online songs (not files on disk), with their covers when those are web addresses.
    pub tracks: Vec<Track>,
    pub favorites: Vec<Mark>,
    pub playlists: Vec<SyncPlaylist>,
    /// Deleted playlists: id and when.
    pub deleted: Vec<Mark>,
    /// How playlists look (pinned, folder, cover), as JSON. Older versions don't have it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub looks: Vec<Look>,
    /// (track ref, unix seconds)
    pub plays: Vec<(String, i64)>,
    #[serde(default)]
    pub now: Option<NowPlaying>,
}

impl Doc {
    /// A fingerprint of the library part, to skip sending docs that haven't changed.
    pub fn digest(&self) -> String {
        let mut d = self.clone();
        d.at = 0;
        d.now = None;
        let bytes = serde_json::to_vec(&d).unwrap_or_default();
        blake3::hash(&bytes).to_hex()[..20].to_string()
    }
}

/// This device's id and name, created on first use.
pub fn identity(db: &Db) -> Result<(String, String)> {
    let id = match db.kv_get("device_id")? {
        Some(id) => id,
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            db.kv_set("device_id", &id)?;
            id
        }
    };
    let name = db
        .kv_get("device_name")?
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(default_name);
    Ok((id, name))
}

fn default_name() -> String {
    if cfg!(target_os = "android") {
        return "My phone".into();
    }
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "My computer".into())
}

fn web_art(t: &Track) -> Option<String> {
    t.art
        .clone()
        .filter(|a| a.starts_with("https://") || a.starts_with("http://"))
}

pub fn build(db: &Db, now_playing: Option<NowPlaying>) -> Result<Doc> {
    let (device, name) = identity(db)?;
    let all = db.tracks()?;
    let by_id: HashMap<&str, &Track> = all.iter().map(|t| (t.id.as_str(), t)).collect();

    let mut tracks: Vec<Track> = all
        .iter()
        .filter(|t| !is_file(&t.source))
        .map(|t| Track {
            art: web_art(t),
            // Counts are per device; plays travel separately.
            play_count: 0,
            last_played: None,
            favorite: false,
            ..t.clone()
        })
        .collect();
    tracks.sort_by(|a, b| a.id.cmp(&b.id));

    // Likes: every liked song, plus every recorded change (unlikes included).
    let mut favs: HashMap<String, Mark> = HashMap::new();
    for t in all.iter().filter(|t| t.favorite) {
        let key = track_ref(t);
        favs.insert(
            key.clone(),
            Mark {
                key,
                on: true,
                at: 0,
            },
        );
    }
    for (key, value, at) in db.marks("fav")? {
        favs.insert(
            key.clone(),
            Mark {
                key,
                on: value == "1",
                at,
            },
        );
    }
    let mut favorites: Vec<Mark> = favs.into_values().collect();
    favorites.sort_by(|a, b| a.key.cmp(&b.key));

    let mut playlists = Vec::new();
    for p in db.playlists()? {
        let items = db.playlist_tracks(&p.id)?.iter().map(track_ref).collect();
        playlists.push(SyncPlaylist {
            id: p.id,
            name: p.name,
            created_at: p.created_at,
            updated_at: p.updated_at,
            items,
        });
    }
    playlists.sort_by(|a, b| a.id.cmp(&b.id));

    let mut deleted: Vec<Mark> = db
        .marks("playlist-deleted")?
        .into_iter()
        .map(|(key, _, at)| Mark { key, on: true, at })
        .collect();
    deleted.sort_by(|a, b| a.key.cmp(&b.key));

    let mut looks: Vec<Look> = db
        .marks("look")?
        .into_iter()
        .map(|(key, value, at)| Look { key, value, at })
        .collect();
    looks.sort_by(|a, b| a.key.cmp(&b.key));

    let since = now() - PLAY_WINDOW;
    let mut st = db
        .conn
        .prepare("SELECT track_id, played_at FROM plays WHERE played_at >= ? ORDER BY played_at")?;
    let plays = st
        .query_map([since], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })?
        .filter_map(|r| r.ok())
        .filter_map(|(id, at)| by_id.get(id.as_str()).map(|t| (track_ref(t), at)))
        .collect();

    Ok(Doc {
        device,
        name,
        at: now(),
        tracks,
        favorites,
        playlists,
        deleted,
        looks,
        plays,
        now: now_playing,
    })
}

/// What a merge changed, for refreshing the screen.
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize)]
pub struct Changes {
    pub tracks: usize,
    pub favorites: usize,
    pub playlists: usize,
    pub plays: usize,
}

impl Changes {
    pub fn any(&self) -> bool {
        self.tracks + self.favorites + self.playlists + self.plays > 0
    }
}

/// Merges another device's doc into this library.
pub fn merge(db: &mut Db, doc: &Doc) -> Result<Changes> {
    let mut ch = Changes::default();
    let tx = db.conn.transaction()?;

    // Online songs this device doesn't have yet. Known songs only gain a missing cover.
    for t in &doc.tracks {
        if is_file(&t.source) {
            continue;
        }
        let added = tx.execute(
            "INSERT OR IGNORE INTO tracks (id, source, uri, title, artist, album, album_artist,
                duration, track_number, disc_number, year, genre, art, mtime, size, date_added,
                extra, track_gain, album_gain)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,0,0,?14,?15,?16,?17)",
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
                t.date_added,
                t.extra,
                t.track_gain,
                t.album_gain
            ],
        )?;
        if added > 0 {
            ch.tracks += 1;
        } else if t.art.is_some() {
            tx.execute(
                "UPDATE tracks SET art = ? WHERE id = ? AND art IS NULL",
                params![t.art, t.id],
            )?;
        }
    }

    // How to find a track here from another device's name for it.
    let mut ids: HashMap<String, String> = HashMap::new();
    {
        let mut st = tx.prepare("SELECT id, source, title, artist FROM tracks")?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?;
        for (id, source, title, artist) in rows.flatten() {
            let key = if is_file(&source) {
                local_ref(&title, &artist)
            } else {
                format!("id:{id}")
            };
            ids.entry(key).or_insert(id);
        }
    }
    let resolve = |r: &str| ids.get(r).cloned();

    // Likes: the newer change wins; unrecorded likes (time 0) only ever add.
    for m in &doc.favorites {
        let Some(id) = resolve(&m.key) else { continue };
        let mine: Option<(String, i64)> = tx
            .query_row(
                "SELECT value, at FROM sync_marks WHERE kind = 'fav' AND key = ?",
                [&m.key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let mine_at = mine.as_ref().map(|m| m.1).unwrap_or(-1);
        if m.at > mine_at || (m.at == 0 && m.on && mine.is_none()) {
            let changed = tx.execute(
                "UPDATE tracks SET favorite = ? WHERE id = ? AND favorite != ?",
                params![m.on as i64, id, m.on as i64],
            )?;
            ch.favorites += changed;
            if m.at > 0 {
                tx.execute(
                    "INSERT OR REPLACE INTO sync_marks(kind, key, value, at) VALUES ('fav', ?, ?, ?)",
                    params![m.key, if m.on { "1" } else { "0" }, m.at],
                )?;
            }
        }
    }

    // Deleted playlists.
    for d in &doc.deleted {
        let updated: Option<i64> = tx
            .query_row(
                "SELECT updated_at FROM playlists WHERE id = ?",
                [&d.key],
                |r| r.get(0),
            )
            .optional()?;
        let known: Option<i64> = tx
            .query_row(
                "SELECT at FROM sync_marks WHERE kind = 'playlist-deleted' AND key = ?",
                [&d.key],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(u) = updated {
            // Kept if it was changed here after the other device deleted it.
            if u <= d.at {
                tx.execute("DELETE FROM playlists WHERE id = ?", [&d.key])?;
                ch.playlists += 1;
            }
        }
        if known.is_none_or(|k| k < d.at) {
            tx.execute(
                "INSERT OR REPLACE INTO sync_marks(kind, key, value, at)
                 VALUES ('playlist-deleted', ?, '', ?)",
                params![d.key, d.at],
            )?;
        }
    }

    // Playlists: the most recently changed version wins.
    for p in &doc.playlists {
        let gone: Option<i64> = tx
            .query_row(
                "SELECT at FROM sync_marks WHERE kind = 'playlist-deleted' AND key = ?",
                [&p.id],
                |r| r.get(0),
            )
            .optional()?;
        if gone.is_some_and(|g| g >= p.updated_at) {
            continue;
        }
        let mine: Option<i64> = tx
            .query_row(
                "SELECT updated_at FROM playlists WHERE id = ?",
                [&p.id],
                |r| r.get(0),
            )
            .optional()?;
        if mine.is_some_and(|m| m > p.updated_at) {
            continue;
        }
        if mine == Some(p.updated_at) {
            // The same version, but songs of it may only have turned up here since.
            let mut st =
                tx.prepare("SELECT track_id FROM playlist_tracks WHERE playlist_id = ?")?;
            let have: HashSet<String> = st
                .query_map([&p.id], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            if (p.items.iter().filter_map(|r| resolve(r))).all(|id| have.contains(&id)) {
                continue;
            }
        }
        // Keep this device's songs that the other device can't name (files only here
        // keep their place at the end), so a sync never loses songs.
        let mut items: Vec<String> = p.items.iter().filter_map(|r| resolve(r)).collect();
        if mine.is_some() {
            let mut st = tx.prepare(
                "SELECT t.id, t.source, t.title, t.artist FROM playlist_tracks pt
                 JOIN tracks t ON t.id = pt.track_id WHERE pt.playlist_id = ? ORDER BY pt.position",
            )?;
            let theirs: HashSet<&str> = p.items.iter().map(String::as_str).collect();
            let rows = st.query_map([&p.id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })?;
            for (id, source, title, artist) in rows.flatten() {
                if is_file(&source) && !theirs.contains(local_ref(&title, &artist).as_str()) {
                    items.push(id);
                }
            }
        }
        tx.execute(
            "INSERT INTO playlists(id, name, created_at, updated_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, updated_at = excluded.updated_at",
            params![p.id, p.name, p.created_at, p.updated_at],
        )?;
        tx.execute("DELETE FROM playlist_tracks WHERE playlist_id = ?", [&p.id])?;
        for (i, id) in items.iter().enumerate() {
            tx.execute(
                "INSERT INTO playlist_tracks(playlist_id, position, track_id) VALUES (?, ?, ?)",
                params![p.id, i as i64, id],
            )?;
        }
        ch.playlists += 1;
    }

    // Looks: the newest wins.
    for l in &doc.looks {
        ch.playlists += tx.execute(
            "INSERT INTO sync_marks(kind, key, value, at) VALUES ('look', ?1, ?2, ?3)
             ON CONFLICT(kind, key) DO UPDATE SET value = excluded.value, at = excluded.at
             WHERE excluded.at > sync_marks.at",
            params![l.key, l.value, l.at],
        )?;
    }

    // Plays: add the ones this device hasn't recorded.
    for (r, at) in &doc.plays {
        let Some(id) = resolve(r) else { continue };
        let exists: bool = tx
            .prepare_cached("SELECT 1 FROM plays WHERE track_id = ? AND played_at = ?")?
            .exists(params![id, at])?;
        if exists {
            continue;
        }
        tx.execute(
            "INSERT INTO plays(track_id, played_at) VALUES (?, ?)",
            params![id, at],
        )?;
        tx.execute(
            "UPDATE tracks SET play_count = play_count + 1,
                last_played = MAX(COALESCE(last_played, 0), ?) WHERE id = ?",
            params![at, id],
        )?;
        ch.plays += 1;
    }

    tx.commit()?;
    Ok(ch)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: &str, title: &str) -> Track {
        Track {
            id: id.into(),
            source: "catalog".into(),
            uri: format!("find:{id}"),
            title: title.into(),
            artist: "Artist".into(),
            album: "Album".into(),
            date_added: 1,
            art: Some("https://img/x.jpg".into()),
            ..Default::default()
        }
    }

    fn file(id: &str, title: &str) -> Track {
        Track {
            id: id.into(),
            source: "local".into(),
            uri: format!("/music/{id}.mp3"),
            title: title.into(),
            artist: "Band".into(),
            album: "LP".into(),
            ..Default::default()
        }
    }

    fn device(id: &str) -> Db {
        let db = Db::memory().unwrap();
        db.kv_set("device_id", id).unwrap();
        db
    }

    #[test]
    fn songs_likes_playlists_and_plays_travel() {
        let pc = device("pc");
        pc.import_tracks(&[song("a", "One"), song("b", "Two")])
            .unwrap();
        pc.upsert_track(&file("f1", "Local Song"), 0, 0).unwrap();
        pc.set_favorite("a", true).unwrap();
        let p = pc.create_playlist("Gym").unwrap();
        let mut pc = pc;
        pc.set_playlist_tracks(&p.id, &["b".into(), "f1".into()])
            .unwrap();
        pc.record_play("a").unwrap();

        // The phone has the same file under another path (so another id).
        let mut phone = device("phone");
        phone.upsert_track(&file("f2", "Local Song"), 0, 0).unwrap();

        let doc = build(&pc, None).unwrap();
        let ch = merge(&mut phone, &doc).unwrap();
        assert_eq!(ch.tracks, 2);
        assert!(phone.track("a").unwrap().unwrap().favorite);
        let lists = phone.playlists().unwrap();
        assert_eq!(lists.len(), 1);
        let ids: Vec<String> = phone
            .playlist_tracks(&lists[0].id)
            .unwrap()
            .into_iter()
            .map(|t| t.id)
            .collect();
        assert_eq!(ids, vec!["b".to_string(), "f2".to_string()]);
        assert_eq!(phone.track("a").unwrap().unwrap().play_count, 1);

        // Merging again changes nothing.
        assert!(!merge(&mut phone, &doc).unwrap().any());
    }

    #[test]
    fn playlist_looks_travel_and_the_newest_wins() {
        let mut pc = device("pc");
        let mut phone = device("phone");
        pc.set_mark("look", "p1", "{\"pinned\":true}", 10).unwrap();
        assert!(merge(&mut phone, &build(&pc, None).unwrap()).unwrap().any());
        phone.set_mark("look", "p1", "{}", 20).unwrap();
        assert!(!merge(&mut phone, &build(&pc, None).unwrap()).unwrap().any());
        merge(&mut pc, &build(&phone, None).unwrap()).unwrap();
        assert_eq!(pc.marks("look").unwrap()[0].1, "{}");
    }

    #[test]
    fn newest_change_wins_and_deletions_travel() {
        let mut pc = device("pc");
        let mut phone = device("phone");
        pc.import_tracks(&[song("a", "One")]).unwrap();
        pc.set_favorite("a", true).unwrap();
        merge(&mut phone, &build(&pc, None).unwrap()).unwrap();
        assert!(phone.track("a").unwrap().unwrap().favorite);

        // Unliked on the phone later: the PC follows.
        phone.set_favorite("a", false).unwrap();
        phone
            .conn
            .execute("UPDATE sync_marks SET at = at + 10", [])
            .unwrap();
        merge(&mut pc, &build(&phone, None).unwrap()).unwrap();
        assert!(!pc.track("a").unwrap().unwrap().favorite);
        // And the PC's older like doesn't come back.
        merge(&mut phone, &build(&pc, None).unwrap()).unwrap();
        assert!(!phone.track("a").unwrap().unwrap().favorite);

        // A playlist deleted on one device goes away on the other.
        let p = pc.create_playlist("Old").unwrap();
        pc.conn
            .execute("UPDATE playlists SET updated_at = 5", [])
            .unwrap();
        merge(&mut phone, &build(&pc, None).unwrap()).unwrap();
        assert_eq!(phone.playlists().unwrap().len(), 1);
        phone.delete_playlist(&p.id).unwrap();
        merge(&mut pc, &build(&phone, None).unwrap()).unwrap();
        assert!(pc.playlists().unwrap().is_empty());
        // ...and isn't brought back by the other device's stale copy.
        merge(&mut phone, &build(&pc, None).unwrap()).unwrap();
        assert!(phone.playlists().unwrap().is_empty());
    }

    #[test]
    fn digest_ignores_time_and_now_playing() {
        let db = device("pc");
        let a = build(&db, None).unwrap();
        let mut b = build(&db, Some(NowPlaying::default())).unwrap();
        b.at += 100;
        assert_eq!(a.digest(), b.digest());
    }
}
