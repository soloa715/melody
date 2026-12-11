//! Pasted links and playlist files.
//!
//! `open_link` plays any web address: a direct audio file, an Icecast/SHOUTcast stream,
//! or an M3U/PLS/XSPF playlist. `parse_playlist` reads the playlist formats people export
//! from other apps (M3U, PLS, XSPF, iTunes/Apple Music XML and text exports, CSV exports
//! from Exportify, TuneMyMusic and Soundiiz, or plain "Artist - Title" lines) so
//! `crate::import` can match them to songs Melody can play.

use super::{guess_from_filename, new_track};
use crate::db::Track;

/// One song in a playlist file: either a location, or a description to match.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    /// A file path or URL, when the playlist has one.
    pub location: Option<String>,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Seconds, 0 when unknown.
    pub duration: f64,
}

#[derive(Debug, Default)]
pub struct Parsed {
    pub name: Option<String>,
    pub entries: Vec<Entry>,
}

/// Decodes text files exported by other apps, which may be UTF-16 (Apple Music) or UTF-8 with a BOM.
pub fn decode_text(bytes: &[u8]) -> String {
    let utf16 = |le: bool, b: &[u8]| {
        let units: Vec<u16> = b
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| {
                if le {
                    u16::from_le_bytes(c)
                } else {
                    u16::from_be_bytes(c)
                }
            })
            .collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(true, rest),
        [0xFE, 0xFF, rest @ ..] => utf16(false, rest),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// Resolves a playlist location against the playlist's own folder or URL.
fn resolve(loc: &str, base: &str) -> String {
    let loc = loc.trim();
    if loc.contains("://") {
        if let Some(path) = loc.strip_prefix("file://") {
            let path = path.strip_prefix("localhost").unwrap_or(path);
            let decoded = percent_encoding::percent_decode_str(path)
                .decode_utf8_lossy()
                .into_owned();
            // file:///C:/Music → C:/Music on Windows
            if decoded.len() > 2 && decoded.as_bytes()[2] == b':' {
                return decoded[1..].to_string();
            }
            return decoded;
        }
        return loc.to_string();
    }
    let absolute = loc.starts_with('/') || loc.starts_with('\\') || loc.get(1..2) == Some(":");
    if absolute || base.is_empty() {
        return loc.to_string();
    }
    if base.starts_with("http://") || base.starts_with("https://") {
        return url::Url::parse(base)
            .and_then(|b| b.join(loc))
            .map(|u| u.to_string())
            .unwrap_or_else(|_| loc.to_string());
    }
    std::path::Path::new(base)
        .join(loc.replace('\\', std::path::MAIN_SEPARATOR_STR))
        .to_string_lossy()
        .into_owned()
}

fn entry_from_location(loc: String) -> Entry {
    let file = loc
        .trim_end_matches('/')
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(&loc);
    let file = percent_encoding::percent_decode_str(file)
        .decode_utf8_lossy()
        .into_owned();
    let (_, artist, title) = guess_from_filename(&file);
    Entry {
        location: Some(loc),
        title,
        artist: artist.unwrap_or_default(),
        ..Default::default()
    }
}

fn split_artist_title(s: &str) -> (String, String) {
    match s.split_once(" - ") {
        Some((a, t)) => (a.trim().into(), t.trim().into()),
        None => (String::new(), s.trim().into()),
    }
}

fn parse_m3u(text: &str, base: &str) -> Parsed {
    let mut out = Parsed::default();
    let mut pending: Option<(f64, String)> = None;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(info) = line.strip_prefix("#EXTINF:") {
            let (dur, label) = info.split_once(',').unwrap_or((info, ""));
            // Attributes like tvg-logo="…" can follow the duration.
            let dur = dur
                .split_whitespace()
                .next()
                .unwrap_or("")
                .parse()
                .unwrap_or(0.0);
            pending = Some((dur, label.trim().to_string()));
        } else if let Some(name) = line.strip_prefix("#PLAYLIST:") {
            out.name = Some(name.trim().into());
        } else if !line.starts_with('#') {
            let mut e = entry_from_location(resolve(line, base));
            if let Some((dur, label)) = pending.take() {
                if dur > 0.0 {
                    e.duration = dur;
                }
                if !label.is_empty() {
                    let (a, t) = split_artist_title(&label);
                    e.title = t;
                    if !a.is_empty() {
                        e.artist = a;
                    }
                }
            }
            out.entries.push(e);
        }
    }
    out
}

fn parse_pls(text: &str, base: &str) -> Parsed {
    use std::collections::BTreeMap;
    let mut files: BTreeMap<u32, Entry> = BTreeMap::new();
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let k = k.trim().to_ascii_lowercase();
        let n = k.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        let Ok(idx) = k[n..].parse::<u32>() else {
            continue;
        };
        let e = files.entry(idx).or_default();
        match &k[..n] {
            "file" => {
                let parsed = entry_from_location(resolve(v, base));
                e.location = parsed.location;
                if e.title.is_empty() {
                    e.title = parsed.title;
                    e.artist = parsed.artist;
                }
            }
            "title" if !v.trim().is_empty() => {
                let (a, t) = split_artist_title(v);
                e.title = t;
                e.artist = a;
            }
            "length" => e.duration = v.trim().parse::<f64>().unwrap_or(0.0).max(0.0),
            _ => {}
        }
    }
    Parsed {
        name: None,
        entries: files
            .into_values()
            .filter(|e| e.location.is_some())
            .collect(),
    }
}

fn child_text<'a>(n: roxmltree::Node<'a, 'a>, name: &str) -> String {
    n.children()
        .find(|c| c.tag_name().name() == name)
        .and_then(|c| c.text())
        .unwrap_or("")
        .trim()
        .to_string()
}

fn parse_xspf(doc: &roxmltree::Document, base: &str) -> Parsed {
    let root = doc.root_element();
    let mut out = Parsed {
        name: Some(child_text(root, "title")).filter(|t| !t.is_empty()),
        ..Default::default()
    };
    for t in root
        .descendants()
        .filter(|n| n.tag_name().name() == "track")
    {
        let loc = child_text(t, "location");
        let mut e = if loc.is_empty() {
            Entry::default()
        } else {
            entry_from_location(resolve(&loc, base))
        };
        let title = child_text(t, "title");
        if !title.is_empty() {
            e.title = title;
        }
        let creator = child_text(t, "creator");
        if !creator.is_empty() {
            e.artist = creator;
        }
        e.album = child_text(t, "album");
        e.duration = child_text(t, "duration").parse::<f64>().unwrap_or(0.0) / 1000.0;
        if !e.title.is_empty() || e.location.is_some() {
            out.entries.push(e);
        }
    }
    out
}

/// Key/value pairs of a plist <dict>.
fn plist_dict<'a>(d: roxmltree::Node<'a, 'a>) -> Vec<(String, roxmltree::Node<'a, 'a>)> {
    let kids: Vec<_> = d.children().filter(|c| c.is_element()).collect();
    kids.chunks(2)
        .filter(|p| p.len() == 2 && p[0].tag_name().name() == "key")
        .map(|p| (p[0].text().unwrap_or("").to_string(), p[1]))
        .collect()
}

/// iTunes / Apple Music "Export Playlist… (XML)" files.
fn parse_plist(doc: &roxmltree::Document) -> Parsed {
    let mut out = Parsed::default();
    let Some(top) = doc.descendants().find(|n| n.tag_name().name() == "dict") else {
        return out;
    };
    let top = plist_dict(top);
    let mut tracks = std::collections::HashMap::new();
    if let Some((_, d)) = top.iter().find(|(k, _)| k == "Tracks") {
        for (id, t) in plist_dict(*d) {
            let mut e = Entry::default();
            for (k, v) in plist_dict(t) {
                let text = v.text().unwrap_or("").to_string();
                match k.as_str() {
                    "Name" => e.title = text,
                    "Artist" => e.artist = text,
                    "Album" => e.album = text,
                    "Total Time" => e.duration = text.parse::<f64>().unwrap_or(0.0) / 1000.0,
                    "Location" => e.location = Some(resolve(&text, "")),
                    _ => {}
                }
            }
            tracks.insert(id, e);
        }
    }
    if let Some((_, arr)) = top.iter().find(|(k, _)| k == "Playlists") {
        if let Some(pl) = arr.children().find(|c| c.tag_name().name() == "dict") {
            for (k, v) in plist_dict(pl) {
                match k.as_str() {
                    "Name" => out.name = v.text().map(String::from),
                    "Playlist Items" => {
                        for item in v.children().filter(|c| c.tag_name().name() == "dict") {
                            for (k, v) in plist_dict(item) {
                                if k == "Track ID" {
                                    if let Some(e) = tracks.get(v.text().unwrap_or("")) {
                                        out.entries.push(e.clone());
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    if out.entries.is_empty() {
        out.entries = tracks.into_values().collect();
    }
    out
}

/// Splits one CSV or TSV line, honouring quotes.
fn split_row(line: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            c if c == sep && !quoted => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out.into_iter().map(|s| s.trim().to_string()).collect()
}

/// CSV/TSV with a header row: Exportify (Spotify), TuneMyMusic, Soundiiz, Apple Music text
/// exports. Returns None when no title column is found.
fn parse_table(text: &str) -> Option<Parsed> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header = lines.next()?;
    let sep = if header.contains('\t') { '\t' } else { ',' };
    let cols: Vec<String> = split_row(header, sep)
        .into_iter()
        .map(|c| c.to_lowercase())
        .collect();
    let find = |names: &[&str]| cols.iter().position(|c| names.contains(&c.as_str()));
    let title = find(&["track name", "title", "name", "song", "song name", "track"])?;
    let artist = find(&[
        "artist name(s)",
        "artist name",
        "artist",
        "artists",
        "artist(s)",
    ]);
    let album = find(&["album name", "album", "album title"]);
    let dur_ms = find(&["duration (ms)", "track duration (ms)", "duration_ms"]);
    let dur_s = find(&["time", "duration"]);
    let mut out = Parsed::default();
    for line in lines {
        let row = split_row(line, sep);
        let get = |i: Option<usize>| i.and_then(|i| row.get(i)).cloned().unwrap_or_default();
        let t = get(Some(title));
        if t.is_empty() {
            continue;
        }
        // Several artists come separated by ";" (Exportify) — the first is enough to match.
        let a = get(artist);
        let a = a.split(';').next().unwrap_or("").trim().to_string();
        let duration = match (dur_ms, dur_s) {
            (Some(_), _) => get(dur_ms).parse::<f64>().unwrap_or(0.0) / 1000.0,
            (None, Some(_)) => get(dur_s).parse::<f64>().unwrap_or(0.0),
            _ => 0.0,
        };
        out.entries.push(Entry {
            location: None,
            title: t,
            artist: a,
            album: get(album),
            duration,
        });
    }
    Some(out)
}

/// Reads any supported playlist format. `base` is the folder (or URL) the playlist came
/// from, for relative paths.
pub fn parse_playlist(text: &str, base: &str) -> Parsed {
    let t = text.trim_start_matches('\u{feff}').trim_start();
    if t.starts_with('<') {
        if let Ok(doc) = roxmltree::Document::parse(t) {
            return match doc.root_element().tag_name().name() {
                "plist" => parse_plist(&doc),
                _ => parse_xspf(&doc, base),
            };
        }
    }
    if t.to_ascii_lowercase().starts_with("[playlist]") {
        return parse_pls(t, base);
    }
    if t.starts_with("#EXTM3U") || t.starts_with("#EXTINF") {
        return parse_m3u(t, base);
    }
    let first = t.lines().next().unwrap_or("");
    if first.contains('\t') || first.contains(',') {
        if let Some(p) = parse_table(t) {
            return p;
        }
    }
    // Plain lines: paths/URLs become locations, "Artist - Title" lines get matched.
    let mut out = Parsed::default();
    for line in t.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if line.starts_with('#') {
            continue;
        }
        let looks_like_path = line.contains("://")
            || line.starts_with('/')
            || line.get(1..3) == Some(":\\")
            || crate::scanner::is_audio(std::path::Path::new(line));
        if looks_like_path {
            out.entries.push(entry_from_location(resolve(line, base)));
        } else {
            let (artist, title) = split_artist_title(line);
            out.entries.push(Entry {
                title,
                artist,
                ..Default::default()
            });
        }
    }
    out
}

fn is_playlist_type(content_type: &str, url: &str) -> bool {
    let ct = content_type.to_ascii_lowercase();
    let path = url
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    ct.contains("mpegurl")
        || ct.contains("scpls")
        || ct.contains("xspf")
        || [".m3u", ".m3u8", ".pls", ".xspf"]
            .iter()
            .any(|e| path.ends_with(e))
}

/// A track for a single web address.
pub fn url_track(url: &str, title: Option<String>, live: bool) -> Track {
    let e = entry_from_location(url.to_string());
    let host = super::subsonic::host_name(url);
    let mut t = new_track(
        if live { "radio" } else { "url" },
        url.to_string(),
        title
            .filter(|t| !t.is_empty())
            .unwrap_or(if e.title.is_empty() {
                host.clone()
            } else {
                e.title
            }),
        if e.artist.is_empty() { host } else { e.artist },
    );
    t.album = if live { "Stream".into() } else { String::new() };
    t
}

/// Opens a pasted web address and returns the tracks it holds.
pub async fn open_link(http: &reqwest::Client, url: &str) -> anyhow::Result<Vec<Track>> {
    let url = url.trim();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        anyhow::bail!("Paste a web address that starts with http:// or https://");
    }
    let r = http
        .get(url)
        .header("Icy-MetaData", "0")
        .timeout(std::time::Duration::from_secs(15))
        .send()
        .await?;
    if !r.status().is_success() {
        anyhow::bail!("The link answered {}", r.status());
    }
    let header = |name: &str| {
        r.headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(String::from)
    };
    let ct = header("content-type").unwrap_or_default();
    let final_url = r.url().to_string();
    if is_playlist_type(&ct, &final_url) {
        if r.content_length().unwrap_or(0) > 2_000_000 {
            anyhow::bail!("That playlist is too large");
        }
        let text = decode_text(&r.bytes().await?);
        if text.contains("#EXT-X-TARGETDURATION") || text.contains("#EXT-X-STREAM-INF") {
            anyhow::bail!("HLS streams (.m3u8 video-style playlists) aren't supported yet");
        }
        let parsed = parse_playlist(&text, &final_url);
        let tracks: Vec<Track> = parsed
            .entries
            .into_iter()
            .filter_map(|e| {
                let loc = e.location?;
                if !loc.starts_with("http") {
                    return None;
                }
                let live =
                    e.duration <= 0.0 && !crate::scanner::is_audio(std::path::Path::new(&loc));
                let mut t = url_track(&loc, Some(e.title), live);
                if !e.artist.is_empty() {
                    t.artist = e.artist;
                }
                t.duration = e.duration.max(0.0);
                Some(t)
            })
            .collect();
        if tracks.is_empty() {
            anyhow::bail!("That playlist has no web addresses Melody can play");
        }
        return Ok(tracks);
    }
    let icy = header("icy-name");
    let audio = ct.starts_with("audio/")
        || ct.starts_with("application/ogg")
        || ct == "application/octet-stream"
        || icy.is_some();
    if !audio {
        anyhow::bail!(
            "That link is a web page ({}), not audio. Try the direct stream or file address.",
            if ct.is_empty() { "unknown type" } else { &ct }
        );
    }
    // Live streams have no length; files do.
    let live = icy.is_some() || r.content_length().is_none();
    drop(r);
    let mut t = url_track(&final_url, icy, live);
    if live {
        t.artist = "Internet radio".into();
    }
    Ok(vec![t])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_m3u_and_pls() {
        let m = parse_playlist(
            "#EXTM3U\n#PLAYLIST:Road trip\n#EXTINF:215,Band - Song\nsub/01 Song.mp3\n/abs/x.flac\nhttp://radio.example/live\n",
            "/home/me/lists",
        );
        assert_eq!(m.name.as_deref(), Some("Road trip"));
        assert_eq!(m.entries.len(), 3);
        let e = &m.entries[0];
        assert_eq!(
            (e.title.as_str(), e.artist.as_str(), e.duration),
            ("Song", "Band", 215.0)
        );
        assert!(e.location.as_deref().unwrap().ends_with("01 Song.mp3"));
        assert_eq!(m.entries[1].location.as_deref(), Some("/abs/x.flac"));

        let p = parse_playlist(
            "[playlist]\nFile1=http://a.example/s\nTitle1=Station One\nLength1=-1\nFile2=b.mp3\nNumberOfEntries=2\n",
            "https://lists.example/dir/x.pls",
        );
        assert_eq!(p.entries.len(), 2);
        assert_eq!(p.entries[0].title, "Station One");
        assert_eq!(p.entries[0].duration, 0.0);
        assert_eq!(
            p.entries[1].location.as_deref(),
            Some("https://lists.example/dir/b.mp3")
        );
    }

    #[test]
    fn reads_exports_from_other_apps() {
        let csv =
            "\"Track URI\",\"Track Name\",\"Artist Name(s)\",\"Album Name\",\"Duration (ms)\"\n\
                   \"spotify:track:1\",\"Song, With Comma\",\"Band;Guest\",\"LP\",\"200000\"\n";
        let c = parse_playlist(csv, "");
        assert_eq!(c.entries.len(), 1);
        let e = &c.entries[0];
        assert_eq!(
            (
                e.title.as_str(),
                e.artist.as_str(),
                e.album.as_str(),
                e.duration
            ),
            ("Song, With Comma", "Band", "LP", 200.0)
        );

        // Apple Music "Export Playlist" text: UTF-16 with a BOM, tab separated.
        let tsv = "Name\tArtist\tComposer\tAlbum\tTime\nSong\tBand\t\tLP\t180\n";
        let mut bytes = vec![0xFF, 0xFE];
        for u in tsv.encode_utf16() {
            bytes.extend_from_slice(&u.to_le_bytes());
        }
        let a = parse_playlist(&decode_text(&bytes), "");
        assert_eq!(a.entries[0].artist, "Band");
        assert_eq!(a.entries[0].duration, 180.0);

        let plist = r#"<?xml version="1.0"?><plist version="1.0"><dict>
          <key>Tracks</key><dict>
            <key>10</key><dict><key>Track ID</key><integer>10</integer><key>Name</key><string>Song</string>
              <key>Artist</key><string>Band</string><key>Total Time</key><integer>201000</integer>
              <key>Location</key><string>file:///Users/me/Music/My%20Song.m4a</string></dict>
          </dict>
          <key>Playlists</key><array><dict><key>Name</key><string>Faves</string>
            <key>Playlist Items</key><array><dict><key>Track ID</key><integer>10</integer></dict></array></dict></array>
        </dict></plist>"#;
        let x = parse_playlist(plist, "");
        assert_eq!(x.name.as_deref(), Some("Faves"));
        assert_eq!(
            x.entries[0].location.as_deref(),
            Some("/Users/me/Music/My Song.m4a")
        );
        assert_eq!(x.entries[0].duration, 201.0);

        let xspf = r#"<playlist version="1" xmlns="http://xspf.org/ns/0/"><title>Mix</title><trackList>
          <track><title>One</title><creator>Band</creator><duration>1000</duration></track></trackList></playlist>"#;
        let s = parse_playlist(xspf, "");
        assert_eq!(s.name.as_deref(), Some("Mix"));
        assert_eq!(s.entries[0].artist, "Band");

        let plain = parse_playlist("Band - Song\nOther Band - Other Song\n", "");
        assert_eq!(plain.entries.len(), 2);
        assert_eq!(plain.entries[1].title, "Other Song");
    }
}
