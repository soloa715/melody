//! Jellyfin (and Emby, which shares most of the API) music libraries.
//! Melody keeps the access token Jellyfin returns at login, never the password.

use super::{get_json, new_track, Item, Page, SearchResults, Server};
use crate::db::Track;
use serde_json::{json, Value};

const CLIENT: &str = "Melody";

fn device_id() -> String {
    // Stable per install is nicer, but a per-login id is fine: Jellyfin just lists it as a device.
    uuid::Uuid::new_v4().simple().to_string()
}

fn auth_header(token: Option<&str>) -> String {
    let mut h = format!(
        r#"MediaBrowser Client="{CLIENT}", Device="Melody", DeviceId="{}", Version="{}""#,
        device_id(),
        env!("CARGO_PKG_VERSION")
    );
    if let Some(t) = token {
        h.push_str(&format!(r#", Token="{t}""#));
    }
    h
}

fn base(s: &Server) -> String {
    s.url.trim_end_matches('/').to_string()
}

pub fn stream_url(s: &Server, id: &str) -> String {
    format!(
        "{}/Audio/{id}/universal?UserId={}&api_key={}&Container=opus,webm|opus,mp3,aac,m4a|aac,m4b|aac,flac,webma,webm|webma,wav,ogg&TranscodingContainer=mp3&TranscodingProtocol=http&AudioCodec=mp3&MaxStreamingBitrate=320000",
        base(s),
        s.extra,
        s.token
    )
}

pub fn image_url(s: &Server, id: &str) -> String {
    format!(
        "{}/Items/{id}/Images/Primary?maxHeight=600&quality=90&api_key={}",
        base(s),
        s.token
    )
}

pub async fn connect(
    http: &reqwest::Client,
    name: &str,
    url: &str,
    username: &str,
    password: &str,
) -> anyhow::Result<Server> {
    let url = url.trim_end_matches('/');
    let r: Value = get_json(
        http.post(format!("{url}/Users/AuthenticateByName"))
            .header("Authorization", auth_header(None))
            .header("X-Emby-Authorization", auth_header(None))
            .json(&json!({ "Username": username, "Pw": password })),
    )
    .await
    .map_err(|e| {
        anyhow::anyhow!("Login failed ({e}). Check the address, username and password.")
    })?;
    let token = r["AccessToken"].as_str().unwrap_or_default().to_string();
    let user_id = r["User"]["Id"].as_str().unwrap_or_default().to_string();
    if token.is_empty() || user_id.is_empty() {
        anyhow::bail!("Login failed: the server didn't return a session");
    }
    let server_name = r["ServerName"].as_str().map(String::from);
    Ok(Server {
        id: format!("jf-{}", &uuid::Uuid::new_v4().simple().to_string()[..8]),
        kind: "jellyfin".into(),
        name: if name.is_empty() {
            server_name.unwrap_or_else(|| super::subsonic::host_name(url))
        } else {
            name.into()
        },
        url: url.into(),
        username: username.into(),
        token,
        extra: user_id,
    })
}

async fn get(
    http: &reqwest::Client,
    s: &Server,
    path: &str,
    params: &[(&str, &str)],
) -> anyhow::Result<Value> {
    get_json(
        http.get(format!("{}{path}", base(s)))
            .header("Authorization", auth_header(Some(&s.token)))
            .header("X-Emby-Token", &s.token)
            .query(params),
    )
    .await
}

fn art(s: &Server, v: &Value) -> Option<String> {
    let id = v["Id"].as_str()?;
    if v["ImageTags"]["Primary"].is_string() {
        return Some(format!("jellyfin://{}/art/{id}", s.id));
    }
    v["AlbumId"]
        .as_str()
        .filter(|_| v["AlbumPrimaryImageTag"].is_string())
        .map(|a| format!("jellyfin://{}/art/{a}", s.id))
}

fn to_track(s: &Server, v: &Value) -> Option<Track> {
    let id = v["Id"].as_str()?;
    let artist = v["Artists"][0]
        .as_str()
        .or(v["AlbumArtist"].as_str())
        .unwrap_or("Unknown Artist");
    let mut t = new_track(
        &s.id,
        format!("jellyfin://{}/{id}", s.id),
        v["Name"].as_str().unwrap_or("Untitled").into(),
        artist.into(),
    );
    t.album = v["Album"].as_str().unwrap_or_default().into();
    t.album_artist = v["AlbumArtist"].as_str().map(String::from);
    // RunTimeTicks are 100-nanosecond units.
    t.duration = v["RunTimeTicks"].as_f64().unwrap_or(0.0) / 10_000_000.0;
    t.track_number = v["IndexNumber"].as_u64().map(|n| n as u32);
    t.disc_number = v["ParentIndexNumber"].as_u64().map(|n| n as u32);
    t.year = v["ProductionYear"].as_i64().map(|y| y as i32);
    t.genre = v["Genres"][0].as_str().map(String::from);
    t.art = art(s, v);
    t.favorite = v["UserData"]["IsFavorite"].as_bool().unwrap_or(false);
    // Jellyfin 10.9+ computes a loudness normalisation gain per track.
    t.track_gain = v["NormalizationGain"].as_f64();
    Some(t)
}

fn to_item(s: &Server, v: &Value) -> Item {
    let kind = match v["Type"].as_str() {
        Some("MusicArtist") => "artist",
        Some("Playlist") => "playlist",
        _ => "album",
    };
    let subtitle = match kind {
        "album" => {
            let artist = v["AlbumArtist"].as_str().unwrap_or_default();
            match v["ProductionYear"].as_i64() {
                Some(y) => format!("{artist} · {y}"),
                None => artist.into(),
            }
        }
        "playlist" => format!("{} songs", v["ChildCount"].as_i64().unwrap_or(0)),
        _ => String::new(),
    };
    Item {
        id: v["Id"].as_str().unwrap_or_default().into(),
        kind: kind.into(),
        title: v["Name"].as_str().unwrap_or_default().into(),
        subtitle,
        art: art(s, v),
        source: s.id.clone(),
    }
}

fn list(v: &Value) -> &[Value] {
    v["Items"].as_array().map(|a| a.as_slice()).unwrap_or(&[])
}

const FIELDS: &str = "PrimaryImageAspectRatio,Genres,ChildCount";

/// Album lists: "newest", "recent" (played), "frequent", "random", "alphabeticalByName".
pub async fn albums(
    http: &reqwest::Client,
    s: &Server,
    sort: &str,
    offset: u32,
) -> anyhow::Result<Vec<Item>> {
    let (by, order) = match sort {
        "newest" => ("DateCreated", "Descending"),
        "recent" => ("DatePlayed", "Descending"),
        "frequent" => ("PlayCount", "Descending"),
        "random" => ("Random", "Ascending"),
        _ => ("SortName", "Ascending"),
    };
    let off = offset.to_string();
    let r = get(
        http,
        s,
        &format!("/Users/{}/Items", s.extra),
        &[
            ("IncludeItemTypes", "MusicAlbum"),
            ("Recursive", "true"),
            ("SortBy", by),
            ("SortOrder", order),
            ("Limit", "60"),
            ("StartIndex", &off),
            ("Fields", FIELDS),
        ],
    )
    .await?;
    Ok(list(&r).iter().map(|v| to_item(s, v)).collect())
}

pub async fn artists(http: &reqwest::Client, s: &Server) -> anyhow::Result<Vec<Item>> {
    let r = get(
        http,
        s,
        "/Artists/AlbumArtists",
        &[
            ("UserId", &s.extra),
            ("SortBy", "SortName"),
            ("Limit", "2000"),
        ],
    )
    .await?;
    Ok(list(&r).iter().map(|v| to_item(s, v)).collect())
}

pub async fn playlists(http: &reqwest::Client, s: &Server) -> anyhow::Result<Vec<Item>> {
    let r = get(
        http,
        s,
        &format!("/Users/{}/Items", s.extra),
        &[
            ("IncludeItemTypes", "Playlist"),
            ("Recursive", "true"),
            ("Fields", FIELDS),
        ],
    )
    .await?;
    Ok(list(&r).iter().map(|v| to_item(s, v)).collect())
}

async fn songs(
    http: &reqwest::Client,
    s: &Server,
    params: &[(&str, &str)],
) -> anyhow::Result<Vec<Track>> {
    let mut p = vec![
        ("IncludeItemTypes", "Audio"),
        ("Recursive", "true"),
        ("Fields", FIELDS),
    ];
    p.extend_from_slice(params);
    let r = get(http, s, &format!("/Users/{}/Items", s.extra), &p).await?;
    Ok(list(&r).iter().filter_map(|v| to_track(s, v)).collect())
}

pub async fn open(
    http: &reqwest::Client,
    s: &Server,
    kind: &str,
    id: &str,
) -> anyhow::Result<Page> {
    let item = if matches!(kind, "random" | "starred") {
        Item {
            id: kind.into(),
            kind: "collection".into(),
            title: if kind == "random" {
                "Random mix"
            } else {
                "Favorites"
            }
            .into(),
            source: s.id.clone(),
            ..Default::default()
        }
    } else {
        to_item(
            s,
            &get(http, s, &format!("/Users/{}/Items/{id}", s.extra), &[]).await?,
        )
    };
    let (tracks, items) = match kind {
        "album" => (
            songs(
                http,
                s,
                &[
                    ("ParentId", id),
                    ("SortBy", "ParentIndexNumber,IndexNumber,SortName"),
                ],
            )
            .await?,
            vec![],
        ),
        "playlist" => {
            let r = get(
                http,
                s,
                &format!("/Playlists/{id}/Items"),
                &[("UserId", &s.extra)],
            )
            .await?;
            (
                list(&r).iter().filter_map(|v| to_track(s, v)).collect(),
                vec![],
            )
        }
        "artist" => {
            let albums = get(
                http,
                s,
                &format!("/Users/{}/Items", s.extra),
                &[
                    ("IncludeItemTypes", "MusicAlbum"),
                    ("Recursive", "true"),
                    ("AlbumArtistIds", id),
                    ("SortBy", "ProductionYear,SortName"),
                    ("SortOrder", "Descending"),
                ],
            )
            .await?;
            let top = songs(
                http,
                s,
                &[
                    ("ArtistIds", id),
                    ("SortBy", "PlayCount"),
                    ("SortOrder", "Descending"),
                    ("Limit", "20"),
                ],
            )
            .await?;
            (top, list(&albums).iter().map(|v| to_item(s, v)).collect())
        }
        "random" => (
            songs(http, s, &[("SortBy", "Random"), ("Limit", "100")]).await?,
            vec![],
        ),
        "starred" => (songs(http, s, &[("Filters", "IsFavorite")]).await?, vec![]),
        _ => anyhow::bail!("can't open {kind}"),
    };
    Ok(Page {
        item,
        tracks,
        items,
        description: None,
    })
}

pub async fn search(http: &reqwest::Client, s: &Server, q: &str) -> anyhow::Result<SearchResults> {
    let r = get(
        http,
        s,
        &format!("/Users/{}/Items", s.extra),
        &[
            ("searchTerm", q),
            ("IncludeItemTypes", "Audio,MusicAlbum,MusicArtist,Playlist"),
            ("Recursive", "true"),
            ("Limit", "80"),
            ("Fields", FIELDS),
        ],
    )
    .await?;
    let mut out = SearchResults::default();
    for v in list(&r) {
        if v["Type"] == "Audio" {
            out.tracks.extend(to_track(s, v));
        } else {
            out.items.push(to_item(s, v));
        }
    }
    Ok(out)
}

/// Reports a finished play so Jellyfin's play counts stay right.
pub async fn report_played(http: &reqwest::Client, s: &Server, id: &str) {
    let _ = http
        .post(format!("{}/Users/{}/PlayedItems/{id}", base(s), s.extra))
        .header("X-Emby-Token", &s.token)
        .send()
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> Server {
        Server {
            id: "jf-1".into(),
            kind: "jellyfin".into(),
            url: "https://jf.example".into(),
            token: "abc".into(),
            extra: "user1".into(),
            ..Default::default()
        }
    }

    #[test]
    fn parses_audio_items() {
        let v: Value = serde_json::from_str(
            r#"{"Items":[
              {"Id":"t1","Type":"Audio","Name":"Song","Artists":["A"],"AlbumArtist":"AA","Album":"Al",
               "RunTimeTicks":2150000000,"IndexNumber":3,"ParentIndexNumber":1,"ProductionYear":2001,
               "AlbumId":"al1","AlbumPrimaryImageTag":"x","UserData":{"IsFavorite":true}},
              {"Id":"al1","Type":"MusicAlbum","Name":"Al","AlbumArtist":"AA","ProductionYear":2001,"ImageTags":{"Primary":"y"}},
              {"Id":"ar1","Type":"MusicArtist","Name":"AA"}
            ]}"#,
        )
        .unwrap();
        let s = server();
        let t = to_track(&s, &list(&v)[0]).unwrap();
        assert_eq!(t.uri, "jellyfin://jf-1/t1");
        assert_eq!(t.duration, 215.0);
        assert_eq!(t.art.as_deref(), Some("jellyfin://jf-1/art/al1"));
        assert!(t.favorite);
        let al = to_item(&s, &list(&v)[1]);
        assert_eq!(
            (al.kind.as_str(), al.subtitle.as_str()),
            ("album", "AA · 2001")
        );
        assert_eq!(to_item(&s, &list(&v)[2]).kind, "artist");
        assert!(stream_url(&s, "t1")
            .starts_with("https://jf.example/Audio/t1/universal?UserId=user1&api_key=abc"));
    }
}
