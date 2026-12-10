//! Internet radio from the community Radio Browser directory (radio-browser.info).
//! Free, no key. Stations become tracks with `source = "radio"` and duration 0 (live).

use super::{get_json, new_track, non_empty};
use crate::db::Track;
use serde::Deserialize;
use std::sync::OnceLock;

const MIRRORS: &[&str] = &[
    "https://de1.api.radio-browser.info",
    "https://de2.api.radio-browser.info",
    "https://fi1.api.radio-browser.info",
    "https://nl1.api.radio-browser.info",
];

static WORKING: OnceLock<std::sync::Mutex<usize>> = OnceLock::new();

#[derive(Deserialize)]
struct Station {
    stationuuid: String,
    name: String,
    #[serde(default)]
    url_resolved: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    favicon: Option<String>,
    #[serde(default)]
    tags: String,
    #[serde(default)]
    country: String,
    #[serde(default)]
    codec: String,
    #[serde(default)]
    bitrate: u32,
}

fn to_track(s: Station) -> Option<Track> {
    let url = if s.url_resolved.is_empty() {
        s.url
    } else {
        s.url_resolved
    };
    if !url.starts_with("http") {
        return None;
    }
    let mut t = new_track("radio", url, s.name.trim().to_string(), String::new());
    let mut desc: Vec<String> = Vec::new();
    if !s.country.is_empty() {
        desc.push(s.country.clone());
    }
    let tags: Vec<&str> = s
        .tags
        .split(',')
        .filter(|t| !t.is_empty())
        .take(3)
        .collect();
    if !tags.is_empty() {
        desc.push(tags.join(", "));
    }
    t.artist = if desc.is_empty() {
        "Radio".into()
    } else {
        desc.join(" · ")
    };
    t.album = match (s.codec.as_str(), s.bitrate) {
        ("", _) => "Internet radio".into(),
        (c, 0) => c.to_string(),
        (c, b) => format!("{c} {b} kbps"),
    };
    t.genre = tags.first().map(|s| s.to_string());
    t.art = non_empty(s.favicon).filter(|f| f.starts_with("https://"));
    // Remember the directory id so we can report plays back (the directory uses clicks to rank).
    t.extra = Some(s.stationuuid);
    Some(t)
}

async fn query(
    http: &reqwest::Client,
    path: &str,
    params: &[(&str, String)],
) -> anyhow::Result<Vec<Track>> {
    let start = *WORKING.get_or_init(Default::default).lock().unwrap();
    let mut last = None;
    for k in 0..MIRRORS.len() {
        let i = (start + k) % MIRRORS.len();
        let req = http
            .get(format!("{}/json/{path}", MIRRORS[i]))
            .query(&[("hidebroken", "true")])
            .query(params)
            .timeout(std::time::Duration::from_secs(10));
        match get_json::<Vec<Station>>(req).await {
            Ok(list) => {
                *WORKING.get().unwrap().lock().unwrap() = i;
                return Ok(parse(list));
            }
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or_else(|| anyhow::anyhow!("radio directory unavailable")))
}

fn parse(list: Vec<Station>) -> Vec<Track> {
    let mut seen = std::collections::HashSet::new();
    list.into_iter()
        .filter_map(to_track)
        .filter(|t| seen.insert(t.uri.clone()))
        .collect()
}

pub async fn top(http: &reqwest::Client, limit: u32) -> anyhow::Result<Vec<Track>> {
    query(http, &format!("stations/topclick/{limit}"), &[]).await
}

/// Search by name, tag (genre) and/or country code.
pub async fn search(
    http: &reqwest::Client,
    name: &str,
    tag: &str,
    country: &str,
    limit: u32,
) -> anyhow::Result<Vec<Track>> {
    let mut p = vec![
        ("limit", limit.to_string()),
        ("order", "clickcount".into()),
        ("reverse", "true".into()),
    ];
    if !name.is_empty() {
        p.push(("name", name.into()));
    }
    if !tag.is_empty() {
        p.push(("tag", tag.into()));
    }
    if !country.is_empty() {
        p.push(("countrycode", country.into()));
    }
    query(http, "stations/search", &p).await
}

/// Tells the directory a station was played (it uses this to rank popular stations).
pub async fn count_click(http: &reqwest::Client, station_uuid: &str) {
    let i = *WORKING.get_or_init(Default::default).lock().unwrap();
    let _ = http
        .get(format!("{}/json/url/{station_uuid}", MIRRORS[i]))
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_stations() {
        let json = r#"[
          {"stationuuid":"a1","name":" Jazz FM ","url":"http://x/old","url_resolved":"https://jazz.example/stream",
           "favicon":"https://jazz.example/icon.png","tags":"jazz,smooth jazz,lounge,extra","country":"Germany",
           "codec":"MP3","bitrate":128},
          {"stationuuid":"a2","name":"Dup","url_resolved":"https://jazz.example/stream"},
          {"stationuuid":"a3","name":"Bad","url_resolved":"rtsp://nope"},
          {"stationuuid":"a4","name":"Plain","url":"http://plain.example/live","favicon":"http://insecure/icon.png"}
        ]"#;
        let list: Vec<Station> = serde_json::from_str(json).unwrap();
        let t = parse(list);
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].title, "Jazz FM");
        assert_eq!(t[0].artist, "Germany · jazz, smooth jazz, lounge");
        assert_eq!(t[0].album, "MP3 128 kbps");
        assert_eq!(t[0].art.as_deref(), Some("https://jazz.example/icon.png"));
        assert_eq!(t[0].duration, 0.0);
        assert_eq!(t[1].uri, "http://plain.example/live");
        assert_eq!(t[1].art, None, "insecure icons are dropped");
    }
}
