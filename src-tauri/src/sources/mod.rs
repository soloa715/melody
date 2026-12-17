//! Online music sources.
//!
//! Every source returns the same `Track` type as the local library, so online songs can
//! be queued, favourited and added to playlists like local ones. Tracks from sources
//! that need credentials use a logical URI (`subsonic://<server>/<song>`) which the
//! media server resolves to a real, authenticated URL only when the song is played.
//! That keeps passwords and tokens out of the database's track table and the webview.

pub mod archive;
pub mod audius;
pub mod catalog;
pub mod jamendo;
pub mod jellyfin;
pub mod links;
pub mod listenbrainz;
pub mod plex;
pub mod podcasts;
pub mod radio;
pub mod somafm;
pub mod spotify;
pub mod spotify_link;
pub mod subsonic;
pub mod webdav;
pub mod youtube;
pub mod ytdlp;

use crate::db::{Db, Track};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

/// Something you can open to see more tracks: an album, artist, playlist, podcast…
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Item {
    /// Source-specific id, passed back to the source to open the item.
    pub id: String,
    /// "album", "artist", "playlist", "podcast", "collection"
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub art: Option<String>,
    /// Which source this came from: "radio", "podcast", "audius", "archive",
    /// or a server id for Subsonic/Jellyfin servers.
    pub source: String,
}

/// An opened item: its tracks and any child items (an artist's albums, for example).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Page {
    pub item: Item,
    pub tracks: Vec<Track>,
    pub items: Vec<Item>,
    pub description: Option<String>,
}

/// Search results across one source.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SearchResults {
    pub tracks: Vec<Track>,
    pub items: Vec<Item>,
}

/// A personal music server the user connected (Subsonic-compatible or Jellyfin).
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Server {
    pub id: String,
    /// "subsonic", "jellyfin", "plex" or "webdav"
    pub kind: String,
    pub name: String,
    pub url: String,
    pub username: String,
    /// Subsonic: salted token. Jellyfin/Plex: access token. WebDAV: the (app) password,
    /// since WebDAV has no token exchange.
    #[serde(default, skip_serializing)]
    pub token: String,
    /// Subsonic: salt. Jellyfin: user id. Plex: music section ids.
    #[serde(default, skip_serializing)]
    pub extra: String,
}

pub type SharedDb = Arc<Mutex<Db>>;

pub fn track_id(uri: &str) -> String {
    crate::scanner::track_id(uri)
}

/// A blank track for a source, with id derived from its URI.
pub fn new_track(source: &str, uri: String, title: String, artist: String) -> Track {
    Track {
        id: track_id(&uri),
        source: source.into(),
        uri,
        title,
        artist,
        album: String::new(),
        date_added: crate::db::now(),
        ..Default::default()
    }
}

pub fn server(db: &SharedDb, id: &str) -> anyhow::Result<Server> {
    db.lock()
        .unwrap()
        .server(id)?
        .ok_or_else(|| anyhow::anyhow!("That server is no longer connected"))
}

/// Turns a track or artwork URI into a URL the media server can fetch.
pub async fn resolve(db: &SharedDb, http: &reqwest::Client, uri: &str) -> anyhow::Result<String> {
    let Some((scheme, rest)) = uri.split_once("://") else {
        anyhow::bail!("not a URL");
    };
    match scheme {
        "http" | "https" => Ok(uri.to_string()),
        "subsonic" => {
            let (sid, path) = rest.split_once('/').unwrap_or((rest, ""));
            let s = server(db, sid)?;
            Ok(match path.strip_prefix("art/") {
                Some(cover) => subsonic::cover_url(&s, cover),
                None => subsonic::stream_url(&s, path),
            })
        }
        "jellyfin" => {
            let (sid, path) = rest.split_once('/').unwrap_or((rest, ""));
            let s = server(db, sid)?;
            Ok(match path.strip_prefix("art/") {
                Some(item) => jellyfin::image_url(&s, item),
                None => jellyfin::stream_url(&s, path),
            })
        }
        "plex" => {
            let (sid, path) = rest.split_once('/').unwrap_or((rest, ""));
            let s = server(db, sid)?;
            Ok(match path.strip_prefix("art/") {
                Some(thumb) => plex::image_url(&s, thumb),
                None => plex::stream_url(&s, path),
            })
        }
        "webdav" => {
            let (sid, path) = rest.split_once('/').unwrap_or((rest, ""));
            let s = server(db, sid)?;
            webdav::file_url(&s, path.strip_prefix("art/").unwrap_or(path))
        }
        "audius" => audius::stream_url(http, rest).await,
        _ => anyhow::bail!("unknown source {scheme}"),
    }
}

/// Shared JSON GET with a clear error message.
pub async fn get_json<T: serde::de::DeserializeOwned>(
    req: reqwest::RequestBuilder,
) -> anyhow::Result<T> {
    let r = req.send().await?;
    let status = r.status();
    if !status.is_success() {
        anyhow::bail!("server answered {status}");
    }
    Ok(r.json().await?)
}

/// Picks a sensible art URL out of an optional string, ignoring empty values.
pub fn non_empty(s: Option<String>) -> Option<String> {
    s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Guesses (track number, artist, title) from a file name such as
/// "03 - Artist - Title.mp3", "03. Title.flac" or "Artist - Title.ogg".
pub fn guess_from_filename(name: &str) -> (Option<u32>, Option<String>, String) {
    let stem = match name.rsplit_once('.') {
        Some((s, ext)) if ext.len() <= 5 && !s.is_empty() => s,
        _ => name,
    };
    let mut rest = stem.trim();
    let mut number = None;
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if !digits.is_empty() && digits.len() <= 3 {
        let after = rest[digits.len()..].trim_start();
        if let Some(a) = after
            .strip_prefix("- ")
            .or_else(|| after.strip_prefix(". "))
            .or_else(|| after.strip_prefix('.'))
            .or_else(|| after.strip_prefix('_'))
            .or_else(|| (after.len() < rest.len() - digits.len()).then_some(after))
        {
            if !a.trim().is_empty() {
                number = digits.parse().ok();
                rest = a.trim();
            }
        }
    }
    match rest.split_once(" - ") {
        Some((artist, title)) if !artist.trim().is_empty() && !title.trim().is_empty() => (
            number,
            Some(artist.trim().to_string()),
            title.trim().to_string(),
        ),
        _ => (number, None, rest.replace('_', " ").trim().to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::guess_from_filename as g;

    #[test]
    fn guesses_titles_from_file_names() {
        assert_eq!(
            g("03 - Band - Song.mp3"),
            (Some(3), Some("Band".into()), "Song".into())
        );
        assert_eq!(g("12. Song.flac"), (Some(12), None, "Song".into()));
        assert_eq!(
            g("Band - Song.ogg"),
            (None, Some("Band".into()), "Song".into())
        );
        assert_eq!(g("1999.mp3"), (None, None, "1999".into()));
        assert_eq!(g("07 Song Name.m4a"), (Some(7), None, "Song Name".into()));
    }
}
