//! Spotify, the allowed way: the Web API with the user's own developer client id.
//!
//! Melody can browse playlists, liked songs and search, and remote-control the official
//! Spotify app (Spotify Connect). The sound always comes out of a Spotify app; Melody
//! never touches Spotify audio. Sign-in uses the PKCE flow, so no client secret is
//! needed, with a fixed loopback redirect because Spotify doesn't allow dynamic ports.

use super::{new_track, Item};
use crate::db::Track;
use anyhow::{anyhow, bail, Context};
use base64::Engine;
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::Digest;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub const API: &str = "https://api.spotify.com/v1";
const ACCOUNTS: &str = "https://accounts.spotify.com";
pub const REDIRECT_PORT: u16 = 8766;
pub const REDIRECT: &str = "http://127.0.0.1:8766/callback";
const SCOPES: &str = "user-read-private playlist-read-private playlist-read-collaborative \
    user-library-read user-read-playback-state user-modify-playback-state \
    user-read-currently-playing";

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Tokens {
    pub access: String,
    pub refresh: String,
    /// Unix seconds when `access` stops working.
    pub expires: i64,
}

#[derive(Deserialize)]
struct TokenRes {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    expires_in: i64,
}

fn random_string(n: usize) -> String {
    rand::thread_rng()
        .sample_iter(&rand::distributions::Alphanumeric)
        .take(n)
        .map(char::from)
        .collect()
}

pub fn challenge(verifier: &str) -> String {
    let hash = sha2::Sha256::digest(verifier.as_bytes());
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(hash)
}

/// A sign-in in progress: the browser URL to open, and what's needed to finish.
pub struct Pending {
    pub url: String,
    listener: tokio::net::TcpListener,
    verifier: String,
    state: String,
    client_id: String,
}

pub async fn start_login(client_id: &str) -> anyhow::Result<Pending> {
    let client_id = client_id.trim();
    if client_id.is_empty() {
        bail!("Paste your Spotify client id first");
    }
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", REDIRECT_PORT))
        .await
        .with_context(|| format!("Port {REDIRECT_PORT} is busy; close other sign-ins and retry"))?;
    let verifier = random_string(64);
    let state = random_string(16);
    let mut url = url::Url::parse(&format!("{ACCOUNTS}/authorize"))?;
    url.query_pairs_mut()
        .append_pair("client_id", client_id)
        .append_pair("response_type", "code")
        .append_pair("redirect_uri", REDIRECT)
        .append_pair("code_challenge_method", "S256")
        .append_pair("code_challenge", &challenge(&verifier))
        .append_pair("state", &state)
        .append_pair("scope", SCOPES);
    Ok(Pending {
        url: url.into(),
        listener,
        verifier,
        state,
        client_id: client_id.to_string(),
    })
}

/// Reads "GET /callback?code=..&state=.. HTTP/1.1" and returns the query pairs.
pub fn parse_callback(request: &str) -> Option<Vec<(String, String)>> {
    let path = request.lines().next()?.split_whitespace().nth(1)?;
    let url = url::Url::parse(&format!("http://127.0.0.1{path}")).ok()?;
    if url.path() != "/callback" {
        return None;
    }
    Some(url.query_pairs().into_owned().collect())
}

const DONE_PAGE: &str = "<!doctype html><meta charset=utf-8><title>Melody</title>\
<body style=\"font:16px system-ui;background:#0b0b10;color:#eee;display:grid;place-items:center;height:90vh\">\
<div><h2>&#9835; Melody is connected to Spotify</h2><p>You can close this tab.</p></div>";

pub async fn finish_login(http: &reqwest::Client, p: Pending) -> anyhow::Result<Tokens> {
    let wait = async {
        loop {
            let (mut sock, _) = p.listener.accept().await?;
            let mut buf = vec![0u8; 8192];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let Some(q) = parse_callback(&req) else {
                let _ = sock
                    .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n")
                    .await;
                continue;
            };
            let get = |k: &str| q.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone());
            let body = if get("error").is_some() {
                "<!doctype html><body style=\"font:16px system-ui\">Sign-in was cancelled. You can close this tab."
            } else {
                DONE_PAGE
            };
            let _ = sock
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                )
                .await;
            if let Some(e) = get("error") {
                bail!("Spotify sign-in failed: {e}");
            }
            if get("state").as_deref() != Some(p.state.as_str()) {
                bail!("Spotify sign-in answer didn't match; try again");
            }
            return get("code").ok_or_else(|| anyhow!("Spotify didn't send a code"));
        }
    };
    let code = tokio::time::timeout(std::time::Duration::from_secs(300), wait)
        .await
        .map_err(|_| anyhow!("Spotify sign-in timed out"))??;
    let res: TokenRes = token_request(
        http,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", REDIRECT),
            ("client_id", &p.client_id),
            ("code_verifier", &p.verifier),
        ],
    )
    .await?;
    Ok(Tokens {
        access: res.access_token,
        refresh: res.refresh_token.unwrap_or_default(),
        expires: crate::db::now() + res.expires_in - 60,
    })
}

async fn token_request(http: &reqwest::Client, form: &[(&str, &str)]) -> anyhow::Result<TokenRes> {
    let r = http
        .post(format!("{ACCOUNTS}/api/token"))
        .form(form)
        .send()
        .await?;
    if !r.status().is_success() {
        let status = r.status();
        let text = r.text().await.unwrap_or_default();
        bail!(
            "Spotify sign-in failed ({status}): {}",
            text.chars().take(200).collect::<String>()
        );
    }
    Ok(r.json().await?)
}

pub async fn refresh(
    http: &reqwest::Client,
    client_id: &str,
    t: &Tokens,
) -> anyhow::Result<Tokens> {
    let res = token_request(
        http,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", &t.refresh),
            ("client_id", client_id),
        ],
    )
    .await?;
    Ok(Tokens {
        access: res.access_token,
        refresh: res.refresh_token.unwrap_or_else(|| t.refresh.clone()),
        expires: crate::db::now() + res.expires_in - 60,
    })
}

/// Calls the Web API. Returns `Value::Null` for empty answers (204).
/// Unix seconds until which Spotify asked for no more requests.
static WAIT_UNTIL: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

/// How many seconds Spotify still wants to be left alone, 0 for none.
pub fn wait_seconds() -> i64 {
    (WAIT_UNTIL.load(std::sync::atomic::Ordering::Relaxed) - crate::db::now()).max(0)
}

/// How long to wait after a 429. Going over the daily quota can mean hours.
fn retry_after(header: Option<&str>) -> i64 {
    header
        .and_then(|h| h.trim().parse::<i64>().ok())
        .unwrap_or(60)
        .clamp(1, 24 * 3600)
}

pub async fn call(
    http: &reqwest::Client,
    token: &str,
    method: reqwest::Method,
    path: &str,
    body: Option<Value>,
) -> anyhow::Result<Value> {
    let url = if path.starts_with("https://") {
        path.to_string()
    } else {
        format!("{API}{path}")
    };
    let mut req = http.request(method, url).bearer_auth(token);
    if let Some(b) = body {
        req = req.json(&b);
    } else {
        req = req.header("Content-Length", "0");
    }
    let r = req.send().await?;
    let status = r.status();
    if status.as_u16() == 429 {
        let header = r.headers().get("retry-after");
        let wait = retry_after(header.and_then(|h| h.to_str().ok()));
        WAIT_UNTIL.store(
            crate::db::now() + wait,
            std::sync::atomic::Ordering::Relaxed,
        );
    }
    let text = r.text().await.unwrap_or_default();
    if !status.is_success() {
        bail!("{}", explain_error(status.as_u16(), &text));
    }
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    Ok(serde_json::from_str(&text).unwrap_or(Value::Null))
}

/// Turns a failed Web API answer into a message that says what to do.
pub fn explain_error(status: u16, body: &str) -> String {
    let msg = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v["error"]["message"].as_str().map(String::from))
        // Some refusals come back as plain text instead of JSON.
        .unwrap_or_else(|| body.trim().chars().take(200).collect());
    let low = msg.to_lowercase();
    match status {
        404 if low.contains("device") => {
            "No Spotify app is open. Open Spotify on this computer or your phone first.".into()
        }
        403 if low.contains("premium") => "This needs Spotify Premium.".into(),
        403 if low.contains("registered") || low.contains("user management") || msg.is_empty() => {
            "Spotify refused this account. In the Spotify developer dashboard, add your account \
             under your app's User Management, and check that the app owner has Premium."
                .into()
        }
        401 => "Spotify sign-in expired. Sign out and connect again.".into(),
        429 => "Spotify says too many requests. Wait a minute and try again.".into(),
        _ if msg.is_empty() => format!("Spotify answered {status}"),
        _ => format!("Spotify answered {status}: {msg}"),
    }
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn best_image(images: &Value) -> Option<String> {
    images
        .as_array()?
        .iter()
        .filter_map(|i| i["url"].as_str())
        .find(|u| u.starts_with("https://"))
        .map(String::from)
}

/// Converts a Spotify track object into a Melody track (uri = "spotify:track:<id>").
pub fn to_track(v: &Value) -> Option<Track> {
    if v["type"].as_str().is_some_and(|t| t != "track") {
        return None;
    }
    let uri = s(&v["uri"]);
    if !uri.starts_with("spotify:track:") {
        return None;
    }
    let artists: Vec<String> = v["artists"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|x| s(&x["name"]))
                .filter(|n| !n.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let mut t = new_track("spotify", uri, s(&v["name"]), artists.join(", "));
    t.album = s(&v["album"]["name"]);
    t.album_artist = v["album"]["artists"][0]["name"].as_str().map(String::from);
    t.duration = v["duration_ms"].as_f64().unwrap_or(0.0) / 1000.0;
    t.track_number = v["track_number"].as_u64().map(|n| n as u32);
    t.year = v["album"]["release_date"]
        .as_str()
        .and_then(|d| d.get(..4))
        .and_then(|y| y.parse().ok());
    t.art = best_image(&v["album"]["images"]);
    Some(t)
}

/// Playlist and saved-track pages wrap tracks as `{ item: {...} }` (2026 API) or
/// `{ track: {...} }` (older API).
pub fn page_tracks(page: &Value) -> Vec<Track> {
    page["items"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|i| {
                    // Playlist pages wrap the track; album pages don't.
                    let t = if i["item"].is_object() {
                        &i["item"]
                    } else if i["track"].is_object() {
                        &i["track"]
                    } else {
                        i
                    };
                    to_track(t)
                })
                .collect()
        })
        .unwrap_or_default()
}

/// What the playlist sync needs to know of one of the account's playlists.
pub fn to_original(v: &Value) -> Option<crate::spotify_sync::Original> {
    let id = s(&v["id"]);
    if id.is_empty() {
        return None;
    }
    let total = v["items"]["total"]
        .as_u64()
        .or(v["tracks"]["total"].as_u64());
    Some(crate::spotify_sync::Original {
        id,
        name: s(&v["name"]),
        snapshot: s(&v["snapshot_id"]),
        empty: total == Some(0),
    })
}

/// The liked songs, from the first page of `/me/tracks`. Spotify gives them no version
/// mark, so the count and the newest song stand in for it.
pub fn liked_original(page: &Value) -> Option<crate::spotify_sync::Original> {
    let total = page["total"].as_u64().filter(|n| *n > 0)?;
    let first = &page["items"][0];
    Some(crate::spotify_sync::Original {
        id: crate::spotify_sync::LIKED.into(),
        name: crate::spotify_sync::LIKED_NAME.into(),
        snapshot: format!(
            "{total} {} {}",
            s(&first["added_at"]),
            s(&first["track"]["id"])
        ),
        empty: false,
    })
}

pub fn to_playlist(v: &Value) -> Option<Item> {
    let id = s(&v["id"]);
    if id.is_empty() {
        return None;
    }
    let count = v["items"]["total"]
        .as_u64()
        .or(v["tracks"]["total"].as_u64());
    let owner = s(&v["owner"]["display_name"]);
    Some(Item {
        id,
        kind: "playlist".into(),
        title: s(&v["name"]),
        subtitle: match count {
            Some(n) if owner.is_empty() => format!("{n} songs"),
            Some(n) => format!("{owner} · {n} songs"),
            None => owner,
        },
        art: best_image(&v["images"]),
        source: "spotify".into(),
    })
}

/// Follows `next` links until `max` tracks are collected.
pub async fn all_tracks(
    http: &reqwest::Client,
    token: &str,
    first: &str,
    max: usize,
) -> anyhow::Result<Vec<Track>> {
    let mut out = vec![];
    let mut next = Some(first.to_string());
    while let Some(url) = next.take() {
        let page = call(http, token, reqwest::Method::GET, &url, None).await?;
        out.extend(page_tracks(&page));
        if out.len() >= max {
            out.truncate(max);
            break;
        }
        next = page["next"].as_str().map(String::from);
    }
    Ok(out)
}

#[derive(Serialize, Default, Debug)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub active: bool,
    pub volume: Option<u64>,
}

pub fn to_device(v: &Value) -> Device {
    Device {
        id: s(&v["id"]),
        name: s(&v["name"]),
        kind: s(&v["type"]),
        active: v["is_active"].as_bool().unwrap_or(false),
        volume: v["volume_percent"].as_u64(),
    }
}

#[derive(Serialize, Default, Debug)]
pub struct PlayState {
    pub playing: bool,
    pub position: f64,
    pub track: Option<Track>,
    pub device: Option<Device>,
    pub shuffle: bool,
    pub repeat: String,
}

pub fn to_state(v: &Value) -> Option<PlayState> {
    if !v.is_object() {
        return None;
    }
    Some(PlayState {
        playing: v["is_playing"].as_bool().unwrap_or(false),
        position: v["progress_ms"].as_f64().unwrap_or(0.0) / 1000.0,
        track: to_track(&v["item"]),
        device: v["device"].is_object().then(|| to_device(&v["device"])),
        shuffle: v["shuffle_state"].as_bool().unwrap_or(false),
        repeat: s(&v["repeat_state"]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn track_json(id: &str) -> Value {
        json!({"type":"track","uri":format!("spotify:track:{id}"),"name":"Song","duration_ms":201500,
          "track_number":3,"artists":[{"name":"A"},{"name":"B"}],
          "album":{"name":"Album","release_date":"2020-02-02","artists":[{"name":"A"}],
                   "images":[{"url":"https://i.scdn.co/image/x"}]}})
    }

    #[test]
    fn waits_as_long_as_spotify_asks() {
        assert_eq!(retry_after(Some("7200")), 7200);
        assert_eq!(retry_after(Some("soon")), 60);
        assert_eq!(retry_after(None), 60);
    }

    #[test]
    fn reads_playlists_for_the_sync() {
        let o = to_original(&serde_json::json!({
            "id": "p1", "name": "Gym", "snapshot_id": "v3", "items": { "total": 0 }
        }))
        .unwrap();
        assert_eq!((o.name.as_str(), o.snapshot.as_str()), ("Gym", "v3"));
        assert!(o.empty);
        // Spotify leaves out what it may not show.
        assert!(to_original(&Value::Null).is_none());
        let page = |total: u64, id: &str| {
            serde_json::json!({
                "total": total, "items": [{ "added_at": "2026", "track": { "id": id } }]
            })
        };
        let a = liked_original(&page(2, "x")).unwrap().snapshot;
        assert_ne!(a, liked_original(&page(3, "x")).unwrap().snapshot);
        assert_ne!(a, liked_original(&page(2, "y")).unwrap().snapshot);
        assert!(liked_original(&page(0, "x")).is_none());
    }

    #[test]
    fn pkce_challenge_matches_rfc_example() {
        // RFC 7636 appendix B.
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn explains_errors() {
        let e = explain_error(
            403,
            "Check settings on developer.spotify.com/dashboard, the user may not be registered.",
        );
        assert!(e.contains("User Management"));
        assert!(explain_error(403, "").contains("User Management"));
        assert!(explain_error(
            403,
            r#"{"error":{"status":403,"message":"Player command failed: Premium required"}}"#
        )
        .contains("Premium"));
        assert!(
            explain_error(404, r#"{"error":{"message":"No active device found"}}"#)
                .contains("No Spotify app")
        );
        assert_eq!(explain_error(500, ""), "Spotify answered 500");
    }

    #[test]
    fn parses_callback() {
        let q =
            parse_callback("GET /callback?code=abc&state=xyz HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        assert!(q.contains(&("code".into(), "abc".into())));
        assert!(q.contains(&("state".into(), "xyz".into())));
        assert!(parse_callback("GET /favicon.ico HTTP/1.1\r\n").is_none());
    }

    #[test]
    fn converts_tracks_in_both_page_shapes() {
        let t = to_track(&track_json("1")).unwrap();
        assert_eq!(t.artist, "A, B");
        assert_eq!(t.duration, 201.5);
        assert_eq!(t.year, Some(2020));
        assert_eq!(t.source, "spotify");
        let new = json!({"items":[{"item":track_json("1")},{"item":{"type":"episode","uri":"spotify:episode:9"}}]});
        let old = json!({"items":[{"track":track_json("2")}]});
        assert_eq!(page_tracks(&new).len(), 1);
        assert_eq!(page_tracks(&old)[0].uri, "spotify:track:2");
    }

    #[test]
    fn converts_playlists_and_state() {
        let p = to_playlist(&json!({"id":"p1","name":"Mix","owner":{"display_name":"K"},
            "items":{"total":12},"images":[{"url":"https://x/y.jpg"}]}))
        .unwrap();
        assert_eq!(p.subtitle, "K · 12 songs");
        let st = to_state(&json!({"is_playing":true,"progress_ms":5000,"item":track_json("3"),
            "device":{"id":"d","name":"PC","type":"Computer","is_active":true,"volume_percent":40}}))
        .unwrap();
        assert!(st.playing);
        assert_eq!(st.position, 5.0);
        assert_eq!(st.device.unwrap().volume, Some(40));
        assert!(to_state(&Value::Null).is_none());
    }
}
