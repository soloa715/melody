//! Audius: a free, open music streaming network with a public API (no key).

use super::{get_json, new_track, Item, SearchResults};
use crate::db::Track;
use serde::Deserialize;
use serde_json::Value;
use tokio::sync::Mutex;

const APP: &str = "Melody";
static HOST: Mutex<Option<String>> = Mutex::const_new(None);

/// Audius asks clients to pick one of its discovery nodes.
async fn host(http: &reqwest::Client) -> anyhow::Result<String> {
    let mut h = HOST.lock().await;
    if let Some(h) = h.as_ref() {
        return Ok(h.clone());
    }
    #[derive(Deserialize)]
    struct Hosts {
        data: Vec<String>,
    }
    let picked = match get_json::<Hosts>(http.get("https://api.audius.co")).await {
        Ok(list) if !list.data.is_empty() => {
            let i = (crate::db::now() as usize) % list.data.len();
            list.data[i].clone()
        }
        _ => "https://api.audius.co".into(),
    };
    *h = Some(picked.clone());
    Ok(picked)
}

async fn reset_host() {
    *HOST.lock().await = None;
}

pub async fn stream_url(http: &reqwest::Client, id: &str) -> anyhow::Result<String> {
    Ok(format!(
        "{}/v1/tracks/{id}/stream?app_name={APP}",
        host(http).await?
    ))
}

fn artwork(v: &Value) -> Option<String> {
    ["480x480", "1000x1000", "150x150"]
        .iter()
        .find_map(|k| v[*k].as_str().map(String::from))
}

fn to_track(v: &Value) -> Option<Track> {
    let id = v["id"].as_str()?;
    if v["is_streamable"] == false {
        return None;
    }
    let mut t = new_track(
        "audius",
        format!("audius://{id}"),
        v["title"].as_str().unwrap_or("Untitled").into(),
        v["user"]["name"]
            .as_str()
            .unwrap_or("Unknown Artist")
            .into(),
    );
    t.album = "Audius".into();
    t.duration = v["duration"].as_f64().unwrap_or(0.0);
    t.genre = v["genre"]
        .as_str()
        .filter(|g| !g.is_empty())
        .map(String::from);
    t.art = artwork(&v["artwork"]);
    Some(t)
}

fn to_playlist(v: &Value) -> Option<Item> {
    Some(Item {
        id: v["id"].as_str()?.into(),
        kind: if v["is_album"] == true {
            "album"
        } else {
            "playlist"
        }
        .into(),
        title: v["playlist_name"].as_str().unwrap_or_default().into(),
        subtitle: v["user"]["name"].as_str().unwrap_or_default().into(),
        art: artwork(&v["artwork"]),
        source: "audius".into(),
    })
}

async fn get(http: &reqwest::Client, path: &str, params: &[(&str, &str)]) -> anyhow::Result<Value> {
    let h = host(http).await?;
    let r = get_json::<Value>(
        http.get(format!("{h}/v1{path}"))
            .query(&[("app_name", APP)])
            .query(params)
            .timeout(std::time::Duration::from_secs(15)),
    )
    .await;
    if r.is_err() {
        reset_host().await;
    }
    r
}

fn tracks(v: &Value) -> Vec<Track> {
    v["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(to_track)
        .collect()
}

/// Trending tracks, optionally for a genre ("Electronic", "Hip-Hop/Rap", …) and time
/// range ("week", "month", "allTime").
pub async fn trending(
    http: &reqwest::Client,
    genre: &str,
    time: &str,
) -> anyhow::Result<Vec<Track>> {
    let mut p = vec![("time", if time.is_empty() { "week" } else { time })];
    if !genre.is_empty() {
        p.push(("genre", genre));
    }
    Ok(tracks(&get(http, "/tracks/trending", &p).await?))
}

pub async fn search(http: &reqwest::Client, q: &str) -> anyhow::Result<SearchResults> {
    let params = [("query", q)];
    let (t, p) = futures::join!(
        get(http, "/tracks/search", &params),
        get(http, "/playlists/search", &params)
    );
    Ok(SearchResults {
        tracks: tracks(&t?),
        items: p
            .map(|p| {
                p["data"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(to_playlist)
                    .collect()
            })
            .unwrap_or_default(),
    })
}

pub async fn playlist(http: &reqwest::Client, id: &str) -> anyhow::Result<super::Page> {
    let info = get(http, &format!("/playlists/{id}"), &[]).await?;
    let item = info["data"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(to_playlist)
        .unwrap_or_default();
    let t = get(http, &format!("/playlists/{id}/tracks"), &[]).await?;
    Ok(super::Page {
        item,
        tracks: tracks(&t),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tracks() {
        let v: Value = serde_json::from_str(
            r#"{"data":[
              {"id":"D7KyD","title":"Tune","duration":201,"genre":"Electronic","user":{"name":"Maker"},
               "artwork":{"150x150":"https://a/150.jpg","480x480":"https://a/480.jpg"}},
              {"id":"x","title":"Gated","is_streamable":false,"user":{"name":"Y"}}
            ]}"#,
        )
        .unwrap();
        let t = tracks(&v);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].uri, "audius://D7KyD");
        assert_eq!(t[0].artist, "Maker");
        assert_eq!(t[0].art.as_deref(), Some("https://a/480.jpg"));
    }
}
