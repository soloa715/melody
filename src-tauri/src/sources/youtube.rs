//! YouTube, the allowed way: search through the YouTube Data API v3 with the user's own
//! API key, and play in YouTube's official embedded player (a visible video, with
//! YouTube's ads), never by pulling out the audio stream.
//!
//! A search costs 100 of the 10,000 free daily quota units, so results are kept small.

use super::{get_json, new_track};
use crate::db::Track;
use serde::Deserialize;

const API: &str = "https://www.googleapis.com/youtube/v3";

#[derive(Deserialize, Default)]
#[serde(default)]
struct List<T> {
    items: Vec<T>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct SearchItem {
    id: SearchId,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct SearchId {
    video_id: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Video {
    id: String,
    snippet: Snippet,
    content_details: Details,
    status: Option<VStatus>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct VStatus {
    embeddable: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Snippet {
    title: String,
    channel_title: String,
    published_at: String,
    thumbnails: Thumbs,
    live_broadcast_content: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Thumbs {
    medium: Option<Thumb>,
    high: Option<Thumb>,
    default: Option<Thumb>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Thumb {
    url: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Details {
    duration: String,
}

/// Parses an ISO 8601 duration such as "PT1H2M3S" into seconds.
pub fn parse_duration(s: &str) -> f64 {
    let Some(rest) = s.strip_prefix('P') else {
        return 0.0;
    };
    let mut total = 0.0;
    let mut num = String::new();
    let mut in_time = false;
    for c in rest.chars() {
        match c {
            'T' => in_time = true,
            '0'..='9' | '.' => num.push(c),
            _ => {
                let n: f64 = num.parse().unwrap_or(0.0);
                num.clear();
                total += n * match (c, in_time) {
                    ('W', false) => 604800.0,
                    ('D', false) => 86400.0,
                    ('H', true) => 3600.0,
                    ('M', true) => 60.0,
                    ('S', true) => 1.0,
                    _ => 0.0,
                };
            }
        }
    }
    total
}

/// Turns "Artist - Song (Official Video)" into ("Artist", "Song"); falls back to the
/// channel name (without " - Topic" or "VEVO") as the artist.
pub fn split_title(title: &str, channel: &str) -> (String, String) {
    let clean = |s: &str| {
        let mut s = s.to_string();
        for junk in [
            "(Official Music Video)",
            "(Official Video)",
            "(Official Audio)",
            "(Official Lyric Video)",
            "(Lyric Video)",
            "(Lyrics)",
            "[Official Music Video]",
            "[Official Video]",
            "[Official Audio]",
            "(Audio)",
            "(Visualizer)",
            "[HD]",
            "(HD)",
        ] {
            if let Some(i) = s.to_lowercase().find(&junk.to_lowercase()) {
                s.replace_range(i..i + junk.len(), "");
            }
        }
        s.trim().to_string()
    };
    for sep in [" - ", " – ", " — ", " | "] {
        if let Some((a, t)) = title.split_once(sep) {
            if !a.trim().is_empty() && !t.trim().is_empty() {
                return (a.trim().to_string(), clean(t));
            }
        }
    }
    let artist = channel
        .trim_end_matches(" - Topic")
        .trim_end_matches("VEVO")
        .trim()
        .to_string();
    (artist, clean(title))
}

pub fn to_track(v: Video) -> Option<Track> {
    // Skip videos whose owners turned off playing outside youtube.com.
    let blocked = v.status.as_ref().and_then(|s| s.embeddable) == Some(false);
    if blocked || v.id.is_empty() || v.snippet.live_broadcast_content == "upcoming" {
        return None;
    }
    let (artist, title) = split_title(&v.snippet.title, &v.snippet.channel_title);
    let mut t = new_track("youtube", format!("youtube:{}", v.id), title, artist);
    t.album = "YouTube".into();
    t.duration = parse_duration(&v.content_details.duration);
    t.year = v.snippet.published_at.get(..4).and_then(|y| y.parse().ok());
    let th = v.snippet.thumbnails;
    t.art = th
        .high
        .or(th.medium)
        .or(th.default)
        .map(|x| x.url)
        .filter(|u| u.starts_with("https://"));
    Some(t)
}

fn check_key(key: &str) -> anyhow::Result<()> {
    if key.trim().is_empty() {
        anyhow::bail!("Add your YouTube API key in Settings first");
    }
    Ok(())
}

async fn videos(http: &reqwest::Client, key: &str, ids: &[String]) -> anyhow::Result<Vec<Track>> {
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let list: List<Video> = get_json(http.get(format!("{API}/videos")).query(&[
        ("part", "snippet,contentDetails,status"),
        ("id", &ids.join(",")),
        ("key", key),
    ]))
    .await?;
    // Keep the search order.
    let mut out: Vec<Track> = list.items.into_iter().filter_map(to_track).collect();
    out.sort_by_key(|t| ids.iter().position(|i| t.uri.ends_with(i.as_str())));
    Ok(out)
}

pub async fn search(http: &reqwest::Client, key: &str, query: &str) -> anyhow::Result<Vec<Track>> {
    check_key(key)?;
    let found: List<SearchItem> = get_json(http.get(format!("{API}/search")).query(&[
        ("part", "snippet"),
        ("type", "video"),
        ("videoEmbeddable", "true"),
        // Only videos that may be played outside youtube.com.
        ("videoSyndicated", "true"),
        ("maxResults", "25"),
        ("q", query),
        ("key", key),
    ]))
    .await?;
    let ids: Vec<String> = found
        .items
        .into_iter()
        .map(|i| i.id.video_id)
        .filter(|i| !i.is_empty())
        .collect();
    videos(http, key, &ids).await
}

/// The most popular music videos right now, for a two-letter region code.
pub async fn popular(
    http: &reqwest::Client,
    key: &str,
    region: &str,
) -> anyhow::Result<Vec<Track>> {
    check_key(key)?;
    let mut q = vec![
        ("part", "snippet,contentDetails,status"),
        ("chart", "mostPopular"),
        ("videoCategoryId", "10"),
        ("maxResults", "50"),
        ("key", key),
    ];
    if region.len() == 2 {
        q.push(("regionCode", region));
    }
    let list: List<Video> = get_json(http.get(format!("{API}/videos")).query(&q)).await?;
    Ok(list.items.into_iter().filter_map(to_track).collect())
}

/// Pulls the video id out of a YouTube link (watch, youtu.be, shorts, music, embed).
pub fn video_id(url: &str) -> Option<String> {
    let u = url::Url::parse(url.trim()).ok()?;
    let host = u
        .host_str()?
        .trim_start_matches("www.")
        .trim_start_matches("m.");
    let id = match host {
        "youtu.be" => u.path_segments()?.next()?.to_string(),
        "youtube.com" | "music.youtube.com" | "youtube-nocookie.com" => {
            let mut seg = u.path_segments()?;
            match seg.next()? {
                "watch" => u.query_pairs().find(|(k, _)| k == "v")?.1.into_owned(),
                "shorts" | "embed" | "live" | "v" => seg.next()?.to_string(),
                _ => return None,
            }
        }
        _ => return None,
    };
    let ok = id.len() == 11
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    ok.then_some(id)
}

pub async fn by_link(http: &reqwest::Client, key: &str, url: &str) -> anyhow::Result<Track> {
    let id = video_id(url).ok_or_else(|| anyhow::anyhow!("That isn't a YouTube video link"))?;
    if key.trim().is_empty() {
        // Without a key we can still play it; we just don't know its title yet.
        return Ok(new_track(
            "youtube",
            format!("youtube:{id}"),
            "YouTube video".into(),
            String::new(),
        ));
    }
    videos(http, key, &[id]).await?.pop().ok_or_else(|| {
        anyhow::anyhow!("That video's owner doesn't allow playing it outside YouTube")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(parse_duration("PT3M33S"), 213.0);
        assert_eq!(parse_duration("PT1H2M3S"), 3723.0);
        assert_eq!(parse_duration("PT45S"), 45.0);
        assert_eq!(parse_duration("P1DT1S"), 86401.0);
        assert_eq!(parse_duration("P0D"), 0.0);
        assert_eq!(parse_duration("junk"), 0.0);
    }

    #[test]
    fn titles() {
        assert_eq!(
            split_title("Daft Punk - Get Lucky (Official Video)", "DaftPunkVEVO"),
            ("Daft Punk".into(), "Get Lucky".into())
        );
        assert_eq!(
            split_title("Clair de Lune", "Claude Debussy - Topic"),
            ("Claude Debussy".into(), "Clair de Lune".into())
        );
        assert_eq!(
            split_title("Song [Official Audio]", "SomeArtistVEVO"),
            ("SomeArtist".into(), "Song".into())
        );
    }

    #[test]
    fn links() {
        let id = Some("dQw4w9WgXcQ".to_string());
        assert_eq!(
            video_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=1"),
            id
        );
        assert_eq!(video_id("https://youtu.be/dQw4w9WgXcQ?si=x"), id);
        assert_eq!(
            video_id("https://music.youtube.com/watch?v=dQw4w9WgXcQ"),
            id
        );
        assert_eq!(video_id("https://youtube.com/shorts/dQw4w9WgXcQ"), id);
        assert_eq!(video_id("https://m.youtube.com/watch?v=dQw4w9WgXcQ"), id);
        assert_eq!(video_id("https://example.com/watch?v=dQw4w9WgXcQ"), None);
        assert_eq!(video_id("https://youtube.com/watch?v=short"), None);
    }

    #[test]
    fn parses_api_response() {
        let json = r#"{"items":[{"id":"abcdefghijk","snippet":{"title":"Artist - Tune",
          "channelTitle":"ArtistVEVO","publishedAt":"2019-05-01T00:00:00Z",
          "thumbnails":{"high":{"url":"https://i.ytimg.com/vi/x/hq.jpg"}},
          "liveBroadcastContent":"none"},"contentDetails":{"duration":"PT4M1S"}}]}"#;
        let l: List<Video> = serde_json::from_str(json).unwrap();
        let t = to_track(l.items.into_iter().next().unwrap()).unwrap();
        assert_eq!(t.uri, "youtube:abcdefghijk");
        assert_eq!((t.artist.as_str(), t.title.as_str()), ("Artist", "Tune"));
        assert_eq!(t.duration, 241.0);
        assert_eq!(t.year, Some(2019));
        assert_eq!(t.source, "youtube");
    }

    #[test]
    fn drops_videos_that_cannot_be_embedded() {
        let json = r#"{"items":[
          {"id":"aaaaaaaaaaa","snippet":{"title":"A - B"},"status":{"embeddable":false}},
          {"id":"bbbbbbbbbbb","snippet":{"title":"C - D"},"status":{"embeddable":true}},
          {"id":"ccccccccccc","snippet":{"title":"E - F"}}]}"#;
        let l: List<Video> = serde_json::from_str(json).unwrap();
        let ids: Vec<String> = l
            .items
            .into_iter()
            .filter_map(to_track)
            .map(|t| t.uri)
            .collect();
        assert_eq!(ids, ["youtube:bbbbbbbbbbb", "youtube:ccccccccccc"]);
    }
}
