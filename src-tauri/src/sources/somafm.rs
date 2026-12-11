//! SomaFM: about 40 listener-supported, ad-free radio channels. Free, no key.

use super::{get_json, new_track, non_empty};
use crate::db::Track;
use serde::Deserialize;

#[derive(Deserialize, Default)]
#[serde(default)]
struct Channels {
    channels: Vec<Channel>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Channel {
    id: String,
    title: String,
    description: String,
    genre: String,
    image: String,
    largeimage: String,
    xlimage: String,
    listeners: String,
}

fn to_track(c: Channel) -> Option<Track> {
    if c.id.is_empty() || !c.id.chars().all(|ch| ch.is_ascii_alphanumeric()) {
        return None;
    }
    let mut t = new_track(
        "radio",
        format!("https://ice2.somafm.com/{}-128-mp3", c.id),
        format!("SomaFM {}", c.title.trim()),
        c.description.trim().to_string(),
    );
    t.album = "SomaFM · mp3 128 kbps".into();
    t.genre = c.genre.split('|').next().map(|g| {
        let mut ch = g.chars();
        ch.next()
            .map(|f| f.to_uppercase().collect::<String>() + ch.as_str())
            .unwrap_or_default()
    });
    t.art = non_empty(Some(c.xlimage))
        .or(non_empty(Some(c.largeimage)))
        .or(non_empty(Some(c.image)))
        .filter(|a| a.starts_with("https://"));
    t.play_count = c.listeners.parse().unwrap_or(0);
    Some(t)
}

fn parse(c: Channels) -> Vec<Track> {
    let mut v: Vec<Track> = c.channels.into_iter().filter_map(to_track).collect();
    // Most listened first; play_count is only used for sorting here and reset after.
    v.sort_by_key(|t| std::cmp::Reverse(t.play_count));
    for t in &mut v {
        t.play_count = 0;
    }
    v
}

pub async fn channels(http: &reqwest::Client) -> anyhow::Result<Vec<Track>> {
    let c: Channels = get_json(http.get("https://api.somafm.com/channels.json")).await?;
    Ok(parse(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_channels() {
        let c: Channels = serde_json::from_str(
            r#"{"channels":[
              {"id":"groovesalad","title":"Groove Salad","description":"Ambient beats","genre":"ambient|electronica",
               "image":"https://api.somafm.com/img/groovesalad120.png","listeners":"900"},
              {"id":"bad/../id","title":"x"},
              {"id":"dronezone","title":"Drone Zone","listeners":"1200"}
            ]}"#,
        )
        .unwrap();
        let t = parse(c);
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].title, "SomaFM Drone Zone");
        assert_eq!(t[1].uri, "https://ice2.somafm.com/groovesalad-128-mp3");
        assert_eq!(t[1].genre.as_deref(), Some("Ambient"));
        assert_eq!(t[1].play_count, 0);
    }
}
