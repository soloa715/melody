//! Walks music folders, reads tags and cover art, and fills the database.

use crate::db::{now, Db, Track};
use anyhow::Result;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::{MimeType, PictureType};
use lofty::tag::{Accessor, ItemKey};
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use walkdir::WalkDir;

pub const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "flac", "ogg", "oga", "opus", "wav", "m4a", "aac", "mp4", "webm", "aiff", "aif", "wma",
];

#[derive(Debug, Clone, Serialize, Default)]
pub struct ScanProgress {
    pub scanned: usize,
    pub total: usize,
    pub added: usize,
    pub removed: usize,
    pub errors: usize,
    pub done: bool,
}

pub fn track_id(uri: &str) -> String {
    blake3::hash(uri.as_bytes()).to_hex()[..16].to_string()
}

pub fn is_audio(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| AUDIO_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Saves cover bytes into the art cache (named by content hash) and returns the file name.
pub fn cache_art(art_dir: &Path, data: &[u8], ext: &str) -> Option<String> {
    let name = format!("{}.{}", &blake3::hash(data).to_hex()[..20], ext);
    let path = art_dir.join(&name);
    if !path.exists() && std::fs::write(&path, data).is_err() {
        return None;
    }
    Some(name)
}

fn folder_cover(dir: &Path, art_dir: &Path) -> Option<String> {
    const NAMES: &[&str] = &["cover", "folder", "front", "album", "artwork"];
    let entries = std::fs::read_dir(dir).ok()?;
    for e in entries.flatten() {
        let p = e.path();
        let stem = p.file_stem()?.to_str()?.to_ascii_lowercase();
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if NAMES.contains(&stem.as_str()) && ["jpg", "jpeg", "png", "webp"].contains(&ext.as_str())
        {
            let data = std::fs::read(&p).ok()?;
            return cache_art(art_dir, &data, &ext);
        }
    }
    None
}

/// Changes to a song's tags. `None` leaves a field alone; an empty string clears it.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct TagEdit {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub year: Option<String>,
    pub track_number: Option<String>,
    pub disc_number: Option<String>,
}

/// Writes tag changes into an audio file (creating a tag if the file has none).
pub fn write_tags(path: &Path, e: &TagEdit) -> Result<()> {
    use lofty::config::WriteOptions;
    use lofty::tag::Tag;
    let mut file = lofty::read_from_path(path)?;
    if file.primary_tag().is_none() {
        let kind = file.primary_tag_type();
        file.insert_tag(Tag::new(kind));
    }
    let tag = file
        .primary_tag_mut()
        .ok_or_else(|| anyhow::anyhow!("this file type can't hold tags"))?;
    fn text(v: &Option<String>) -> Option<Option<String>> {
        v.as_ref().map(|s| {
            let s = s.trim();
            (!s.is_empty()).then(|| s.to_string())
        })
    }
    fn number(v: &Option<String>, what: &str) -> Result<Option<Option<u32>>> {
        match text(v) {
            None => Ok(None),
            Some(None) => Ok(Some(None)),
            Some(Some(s)) => s
                .split('/')
                .next()
                .unwrap_or("")
                .trim()
                .parse()
                .map(|n| Some(Some(n)))
                .map_err(|_| anyhow::anyhow!("{what} must be a number")),
        }
    }
    match text(&e.title) {
        Some(Some(v)) => tag.set_title(v),
        Some(None) => tag.remove_title(),
        None => {}
    }
    match text(&e.artist) {
        Some(Some(v)) => tag.set_artist(v),
        Some(None) => tag.remove_artist(),
        None => {}
    }
    match text(&e.album) {
        Some(Some(v)) => tag.set_album(v),
        Some(None) => tag.remove_album(),
        None => {}
    }
    match text(&e.genre) {
        Some(Some(v)) => tag.set_genre(v),
        Some(None) => tag.remove_genre(),
        None => {}
    }
    match text(&e.album_artist) {
        Some(Some(v)) => {
            tag.insert_text(ItemKey::AlbumArtist, v);
        }
        Some(None) => tag.remove_key(&ItemKey::AlbumArtist),
        None => {}
    }
    match number(&e.year, "Year")? {
        Some(Some(n)) => tag.set_year(n),
        Some(None) => tag.remove_year(),
        None => {}
    }
    match number(&e.track_number, "Track number")? {
        Some(Some(n)) => tag.set_track(n),
        Some(None) => tag.remove_track(),
        None => {}
    }
    match number(&e.disc_number, "Disc number")? {
        Some(Some(n)) => tag.set_disk(n),
        Some(None) => tag.remove_disk(),
        None => {}
    }
    file.save_to_path(path, WriteOptions::default())?;
    Ok(())
}

/// Puts cover art into an audio file, replacing any front cover it had.
pub fn write_cover(path: &Path, data: Vec<u8>) -> Result<()> {
    use lofty::config::WriteOptions;
    use lofty::picture::{MimeType, Picture, PictureType};
    use lofty::tag::Tag;
    let mut file = lofty::read_from_path(path)?;
    if file.primary_tag().is_none() {
        let kind = file.primary_tag_type();
        file.insert_tag(Tag::new(kind));
    }
    let tag = file
        .primary_tag_mut()
        .ok_or_else(|| anyhow::anyhow!("this file type can't hold tags"))?;
    let mime = if data.starts_with(&[0x89, b'P', b'N', b'G']) {
        MimeType::Png
    } else {
        MimeType::Jpeg
    };
    tag.remove_picture_type(PictureType::CoverFront);
    tag.push_picture(Picture::new_unchecked(
        PictureType::CoverFront,
        Some(mime),
        None,
        data,
    ));
    file.save_to_path(path, WriteOptions::default())?;
    Ok(())
}

/// Reads a ReplayGain value such as "-6.54 dB" or "+1.2".
pub fn parse_gain(s: &str) -> Option<f64> {
    let n: String = s
        .trim()
        .trim_end_matches(|c: char| c.is_alphabetic() || c.is_whitespace())
        .trim_start_matches('+')
        .to_string();
    n.parse::<f64>()
        .ok()
        .filter(|g| g.is_finite() && g.abs() < 60.0)
}

pub fn read_track(path: &Path, art_dir: &Path) -> Result<Track> {
    let uri = path.to_string_lossy().to_string();
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Unknown".into());
    let mut t = Track {
        id: track_id(&uri),
        source: "local".into(),
        uri,
        title: stem,
        artist: "Unknown Artist".into(),
        album: "Unknown Album".into(),
        date_added: now(),
        ..Default::default()
    };

    let tagged = lofty::read_from_path(path)?;
    t.duration = tagged.properties().duration().as_secs_f64();
    if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
        let clean = |s: std::borrow::Cow<str>| {
            let s = s.trim().to_string();
            (!s.is_empty()).then_some(s)
        };
        if let Some(v) = tag.title().and_then(clean) {
            t.title = v;
        }
        if let Some(v) = tag.artist().and_then(clean) {
            t.artist = v;
        }
        if let Some(v) = tag.album().and_then(clean) {
            t.album = v;
        }
        t.album_artist = tag
            .get_string(&ItemKey::AlbumArtist)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        t.genre = tag.genre().and_then(clean);
        t.track_number = tag.track();
        t.disc_number = tag.disk();
        t.year = tag.year().map(|y| y as i32).or_else(|| {
            tag.get_string(&ItemKey::RecordingDate)
                .and_then(|d| d.get(..4))
                .and_then(|y| y.parse().ok())
        });
        t.track_gain = tag
            .get_string(&ItemKey::ReplayGainTrackGain)
            .and_then(parse_gain);
        t.album_gain = tag
            .get_string(&ItemKey::ReplayGainAlbumGain)
            .and_then(parse_gain);
        let pic = tag
            .pictures()
            .iter()
            .find(|p| p.pic_type() == PictureType::CoverFront)
            .or_else(|| tag.pictures().first());
        if let Some(pic) = pic {
            let ext = match pic.mime_type() {
                Some(MimeType::Png) => "png",
                Some(MimeType::Gif) => "gif",
                Some(MimeType::Bmp) => "bmp",
                _ => "jpg",
            };
            t.art = cache_art(art_dir, pic.data(), ext);
        }
    }
    if t.art.is_none() {
        if let Some(dir) = path.parent() {
            t.art = folder_cover(dir, art_dir);
        }
    }
    Ok(t)
}

/// Reads lyrics embedded in a file's tags (USLT / LYRICS), if any.
pub fn embedded_lyrics(path: &Path) -> Option<String> {
    let tagged = lofty::read_from_path(path).ok()?;
    tagged.tags().iter().find_map(|tag| {
        tag.get_string(&ItemKey::Lyrics)
            .map(|s| s.to_string())
            .filter(|s| !s.trim().is_empty())
    })
}

pub fn stamp(path: &Path) -> (i64, i64) {
    std::fs::metadata(path)
        .map(|m| {
            let mtime = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            (mtime, m.len() as i64)
        })
        .unwrap_or((0, 0))
}

/// Scans every folder. Unchanged files are skipped, vanished files are removed.
pub fn scan(
    db: &Mutex<Db>,
    folders: &[String],
    art_dir: &Path,
    mut progress: impl FnMut(&ScanProgress),
) -> Result<ScanProgress> {
    let files: Vec<PathBuf> = folders
        .iter()
        .flat_map(|f| {
            WalkDir::new(f)
                .follow_links(true)
                .into_iter()
                .filter_map(|e| e.ok())
                .filter(|e| e.file_type().is_file() && is_audio(e.path()))
                .map(|e| e.into_path())
        })
        .collect();

    let mut p = ScanProgress {
        total: files.len(),
        ..Default::default()
    };
    let mut seen = HashSet::new();

    for path in &files {
        let uri = path.to_string_lossy().to_string();
        seen.insert(uri.clone());
        let (mtime, size) = stamp(path);
        let known = db.lock().unwrap().file_stamp(&uri)?;
        if known != Some((mtime, size)) {
            match read_track(path, art_dir) {
                Ok(t) => {
                    db.lock().unwrap().upsert_track(&t, mtime, size)?;
                    if known.is_none() {
                        p.added += 1;
                    }
                }
                Err(e) => {
                    log::warn!("could not read {}: {e}", path.display());
                    p.errors += 1;
                }
            }
        }
        p.scanned += 1;
        if p.scanned.is_multiple_of(25) {
            progress(&p);
        }
    }

    let db = db.lock().unwrap();
    for uri in db.local_uris()? {
        let inside = folders.iter().any(|f| Path::new(&uri).starts_with(f));
        if !seen.contains(&uri) && (!inside || !Path::new(&uri).exists()) {
            db.delete_by_uri(&uri)?;
            p.removed += 1;
        }
    }
    p.done = true;
    progress(&p);
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes one second of 8 kHz mono silence as a WAV file.
    fn write_wav(path: &Path) {
        let rate: u32 = 8000;
        let data_len: u32 = rate * 2;
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + data_len).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&rate.to_le_bytes());
        b.extend_from_slice(&(rate * 2).to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&data_len.to_le_bytes());
        b.resize(b.len() + data_len as usize, 0);
        std::fs::write(path, b).unwrap();
    }

    #[test]
    fn scans_adds_skips_and_removes() {
        let root = std::env::temp_dir().join(format!("melody-scan-{}", std::process::id()));
        let music = root.join("music");
        let art = root.join("art");
        std::fs::create_dir_all(music.join("Album")).unwrap();
        std::fs::create_dir_all(&art).unwrap();
        write_wav(&music.join("Album/01 First.wav"));
        write_wav(&music.join("Album/02 Second.wav"));
        std::fs::write(music.join("Album/cover.jpg"), b"fakejpeg").unwrap();
        std::fs::write(music.join("notes.txt"), b"x").unwrap();

        let db = Mutex::new(Db::memory().unwrap());
        let folders = vec![music.to_string_lossy().to_string()];
        let p = scan(&db, &folders, &art, |_| {}).unwrap();
        assert_eq!((p.total, p.added, p.errors), (2, 2, 0));

        let tracks = db.lock().unwrap().tracks().unwrap();
        assert_eq!(tracks[0].title, "01 First");
        assert!((tracks[0].duration - 1.0).abs() < 0.05);
        assert!(tracks[0].art.is_some(), "folder cover should be used");

        let p = scan(&db, &folders, &art, |_| {}).unwrap();
        assert_eq!(p.added, 0, "unchanged files are skipped");

        std::fs::remove_file(music.join("Album/02 Second.wav")).unwrap();
        let p = scan(&db, &folders, &art, |_| {}).unwrap();
        assert_eq!(p.removed, 1);
        assert_eq!(db.lock().unwrap().tracks().unwrap().len(), 1);
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn parses_replaygain_values() {
        assert_eq!(parse_gain("-6.54 dB"), Some(-6.54));
        assert_eq!(parse_gain("+1.20 dB"), Some(1.2));
        assert_eq!(parse_gain("0.5"), Some(0.5));
        assert_eq!(parse_gain("loud"), None);
    }

    #[test]
    fn writes_tags_into_files() {
        let dir = std::env::temp_dir().join(format!("melody-tags-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("t.wav");
        write_wav(&f);
        let edit = TagEdit {
            title: Some("New Title".into()),
            artist: Some("Band".into()),
            year: Some("1999".into()),
            track_number: Some("3/12".into()),
            ..Default::default()
        };
        write_tags(&f, &edit).unwrap();
        let t = read_track(&f, &dir).unwrap();
        assert_eq!(t.title, "New Title");
        assert_eq!(t.artist, "Band");
        assert_eq!(t.year, Some(1999));
        assert_eq!(t.track_number, Some(3));
        // Clearing a field and leaving others alone.
        write_tags(
            &f,
            &TagEdit {
                artist: Some(String::new()),
                ..Default::default()
            },
        )
        .unwrap();
        let t = read_track(&f, &dir).unwrap();
        assert_eq!(t.artist, "Unknown Artist");
        assert_eq!(t.title, "New Title");
        assert!(write_tags(
            &f,
            &TagEdit {
                year: Some("soon".into()),
                ..Default::default()
            }
        )
        .is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
