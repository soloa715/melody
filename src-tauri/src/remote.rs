//! Web remote: a tiny page on the local network for controlling Melody from a phone.
//!
//! Off by default. When switched on it listens on all interfaces, and every request must
//! carry a random key that is part of the link shown in Settings. It can only send
//! player commands (play/pause, next, previous, volume, seek) and read what's playing;
//! it can't read files or the library.

use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

pub struct Remote {
    pub url: String,
    stop: tokio::sync::oneshot::Sender<()>,
}

impl Remote {
    pub fn stop(self) {
        let _ = self.stop.send(());
    }
}

/// What the page shows, pushed by the frontend whenever it changes.
pub type Shared = Arc<Mutex<serde_json::Value>>;

#[derive(Clone)]
struct Ctx {
    key: String,
    app: Option<AppHandle>,
    now: Shared,
    #[cfg(test)]
    sent: Arc<Mutex<Vec<Command>>>,
}

#[derive(Deserialize)]
struct KeyQuery {
    k: String,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
pub struct Command {
    /// toggle, next, prev, volume, seek
    pub c: String,
    #[serde(default)]
    pub v: Option<f64>,
}

const PAGE: &str = include_str!("remote.html");

fn random_key() -> String {
    use rand::Rng;
    rand::thread_rng()
        .sample_iter(&rand::distributions::Alphanumeric)
        .take(12)
        .map(char::from)
        .collect()
}

/// The address other devices on the network can reach this computer at.
pub fn lan_ip() -> String {
    // Connecting a UDP socket sends nothing; it just picks the outgoing interface.
    std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("10.255.255.255:9")?;
            s.local_addr()
        })
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "127.0.0.1".into())
}

async fn page(State(ctx): State<Ctx>, Query(q): Query<KeyQuery>) -> Response {
    if q.k != ctx.key {
        return (
            StatusCode::FORBIDDEN,
            "This remote link has expired. Open the new one from Melody's settings.",
        )
            .into_response();
    }
    Html(PAGE).into_response()
}

async fn state(State(ctx): State<Ctx>, Query(q): Query<KeyQuery>) -> Response {
    if q.k != ctx.key {
        return StatusCode::FORBIDDEN.into_response();
    }
    Json(ctx.now.lock().unwrap().clone()).into_response()
}

async fn command(
    State(ctx): State<Ctx>,
    Query(q): Query<KeyQuery>,
    Json(cmd): Json<Command>,
) -> Response {
    if q.k != ctx.key {
        return StatusCode::FORBIDDEN.into_response();
    }
    if !matches!(
        cmd.c.as_str(),
        "toggle" | "next" | "prev" | "volume" | "seek"
    ) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    #[cfg(test)]
    ctx.sent.lock().unwrap().push(cmd.clone());
    if let Some(app) = &ctx.app {
        let _ = app.emit("remote-command", &cmd);
    }
    StatusCode::NO_CONTENT.into_response()
}

fn router(ctx: Ctx) -> Router {
    Router::new()
        .route("/", get(page))
        .route("/api/state", get(state))
        .route("/api/cmd", post(command))
        .with_state(ctx)
}

async fn bind() -> std::io::Result<tokio::net::TcpListener> {
    match tokio::net::TcpListener::bind("0.0.0.0:8765").await {
        Ok(l) => Ok(l),
        Err(_) => tokio::net::TcpListener::bind("0.0.0.0:0").await,
    }
}

pub async fn start(app: AppHandle, now: Shared) -> anyhow::Result<Remote> {
    let key = random_key();
    let listener = bind().await?;
    let port = listener.local_addr()?.port();
    let ctx = Ctx {
        key: key.clone(),
        app: Some(app),
        now,
        #[cfg(test)]
        sent: Default::default(),
    };
    let (tx, rx) = tokio::sync::oneshot::channel::<()>();
    tauri::async_runtime::spawn(async move {
        let _ = axum::serve(listener, router(ctx))
            .with_graceful_shutdown(async {
                let _ = rx.await;
            })
            .await;
    });
    Ok(Remote {
        url: format!("http://{}:{port}/?k={key}", lan_ip()),
        stop: tx,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn needs_the_key_and_forwards_commands() {
        let sent: Arc<Mutex<Vec<Command>>> = Default::default();
        let now: Shared = Arc::new(Mutex::new(serde_json::json!({"title": "Song"})));
        let ctx = Ctx {
            key: "secret".into(),
            app: None,
            now,
            sent: sent.clone(),
        };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move { axum::serve(listener, router(ctx)).await.unwrap() });
        let base = format!("http://127.0.0.1:{port}");
        let c = reqwest::Client::new();

        assert_eq!(
            c.get(format!("{base}/?k=nope"))
                .send()
                .await
                .unwrap()
                .status(),
            403
        );
        let page = c.get(format!("{base}/?k=secret")).send().await.unwrap();
        assert!(page.text().await.unwrap().contains("Melody remote"));
        let s: serde_json::Value = c
            .get(format!("{base}/api/state?k=secret"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(s["title"], "Song");
        let r = c
            .post(format!("{base}/api/cmd?k=secret"))
            .json(&serde_json::json!({"c": "volume", "v": 0.5}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 204);
        let r = c
            .post(format!("{base}/api/cmd?k=secret"))
            .json(&serde_json::json!({"c": "rm -rf"}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 400);
        let r = c
            .post(format!("{base}/api/cmd?k=bad"))
            .json(&serde_json::json!({"c": "next"}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 403);
        assert_eq!(
            *sent.lock().unwrap(),
            vec![Command {
                c: "volume".into(),
                v: Some(0.5)
            }]
        );
    }
}
