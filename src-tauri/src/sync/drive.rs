//! Syncing through the user's own Google Drive, for when devices aren't on the same
//! network.
//!
//! Each device writes its doc to `melody-<device id>.json` in Drive's hidden app folder
//! (scope `drive.appdata`: Melody can't see any other file) and reads the other devices'
//! files. Nothing is ever written to someone else's file, so there are no conflicts.
//!
//! Sign-in uses Melody's own OAuth client ("Desktop app" type), built in from the
//! MELODY_GOOGLE_CLIENT_ID and MELODY_GOOGLE_CLIENT_SECRET environment variables, with
//! PKCE and a one-off listener on 127.0.0.1. (Google doesn't treat the secret of a
//! desktop client as confidential; it can always be read out of the app.) Once one
//! device is signed in, paired devices on the same Wi-Fi receive the sign-in too.

use super::{build, merge, Doc, NowPlaying};
use crate::db::{now, Db};
use anyhow::{anyhow, bail};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const AUTH: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN: &str = "https://oauth2.googleapis.com/token";
const FILES: &str = "https://www.googleapis.com/drive/v3/files";
const UPLOAD: &str = "https://www.googleapis.com/upload/drive/v3/files";
const SCOPE: &str = "https://www.googleapis.com/auth/drive.appdata";
const EVERY: Duration = Duration::from_secs(45);

/// Melody's Google client, or None in a build made without one.
fn client() -> Option<(&'static str, &'static str)> {
    built_in(
        option_env!("MELODY_GOOGLE_CLIENT_ID"),
        option_env!("MELODY_GOOGLE_CLIENT_SECRET"),
    )
}

/// CI passes empty values when the repository secrets aren't set.
fn built_in<'a>(id: Option<&'a str>, secret: Option<&'a str>) -> Option<(&'a str, &'a str)> {
    let id = id?.trim();
    let secret = secret?.trim();
    (id.ends_with(".apps.googleusercontent.com") && !secret.is_empty()).then_some((id, secret))
}

/// A Google sign-in that can be passed to paired devices.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Account {
    pub client_id: String,
    pub client_secret: String,
    pub refresh: String,
}

pub fn account(db: &Arc<Mutex<Db>>) -> Option<Account> {
    db.lock()
        .ok()?
        .kv_get("drive_account")
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok())
        .filter(|a: &Account| !a.refresh.is_empty())
}

fn save_account(db: &Arc<Mutex<Db>>, a: Option<&Account>) {
    if let Ok(db) = db.lock() {
        let v = a
            .map(|a| serde_json::to_string(a).unwrap_or_default())
            .unwrap_or_default();
        let _ = db.kv_set("drive_account", &v);
    }
}

/// Uses a sign-in from a paired device when this one has none (and wasn't signed out
/// on purpose).
pub fn adopt(db: &Arc<Mutex<Db>>, a: Account) {
    if a.refresh.is_empty() || account(db).is_some() {
        return;
    }
    let off = db
        .lock()
        .ok()
        .and_then(|d| d.kv_get("drive_off").ok().flatten())
        .is_some();
    if !off {
        log::info!("Google Drive sync set up from a paired device");
        save_account(db, Some(&a));
    }
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct OtherDevice {
    pub id: String,
    pub name: String,
    pub at: i64,
    pub now: Option<NowPlaying>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Status {
    /// This build has Melody's Google client, so signing in is possible.
    pub available: bool,
    pub signed_in: bool,
    pub last_sync: Option<i64>,
    pub error: Option<String>,
    pub busy: bool,
    pub devices: Vec<OtherDevice>,
}

#[derive(Default)]
struct State {
    access: Option<(String, i64)>,
    own_file: Option<String>,
    sent: Option<String>,
    sent_now: Option<String>,
    sent_at: i64,
    /// Drive file id → modified time already merged.
    seen: HashMap<String, String>,
    devices: HashMap<String, OtherDevice>,
    last_sync: Option<i64>,
    error: Option<String>,
    busy: bool,
}

pub struct Drive {
    db: Arc<Mutex<Db>>,
    app: Option<AppHandle>,
    http: reqwest::Client,
    lan: Arc<super::lan::Lan>,
    state: Mutex<State>,
    poke: tokio::sync::Notify,
}

#[derive(Deserialize)]
struct TokenRes {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    expires_in: i64,
}

#[derive(Deserialize)]
struct FileList {
    #[serde(default)]
    files: Vec<File>,
}

#[derive(Deserialize, Clone)]
struct File {
    id: String,
    name: String,
    #[serde(rename = "modifiedTime", default)]
    modified: String,
}

async fn check(r: reqwest::Response, what: &str) -> anyhow::Result<reqwest::Response> {
    if r.status().is_success() {
        return Ok(r);
    }
    let status = r.status();
    let text = r.text().await.unwrap_or_default();
    if text.contains("accessNotConfigured") || text.contains("has not been used in project") {
        bail!("The Google Drive API is turned off in Melody's Google Cloud project.");
    }
    if text.contains("invalid_grant") {
        bail!("Google signed Melody out. Sign in to Google Drive again.");
    }
    bail!(
        "{what} failed ({status}): {}",
        text.chars().take(200).collect::<String>()
    )
}

/// What a sign-in page sends back to the 127.0.0.1 listener.
fn callback_code(request: &str, state: &str) -> anyhow::Result<Option<String>> {
    let Some(q) = crate::sources::spotify::parse_callback(request) else {
        return Ok(None);
    };
    let get = |k: &str| q.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone());
    if let Some(e) = get("error") {
        bail!("Google sign-in was cancelled ({e})");
    }
    if get("state").as_deref() != Some(state) {
        bail!("Google's answer didn't match; try again");
    }
    get("code")
        .map(Some)
        .ok_or_else(|| anyhow!("Google didn't send a code"))
}

pub struct Login {
    pub url: String,
    listener: tokio::net::TcpListener,
    redirect: String,
    verifier: String,
    state: String,
    client_id: String,
    client_secret: String,
}

impl Drive {
    pub fn new(
        db: Arc<Mutex<Db>>,
        app: Option<AppHandle>,
        http: reqwest::Client,
        lan: Arc<super::lan::Lan>,
    ) -> Arc<Self> {
        Arc::new(Self {
            db,
            app,
            http,
            lan,
            state: Default::default(),
            poke: tokio::sync::Notify::new(),
        })
    }

    pub fn status(&self) -> Status {
        let st = self.state.lock().unwrap();
        let mut devices: Vec<OtherDevice> = st.devices.values().cloned().collect();
        devices.sort_by_key(|d| std::cmp::Reverse(d.at));
        Status {
            available: client().is_some(),
            signed_in: account(&self.db).is_some(),
            last_sync: st.last_sync,
            error: st.error.clone(),
            busy: st.busy,
            devices,
        }
    }

    pub fn sync_soon(&self) {
        self.poke.notify_one();
    }

    pub async fn start_login(&self) -> anyhow::Result<Login> {
        let Some((client_id, client_secret)) = client() else {
            bail!("Google Drive sync isn't set up in this version of Melody");
        };
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
        let redirect = format!(
            "http://127.0.0.1:{}/callback",
            listener.local_addr()?.port()
        );
        let verifier = super::lan_random(64);
        let state = super::lan_random(16);
        let mut url = url::Url::parse(AUTH)?;
        url.query_pairs_mut()
            .append_pair("client_id", client_id)
            .append_pair("redirect_uri", &redirect)
            .append_pair("response_type", "code")
            .append_pair("scope", SCOPE)
            .append_pair("access_type", "offline")
            .append_pair("prompt", "consent")
            .append_pair("state", &state)
            .append_pair("code_challenge_method", "S256")
            .append_pair(
                "code_challenge",
                &crate::sources::spotify::challenge(&verifier),
            );
        Ok(Login {
            url: url.into(),
            listener,
            redirect,
            verifier,
            state,
            client_id: client_id.into(),
            client_secret: client_secret.into(),
        })
    }

    pub async fn finish_login(&self, l: Login) -> anyhow::Result<()> {
        let wait = async {
            loop {
                let (mut sock, _) = l.listener.accept().await?;
                let mut buf = vec![0u8; 8192];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let got = callback_code(&req, &l.state);
                let body = match &got {
                    Ok(Some(_)) => "<h2>&#9835; Melody is connected to Google Drive</h2><p>You can close this tab and go back to Melody.</p>",
                    Ok(None) => {
                        let _ = sock
                            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n")
                            .await;
                        continue;
                    }
                    Err(_) => "<h2>Sign-in didn't finish</h2><p>Go back to Melody and try again.</p>",
                };
                let page = format!(
                    "<!doctype html><meta charset=utf-8><title>Melody</title><body style=\"font:16px system-ui;background:#101214;color:#eee;display:grid;place-items:center;height:90vh\"><div>{body}</div>"
                );
                let _ = sock
                    .write_all(
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
                            page.len()
                        )
                        .as_bytes(),
                    )
                    .await;
                return got.map(|c| c.unwrap_or_default());
            }
        };
        let code = tokio::time::timeout(Duration::from_secs(600), wait)
            .await
            .map_err(|_| anyhow!("Google sign-in timed out"))??;
        let r = self
            .http
            .post(TOKEN)
            .form(&[
                ("grant_type", "authorization_code"),
                ("code", code.as_str()),
                ("redirect_uri", l.redirect.as_str()),
                ("client_id", l.client_id.as_str()),
                ("client_secret", l.client_secret.as_str()),
                ("code_verifier", l.verifier.as_str()),
            ])
            .send()
            .await?;
        let t: TokenRes = check(r, "Google sign-in").await?.json().await?;
        let refresh = t
            .refresh_token
            .ok_or_else(|| anyhow!("Google didn't allow offline access; try signing in again"))?;
        save_account(
            &self.db,
            Some(&Account {
                client_id: l.client_id,
                client_secret: l.client_secret,
                refresh,
            }),
        );
        if let Ok(db) = self.db.lock() {
            let _ = db.kv_set("drive_off", "");
        }
        {
            let mut st = self.state.lock().unwrap();
            st.access = Some((t.access_token, now() + t.expires_in - 60));
            st.error = None;
        }
        self.poke.notify_one();
        // Paired devices pick the sign-in up on their next sync.
        self.lan.sync_soon();
        Ok(())
    }

    pub fn sign_out(&self) {
        save_account(&self.db, None);
        if let Ok(db) = self.db.lock() {
            let _ = db.kv_set("drive_off", "1");
        }
        *self.state.lock().unwrap() = State::default();
    }

    async fn token(&self, a: &Account) -> anyhow::Result<String> {
        if let Some((t, exp)) = self.state.lock().unwrap().access.clone() {
            if exp > now() {
                return Ok(t);
            }
        }
        let r = self
            .http
            .post(TOKEN)
            .form(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", a.refresh.as_str()),
                ("client_id", a.client_id.as_str()),
                ("client_secret", a.client_secret.as_str()),
            ])
            .send()
            .await?;
        let t: TokenRes = check(r, "Google sign-in").await?.json().await?;
        self.state.lock().unwrap().access =
            Some((t.access_token.clone(), now() + t.expires_in - 60));
        Ok(t.access_token)
    }

    async fn list(&self, token: &str) -> anyhow::Result<Vec<File>> {
        let r = self
            .http
            .get(FILES)
            .bearer_auth(token)
            .query(&[
                ("spaces", "appDataFolder"),
                ("fields", "files(id,name,modifiedTime)"),
                ("pageSize", "100"),
            ])
            .send()
            .await?;
        Ok(check(r, "Reading Google Drive")
            .await?
            .json::<FileList>()
            .await?
            .files)
    }

    async fn upload(&self, token: &str, name: &str, body: Vec<u8>) -> anyhow::Result<()> {
        let existing = self.state.lock().unwrap().own_file.clone();
        if let Some(id) = existing {
            let r = self
                .http
                .patch(format!("{UPLOAD}/{id}"))
                .bearer_auth(token)
                .query(&[("uploadType", "media")])
                .header("content-type", "application/json")
                .body(body.clone())
                .send()
                .await?;
            if r.status() != reqwest::StatusCode::NOT_FOUND {
                check(r, "Saving to Google Drive").await?;
                return Ok(());
            }
            self.state.lock().unwrap().own_file = None;
        }
        let boundary = format!("melody{}", super::lan_random(16));
        let meta = serde_json::json!({ "name": name, "parents": ["appDataFolder"] });
        let mut data = format!(
            "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{meta}\r\n--{boundary}\r\nContent-Type: application/json\r\n\r\n"
        )
        .into_bytes();
        data.extend_from_slice(&body);
        data.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let r = self
            .http
            .post(UPLOAD)
            .bearer_auth(token)
            .query(&[("uploadType", "multipart"), ("fields", "id")])
            .header(
                "content-type",
                format!("multipart/related; boundary={boundary}"),
            )
            .body(data)
            .send()
            .await?;
        #[derive(Deserialize)]
        struct Created {
            id: String,
        }
        let c: Created = check(r, "Saving to Google Drive").await?.json().await?;
        self.state.lock().unwrap().own_file = Some(c.id);
        Ok(())
    }

    async fn sync_once(&self) -> anyhow::Result<()> {
        let Some(acc) = account(&self.db) else {
            return Ok(());
        };
        let token = self.token(&acc).await?;
        let my_id = self.lan.id.clone();
        let my_name = format!("melody-{my_id}.json");
        let files = self.list(&token).await?;
        if let Some(f) = files.iter().find(|f| f.name == my_name) {
            self.state.lock().unwrap().own_file = Some(f.id.clone());
        }

        // Read the other devices' files that changed.
        let mut changed = super::Changes::default();
        for f in files
            .iter()
            .filter(|f| f.name != my_name && f.name.starts_with("melody-"))
        {
            let known = self.state.lock().unwrap().seen.get(&f.id).cloned();
            if known.as_deref() == Some(f.modified.as_str()) {
                continue;
            }
            let r = self
                .http
                .get(format!("{FILES}/{}", f.id))
                .bearer_auth(&token)
                .query(&[("alt", "media")])
                .send()
                .await?;
            let bytes = check(r, "Reading Google Drive").await?.bytes().await?;
            let doc: Doc = match serde_json::from_slice(&bytes) {
                Ok(d) => d,
                Err(e) => {
                    log::warn!("drive: unreadable {}: {e}", f.name);
                    self.state
                        .lock()
                        .unwrap()
                        .seen
                        .insert(f.id.clone(), f.modified.clone());
                    continue;
                }
            };
            let info = OtherDevice {
                id: doc.device.clone(),
                name: doc.name.clone(),
                at: doc.at,
                now: doc.now.clone(),
            };
            let db = self.db.clone();
            let ch =
                tokio::task::spawn_blocking(move || merge(&mut db.lock().unwrap(), &doc)).await??;
            changed.tracks += ch.tracks;
            changed.favorites += ch.favorites;
            changed.playlists += ch.playlists;
            changed.plays += ch.plays;
            let mut st = self.state.lock().unwrap();
            st.seen.insert(f.id.clone(), f.modified.clone());
            st.devices.insert(info.id.clone(), info);
        }
        if changed.any() {
            log::info!("drive sync: {changed:?}");
            if let Some(app) = &self.app {
                let _ = app.emit("library-synced", changed);
            }
            self.lan.sync_soon();
        }

        // Write this device's file when the library or the song changed (the playing
        // position alone is refreshed at most every few minutes).
        let db = self.db.clone();
        let now_playing = self.lan.now();
        let doc =
            tokio::task::spawn_blocking(move || build(&db.lock().unwrap(), now_playing)).await??;
        let digest = doc.digest();
        let now_key = doc
            .now
            .as_ref()
            .map(|n| {
                format!(
                    "{}|{}|{}",
                    n.queue.get(n.index).map(|t| t.id.as_str()).unwrap_or(""),
                    n.playing,
                    n.queue.len()
                )
            })
            .unwrap_or_default();
        let (due, stale) = {
            let st = self.state.lock().unwrap();
            (
                st.sent.as_deref() != Some(&digest) || st.sent_now.as_deref() != Some(&now_key),
                now() - st.sent_at > 300,
            )
        };
        if due || stale {
            self.upload(&token, &my_name, serde_json::to_vec(&doc)?)
                .await?;
            let mut st = self.state.lock().unwrap();
            st.sent = Some(digest);
            st.sent_now = Some(now_key);
            st.sent_at = now();
        }
        Ok(())
    }

    pub async fn sync_now(&self) -> anyhow::Result<()> {
        self.state.lock().unwrap().busy = true;
        let r = self.sync_once().await;
        let mut st = self.state.lock().unwrap();
        st.busy = false;
        match &r {
            Ok(()) => {
                st.last_sync = Some(now());
                st.error = None;
            }
            Err(e) => st.error = Some(e.to_string()),
        }
        r
    }
}

pub fn start(drive: Arc<Drive>) {
    tauri::async_runtime::spawn(async move {
        // Give the app a moment to start before the first sync.
        tokio::time::sleep(Duration::from_secs(5)).await;
        loop {
            if account(&drive.db).is_some() {
                if let Err(e) = drive.sync_now().await {
                    log::info!("drive sync: {e:#}");
                }
            }
            let _ = tokio::time::timeout(EVERY, drive.poke.notified()).await;
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_sign_in_answer() {
        let ok = "GET /callback?code=abc&state=s1 HTTP/1.1\r\nHost: x\r\n\r\n";
        assert_eq!(callback_code(ok, "s1").unwrap().as_deref(), Some("abc"));
        assert!(callback_code(ok, "other").is_err());
        let denied = "GET /callback?error=access_denied&state=s1 HTTP/1.1\r\n\r\n";
        assert!(callback_code(denied, "s1").is_err());
        assert!(callback_code("GET /favicon.ico HTTP/1.1\r\n", "s1")
            .unwrap()
            .is_none());
    }

    #[test]
    fn uses_the_built_in_client_only_when_complete() {
        let id = "1-a.apps.googleusercontent.com";
        assert_eq!(
            built_in(Some(" 1-a.apps.googleusercontent.com\n"), Some("s")),
            Some((id, "s"))
        );
        assert_eq!(built_in(Some(""), Some("")), None);
        assert_eq!(built_in(Some(id), Some("")), None);
        assert_eq!(built_in(None, None), None);
    }

    #[test]
    fn takes_a_sign_in_from_a_paired_device_once() {
        let db = Arc::new(Mutex::new(Db::memory().unwrap()));
        let a = Account {
            client_id: "x.apps.googleusercontent.com".into(),
            client_secret: "s".into(),
            refresh: "r".into(),
        };
        adopt(&db, a.clone());
        assert_eq!(account(&db), Some(a.clone()));
        // Signed out on purpose here: a paired device doesn't sign it back in.
        save_account(&db, None);
        db.lock().unwrap().kv_set("drive_off", "1").unwrap();
        adopt(&db, a);
        assert_eq!(account(&db), None);
    }
}
