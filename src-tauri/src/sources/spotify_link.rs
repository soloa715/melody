//! Reads the song list of a public Spotify playlist or album from its embed page, the
//! same page Spotify serves for players on other websites. No account or developer key
//! is needed; Melody only takes the names and finds the songs elsewhere.

use super::links::Entry;
use anyhow::{anyhow, Result};
use serde_json::Value;

/// ("playlist" | "album", id) for a Spotify link or URI.
pub fn parse(link: &str) -> Option<(&'static str, String)> {
    let link = link.trim();
    let rest = if let Some(r) = link.strip_prefix("spotify:") {
        r.replace(':', "/")
    } else {
        let u = url::Url::parse(link).ok()?;
        if !u.host_str()?.ends_with("spotify.com") {
            return None;
        }
        u.path().trim_start_matches('/').to_string()
    };
    let parts: Vec<&str> = rest.split('/').filter(|p| !p.is_empty()).collect();
    for w in parts.windows(2) {
        let kind = match w[0] {
            "playlist" => "playlist",
            "album" => "album",
            _ => continue,
        };
        let id = w[1];
        if !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Some((kind, id.to_string()));
        }
    }
    None
}

/// The page's embedded data: (name, songs).
pub fn read_embed(html: &str) -> Result<(String, Vec<Entry>)> {
    const START: &str = r#"<script id="__NEXT_DATA__" type="application/json">"#;
    let i = html
        .find(START)
        .ok_or_else(|| anyhow!("Spotify's page didn't include the song list"))?
        + START.len();
    let j = html[i..]
        .find("</script>")
        .ok_or_else(|| anyhow!("Spotify's page was cut off"))?;
    let v: Value = serde_json::from_str(&html[i..i + j])?;
    let e = v
        .pointer("/props/pageProps/state/data/entity")
        .ok_or_else(|| anyhow!("That playlist is private or doesn't exist"))?;
    let name = e
        .get("name")
        .or_else(|| e.get("title"))
        .and_then(Value::as_str)
        .unwrap_or("Spotify playlist")
        .to_string();
    let album = (e.get("type").and_then(Value::as_str) == Some("album")).then(|| name.clone());
    let list = e
        .get("trackList")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let entries = list
        .iter()
        .filter_map(|t| {
            let title = t.get("title")?.as_str()?.trim().to_string();
            let artists = t.get("subtitle").and_then(Value::as_str).unwrap_or("");
            // "Artist A,\u{a0}Artist B": the first is the main artist. Only that
            // separator counts: "Tyler, The Creator" is one artist.
            let artist = artists
                .split(",\u{a0}")
                .next()
                .unwrap_or("")
                .trim_matches(|c: char| c.is_whitespace() || c == '\u{a0}')
                .to_string();
            Some(Entry {
                location: None,
                title,
                artist,
                album: album.clone().unwrap_or_default(),
                duration: t.get("duration").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0,
            })
        })
        .filter(|e| !e.title.is_empty())
        .collect();
    Ok((name, entries))
}

pub async fn fetch(http: &reqwest::Client, link: &str) -> Result<(String, Vec<Entry>)> {
    let (kind, id) =
        parse(link).ok_or_else(|| anyhow!("That isn't a Spotify playlist or album link"))?;
    let html = http
        .get(format!("https://open.spotify.com/embed/{kind}/{id}"))
        .header("Accept-Language", "en")
        .send()
        .await?
        .error_for_status()
        .map_err(|_| anyhow!("Spotify couldn't open that playlist (is it public?)"))?
        .text()
        .await?;
    read_embed(&html)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_links() {
        assert_eq!(
            parse("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M?si=abc"),
            Some(("playlist", "37i9dQZF1DXcBWIGoYBM5M".into()))
        );
        assert_eq!(
            parse("https://open.spotify.com/intl-de/album/4m2880jivSbbyEGAKfITCa"),
            Some(("album", "4m2880jivSbbyEGAKfITCa".into()))
        );
        assert_eq!(
            parse("spotify:playlist:37i9dQZF1DXcBWIGoYBM5M"),
            Some(("playlist", "37i9dQZF1DXcBWIGoYBM5M".into()))
        );
        assert_eq!(parse("https://example.com/playlist/abc"), None);
        assert_eq!(parse("https://open.spotify.com/track/abc"), None);
    }

    #[test]
    fn reads_the_embed_page() {
        let html = r#"<html><script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"data":{"entity":{"type":"playlist","name":"Today’s Top Hits","trackList":[{"title":"VOGUE (feat. Tame Impala & FKA Twigs)","subtitle":"Don Toliver,\u00a0Tame Impala","duration":187906},{"title":"EARFQUAKE","subtitle":"Tyler, The Creator,\u00a0Playboi Carti","duration":190000},{"title":"","subtitle":"x"}]}}}}}}</script></html>"#;
        let (name, e) = read_embed(html).unwrap();
        assert_eq!(name, "Today’s Top Hits");
        assert_eq!(e.len(), 2);
        assert_eq!(e[0].artist, "Don Toliver");
        assert_eq!(e[1].artist, "Tyler, The Creator");
        assert!((e[0].duration - 187.906).abs() < 0.01);
    }
}
