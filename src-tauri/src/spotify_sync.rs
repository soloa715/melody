//! Playlists that follow Spotify.
//!
//! An imported Spotify playlist stays linked to the original. Every so often Melody
//! reads the original again and brings its changes over: new songs, removed songs, the
//! order and the name. Nothing is ever changed on Spotify, and what the user did to the
//! Melody copy stays: songs they added are kept, songs they removed don't come back.

use crate::db::Db;
use crate::sources::links::Entry;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const KEY: &str = "spotify_links";

/// A song of the original, and the Melody song that stands for it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Song {
    pub key: String,
    /// None when nothing playable was found.
    pub id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Link {
    /// The Melody playlist.
    pub playlist: String,
    /// The Spotify playlist's id, or "liked" for the liked songs.
    pub spotify: String,
    /// Its name on Spotify at the last look.
    pub name: String,
    pub songs: Vec<Song>,
    /// Unix seconds of the last look.
    pub checked: i64,
    #[serde(default)]
    pub error: Option<String>,
    /// Only the first songs could be read (not signed in to Spotify).
    #[serde(default)]
    pub partial: bool,
}

impl Link {
    /// The address `import_spotify_link` reads it from.
    pub fn address(&self) -> String {
        match self.spotify.as_str() {
            "liked" => "spotify:liked".into(),
            id => format!("spotify:playlist:{id}"),
        }
    }
}

pub fn links(db: &Db) -> Vec<Link> {
    db.kv_get(KEY)
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save(db: &Db, list: &[Link]) -> anyhow::Result<()> {
    db.kv_set(KEY, &serde_json::to_string(list)?)
}

/// Adds a link, or replaces the one its playlist had.
pub fn put(db: &Db, link: Link) -> anyhow::Result<()> {
    let mut list = links(db);
    match list.iter_mut().find(|l| l.playlist == link.playlist) {
        Some(l) => *l = link,
        None => list.push(link),
    }
    save(db, &list)
}

pub fn remove(db: &Db, playlist: &str) -> anyhow::Result<()> {
    let mut list = links(db);
    list.retain(|l| l.playlist != playlist);
    save(db, &list)
}

/// Names a song the same way whether it came from the Web API ("A, B") or from the
/// public page (only the first artist).
pub fn key(e: &Entry) -> String {
    let artist = e.artist.split(", ").next().unwrap_or("");
    format!("{}|{}", e.title.trim(), artist.trim()).to_lowercase()
}

/// The songs the original has now. With a partial read, the ones known from before that
/// weren't in it are kept, since they may just be further down.
pub fn known(prev: &[Song], read: Vec<Song>, partial: bool) -> Vec<Song> {
    let mut out = read;
    if partial {
        let have: HashSet<String> = out.iter().map(|s| s.key.clone()).collect();
        out.extend(prev.iter().filter(|s| !have.contains(&s.key)).cloned());
    }
    out
}

/// The new contents of the Melody playlist: `now` is the original's songs, `prev` the
/// ones at the last look, `here` what the Melody playlist holds.
pub fn merge(prev: &[Song], now: &[Song], here: &[String]) -> Vec<String> {
    let before: HashSet<&str> = prev.iter().filter_map(|s| s.id.as_deref()).collect();
    let mine: HashSet<&str> = here.iter().map(String::as_str).collect();
    let mut seen = HashSet::new();
    let mut out: Vec<String> = now
        .iter()
        .filter_map(|s| s.id.as_deref())
        // Removed from the Melody copy by the user.
        .filter(|id| !before.contains(id) || mine.contains(id))
        .filter(|id| seen.insert(id.to_string()))
        .map(String::from)
        .collect();
    let added: Vec<String> = here
        .iter()
        .filter(|id| !before.contains(id.as_str()) && !seen.contains(*id))
        .cloned()
        .collect();
    out.extend(added);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn songs(ids: &[&str]) -> Vec<Song> {
        ids.iter()
            .map(|i| Song {
                key: i.to_string(),
                id: Some(i.to_string()),
            })
            .collect()
    }
    fn ids(l: &[&str]) -> Vec<String> {
        l.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn follows_the_original() {
        let prev = songs(&["a", "b", "c"]);
        // b removed, d added, order changed.
        assert_eq!(
            merge(&prev, &songs(&["c", "a", "d"]), &ids(&["a", "b", "c"])),
            ids(&["c", "a", "d"])
        );
    }

    #[test]
    fn keeps_what_the_user_did() {
        let prev = songs(&["a", "b", "c"]);
        // The user removed b and added x; Spotify added d.
        let out = merge(&prev, &songs(&["a", "b", "c", "d"]), &ids(&["a", "x", "c"]));
        assert_eq!(out, ids(&["a", "c", "d", "x"]));
        // b still doesn't come back the next time.
        let again = merge(
            &songs(&["a", "b", "c", "d"]),
            &songs(&["a", "b", "c", "d"]),
            &out,
        );
        assert_eq!(again, out);
    }

    #[test]
    fn a_partial_read_removes_nothing() {
        let prev = songs(&["a", "b", "c"]);
        let now = known(&prev, songs(&["n", "a"]), true);
        assert_eq!(
            merge(&prev, &now, &ids(&["a", "b", "c"])),
            ids(&["n", "a", "b", "c"])
        );
        assert_eq!(known(&prev, songs(&["n", "a"]), false).len(), 2);
    }

    #[test]
    fn a_first_link_adopts_an_existing_playlist() {
        assert_eq!(
            merge(&[], &songs(&["a", "b"]), &ids(&["b", "x"])),
            ids(&["a", "b", "x"])
        );
    }

    #[test]
    fn same_song_from_both_sources() {
        let e = |artist: &str| Entry {
            title: "EARFQUAKE".into(),
            artist: artist.into(),
            ..Default::default()
        };
        assert_eq!(
            key(&e("Tyler, The Creator, Playboi Carti")),
            key(&e("Tyler, The Creator"))
        );
    }

    #[test]
    fn links_are_kept() {
        let db = Db::memory().unwrap();
        let l = Link {
            playlist: "p".into(),
            spotify: "x".into(),
            ..Default::default()
        };
        put(&db, l.clone()).unwrap();
        put(&db, Link { checked: 5, ..l }).unwrap();
        assert_eq!(links(&db).len(), 1);
        assert_eq!(links(&db)[0].checked, 5);
        remove(&db, "p").unwrap();
        assert!(links(&db).is_empty());
    }
}
