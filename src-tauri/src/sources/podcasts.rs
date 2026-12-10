//! Podcasts: search the iTunes podcast directory (free, no key) and read RSS feeds.

use super::{get_json, new_track, non_empty, Item, Page};
use serde::Deserialize;

#[derive(Deserialize)]
struct ItunesResults {
    results: Vec<ItunesPodcast>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ItunesPodcast {
    feed_url: Option<String>,
    collection_name: Option<String>,
    artist_name: Option<String>,
    artwork_url600: Option<String>,
    artwork_url100: Option<String>,
}

fn parse_search(r: ItunesResults) -> Vec<Item> {
    r.results
        .into_iter()
        .filter_map(|p| {
            Some(Item {
                id: non_empty(p.feed_url)?,
                kind: "podcast".into(),
                title: p.collection_name.unwrap_or_default(),
                subtitle: p.artist_name.unwrap_or_default(),
                art: non_empty(p.artwork_url600).or(non_empty(p.artwork_url100)),
                source: "podcast".into(),
            })
        })
        .collect()
}

pub async fn search(http: &reqwest::Client, term: &str) -> anyhow::Result<Vec<Item>> {
    let r: ItunesResults = get_json(http.get("https://itunes.apple.com/search").query(&[
        ("media", "podcast"),
        ("term", term),
        ("limit", "40"),
    ]))
    .await?;
    Ok(parse_search(r))
}

/// Popular podcasts for the start page (iTunes top chart, US store).
pub async fn top(http: &reqwest::Client) -> anyhow::Result<Vec<Item>> {
    #[derive(Deserialize)]
    struct Feed {
        feed: Results,
    }
    #[derive(Deserialize)]
    struct Results {
        results: Vec<Entry>,
    }
    #[derive(Deserialize)]
    struct Entry {
        id: String,
    }
    let chart: Feed = get_json(
        http.get("https://rss.applemarketingtools.com/api/v2/us/podcasts/top/30/podcasts.json"),
    )
    .await?;
    let ids: Vec<String> = chart.feed.results.into_iter().map(|e| e.id).collect();
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let r: ItunesResults = get_json(
        http.get("https://itunes.apple.com/lookup")
            .query(&[("id", ids.join(",")), ("entity", "podcast".into())]),
    )
    .await?;
    Ok(parse_search(r))
}

/// Parses "HH:MM:SS", "MM:SS" or plain seconds.
fn parse_duration(s: &str) -> f64 {
    s.trim()
        .split(':')
        .try_fold(0.0, |acc, p| {
            p.trim().parse::<f64>().map(|v| acc * 60.0 + v)
        })
        .unwrap_or(0.0)
}

/// Unix time from an RFC 2822 date such as "Tue, 10 Jun 2025 04:00:00 +0000".
fn parse_date(s: &str) -> Option<i64> {
    const MONTHS: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let parts: Vec<&str> = s.split_whitespace().collect();
    let p = if parts.first()?.ends_with(',') {
        &parts[1..]
    } else {
        &parts[..]
    };
    let day: i64 = p.first()?.parse().ok()?;
    let month = MONTHS.iter().position(|m| {
        p.get(1)
            .map(|x| x.to_ascii_lowercase().starts_with(m))
            .unwrap_or(false)
    })? as i64
        + 1;
    let year: i64 = p.get(2)?.parse().ok()?;
    let hms: Vec<i64> = p
        .get(3)
        .map(|t| t.split(':').filter_map(|x| x.parse().ok()).collect())
        .unwrap_or_default();
    // Days since epoch (civil calendar algorithm).
    let (y, m) = if month <= 2 {
        (year - 1, month + 9)
    } else {
        (year, month - 3)
    };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * m + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(
        days * 86400
            + hms.first().copied().unwrap_or(0) * 3600
            + hms.get(1).copied().unwrap_or(0) * 60
            + hms.get(2).copied().unwrap_or(0),
    )
}

/// Reads a podcast RSS feed into a page of episodes (newest first).
pub fn parse_feed(feed_url: &str, xml: &str) -> anyhow::Result<Page> {
    let doc = roxmltree::Document::parse(xml)?;
    let channel = doc
        .descendants()
        .find(|n| n.has_tag_name("channel"))
        .ok_or_else(|| anyhow::anyhow!("not a podcast feed"))?;
    let child_text = |node: roxmltree::Node, name: &str| -> Option<String> {
        node.children()
            .find(|c| c.tag_name().name() == name)
            .and_then(|c| c.text())
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
    };
    let image = |node: roxmltree::Node| -> Option<String> {
        node.children()
            .find(|c| c.tag_name().name() == "image")
            .and_then(|c| {
                c.attribute("href")
                    .map(String::from)
                    .or_else(|| child_text(c, "url"))
            })
    };
    let title = child_text(channel, "title").unwrap_or_else(|| "Podcast".into());
    let author = child_text(channel, "author").unwrap_or_default();
    let art = image(channel);
    let item = Item {
        id: feed_url.into(),
        kind: "podcast".into(),
        title: title.clone(),
        subtitle: author,
        art: art.clone(),
        source: "podcast".into(),
    };

    let mut tracks = Vec::new();
    for ep in channel.children().filter(|c| c.has_tag_name("item")) {
        let Some(url) = ep
            .children()
            .find(|c| c.has_tag_name("enclosure"))
            .and_then(|e| e.attribute("url"))
        else {
            continue;
        };
        let mut t = new_track(
            "podcast",
            url.to_string(),
            child_text(ep, "title").unwrap_or_else(|| "Episode".into()),
            title.clone(),
        );
        t.album = title.clone();
        t.duration = child_text(ep, "duration")
            .map(|d| parse_duration(&d))
            .unwrap_or(0.0);
        t.art = image(ep).or_else(|| art.clone());
        if let Some(d) = child_text(ep, "pubDate").and_then(|d| parse_date(&d)) {
            t.date_added = d;
            t.year = Some((1970 + d / 31_556_952) as i32);
        }
        t.extra = Some(feed_url.to_string());
        tracks.push(t);
    }
    tracks.sort_by_key(|t| std::cmp::Reverse(t.date_added));
    let description = child_text(channel, "summary").or_else(|| child_text(channel, "description"));
    Ok(Page {
        item,
        tracks,
        items: vec![],
        description,
    })
}

pub async fn feed(http: &reqwest::Client, feed_url: &str) -> anyhow::Result<Page> {
    let r = http.get(feed_url).send().await?;
    if !r.status().is_success() {
        anyhow::bail!("feed answered {}", r.status());
    }
    let text = r.text().await?;
    parse_feed(feed_url, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FEED: &str = r#"<?xml version="1.0"?>
<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
<channel>
  <title>Test Cast</title>
  <itunes:author>Some Host</itunes:author>
  <itunes:image href="https://img.example/show.jpg"/>
  <description>About things</description>
  <item>
    <title>Older</title>
    <pubDate>Mon, 02 Jun 2025 10:00:00 +0000</pubDate>
    <enclosure url="https://cdn.example/1.mp3" type="audio/mpeg" length="1"/>
    <itunes:duration>45:30</itunes:duration>
  </item>
  <item>
    <title>Newer</title>
    <pubDate>Tue, 10 Jun 2025 04:00:00 +0000</pubDate>
    <enclosure url="https://cdn.example/2.mp3" type="audio/mpeg" length="1"/>
    <itunes:duration>3725</itunes:duration>
    <itunes:image href="https://img.example/ep2.jpg"/>
  </item>
  <item><title>No audio</title></item>
</channel>
</rss>"#;

    #[test]
    fn parses_feed() {
        let p = parse_feed("https://feed.example/rss", FEED).unwrap();
        assert_eq!(p.item.title, "Test Cast");
        assert_eq!(p.item.subtitle, "Some Host");
        assert_eq!(p.item.art.as_deref(), Some("https://img.example/show.jpg"));
        assert_eq!(p.description.as_deref(), Some("About things"));
        assert_eq!(p.tracks.len(), 2);
        assert_eq!(p.tracks[0].title, "Newer");
        assert_eq!(p.tracks[0].duration, 3725.0);
        assert_eq!(
            p.tracks[0].art.as_deref(),
            Some("https://img.example/ep2.jpg")
        );
        assert_eq!(p.tracks[1].duration, 2730.0);
        assert_eq!(
            p.tracks[1].art.as_deref(),
            Some("https://img.example/show.jpg")
        );
        assert_eq!(p.tracks[0].source, "podcast");
        assert_eq!(
            p.tracks[0].extra.as_deref(),
            Some("https://feed.example/rss")
        );
    }

    #[test]
    fn parses_dates() {
        assert_eq!(parse_date("Thu, 01 Jan 1970 00:00:10 +0000"), Some(10));
        assert_eq!(
            parse_date("Tue, 10 Jun 2025 04:00:00 +0000"),
            Some(1749528000)
        );
        assert_eq!(parse_date("garbage"), None);
    }

    #[test]
    fn parses_itunes_search() {
        let r: ItunesResults = serde_json::from_str(
            r#"{"results":[{"feedUrl":"https://f/rss","collectionName":"Show","artistName":"Me","artworkUrl600":"https://a/600.jpg"},{"collectionName":"No feed"}]}"#,
        )
        .unwrap();
        let items = parse_search(r);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "https://f/rss");
        assert_eq!(items[0].art.as_deref(), Some("https://a/600.jpg"));
    }
}
