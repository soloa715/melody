//! Finds lyrics for a track. Parsing (LRC, word-timed LRC, Melody's colour/animation
//! format) happens in the frontend; the backend only finds the raw text.
//!
//! Lookup order: lyrics saved in Melody → a `.lrc`/`.txt` file next to the song →
//! lyrics embedded in the tags → LRCLIB (online, free, no key).

use crate::db::Track;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FoundLyrics {
    pub text: String,
    pub synced: bool,
    pub source: String,
}

fn looks_synced(text: &str) -> bool {
    text.lines().any(|l| {
        let l = l.trim_start();
        l.len() > 3 && l.starts_with('[') && l.as_bytes()[1].is_ascii_digit()
    })
}

fn found(text: String, source: &str) -> FoundLyrics {
    FoundLyrics {
        synced: looks_synced(&text),
        text,
        source: source.into(),
    }
}

pub fn saved_path(lyrics_dir: &Path, track_id: &str) -> PathBuf {
    lyrics_dir.join(format!("{track_id}.lrc"))
}

pub fn find_local(track: &Track, lyrics_dir: &Path) -> Option<FoundLyrics> {
    if let Ok(text) = std::fs::read_to_string(saved_path(lyrics_dir, &track.id)) {
        return Some(found(text, "saved"));
    }
    if track.source == "local" {
        let p = Path::new(&track.uri);
        for ext in ["lrc", "txt"] {
            if let Ok(text) = std::fs::read_to_string(p.with_extension(ext)) {
                if !text.trim().is_empty() {
                    return Some(found(text, "file"));
                }
            }
        }
        if let Some(text) = crate::scanner::embedded_lyrics(p) {
            return Some(found(text, "embedded"));
        }
    }
    None
}

#[derive(Deserialize)]
struct LrclibItem {
    #[serde(rename = "syncedLyrics")]
    synced: Option<String>,
    #[serde(rename = "plainLyrics")]
    plain: Option<String>,
    #[serde(default)]
    duration: f64,
    #[serde(default)]
    instrumental: bool,
}

impl LrclibItem {
    fn into_found(self) -> Option<FoundLyrics> {
        if self.instrumental {
            return Some(FoundLyrics {
                text: String::new(),
                synced: false,
                source: "lrclib-instrumental".into(),
            });
        }
        self.synced
            .filter(|s| !s.trim().is_empty())
            .map(|s| found(s, "lrclib"))
            .or_else(|| {
                self.plain
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| found(s, "lrclib"))
            })
    }
}

const LRCLIB: &str = "https://lrclib.net/api";

pub async fn fetch_online(
    http: &reqwest::Client,
    track: &Track,
) -> anyhow::Result<Option<FoundLyrics>> {
    let artist = track.artist.as_str();
    if track.title.is_empty() || artist == "Unknown Artist" {
        return Ok(None);
    }
    // Exact match first.
    let mut q = vec![
        ("track_name", track.title.clone()),
        ("artist_name", artist.to_string()),
    ];
    if track.album != "Unknown Album" {
        q.push(("album_name", track.album.clone()));
    }
    if track.duration > 0.0 {
        q.push(("duration", format!("{}", track.duration.round() as i64)));
    }
    let r = http.get(format!("{LRCLIB}/get")).query(&q).send().await?;
    if r.status().is_success() {
        if let Some(f) = r.json::<LrclibItem>().await?.into_found() {
            return Ok(Some(f));
        }
    }
    // Then a search, preferring synced results with the closest duration.
    let r = http
        .get(format!("{LRCLIB}/search"))
        .query(&[
            ("track_name", track.title.as_str()),
            ("artist_name", artist),
        ])
        .send()
        .await?;
    if !r.status().is_success() {
        return Ok(None);
    }
    let mut items: Vec<LrclibItem> = r.json().await?;
    items.sort_by(|a, b| {
        let score = |i: &LrclibItem| {
            let synced = if i.synced.is_some() { 0.0 } else { 1000.0 };
            synced + (i.duration - track.duration).abs()
        };
        score(a).total_cmp(&score(b))
    });
    Ok(items.into_iter().find_map(|i| i.into_found()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_synced_lyrics() {
        assert!(looks_synced("[ar:x]\n[00:12.00]Hello"));
        assert!(!looks_synced("Hello\nWorld"));
        assert!(!looks_synced("[Chorus]\nla la"));
    }
}
