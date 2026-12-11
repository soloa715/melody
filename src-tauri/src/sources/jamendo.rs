//! Jamendo: over 600,000 Creative Commons songs, free to stream.
//!
//! The API needs a free client id from https://devportal.jamendo.com, which the user
//! pastes into Settings. Song URLs are plain MP3 links, so no logical URI is needed.

use super::{get_json, new_track, non_empty, Item, Page, SearchResults};
use crate::db::Track;
use serde::Deserialize;

const API: &str = "https://api.jamendo.com/v3.0";

#[derive(Deserialize, Default)]
#[serde(default)]
struct Res<T> {
    headers: Headers,
    results: Vec<T>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Headers {
    status: String,
    error_message: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct JTrack {
    name: String,
    artist_name: String,
    album_name: String,
    position: Option<u32>,
    duration: f64,
    releasedate: String,
    album_image: String,
    image: String,
    audio: String,
    musicinfo: Option<MusicInfo>,
    license_ccurl: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct MusicInfo {
    tags: Tags,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Tags {
    genres: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct JAlbum {
    id: String,
    name: String,
    artist_name: String,
    releasedate: String,
    image: String,
}

fn year(date: &str) -> Option<i32> {
    date.get(..4).and_then(|y| y.parse().ok())
}

fn to_track(t: JTrack) -> Option<Track> {
    if !t.audio.starts_with("https://") {
        return None;
    }
    let mut x = new_track("jamendo", t.audio, t.name, t.artist_name);
    x.album = t.album_name;
    x.duration = t.duration;
    x.track_number = t.position;
    x.year = year(&t.releasedate);
    x.art = non_empty(Some(t.album_image))
        .or(non_empty(Some(t.image)))
        .filter(|a| a.starts_with("https://"));
    x.genre = t
        .musicinfo
        .and_then(|m| m.tags.genres.into_iter().next())
        .map(|g| {
            let mut c = g.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        });
    // Keep the licence link so the app can show it.
    x.extra = non_empty(Some(t.license_ccurl));
    Some(x)
}

fn to_item(a: JAlbum) -> Item {
    Item {
        id: a.id,
        kind: "album".into(),
        title: a.name,
        subtitle: match year(&a.releasedate) {
            Some(y) => format!("{} · {y}", a.artist_name),
            None => a.artist_name,
        },
        art: non_empty(Some(a.image)).filter(|a| a.starts_with("https://")),
        source: "jamendo".into(),
    }
}

async fn get<T: serde::de::DeserializeOwned + Default>(
    http: &reqwest::Client,
    client_id: &str,
    path: &str,
    params: &[(&str, &str)],
) -> anyhow::Result<Vec<T>> {
    if client_id.trim().is_empty() {
        anyhow::bail!("Add your free Jamendo client id in Settings to use Jamendo");
    }
    let r: Res<T> = get_json(
        http.get(format!("{API}{path}"))
            .query(&[
                ("client_id", client_id.trim()),
                ("format", "json"),
                ("audioformat", "mp32"),
                ("imagesize", "600"),
            ])
            .query(params),
    )
    .await?;
    if r.headers.status == "failed" {
        anyhow::bail!("Jamendo: {}", r.headers.error_message);
    }
    Ok(r.results)
}

/// Popular songs, optionally in one genre tag ("rock", "electronic", "lounge"…).
/// `order` is "popularity_week", "popularity_month", "popularity_total" or "releasedate_desc".
pub async fn popular(
    http: &reqwest::Client,
    client_id: &str,
    tag: &str,
    order: &str,
) -> anyhow::Result<Vec<Track>> {
    let order = if order.is_empty() {
        "popularity_week"
    } else {
        order
    };
    let mut p = vec![
        ("order", order),
        ("limit", "100"),
        ("include", "musicinfo licenses"),
    ];
    if !tag.is_empty() {
        p.push(("tags", tag));
    }
    let r: Vec<JTrack> = get(http, client_id, "/tracks/", &p).await?;
    Ok(r.into_iter().filter_map(to_track).collect())
}

pub async fn search(
    http: &reqwest::Client,
    client_id: &str,
    q: &str,
) -> anyhow::Result<SearchResults> {
    let p = [
        ("search", q),
        ("limit", "60"),
        ("include", "musicinfo licenses"),
    ];
    let ap = [("namesearch", q), ("limit", "30")];
    let (tracks, albums) = futures::join!(
        get::<JTrack>(http, client_id, "/tracks/", &p),
        get::<JAlbum>(http, client_id, "/albums/", &ap),
    );
    Ok(SearchResults {
        tracks: tracks?.into_iter().filter_map(to_track).collect(),
        items: albums
            .unwrap_or_default()
            .into_iter()
            .map(to_item)
            .collect(),
    })
}

pub async fn album(http: &reqwest::Client, client_id: &str, id: &str) -> anyhow::Result<Page> {
    let p = [
        ("album_id", id),
        ("order", "position"),
        ("limit", "200"),
        ("include", "musicinfo licenses"),
    ];
    let ap = [("id", id)];
    let (tracks, albums) = futures::join!(
        get::<JTrack>(http, client_id, "/tracks/", &p),
        get::<JAlbum>(http, client_id, "/albums/", &ap),
    );
    Ok(Page {
        item: albums?.into_iter().next().map(to_item).unwrap_or_default(),
        tracks: tracks?.into_iter().filter_map(to_track).collect(),
        items: vec![],
        description: Some("Creative Commons music from Jamendo".into()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tracks() {
        let r: Res<JTrack> = serde_json::from_str(
            r#"{"headers":{"status":"success"},"results":[
              {"id":"1","name":"Song","artist_name":"Band","album_name":"LP","position":2,"duration":200,
               "releasedate":"2014-05-01","album_image":"https://img/1.jpg","audio":"https://prod/1.mp3",
               "musicinfo":{"tags":{"genres":["electronic"]}},"license_ccurl":"http://cc/by"},
              {"id":"2","name":"No audio","audio":""}
            ]}"#,
        )
        .unwrap();
        let t: Vec<Track> = r.results.into_iter().filter_map(to_track).collect();
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].source, "jamendo");
        assert_eq!(t[0].year, Some(2014));
        assert_eq!(t[0].genre.as_deref(), Some("Electronic"));
        assert_eq!(t[0].track_number, Some(2));
    }
}
