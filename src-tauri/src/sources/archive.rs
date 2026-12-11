//! The Internet Archive's audio collections: live concerts (the Live Music Archive),
//! old-time radio, 78rpm records, netlabels, public-domain recordings. Free, no key.

use super::{get_json, new_track, Item, Page};
use crate::db::Track;
use serde_json::Value;

const BASE: &str = "https://archive.org";

pub fn thumb(id: &str) -> String {
    format!("{BASE}/services/img/{id}")
}

fn first_str(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Array(a) => a.first().and_then(|x| x.as_str()).map(String::from),
        _ => None,
    }
}

fn doc_item(v: &Value) -> Option<Item> {
    let id = v["identifier"].as_str()?;
    let creator = first_str(&v["creator"]).unwrap_or_default();
    let date = first_str(&v["date"]).map(|d| d.chars().take(10).collect::<String>());
    Some(Item {
        id: id.into(),
        kind: "album".into(),
        title: first_str(&v["title"]).unwrap_or_else(|| id.into()),
        subtitle: [Some(creator), date]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
        art: Some(thumb(id)),
        source: "archive".into(),
    })
}

/// Searches audio items. `collection` narrows it, e.g. "etree" (live concerts),
/// "oldtimeradio", "78rpm", "netlabels", "audio_music".
pub async fn search(
    http: &reqwest::Client,
    q: &str,
    collection: &str,
    page: u32,
) -> anyhow::Result<Vec<Item>> {
    let mut query = String::from("mediatype:(audio OR etree)");
    if !collection.is_empty() {
        query.push_str(&format!(" AND collection:({collection})"));
    }
    if !q.trim().is_empty() {
        query.push_str(&format!(" AND ({})", q.trim()));
    }
    let page = page.max(1).to_string();
    let v: Value = get_json(http.get(format!("{BASE}/advancedsearch.php")).query(&[
        ("q", query.as_str()),
        ("fl[]", "identifier"),
        ("fl[]", "title"),
        ("fl[]", "creator"),
        ("fl[]", "date"),
        ("sort[]", "downloads desc"),
        ("rows", "50"),
        ("page", page.as_str()),
        ("output", "json"),
    ]))
    .await?;
    Ok(v["response"]["docs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(doc_item)
        .collect())
}

/// Picks one audio rendition per track (prefers MP3 for size, then Ogg, then FLAC).
pub fn parse_metadata(id: &str, v: &Value) -> Page {
    let meta = &v["metadata"];
    let artist = first_str(&meta["creator"]).unwrap_or_else(|| "Unknown Artist".into());
    let album = first_str(&meta["title"]).unwrap_or_else(|| id.into());
    let year = first_str(&meta["date"]).and_then(|d| d.get(..4).and_then(|y| y.parse().ok()));
    let files = v["files"].as_array().cloned().unwrap_or_default();

    let rank = |f: &Value| match f["format"].as_str().unwrap_or("") {
        "VBR MP3" | "MP3" | "128Kbps MP3" | "64Kbps MP3" => Some(0),
        "Ogg Vorbis" => Some(1),
        "Flac" | "24bit Flac" => Some(2),
        _ => None,
    };
    // Group renditions by the original file name without extension.
    let mut best: Vec<(String, i32, Value)> = Vec::new();
    for f in &files {
        let Some(r) = rank(f) else { continue };
        let name = f["name"].as_str().unwrap_or_default();
        let stem = name
            .rsplit_once('.')
            .map(|(s, _)| s)
            .unwrap_or(name)
            .to_string();
        match best.iter_mut().find(|(s, _, _)| *s == stem) {
            Some(entry) if r < entry.1 => *entry = (stem, r, f.clone()),
            Some(_) => {}
            None => best.push((stem, r, f.clone())),
        }
    }
    let mut tracks: Vec<Track> = best
        .into_iter()
        .map(|(_, _, f)| {
            let name = f["name"].as_str().unwrap_or_default();
            let path: String = name
                .split('/')
                .map(|seg| {
                    url::form_urlencoded::byte_serialize(seg.as_bytes())
                        .collect::<String>()
                        .replace('+', "%20")
                })
                .collect::<Vec<_>>()
                .join("/");
            let title = f["title"].as_str().map(String::from).unwrap_or_else(|| {
                let file = name.rsplit('/').next().unwrap_or(name);
                file.rsplit_once('.')
                    .map(|(s, _)| s)
                    .unwrap_or(file)
                    .to_string()
            });
            let mut t = new_track(
                "archive",
                format!("{BASE}/download/{id}/{path}"),
                title,
                f["creator"]
                    .as_str()
                    .map(String::from)
                    .unwrap_or_else(|| artist.clone()),
            );
            t.album = album.clone();
            t.year = year;
            t.art = Some(thumb(id));
            t.duration = f["length"]
                .as_str()
                .map(|l| {
                    l.split(':')
                        .try_fold(0.0, |a, p| p.parse::<f64>().map(|x| a * 60.0 + x))
                        .unwrap_or(0.0)
                })
                .unwrap_or(0.0);
            t.track_number = f["track"]
                .as_str()
                .and_then(|n| n.split('/').next())
                .and_then(|n| n.trim().parse().ok());
            t.extra = Some(id.into());
            t
        })
        .collect();
    tracks.sort_by(|a, b| a.track_number.cmp(&b.track_number).then(a.uri.cmp(&b.uri)));

    Page {
        item: Item {
            id: id.into(),
            kind: "album".into(),
            title: album,
            subtitle: artist,
            art: Some(thumb(id)),
            source: "archive".into(),
        },
        tracks,
        items: vec![],
        description: first_str(&meta["description"]).map(|d| {
            // Descriptions are HTML; keep the text.
            let mut out = String::new();
            let mut tag = false;
            for c in d.chars() {
                match c {
                    '<' => tag = true,
                    '>' => tag = false,
                    _ if !tag => out.push(c),
                    _ => {}
                }
            }
            out.trim().chars().take(600).collect()
        }),
    }
}

pub async fn open(http: &reqwest::Client, id: &str) -> anyhow::Result<Page> {
    let v: Value = get_json(http.get(format!("{BASE}/metadata/{id}"))).await?;
    Ok(parse_metadata(id, &v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_one_file_per_track() {
        let v: Value = serde_json::from_str(
            r#"{"metadata":{"title":"Live at the Hall","creator":"The Band","date":"1977-05-08",
                 "description":"<p>Great <b>show</b></p>"},
               "files":[
                 {"name":"d1t02.flac","format":"Flac","title":"Second","track":"2","length":"300.5"},
                 {"name":"d1t02.mp3","format":"VBR MP3","title":"Second","track":"2","length":"05:00"},
                 {"name":"d1t01.flac","format":"Flac","title":"First","track":"1/10","length":"120"},
                 {"name":"cover.jpg","format":"JPEG"},
                 {"name":"sub dir/odd name.ogg","format":"Ogg Vorbis","track":"3"}
               ]}"#,
        )
        .unwrap();
        let p = parse_metadata("gd77", &v);
        assert_eq!(p.description.as_deref(), Some("Great show"));
        let t: Vec<(&str, &str)> = p
            .tracks
            .iter()
            .map(|t| (t.title.as_str(), t.uri.as_str()))
            .collect();
        assert_eq!(
            t,
            vec![
                ("First", "https://archive.org/download/gd77/d1t01.flac"),
                ("Second", "https://archive.org/download/gd77/d1t02.mp3"),
                (
                    "odd name",
                    "https://archive.org/download/gd77/sub%20dir/odd%20name.ogg"
                ),
            ]
        );
        assert_eq!(p.tracks[1].duration, 300.0);
        assert_eq!(p.tracks[0].year, Some(1977));
        assert_eq!(p.tracks[0].artist, "The Band");
    }

    #[test]
    fn parses_search_docs() {
        let v: Value = serde_json::from_str(
            r#"{"identifier":"x1","title":"Show","creator":["A","B"],"date":"1980-01-02T00:00:00Z"}"#,
        )
        .unwrap();
        let i = doc_item(&v).unwrap();
        assert_eq!(i.subtitle, "A · 1980-01-02");
        assert_eq!(
            i.art.as_deref(),
            Some("https://archive.org/services/img/x1")
        );
    }
}
