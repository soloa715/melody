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
        let made = text.starts_with(crate::transcribe::MARK);
        return Some(found(
            text,
            if made {
                "made by speech to text"
            } else {
                "saved"
            },
        ));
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
    #[serde(default)]
    id: i64,
    #[serde(rename = "trackName", default)]
    title: String,
    #[serde(rename = "artistName", default)]
    artist: String,
    #[serde(rename = "albumName", default)]
    album: String,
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

/// One LRCLIB result, for picking the right lyrics by hand.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricsChoice {
    pub id: i64,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    pub synced: bool,
    pub instrumental: bool,
    /// The first few lines, so the right version can be recognised.
    pub preview: String,
}

const LRCLIB: &str = "https://lrclib.net/api";

/// Lowercase, without punctuation, Arabic diacritics or extra spaces, for comparing names.
pub fn norm(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars().flat_map(char::to_lowercase) {
        // Arabic harakat, tatweel and similar marks.
        if ('\u{064B}'..='\u{065F}').contains(&c) || c == '\u{0640}' || c == '\u{0670}' {
            continue;
        }
        let c = match c {
            'أ' | 'إ' | 'آ' => 'ا',
            'ى' => 'ي',
            'ة' => 'ه',
            c => c,
        };
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.ends_with(' ') && !out.is_empty() {
            out.push(' ');
        }
    }
    out.trim_end().to_string()
}

/// Words in brackets that are about the upload, not the song.
const NOISE: &[&str] = &[
    "official",
    "video",
    "audio",
    "lyric",
    "lyrics",
    "clip",
    "visualizer",
    "hd",
    "4k",
    "mv",
    "music video",
    "remaster",
    "live",
    "كليب",
    "فيديو",
    "حصري",
    "اغنية",
    "أغنية",
    "بالكلمات",
    "مع الكلمات",
    "كلمات",
    "رسمي",
];

/// Turns a video title like "Artist - Song (Official Video)" and its channel into the
/// song's title and artist.
pub fn clean_names(title: &str, artist: &str) -> (String, String) {
    let mut t = title.to_string();
    // Drop bracketed parts that mention the upload ("(Official Video)", "[4K]", "| حصري").
    loop {
        let open = t.find(['(', '[', '【']);
        let Some(o) = open else { break };
        let close = match &t[o..].chars().next() {
            Some('(') => ')',
            Some('[') => ']',
            _ => '】',
        };
        let Some(c) = t[o..].find(close).map(|c| o + c + close.len_utf8()) else {
            break;
        };
        let inner = t[o..c].to_lowercase();
        if NOISE.iter().any(|w| inner.contains(w)) {
            t.replace_range(o..c, " ");
        } else {
            break;
        }
    }
    if let Some(i) = t.find('|') {
        t.truncate(i);
    }
    let mut a = artist
        .trim()
        .trim_end_matches(" - Topic")
        .trim_end_matches("VEVO")
        .trim()
        .to_string();
    // "Artist - Song": use the part before the dash as the artist when it matches the
    // channel or there's no artist at all.
    for dash in [" - ", " – ", " — "] {
        if let Some((left, right)) = t.split_once(dash) {
            let (l, r) = (left.trim().to_string(), right.trim().to_string());
            let squash = |s: &str| norm(s).replace(' ', "");
            let (ca, cl) = (squash(&a), squash(&l));
            if a.is_empty() || (!cl.is_empty() && (ca.contains(&cl) || cl.contains(&ca))) {
                a = l;
                t = r;
            }
            break;
        }
    }
    (t.split_whitespace().collect::<Vec<_>>().join(" "), a)
}

/// How well a result fits the song; None when it is probably a different song.
fn fit(i: &LrclibItem, title: &str, artist: &str, duration: f64) -> Option<f64> {
    let (want, got) = (norm(title), norm(&i.title));
    if want.is_empty() || !(got == want || got.starts_with(&want) || want.starts_with(&got)) {
        return None;
    }
    let artist_ok = !artist.is_empty() && {
        let (a, b) = (norm(artist), norm(&i.artist));
        !b.is_empty() && (a.contains(&b) || b.contains(&a))
    };
    let diff = (i.duration - duration).abs();
    match (artist_ok, duration > 0.0) {
        // Same title and artist: allow for intros and outros in videos.
        (true, true) if diff > 20.0 => return None,
        (true, _) => {}
        // Only the title matches: a cover or a different song with the same name is
        // likely, so the length has to agree closely.
        (false, true) if diff > 3.0 => return None,
        (false, true) => {}
        (false, false) => return None,
    }
    let synced = if i.synced.is_some() { 0.0 } else { 50.0 };
    let exact = if got == want { 0.0 } else { 10.0 };
    Some(synced + exact + if duration > 0.0 { diff } else { 0.0 })
}

async fn search(http: &reqwest::Client, q: &[(&str, &str)]) -> anyhow::Result<Vec<LrclibItem>> {
    let r = http.get(format!("{LRCLIB}/search")).query(q).send().await?;
    if !r.status().is_success() {
        return Ok(Vec::new());
    }
    Ok(r.json().await?)
}

pub async fn fetch_online(
    http: &reqwest::Client,
    track: &Track,
) -> anyhow::Result<Option<FoundLyrics>> {
    let raw_artist = if track.artist == "Unknown Artist" {
        ""
    } else {
        track.artist.as_str()
    };
    let (title, artist) = clean_names(&track.title, raw_artist);
    if title.is_empty() {
        return Ok(None);
    }
    // Exact match first, when the artist is known.
    if !artist.is_empty() {
        let mut q = vec![
            ("track_name", title.clone()),
            ("artist_name", artist.clone()),
        ];
        if track.album != "Unknown Album" && !track.album.is_empty() {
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
    }
    // Then a search, keeping only results that are really this song.
    let mut items = if artist.is_empty() {
        search(http, &[("q", title.as_str())]).await?
    } else {
        let mut v = search(
            http,
            &[
                ("track_name", title.as_str()),
                ("artist_name", artist.as_str()),
            ],
        )
        .await?;
        if v.is_empty() {
            v = search(http, &[("q", &format!("{artist} {title}"))]).await?;
        }
        v
    };
    let mut scored: Vec<(f64, LrclibItem)> = items
        .drain(..)
        .filter_map(|i| fit(&i, &title, &artist, track.duration).map(|s| (s, i)))
        .collect();
    scored.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(scored.into_iter().find_map(|(_, i)| i.into_found()))
}

/// LRCLIB results for a typed search, for choosing lyrics by hand.
pub async fn choices(
    http: &reqwest::Client,
    query: &str,
    duration: f64,
) -> anyhow::Result<Vec<LyricsChoice>> {
    let mut items = search(http, &[("q", query.trim())]).await?;
    if duration > 0.0 {
        items.sort_by(|a, b| {
            let d = |i: &LrclibItem| {
                (i.duration - duration).abs() + if i.synced.is_some() { 0.0 } else { 30.0 }
            };
            d(a).total_cmp(&d(b))
        });
    }
    Ok(items
        .into_iter()
        .take(25)
        .map(|i| {
            let text = i.synced.as_deref().or(i.plain.as_deref()).unwrap_or("");
            let preview = text
                .lines()
                .map(|l| {
                    // Drop "[00:12.34]" timestamps.
                    let mut l = l.trim();
                    while l.starts_with('[') {
                        match l.find(']') {
                            Some(e) => l = l[e + 1..].trim_start(),
                            None => break,
                        }
                    }
                    l
                })
                .filter(|l| !l.is_empty())
                .take(3)
                .collect::<Vec<_>>()
                .join(" / ");
            LyricsChoice {
                id: i.id,
                title: i.title,
                artist: i.artist,
                album: i.album,
                duration: i.duration,
                synced: i.synced.as_deref().is_some_and(|s| !s.trim().is_empty()),
                instrumental: i.instrumental,
                preview,
            }
        })
        .collect())
}

/// The lyrics of one LRCLIB result.
pub async fn by_id(http: &reqwest::Client, id: i64) -> anyhow::Result<FoundLyrics> {
    let r = http.get(format!("{LRCLIB}/get/{id}")).send().await?;
    anyhow::ensure!(r.status().is_success(), "LRCLIB answered {}", r.status());
    r.json::<LrclibItem>()
        .await?
        .into_found()
        .ok_or_else(|| anyhow::anyhow!("Those lyrics are empty"))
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

    #[test]
    fn cleans_video_titles() {
        assert_eq!(
            clean_names("Daft Punk - Get Lucky (Official Video)", "DaftPunkVEVO"),
            ("Get Lucky".into(), "Daft Punk".into())
        );
        assert_eq!(
            clean_names("Get Lucky", "Daft Punk - Topic"),
            ("Get Lucky".into(), "Daft Punk".into())
        );
        assert_eq!(
            clean_names("حبيب علي - والله حرام (فيديو كليب حصري)", ""),
            ("والله حرام".into(), "حبيب علي".into())
        );
        // A dash inside the song title stays when the channel is someone else.
        assert_eq!(
            clean_names("Song - Remix", "Someone"),
            ("Song - Remix".into(), "Someone".into())
        );
    }

    fn item(title: &str, artist: &str, duration: f64) -> LrclibItem {
        LrclibItem {
            id: 1,
            title: title.into(),
            artist: artist.into(),
            album: String::new(),
            synced: Some("[00:01.00]x".into()),
            plain: None,
            duration,
            instrumental: false,
        }
    }

    #[test]
    fn rejects_other_songs_with_the_same_title() {
        // No artist and no length: a same-titled song can't be told apart.
        assert!(fit(&item("والله حرام", "Other", 200.0), "والله حرام", "", 0.0).is_none());
        // No artist: the length must agree closely.
        assert!(fit(&item("والله حرام", "Other", 200.0), "والله حرام", "", 240.0).is_none());
        assert!(fit(
            &item("والله حرام", "Habib Ali", 241.0),
            "والله حرام",
            "",
            240.0
        )
        .is_some());
        // Artist matches: videos with intros are fine.
        assert!(fit(
            &item("Get Lucky", "Daft Punk", 248.0),
            "Get Lucky",
            "Daft Punk",
            260.0
        )
        .is_some());
        assert!(fit(
            &item("Get Lucky", "Daft Punk", 248.0),
            "Get Lucky",
            "Daft Punk",
            369.0
        )
        .is_none());
        assert!(fit(
            &item("Get Up", "Daft Punk", 248.0),
            "Get Lucky",
            "Daft Punk",
            248.0
        )
        .is_none());
        assert_eq!(norm("إِنَّكَ"), norm("انك"));
    }
}
