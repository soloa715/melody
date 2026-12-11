//! Subsonic-compatible servers: Navidrome, Airsonic, Gonic, Ampache (Subsonic API), …
//!
//! Melody stores a salted token (md5(password + salt)) instead of the password.

use super::{get_json, new_track, Item, Page, SearchResults, Server};
use crate::db::Track;
use md5::{Digest, Md5};
use serde::Deserialize;
use serde_json::Value;

const API: &str = "1.16.1";
const CLIENT: &str = "Melody";

pub fn make_token(password: &str) -> (String, String) {
    let salt = uuid::Uuid::new_v4().simple().to_string()[..12].to_string();
    let token = format!("{:x}", Md5::digest(format!("{password}{salt}").as_bytes()));
    (token, salt)
}

fn auth(s: &Server) -> String {
    format!(
        "u={}&t={}&s={}&v={API}&c={CLIENT}",
        urlencode(&s.username),
        s.token,
        s.extra
    )
}

fn urlencode(v: &str) -> String {
    url::form_urlencoded::byte_serialize(v.as_bytes()).collect()
}

fn base(s: &Server) -> String {
    s.url.trim_end_matches('/').to_string()
}

pub fn stream_url(s: &Server, id: &str) -> String {
    format!("{}/rest/stream?id={}&{}", base(s), urlencode(id), auth(s))
}

pub fn cover_url(s: &Server, id: &str) -> String {
    format!(
        "{}/rest/getCoverArt?id={}&size=600&{}",
        base(s),
        urlencode(id),
        auth(s)
    )
}

async fn call(
    http: &reqwest::Client,
    s: &Server,
    method: &str,
    params: &[(&str, &str)],
) -> anyhow::Result<Value> {
    let url = format!("{}/rest/{method}?{}&f=json", base(s), auth(s));
    let v: Value = get_json(http.get(url).query(params)).await?;
    let r = &v["subsonic-response"];
    if r["status"] != "ok" {
        let msg = r["error"]["message"].as_str().unwrap_or("request failed");
        anyhow::bail!("{msg}");
    }
    Ok(r.clone())
}

/// Checks the login and returns a server ready to save.
pub async fn connect(
    http: &reqwest::Client,
    name: &str,
    url: &str,
    username: &str,
    password: &str,
) -> anyhow::Result<Server> {
    let (token, salt) = make_token(password);
    let s = Server {
        id: format!("sub-{}", &uuid::Uuid::new_v4().simple().to_string()[..8]),
        kind: "subsonic".into(),
        name: if name.is_empty() {
            host_name(url)
        } else {
            name.into()
        },
        url: url.trim_end_matches('/').into(),
        username: username.into(),
        token,
        extra: salt,
    };
    call(http, &s, "ping", &[]).await?;
    Ok(s)
}

pub fn host_name(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(String::from))
        .unwrap_or_else(|| url.into())
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Song {
    id: String,
    title: String,
    artist: Option<String>,
    album: Option<String>,
    duration: Option<f64>,
    track: Option<u32>,
    disc_number: Option<u32>,
    year: Option<i32>,
    genre: Option<String>,
    cover_art: Option<String>,
    starred: Option<String>,
    /// OpenSubsonic extension (Navidrome and others).
    replay_gain: Option<ReplayGain>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct ReplayGain {
    track_gain: Option<f64>,
    album_gain: Option<f64>,
}

fn song(s: &Server, x: Song) -> Track {
    let mut t = new_track(
        &s.id,
        format!("subsonic://{}/{}", s.id, x.id),
        x.title,
        x.artist.unwrap_or_else(|| "Unknown Artist".into()),
    );
    t.album = x.album.unwrap_or_default();
    t.duration = x.duration.unwrap_or(0.0);
    t.track_number = x.track;
    t.disc_number = x.disc_number;
    t.year = x.year;
    t.genre = x.genre;
    t.art = x.cover_art.map(|c| format!("subsonic://{}/art/{c}", s.id));
    t.favorite = x.starred.is_some();
    if let Some(g) = x.replay_gain {
        t.track_gain = g.track_gain;
        t.album_gain = g.album_gain;
    }
    t
}

fn songs(s: &Server, v: &Value) -> Vec<Track> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| serde_json::from_value::<Song>(x.clone()).ok())
                .filter(|x| !x.id.is_empty())
                .map(|x| song(s, x))
                .collect()
        })
        .unwrap_or_default()
}

fn album_item(s: &Server, v: &Value) -> Item {
    let str_of = |k: &str| v[k].as_str().unwrap_or_default().to_string();
    let year = v["year"]
        .as_i64()
        .map(|y| format!(" · {y}"))
        .unwrap_or_default();
    Item {
        id: str_of("id"),
        kind: "album".into(),
        title: if v["name"].is_string() {
            str_of("name")
        } else {
            str_of("title")
        },
        subtitle: format!("{}{year}", str_of("artist")),
        art: v["coverArt"]
            .as_str()
            .map(|c| format!("subsonic://{}/art/{c}", s.id)),
        source: s.id.clone(),
    }
}

fn artist_item(s: &Server, v: &Value) -> Item {
    Item {
        id: v["id"].as_str().unwrap_or_default().into(),
        kind: "artist".into(),
        title: v["name"].as_str().unwrap_or_default().into(),
        subtitle: v["albumCount"]
            .as_i64()
            .map(|n| format!("{n} album{}", if n == 1 { "" } else { "s" }))
            .unwrap_or_default(),
        art: v["coverArt"]
            .as_str()
            .map(|c| format!("subsonic://{}/art/{c}", s.id)),
        source: s.id.clone(),
    }
}

fn items(v: &Value, f: impl Fn(&Value) -> Item) -> Vec<Item> {
    v.as_array()
        .map(|a| a.iter().map(f).collect())
        .unwrap_or_default()
}

/// Album lists: "newest", "recent", "frequent", "random", "alphabeticalByName", "starred".
pub async fn albums(
    http: &reqwest::Client,
    s: &Server,
    list: &str,
    offset: u32,
) -> anyhow::Result<Vec<Item>> {
    let off = offset.to_string();
    let r = call(
        http,
        s,
        "getAlbumList2",
        &[("type", list), ("size", "60"), ("offset", &off)],
    )
    .await?;
    Ok(items(&r["albumList2"]["album"], |v| album_item(s, v)))
}

pub async fn artists(http: &reqwest::Client, s: &Server) -> anyhow::Result<Vec<Item>> {
    let r = call(http, s, "getArtists", &[]).await?;
    let mut out = Vec::new();
    for idx in r["artists"]["index"].as_array().into_iter().flatten() {
        out.extend(items(&idx["artist"], |v| artist_item(s, v)));
    }
    Ok(out)
}

pub async fn playlists(http: &reqwest::Client, s: &Server) -> anyhow::Result<Vec<Item>> {
    let r = call(http, s, "getPlaylists", &[]).await?;
    Ok(items(&r["playlists"]["playlist"], |v| Item {
        id: v["id"].as_str().unwrap_or_default().into(),
        kind: "playlist".into(),
        title: v["name"].as_str().unwrap_or_default().into(),
        subtitle: format!("{} songs", v["songCount"].as_i64().unwrap_or(0)),
        art: v["coverArt"]
            .as_str()
            .map(|c| format!("subsonic://{}/art/{c}", s.id)),
        source: s.id.clone(),
    }))
}

pub async fn open(
    http: &reqwest::Client,
    s: &Server,
    kind: &str,
    id: &str,
) -> anyhow::Result<Page> {
    match kind {
        "album" => {
            let r = call(http, s, "getAlbum", &[("id", id)]).await?;
            Ok(Page {
                item: album_item(s, &r["album"]),
                tracks: songs(s, &r["album"]["song"]),
                ..Default::default()
            })
        }
        "artist" => {
            let r = call(http, s, "getArtist", &[("id", id)]).await?;
            let top = call(
                http,
                s,
                "getTopSongs",
                &[
                    ("artist", r["artist"]["name"].as_str().unwrap_or_default()),
                    ("count", "20"),
                ],
            )
            .await
            .map(|t| songs(s, &t["topSongs"]["song"]))
            .unwrap_or_default();
            Ok(Page {
                item: artist_item(s, &r["artist"]),
                items: items(&r["artist"]["album"], |v| album_item(s, v)),
                tracks: top,
                ..Default::default()
            })
        }
        "playlist" => {
            let r = call(http, s, "getPlaylist", &[("id", id)]).await?;
            let p = &r["playlist"];
            Ok(Page {
                item: Item {
                    id: id.into(),
                    kind: "playlist".into(),
                    title: p["name"].as_str().unwrap_or_default().into(),
                    subtitle: p["owner"].as_str().unwrap_or_default().into(),
                    art: p["coverArt"]
                        .as_str()
                        .map(|c| format!("subsonic://{}/art/{c}", s.id)),
                    source: s.id.clone(),
                },
                tracks: songs(s, &p["entry"]),
                ..Default::default()
            })
        }
        "random" => {
            let r = call(http, s, "getRandomSongs", &[("size", "100")]).await?;
            Ok(Page {
                item: Item {
                    id: "random".into(),
                    kind: "collection".into(),
                    title: "Random mix".into(),
                    source: s.id.clone(),
                    ..Default::default()
                },
                tracks: songs(s, &r["randomSongs"]["song"]),
                ..Default::default()
            })
        }
        "starred" => {
            let r = call(http, s, "getStarred2", &[]).await?;
            Ok(Page {
                item: Item {
                    id: "starred".into(),
                    kind: "collection".into(),
                    title: "Starred".into(),
                    source: s.id.clone(),
                    ..Default::default()
                },
                tracks: songs(s, &r["starred2"]["song"]),
                items: items(&r["starred2"]["album"], |v| album_item(s, v)),
                ..Default::default()
            })
        }
        _ => anyhow::bail!("can't open {kind}"),
    }
}

pub async fn search(http: &reqwest::Client, s: &Server, q: &str) -> anyhow::Result<SearchResults> {
    let r = call(
        http,
        s,
        "search3",
        &[
            ("query", q),
            ("songCount", "50"),
            ("albumCount", "20"),
            ("artistCount", "20"),
        ],
    )
    .await?;
    let res = &r["searchResult3"];
    let mut items_out = items(&res["artist"], |v| artist_item(s, v));
    items_out.extend(items(&res["album"], |v| album_item(s, v)));
    Ok(SearchResults {
        tracks: songs(s, &res["song"]),
        items: items_out,
    })
}

/// Tells the server a song was played (it keeps its own play counts / scrobbles).
pub async fn scrobble(http: &reqwest::Client, s: &Server, id: &str) {
    let _ = call(http, s, "scrobble", &[("id", id), ("submission", "true")]).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> Server {
        Server {
            id: "sub-1".into(),
            kind: "subsonic".into(),
            name: "Home".into(),
            url: "https://music.example/".into(),
            username: "me@x".into(),
            token: "tok".into(),
            extra: "salt".into(),
        }
    }

    #[test]
    fn builds_urls_without_the_password() {
        let s = server();
        assert_eq!(
            stream_url(&s, "42"),
            "https://music.example/rest/stream?id=42&u=me%40x&t=tok&s=salt&v=1.16.1&c=Melody"
        );
        let (t, salt) = make_token("sesame");
        assert_eq!(
            t,
            format!("{:x}", Md5::digest(format!("sesame{salt}").as_bytes()))
        );
        assert!(!t.contains("sesame"));
    }

    #[test]
    fn parses_album() {
        let v: Value = serde_json::from_str(
            r#"{"album":{"id":"al1","name":"Blue","artist":"Joni","year":1971,"coverArt":"al-al1",
                "song":[{"id":"s1","title":"All I Want","artist":"Joni","album":"Blue","duration":214,
                         "track":1,"coverArt":"al-al1","starred":"2024-01-01"},
                        {"id":"s2","title":"My Old Man","duration":215,"track":2}]}}"#,
        )
        .unwrap();
        let s = server();
        let item = album_item(&s, &v["album"]);
        assert_eq!(item.title, "Blue");
        assert_eq!(item.subtitle, "Joni · 1971");
        assert_eq!(item.art.as_deref(), Some("subsonic://sub-1/art/al-al1"));
        let t = songs(&s, &v["album"]["song"]);
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].uri, "subsonic://sub-1/s1");
        assert_eq!(t[0].source, "sub-1");
        assert!(t[0].favorite);
        assert_eq!(t[1].artist, "Unknown Artist");
    }

    /// End to end against a fake Subsonic server: log in, open an album, then play a
    /// song through Melody's media server (which must add the auth parameters).
    #[tokio::test]
    async fn connects_browses_and_streams_via_media_server() {
        use axum::{extract::Query, routing::get, Json, Router};
        use std::collections::HashMap;

        async fn rest(
            axum::extract::Path(method): axum::extract::Path<String>,
            Query(q): Query<HashMap<String, String>>,
        ) -> axum::response::Response {
            use axum::response::IntoResponse;
            let salt = q.get("s").cloned().unwrap_or_default();
            let good = format!("{:x}", Md5::digest(format!("sesame{salt}").as_bytes()));
            if q.get("t") != Some(&good) || q.get("u").map(String::as_str) != Some("me") {
                return Json(serde_json::json!({"subsonic-response":{"status":"failed","error":{"code":40,"message":"Wrong username or password"}}})).into_response();
            }
            match method.as_str() {
                "ping" => Json(serde_json::json!({"subsonic-response":{"status":"ok"}})).into_response(),
                "getAlbum" => Json(serde_json::json!({"subsonic-response":{"status":"ok","album":{
                    "id":"al1","name":"Blue","artist":"Joni","song":[{"id":"s1","title":"River","duration":240}]}}}))
                .into_response(),
                "stream" => format!("audio-for-{}", q["id"]).into_response(),
                _ => axum::http::StatusCode::NOT_FOUND.into_response(),
            }
        }

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            axum::serve(listener, Router::new().route("/rest/{method}", get(rest)))
                .await
                .unwrap();
        });
        let http = reqwest::Client::new();
        let url = format!("http://127.0.0.1:{port}");

        assert!(connect(&http, "", &url, "me", "wrong").await.is_err());
        let s = connect(&http, "", &url, "me", "sesame").await.unwrap();
        assert_eq!(s.name, "127.0.0.1");

        let db = std::sync::Arc::new(std::sync::Mutex::new(crate::db::Db::memory().unwrap()));
        db.lock().unwrap().save_server(&s).unwrap();
        let page = open(&http, &s, "album", "al1").await.unwrap();
        assert_eq!(page.tracks[0].title, "River");

        let mport = crate::server::start("tok".into(), std::env::temp_dir(), http.clone(), db)
            .await
            .unwrap();
        let body = http
            .get(format!("http://127.0.0.1:{mport}/stream"))
            .query(&[("uri", page.tracks[0].uri.as_str()), ("t", "tok")])
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        assert_eq!(body, "audio-for-s1");
    }
}
