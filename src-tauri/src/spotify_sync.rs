//! Playlists that follow Spotify.
//!
//! An imported Spotify playlist stays linked to the original. Every so often Melody
//! reads the original again and brings its changes over: new songs, removed songs, the
//! order and the name. Nothing is ever changed on Spotify, and what the user did to the
//! Melody copy stays: songs they added are kept, songs they removed don't come back.
//!
//! Signed in to Spotify, all playlists of the account come over by themselves, and one
//! deleted on Spotify is deleted here too.

use crate::db::Db;
use crate::sources::links::Entry;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const KEY: &str = "spotify_links";
const LEFT_OUT: &str = "spotify_left_out";
pub const LIKED: &str = "liked";
pub const LIKED_NAME: &str = "Spotify liked songs";
/// How long an unchanged playlist goes without being read in full. That read also looks
/// again for songs that weren't found before.
const FULL_READ: i64 = 24 * 3600;
/// The same when many songs weren't found, which is more likely a bad connection.
const RETRY_READ: i64 = 20 * 60;
/// How often playlists outside the account (public links) are read.
const PUBLIC_READ: i64 = 20 * 60;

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
    /// Spotify's version mark of the songs at the last full read.
    #[serde(default)]
    pub snapshot: String,
    /// Unix seconds of the last full read.
    #[serde(default)]
    pub read: i64,
    /// The Spotify account that has this playlist.
    #[serde(default)]
    pub account: Option<String>,
    /// It was missing from the account at the last look.
    #[serde(default)]
    pub gone: bool,
}

/// A playlist as the Spotify account lists it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Original {
    pub id: String,
    pub name: String,
    pub snapshot: String,
    pub empty: bool,
}

/// What a look at the Spotify account asks for.
#[derive(Debug, Default)]
pub struct Plan {
    /// Playlists to read, with how the account lists them. New ones have no songs yet.
    pub read: Vec<(Link, Option<Original>)>,
    /// Melody playlists whose original was deleted on Spotify.
    pub deleted: Vec<Link>,
    /// Links missing from the account for the first time.
    pub missing: Vec<String>,
    /// Links that are up to date.
    pub same: Vec<String>,
}

/// The id of a playlist Melody made by itself. It is the same on every device, so paired
/// devices that are both signed in to Spotify don't end up with two copies.
pub fn own_id(spotify: &str) -> String {
    format!("spotify-{spotify}")
}

/// What the account holds, for `plan`.
pub struct Account {
    pub id: String,
    pub lists: Vec<Original>,
    /// False when the list was cut short, so a missing playlist means nothing.
    pub complete: bool,
}

/// Compares the links with the account. `auto` brings in playlists that aren't here yet
/// and deletes the ones that are gone; `left_out` are the ones the user doesn't want.
pub fn plan(
    links: &[Link],
    account: Option<&Account>,
    left_out: &HashSet<String>,
    auto: bool,
    force: bool,
    now: i64,
) -> Plan {
    let mut out = Plan::default();
    let listed = |id: &str| account.and_then(|a| a.lists.iter().find(|o| o.id == id));
    for l in links {
        if let Some(o) = listed(&l.spotify) {
            let due = l.snapshot.is_empty()
                || l.snapshot != o.snapshot
                || l.name != o.name
                || l.error.is_some()
                || now - l.read >= l.full_read_after();
            if due {
                out.read.push((l.clone(), Some(o.clone())));
            } else {
                out.same.push(l.playlist.clone());
            }
        } else if auto && account.is_some_and(|a| a.complete && l.account.as_ref() == Some(&a.id)) {
            // Only believed the second time, in case Spotify had a hiccup.
            if l.gone {
                out.deleted.push(l.clone());
            } else {
                out.missing.push(l.playlist.clone());
            }
        } else if force || now - l.checked >= PUBLIC_READ {
            out.read.push((l.clone(), None));
        }
    }
    if let (true, Some(a)) = (auto, account) {
        for o in &a.lists {
            if !left_out.contains(&o.id) && !links.iter().any(|l| l.spotify == o.id) {
                let link = Link {
                    playlist: own_id(&o.id),
                    spotify: o.id.clone(),
                    ..Default::default()
                };
                out.read.push((link, Some(o.clone())));
            }
        }
    }
    out
}

/// Spotify playlists that must not come in by themselves: the user deleted the Melody
/// copy (here or on a paired device) or stopped following.
pub fn left_out(db: &Db) -> anyhow::Result<HashSet<String>> {
    let mut out: HashSet<String> = db
        .kv_get(LEFT_OUT)?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    for (id, _, _) in db.marks("playlist-deleted")? {
        out.extend(id.strip_prefix("spotify-").map(String::from));
    }
    Ok(out)
}

pub fn leave_out(db: &Db, spotify: &str) -> anyhow::Result<()> {
    let mut list: HashSet<String> = db
        .kv_get(LEFT_OUT)?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    list.insert(spotify.to_string());
    db.kv_set(LEFT_OUT, &serde_json::to_string(&list)?)
}

/// Notes the outcome of a look for the links that needed no reading.
pub fn note(db: &Db, same: &[String], missing: &[String], now: i64) -> anyhow::Result<()> {
    let mut list = links(db);
    for l in &mut list {
        if same.contains(&l.playlist) {
            l.checked = now;
            l.gone = false;
        } else if missing.contains(&l.playlist) {
            l.gone = true;
        }
    }
    save(db, &list)
}

/// Whether the user put songs of their own in the Melody copy.
pub fn has_own_songs(link: &Link, here: &[String]) -> bool {
    let known: HashSet<&str> = link.songs.iter().filter_map(|s| s.id.as_deref()).collect();
    here.iter().any(|id| !known.contains(id.as_str()))
}

impl Link {
    fn full_read_after(&self) -> i64 {
        let missing = self.songs.iter().filter(|s| s.id.is_none()).count();
        if missing * 4 > self.songs.len() {
            RETRY_READ
        } else {
            FULL_READ
        }
    }

    /// The address `import_spotify_link` reads it from.
    pub fn address(&self) -> String {
        match self.spotify.as_str() {
            LIKED => "spotify:liked".into(),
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

    fn original(id: &str, snapshot: &str) -> Original {
        Original {
            id: id.into(),
            name: id.to_uppercase(),
            snapshot: snapshot.into(),
            empty: false,
        }
    }
    fn account(lists: Vec<Original>) -> Account {
        Account {
            id: "me".into(),
            lists,
            complete: true,
        }
    }
    fn link(id: &str, snapshot: &str) -> Link {
        Link {
            playlist: own_id(id),
            spotify: id.into(),
            name: id.to_uppercase(),
            snapshot: snapshot.into(),
            read: 1000,
            checked: 1000,
            account: Some("me".into()),
            ..Default::default()
        }
    }
    fn reads(p: &Plan) -> Vec<&str> {
        p.read.iter().map(|(l, _)| l.spotify.as_str()).collect()
    }

    #[test]
    fn new_and_changed_playlists_are_read() {
        let links = [link("a", "1"), link("b", "1"), link("c", "1")];
        let mut renamed = original("c", "1");
        renamed.name = "New name".into();
        let acc = account(vec![
            original("a", "1"),
            original("b", "2"),
            renamed,
            original("d", "1"),
            original("e", "1"),
        ]);
        let skip = HashSet::from(["e".to_string()]);
        let p = plan(&links, Some(&acc), &skip, true, false, 1100);
        assert_eq!(reads(&p), ["b", "c", "d"]);
        assert_eq!(p.same, [own_id("a")]);
        // Without the switch only the playlists already here are followed.
        let p = plan(&links, Some(&acc), &skip, false, false, 1100);
        assert_eq!(reads(&p), ["b", "c"]);
        // Once a day everything is read.
        let p = plan(&links, Some(&acc), &skip, true, false, 1000 + FULL_READ);
        assert_eq!(reads(&p), ["a", "b", "c", "d"]);
    }

    #[test]
    fn songs_not_found_are_tried_again_soon() {
        let mut l = link("a", "1");
        l.songs = songs(&["x", "y"]);
        let acc = account(vec![original("a", "1")]);
        let due = |l: &Link| {
            let none = HashSet::new();
            let at = 1000 + RETRY_READ;
            !plan(std::slice::from_ref(l), Some(&acc), &none, true, false, at)
                .read
                .is_empty()
        };
        assert!(!due(&l));
        l.songs[0].id = None;
        assert!(due(&l));
    }

    #[test]
    fn deleted_on_spotify_takes_two_looks() {
        let db = Db::memory().unwrap();
        put(&db, link("a", "1")).unwrap();
        let acc = account(vec![]);
        let none = HashSet::new();
        let p = plan(&links(&db), Some(&acc), &none, true, false, 1100);
        assert!(p.deleted.is_empty() && p.read.is_empty());
        note(&db, &p.same, &p.missing, 1100).unwrap();
        let p = plan(&links(&db), Some(&acc), &none, true, false, 1200);
        assert_eq!(p.deleted.len(), 1);
        // Back again in time: nothing happened.
        note(&db, &[own_id("a")], &[], 1200).unwrap();
        assert!(!links(&db)[0].gone);
    }

    #[test]
    fn another_account_or_a_cut_list_deletes_nothing() {
        let mut l = link("a", "1");
        l.gone = true;
        let none = HashSet::new();
        let mut acc = account(vec![]);
        acc.complete = false;
        assert!(plan(
            std::slice::from_ref(&l),
            Some(&acc),
            &none,
            true,
            false,
            1100
        )
        .deleted
        .is_empty());
        acc.complete = true;
        acc.id = "someone else".into();
        assert!(plan(
            std::slice::from_ref(&l),
            Some(&acc),
            &none,
            true,
            false,
            1100
        )
        .deleted
        .is_empty());
        assert!(plan(&[l], None, &none, true, false, 1100)
            .deleted
            .is_empty());
    }

    #[test]
    fn public_links_are_read_now_and_then() {
        let mut l = link("a", "");
        l.account = None;
        let none = HashSet::new();
        let at = |force, now| {
            plan(std::slice::from_ref(&l), None, &none, true, force, now)
                .read
                .len()
        };
        assert_eq!(at(false, 1100), 0);
        assert_eq!(at(true, 1100), 1);
        assert_eq!(at(false, 1000 + PUBLIC_READ), 1);
    }

    #[test]
    fn deleted_here_stays_away() {
        let db = Db::memory().unwrap();
        leave_out(&db, "x").unwrap();
        let p = db.create_playlist_as(&own_id("y"), "Y").unwrap();
        db.delete_playlist(&p.id).unwrap();
        let out = left_out(&db).unwrap();
        assert!(out.contains("x") && out.contains("y"));
    }

    #[test]
    fn own_songs_are_noticed() {
        let mut l = link("a", "1");
        l.songs = songs(&["a", "b"]);
        assert!(!has_own_songs(&l, &ids(&["b"])));
        assert!(has_own_songs(&l, &ids(&["b", "mine"])));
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
