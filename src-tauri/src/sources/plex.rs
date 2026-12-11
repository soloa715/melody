//! Plex Media Server music libraries.
//!
//! Sign-in goes through plex.tv and Melody keeps only the auth token it returns. People
//! who already have a token (or use two-factor sign-in) can paste it instead of a password.
//! The music library section ids are stored in `Server::extra`, comma separated.

use super::{get_json, new_track, Item, Page, SearchResults, Server};
use crate::db::Track;
use serde_json::Value;

const PRODUCT: &str = "Melody";

fn client_id() -> String {
    format!("melody-{}", uuid::Uuid::new_v4().simple())
}

fn base(s: &Server) -> String {
    s.url.trim_end_matches('/').to_string()
}

fn enc(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

/// `plex://<server>/<part key>` → the file URL on the Plex server.
pub fn stream_url(s: &Server, part: &str) -> String {
    format!(
        "{}/{}?download=0&X-Plex-Token={}",
        base(s),
        part.trim_start_matches('/'),
        s.token
    )
}

/// `plex://<server>/art/<thumb path>` → a resized image.
pub fn image_url(s: &Server, thumb: &str) -> String {
    format!(
        "{}/photo/:/transcode?width=600&height=600&minSize=1&upscale=1&url={}&X-Plex-Token={}",
        base(s),
        enc(&format!("/{}", thumb.trim_start_matches('/'))),
        s.token
    )
}

async fn sign_in(http: &reqwest::Client, login: &str, password: &str) -> anyhow::Result<String> {
    let r: Value = get_json(
        http.post("https://plex.tv/api/v2/users/signin")
            .header("Accept", "application/json")
            .header("X-Plex-Product", PRODUCT)
            .header("X-Plex-Client-Identifier", client_id())
            .form(&[("login", login), ("password", password)]),
    )
    .await
    .map_err(|e| {
        anyhow::anyhow!(
            "Plex sign-in failed ({e}). Check your email and password, or paste a Plex token instead."
        )
    })?;
    r["authToken"]
        .as_str()
        .map(String::from)
        .ok_or_else(|| anyhow::anyhow!("Plex sign-in didn't return a token"))
}

async fn get(
    http: &reqwest::Client,
    url: &str,
    token: &str,
    params: &[(&str, &str)],
) -> anyhow::Result<Value> {
    let v: Value = get_json(
        http.get(url)
            .header("Accept", "application/json")
            .header("X-Plex-Token", token)
            .header("X-Plex-Product", PRODUCT)
            .query(params),
    )
    .await?;
    Ok(v["MediaContainer"].clone())
}

/// The music sections of a Plex server, as (key, title).
pub fn music_sections(container: &Value) -> Vec<(String, String)> {
    container["Directory"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or(&[])
        .iter()
        .filter(|d| d["type"] == "artist")
        .filter_map(|d| {
            Some((
                d["key"].as_str()?.to_string(),
                d["title"].as_str().unwrap_or_default().to_string(),
            ))
        })
        .collect()
}

/// Connects with either a plex.tv login (email/username + password) or, when the
/// username is empty, a Plex token pasted into the password field.
pub async fn connect(
    http: &reqwest::Client,
    name: &str,
    url: &str,
    username: &str,
    password: &str,
) -> anyhow::Result<Server> {
    let url = url.trim_end_matches('/');
    let token = if username.is_empty() {
        password.trim().to_string()
    } else {
        sign_in(http, username, password).await?
    };
    if token.is_empty() {
        anyhow::bail!("Enter your Plex login, or leave the username empty and paste a Plex token");
    }
    let sections = get(http, &format!("{url}/library/sections"), &token, &[])
        .await
        .map_err(|e| {
            anyhow::anyhow!("Couldn't reach the Plex server ({e}). Check the address, for example http://192.168.1.10:32400")
        })?;
    let music = music_sections(&sections);
    if music.is_empty() {
        anyhow::bail!("This Plex server has no music libraries");
    }
    let server_name = sections["friendlyName"].as_str().map(String::from);
    Ok(Server {
        id: format!("plex-{}", &uuid::Uuid::new_v4().simple().to_string()[..8]),
        kind: "plex".into(),
        name: if name.is_empty() {
            server_name.unwrap_or_else(|| super::subsonic::host_name(url))
        } else {
            name.into()
        },
        url: url.into(),
        username: username.into(),
        token,
        extra: music
            .iter()
            .map(|(k, _)| k.as_str())
            .collect::<Vec<_>>()
            .join(","),
    })
}

fn sections(s: &Server) -> Vec<&str> {
    s.extra.split(',').filter(|k| !k.is_empty()).collect()
}

fn metadata(v: &Value) -> &[Value] {
    v["Metadata"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or(&[])
}

fn art(s: &Server, v: &Value) -> Option<String> {
    ["thumb", "parentThumb", "grandparentThumb", "composite"]
        .iter()
        .find_map(|k| v[*k].as_str().filter(|t| !t.is_empty()))
        .map(|t| format!("plex://{}/art/{}", s.id, t.trim_start_matches('/')))
}

pub fn to_track(s: &Server, v: &Value) -> Option<Track> {
    let part = v["Media"][0]["Part"][0]["key"].as_str()?;
    let artist = v["originalTitle"]
        .as_str()
        .or(v["grandparentTitle"].as_str())
        .unwrap_or("Unknown Artist");
    let mut t = new_track(
        &s.id,
        format!("plex://{}/{}", s.id, part.trim_start_matches('/')),
        v["title"].as_str().unwrap_or("Untitled").into(),
        artist.into(),
    );
    t.album = v["parentTitle"].as_str().unwrap_or_default().into();
    t.album_artist = v["grandparentTitle"].as_str().map(String::from);
    t.duration = v["duration"].as_f64().unwrap_or(0.0) / 1000.0;
    t.track_number = v["index"].as_u64().map(|n| n as u32);
    t.disc_number = v["parentIndex"].as_u64().map(|n| n as u32);
    t.year = v["parentYear"]
        .as_i64()
        .or(v["year"].as_i64())
        .map(|y| y as i32);
    t.genre = v["Genre"][0]["tag"].as_str().map(String::from);
    t.art = art(s, v);
    // Plex counts plays by rating key, which isn't part of the stream URI.
    t.extra = v["ratingKey"].as_str().map(String::from);
    Some(t)
}

pub fn to_item(s: &Server, v: &Value) -> Item {
    let kind = match v["type"].as_str() {
        Some("artist") => "artist",
        Some("playlist") => "playlist",
        _ => "album",
    };
    let subtitle = match kind {
        "album" => {
            let artist = v["parentTitle"].as_str().unwrap_or_default();
            match v["year"].as_i64() {
                Some(y) => format!("{artist} · {y}"),
                None => artist.into(),
            }
        }
        "playlist" => format!("{} songs", v["leafCount"].as_i64().unwrap_or(0)),
        _ => String::new(),
    };
    Item {
        id: v["ratingKey"].as_str().unwrap_or_default().into(),
        kind: kind.into(),
        title: v["title"].as_str().unwrap_or_default().into(),
        subtitle,
        art: art(s, v),
        source: s.id.clone(),
    }
}

/// Runs the same listing on every music section and joins the results.
async fn each_section(
    http: &reqwest::Client,
    s: &Server,
    params: &[(&str, &str)],
) -> anyhow::Result<Vec<Value>> {
    let mut out = Vec::new();
    for sec in sections(s) {
        let r = get(
            http,
            &format!("{}/library/sections/{sec}/all", base(s)),
            &s.token,
            params,
        )
        .await?;
        out.extend(metadata(&r).iter().cloned());
    }
    Ok(out)
}

/// Album lists: "newest", "recent" (played), "frequent", "random", "alphabeticalByName".
pub async fn albums(
    http: &reqwest::Client,
    s: &Server,
    sort: &str,
    offset: u32,
) -> anyhow::Result<Vec<Item>> {
    let by = match sort {
        "newest" => "addedAt:desc",
        "recent" => "lastViewedAt:desc",
        "frequent" => "viewCount:desc",
        "random" => "random",
        _ => "titleSort",
    };
    let off = offset.to_string();
    let r = each_section(
        http,
        s,
        &[
            ("type", "9"),
            ("sort", by),
            ("X-Plex-Container-Start", &off),
            ("X-Plex-Container-Size", "60"),
        ],
    )
    .await?;
    Ok(r.iter().map(|v| to_item(s, v)).collect())
}

pub async fn artists(http: &reqwest::Client, s: &Server) -> anyhow::Result<Vec<Item>> {
    let r = each_section(http, s, &[("type", "8"), ("sort", "titleSort")]).await?;
    Ok(r.iter().map(|v| to_item(s, v)).collect())
}

pub async fn playlists(http: &reqwest::Client, s: &Server) -> anyhow::Result<Vec<Item>> {
    let r = get(
        http,
        &format!("{}/playlists", base(s)),
        &s.token,
        &[("playlistType", "audio")],
    )
    .await?;
    Ok(metadata(&r).iter().map(|v| to_item(s, v)).collect())
}

async fn tracks_at(http: &reqwest::Client, s: &Server, path: &str) -> anyhow::Result<Vec<Track>> {
    let r = get(http, &format!("{}{path}", base(s)), &s.token, &[]).await?;
    Ok(metadata(&r).iter().filter_map(|v| to_track(s, v)).collect())
}

pub async fn open(
    http: &reqwest::Client,
    s: &Server,
    kind: &str,
    id: &str,
) -> anyhow::Result<Page> {
    if matches!(kind, "random" | "starred") {
        let params: &[(&str, &str)] = if kind == "random" {
            &[
                ("type", "10"),
                ("sort", "random"),
                ("X-Plex-Container-Size", "100"),
            ]
        } else {
            &[
                ("type", "10"),
                ("sort", "userRating:desc"),
                ("X-Plex-Container-Size", "300"),
            ]
        };
        let r = each_section(http, s, params).await?;
        let tracks = r
            .iter()
            .filter(|v| kind == "random" || v["userRating"].as_f64().unwrap_or(0.0) > 0.0)
            .filter_map(|v| to_track(s, v))
            .collect();
        return Ok(Page {
            item: Item {
                id: kind.into(),
                kind: "collection".into(),
                title: if kind == "random" {
                    "Random mix"
                } else {
                    "Rated songs"
                }
                .into(),
                source: s.id.clone(),
                ..Default::default()
            },
            tracks,
            ..Default::default()
        });
    }
    let meta = if kind == "playlist" {
        get(http, &format!("{}/playlists/{id}", base(s)), &s.token, &[]).await?
    } else {
        get(
            http,
            &format!("{}/library/metadata/{id}", base(s)),
            &s.token,
            &[],
        )
        .await?
    };
    let item = metadata(&meta)
        .first()
        .map(|v| to_item(s, v))
        .unwrap_or_default();
    let description = metadata(&meta)
        .first()
        .and_then(|v| v["summary"].as_str())
        .filter(|d| !d.is_empty())
        .map(String::from);
    let (tracks, items) = match kind {
        "album" => (
            tracks_at(http, s, &format!("/library/metadata/{id}/children")).await?,
            vec![],
        ),
        "playlist" => (
            tracks_at(http, s, &format!("/playlists/{id}/items")).await?,
            vec![],
        ),
        "artist" => {
            let albums = get(
                http,
                &format!("{}/library/metadata/{id}/children", base(s)),
                &s.token,
                &[],
            )
            .await?;
            let mut all = tracks_at(http, s, &format!("/library/metadata/{id}/allLeaves")).await?;
            all.truncate(200);
            (
                all,
                metadata(&albums).iter().map(|v| to_item(s, v)).collect(),
            )
        }
        _ => anyhow::bail!("can't open {kind}"),
    };
    Ok(Page {
        item,
        tracks,
        items,
        description,
    })
}

pub fn parse_search(s: &Server, container: &Value) -> SearchResults {
    let mut out = SearchResults::default();
    for hub in container["Hub"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or(&[])
    {
        for v in metadata(hub) {
            match v["type"].as_str() {
                Some("track") => out.tracks.extend(to_track(s, v)),
                Some("album" | "artist" | "playlist") => out.items.push(to_item(s, v)),
                _ => {}
            }
        }
    }
    out
}

pub async fn search(http: &reqwest::Client, s: &Server, q: &str) -> anyhow::Result<SearchResults> {
    let r = get(
        http,
        &format!("{}/hubs/search", base(s)),
        &s.token,
        &[("query", q), ("limit", "30")],
    )
    .await?;
    Ok(parse_search(s, &r))
}

/// Marks a song as played so Plex's play counts and history stay right.
pub async fn scrobble(http: &reqwest::Client, s: &Server, rating_key: &str) {
    let _ = http
        .get(format!("{}/:/scrobble", base(s)))
        .header("X-Plex-Token", &s.token)
        .query(&[
            ("identifier", "com.plexapp.plugins.library"),
            ("key", rating_key),
        ])
        .send()
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> Server {
        Server {
            id: "plex-1".into(),
            kind: "plex".into(),
            url: "http://nas:32400".into(),
            token: "tok".into(),
            extra: "3".into(),
            ..Default::default()
        }
    }

    #[test]
    fn parses_sections_tracks_and_search() {
        let secs: Value = serde_json::from_str(
            r#"{"Directory":[{"key":"1","type":"movie","title":"Films"},{"key":"3","type":"artist","title":"Music"}]}"#,
        )
        .unwrap();
        assert_eq!(music_sections(&secs), vec![("3".into(), "Music".into())]);

        let s = server();
        let hub: Value = serde_json::from_str(
            r#"{"Hub":[
              {"type":"track","Metadata":[{"type":"track","ratingKey":"55","title":"Song","grandparentTitle":"Band",
                "parentTitle":"Album","index":2,"parentIndex":1,"duration":181000,"parentYear":1999,
                "parentThumb":"/library/metadata/50/thumb/1","Genre":[{"tag":"Rock"}],
                "Media":[{"Part":[{"key":"/library/parts/77/1600/file.flac"}]}]}]},
              {"type":"album","Metadata":[{"type":"album","ratingKey":"50","title":"Album","parentTitle":"Band","year":1999,"thumb":"/library/metadata/50/thumb/1"}]}
            ]}"#,
        )
        .unwrap();
        let r = parse_search(&s, &hub);
        let t = &r.tracks[0];
        assert_eq!(t.uri, "plex://plex-1/library/parts/77/1600/file.flac");
        assert_eq!(t.duration, 181.0);
        assert_eq!(t.extra.as_deref(), Some("55"));
        assert_eq!(t.year, Some(1999));
        assert_eq!(
            t.art.as_deref(),
            Some("plex://plex-1/art/library/metadata/50/thumb/1")
        );
        assert_eq!(r.items[0].subtitle, "Band · 1999");
        assert_eq!(
            stream_url(&s, "library/parts/77/1600/file.flac"),
            "http://nas:32400/library/parts/77/1600/file.flac?download=0&X-Plex-Token=tok"
        );
        assert!(image_url(&s, "library/metadata/50/thumb/1")
            .contains("url=%2Flibrary%2Fmetadata%2F50%2Fthumb%2F1"));
    }
}
