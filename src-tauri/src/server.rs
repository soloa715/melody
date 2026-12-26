//! A small HTTP server on 127.0.0.1 that feeds audio and artwork to the web player.
//!
//! The player runs in the webview (HTML audio + Web Audio for EQ, crossfade and
//! visualisation). Web Audio only processes media that is served with CORS headers,
//! so local files and remote streams both go through this server:
//!
//! * `/file?path=…&t=…`  – a local audio file, with HTTP Range support for seeking
//! * `/proxy?url=…&t=…`  – a remote stream (radio, podcasts, media servers), passed through
//! * `/stream?uri=…&t=…` – an online track by its logical URI (`subsonic://…`), resolved
//!   to an authenticated URL here so credentials never reach the webview
//! * `/img?uri=…&t=…`    – artwork from a source that needs credentials
//! * `/art/<name>`       – cached cover art
//!
//! `t` is a random token created at startup, so other programs and web pages on the
//! machine can't use the server to read files.

use axum::{
    body::Body,
    extract::{Query, Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use futures_util::TryStreamExt;
use serde::Deserialize;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use tower::ServiceExt;
use tower_http::{cors::CorsLayer, services::ServeDir, services::ServeFile};

#[derive(Clone)]
struct Ctx {
    token: String,
    http: reqwest::Client,
    db: crate::sources::SharedDb,
}

#[derive(Deserialize)]
struct UriQuery {
    uri: String,
    t: String,
    /// Different each time a song is loaded; see [`Pin`].
    n: Option<String>,
}

/// What a loaded song plays from. The player asks for a song in pieces, and all of them
/// have to come from the same file, also when a copy of it was saved or the phone went
/// from Wi-Fi to mobile data in the meantime.
#[derive(Clone)]
enum Pin {
    File(PathBuf),
    Net { uri: String, small: bool },
}

/// The songs loaded last.
fn pins() -> &'static Mutex<VecDeque<(String, Pin)>> {
    static P: OnceLock<Mutex<VecDeque<(String, Pin)>>> = OnceLock::new();
    P.get_or_init(Default::default)
}

fn pinned(n: Option<&str>) -> Option<Pin> {
    let pins = pins().lock().unwrap();
    pins.iter()
        .find(|(k, _)| Some(k.as_str()) == n)
        .map(|(_, p)| p.clone())
}

fn pin(n: Option<&str>, to: Pin) {
    let Some(n) = n else { return };
    let mut pins = pins().lock().unwrap();
    pins.retain(|(k, _)| k != n);
    pins.push_back((n.to_string(), to));
    if pins.len() > 20 {
        pins.pop_front();
    }
}

/// Why songs didn't play last time, by the URI the player asked for.
fn troubles() -> &'static Mutex<HashMap<String, String>> {
    static T: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    T.get_or_init(Default::default)
}

pub fn take_trouble(uri: &str) -> Option<String> {
    troubles().lock().unwrap().remove(uri)
}

fn trouble(uri: &str, why: String) {
    log::warn!("can't play {uri}: {why}");
    troubles().lock().unwrap().insert(uri.to_string(), why);
}

#[derive(Deserialize)]
struct FileQuery {
    path: String,
    t: String,
}

#[derive(Deserialize)]
struct ProxyQuery {
    url: String,
    t: String,
}

async fn file(State(ctx): State<Ctx>, Query(q): Query<FileQuery>, req: Request) -> Response {
    if q.t != ctx.token {
        return StatusCode::FORBIDDEN.into_response();
    }
    let path = PathBuf::from(&q.path);
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !crate::scanner::AUDIO_EXTENSIONS.contains(&ext.as_str()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    match ServeFile::new(path).oneshot(req).await {
        Ok(r) => r.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

const PASS_HEADERS: &[header::HeaderName] = &[
    header::CONTENT_TYPE,
    header::CONTENT_LENGTH,
    header::CONTENT_RANGE,
    header::ACCEPT_RANGES,
];

async fn proxy(
    State(ctx): State<Ctx>,
    Query(q): Query<ProxyQuery>,
    headers: HeaderMap,
) -> Response {
    if q.t != ctx.token {
        return StatusCode::FORBIDDEN.into_response();
    }
    if let Some(path) = crate::downloads::lookup(&q.url) {
        return serve_cached(path, &headers).await;
    }
    forward(&ctx.http, &q.url, &headers, &[]).await
}

/// Plays a YouTube / yt-dlp song: yt-dlp finds the audio, and this server passes it on
/// (with Range support, so seeking works). Streams that aren't plain files (HLS, live)
/// are downloaded by yt-dlp itself and piped through.
async fn play_ytdlp(ctx: &Ctx, uri: &str, n: Option<&str>, headers: &HeaderMap) -> Response {
    use crate::sources::{catalog, ytdlp};
    // A catalogue song: find a recording of it first.
    let mut found;
    let asked = uri;
    let mut small = None;
    let mut uri = if let Some(Pin::Net { uri, small: s }) = pinned(n) {
        small = Some(s);
        found = uri;
        found.as_str()
    } else if catalog::is_find(uri) {
        match catalog::source_for(&ctx.db, uri).await {
            Ok(u) => {
                found = u;
                found.as_str()
            }
            Err(e) => {
                trouble(asked, e.to_string());
                return (StatusCode::BAD_GATEWAY, e.to_string()).into_response();
            }
        }
    } else {
        uri
    };
    if small.is_none() {
        if let Some(path) = crate::audiocache::lookup(uri) {
            pin(n, Pin::File(path.clone()));
            return serve_cached(path, headers).await;
        }
    }
    let mut small = small.unwrap_or_else(|| ytdlp::wants_small(uri));
    let mut replaced = false;
    for attempt in 0..2 {
        let mut got = ytdlp::resolve_as(uri, small).await;
        if let (Err(e), true, false) = (&got, catalog::is_find(asked), replaced) {
            // The recording found earlier is gone: play another one.
            let why = e.to_string();
            log::info!("{uri} no longer plays ({why}); looking for another recording");
            catalog::forget(&ctx.db, asked, &why);
            replaced = true;
            if !ytdlp::is_general_trouble(&why) {
                got = match catalog::source_for(&ctx.db, asked).await {
                    Ok(u) => {
                        found = u;
                        uri = found.as_str();
                        small = ytdlp::wants_small(uri);
                        ytdlp::resolve_as(uri, small).await
                    }
                    Err(e) => Err(e),
                };
            }
        }
        let s = match got {
            Ok(s) => s,
            Err(e) => {
                trouble(asked, e.to_string());
                return (StatusCode::BAD_GATEWAY, e.to_string()).into_response();
            }
        };
        if !s.direct {
            return pipe(&s).await;
        }
        let r = forward(&ctx.http, &s.url, headers, &s.headers).await;
        let refused = matches!(r.status().as_u16(), 403 | 404 | 410);
        // An expired or refused address: ask yt-dlp again once.
        if attempt == 0 && refused {
            #[cfg(not(target_os = "android"))]
            if s.quick {
                crate::sources::quick::refused(uri);
            }
            ytdlp::forget_stream(uri);
            continue;
        }
        // Still refused (YouTube sometimes won't hand the address to anyone but
        // yt-dlp's own downloader): let yt-dlp fetch it and pass the audio through.
        if refused {
            trouble(
                asked,
                format!(
                    "YouTube refused to send the audio ({})",
                    r.status().as_u16()
                ),
            );
            return pipe(&s).await;
        }
        if r.status().is_success() {
            pin(
                n,
                Pin::Net {
                    uri: uri.to_string(),
                    small,
                },
            );
        } else if r.status() != StatusCode::RANGE_NOT_SATISFIABLE {
            trouble(
                asked,
                format!("the audio didn't come ({})", r.status().as_u16()),
            );
        }
        // The copy for the cache is a second download, so not on mobile data.
        if r.status().is_success() && s.duration > 0.0 && !ytdlp::saving_data() {
            crate::audiocache::fill(
                ctx.http.clone(),
                uri.to_string(),
                s.url.clone(),
                s.headers.clone(),
                s.ext.clone(),
            );
        }
        return r;
    }
    StatusCode::BAD_GATEWAY.into_response()
}

/// Plays a downloaded or cached song, with Range support for seeking.
async fn serve_cached(path: PathBuf, headers: &HeaderMap) -> Response {
    let mut req = Request::builder().uri("/");
    if let Some(r) = headers.get(header::RANGE) {
        req = req.header(header::RANGE, r);
    }
    let Ok(req) = req.body(Body::empty()) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let mime: mime::Mime = crate::audiocache::mime_of(&path)
        .parse()
        .unwrap_or(mime::APPLICATION_OCTET_STREAM);
    match ServeFile::new_with_mime(path, &mime).oneshot(req).await {
        Ok(r) => r.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn pipe(s: &crate::sources::ytdlp::Stream) -> Response {
    use futures_util::StreamExt;
    let mut child = match crate::sources::ytdlp::pipe(s).await {
        Ok(c) => c,
        Err(e) => return (StatusCode::BAD_GATEWAY, e.to_string()).into_response(),
    };
    let Some(out) = child.stdout.take() else {
        return StatusCode::BAD_GATEWAY.into_response();
    };
    // The body owns the yt-dlp process: when the player lets go, yt-dlp is stopped.
    let body = tokio_util::io::ReaderStream::new(out).map(move |chunk| {
        let _keep_alive = &child;
        chunk
    });
    Response::builder()
        .header(header::CONTENT_TYPE, s.mime)
        .body(Body::from_stream(body))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn stream(State(ctx): State<Ctx>, Query(q): Query<UriQuery>, headers: HeaderMap) -> Response {
    if q.t != ctx.token {
        return StatusCode::FORBIDDEN.into_response();
    }
    let n = q.n.as_deref();
    match pinned(n) {
        Some(Pin::File(path)) if path.is_file() => return serve_cached(path, &headers).await,
        Some(Pin::Net { .. }) => {}
        _ => {
            if let Some(path) = crate::downloads::lookup(&q.uri) {
                pin(n, Pin::File(path.clone()));
                return serve_cached(path, &headers).await;
            }
        }
    }
    if crate::sources::ytdlp::handles(&q.uri) || crate::sources::catalog::is_find(&q.uri) {
        return play_ytdlp(&ctx, &q.uri, n, &headers).await;
    }
    match crate::sources::resolve(&ctx.db, &ctx.http, &q.uri).await {
        Ok(url) => forward(&ctx.http, &url, &headers, &[]).await,
        Err(e) => {
            log::warn!("can't resolve {}: {e}", q.uri);
            StatusCode::NOT_FOUND.into_response()
        }
    }
}

async fn forward(
    http: &reqwest::Client,
    url: &str,
    headers: &HeaderMap,
    extra: &[(String, String)],
) -> Response {
    let Ok(url) = url::Url::parse(url) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if !matches!(url.scheme(), "http" | "https") {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let youtube = url
        .host_str()
        .is_some_and(|h| h.ends_with(".googlevideo.com"));
    let mut req = http.get(url);
    for (k, v) in extra {
        req = req.header(k.as_str(), v.as_str());
    }
    let range = headers.get(header::RANGE).and_then(|r| r.to_str().ok());
    if youtube {
        // YouTube refuses (403) open-ended requests for many songs; ask for it in
        // pieces like yt-dlp does. The player asks for the next piece by itself.
        req = req.header(header::RANGE, youtube_range(range));
    } else if let Some(range) = range {
        req = req.header(header::RANGE, range);
    }
    let upstream = match req.send().await {
        Ok(r) => r,
        Err(e) => {
            log::warn!("proxy request failed: {e}");
            return StatusCode::BAD_GATEWAY.into_response();
        }
    };
    let status = StatusCode::from_u16(upstream.status().as_u16()).unwrap_or(StatusCode::OK);
    let mut out = Response::builder().status(status);
    for h in PASS_HEADERS {
        if let Some(v) = upstream.headers().get(h.as_str()) {
            if let Ok(v) = HeaderValue::from_bytes(v.as_bytes()) {
                out = out.header(h, v);
            }
        }
    }
    let stream = upstream.bytes_stream().map_err(std::io::Error::other);
    out.body(Body::from_stream(stream))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

/// YouTube's audio host serves at most this much per request (yt-dlp's chunk size).
const YOUTUBE_CHUNK: u64 = 10 * 1024 * 1024;

/// The player's Range header, with an open or oversized end capped to one chunk.
fn youtube_range(range: Option<&str>) -> String {
    let parsed = range
        .and_then(|r| r.trim().strip_prefix("bytes="))
        .filter(|r| !r.contains(','))
        .and_then(|r| r.split_once('-'))
        .and_then(|(a, b)| {
            let start: u64 = a.trim().parse().ok()?;
            let end = b.trim().parse::<u64>().ok();
            Some((start, end))
        });
    let (start, end) = parsed.unwrap_or((0, None));
    let cap = start + YOUTUBE_CHUNK - 1;
    let end = end.map_or(cap, |e| e.min(cap));
    format!("bytes={start}-{end}")
}

/// Starts the server on a free port and returns that port.
pub async fn start(
    token: String,
    art_dir: PathBuf,
    http: reqwest::Client,
    db: crate::sources::SharedDb,
) -> anyhow::Result<u16> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    let app = router(token, art_dir, http, db);
    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app).await {
            log::error!("media server stopped: {e}");
        }
    });
    Ok(port)
}

/// The page that hosts YouTube's and SoundCloud's official players (see embed.html).
/// It holds no secrets, so it needs no token.
async fn embed() -> Response {
    (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::REFERRER_POLICY, "strict-origin-when-cross-origin"),
        ],
        include_str!("embed.html"),
    )
        .into_response()
}

fn router(
    token: String,
    art_dir: PathBuf,
    http: reqwest::Client,
    db: crate::sources::SharedDb,
) -> Router {
    Router::new()
        .route("/file", get(file))
        .route("/proxy", get(proxy))
        .route("/stream", get(stream))
        .route("/img", get(stream))
        .route("/embed", get(embed))
        .nest_service("/art", ServeDir::new(art_dir))
        .layer(CorsLayer::permissive().expose_headers([
            header::CONTENT_RANGE,
            header::CONTENT_LENGTH,
            header::ACCEPT_RANGES,
        ]))
        .with_state(Ctx { token, http, db })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loaded_song_stays_with_its_file() {
        assert!(pinned(None).is_none());
        pin(Some("a"), Pin::File("one".into()));
        pin(Some("a"), Pin::File("two".into()));
        assert!(matches!(pinned(Some("a")), Some(Pin::File(p)) if p.to_str() == Some("two")));
        pin(None, Pin::File("three".into()));
        for i in 0..20 {
            pin(Some(&i.to_string()), Pin::File("x".into()));
        }
        assert!(pinned(Some("a")).is_none() && pinned(Some("19")).is_some());
    }

    #[tokio::test]
    async fn serves_files_with_range_and_rejects_bad_tokens() {
        let dir = std::env::temp_dir().join(format!("melody-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let song = dir.join("song.mp3");
        std::fs::write(&song, b"0123456789").unwrap();

        let db = std::sync::Arc::new(std::sync::Mutex::new(crate::db::Db::memory().unwrap()));
        let port = start(
            "tok".into(),
            dir.clone(),
            reqwest::Client::new(),
            db.clone(),
        )
        .await
        .unwrap();
        let base = format!("http://127.0.0.1:{port}");
        let c = reqwest::Client::new();
        let path = song.to_string_lossy().to_string();

        let r = c
            .get(format!("{base}/file"))
            .query(&[("path", path.as_str()), ("t", "tok")])
            .header("Range", "bytes=2-4")
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 206);
        assert!(r.headers().contains_key("access-control-allow-origin"));
        assert_eq!(r.bytes().await.unwrap().as_ref(), b"234");

        let r = c
            .get(format!("{base}/file"))
            .query(&[("path", path.as_str()), ("t", "nope")])
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 403);

        // The embedded-player page is served with a referrer policy YouTube accepts.
        let r = c
            .get(format!("{base}/embed?kind=yt&v=x"))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 200);
        assert_eq!(
            r.headers()["referrer-policy"],
            "strict-origin-when-cross-origin"
        );
        assert!(r.text().await.unwrap().contains("melody-embed"));

        // Only audio files can be read.
        let secret = dir.join("secret.txt");
        std::fs::write(&secret, b"x").unwrap();
        let r = c
            .get(format!("{base}/file"))
            .query(&[("path", secret.to_string_lossy().as_ref()), ("t", "tok")])
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 403);

        // The proxy passes data and ranges through (proxying the file endpoint itself).
        let inner = format!(
            "{base}/file?path={}&t=tok",
            url::form_urlencoded::byte_serialize(path.as_bytes()).collect::<String>()
        );
        let r = c
            .get(format!("{base}/proxy"))
            .query(&[("url", inner.as_str()), ("t", "tok")])
            .header("Range", "bytes=5-")
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 206);
        assert_eq!(r.bytes().await.unwrap().as_ref(), b"56789");

        // Logical URIs resolve through the database; unknown servers are a 404.
        let r = c
            .get(format!("{base}/stream"))
            .query(&[("uri", "subsonic://nope/1"), ("t", "tok")])
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 404);
        let r = c
            .get(format!("{base}/stream"))
            .query(&[("uri", inner.as_str()), ("t", "tok")])
            .send()
            .await
            .unwrap();
        assert_eq!(r.bytes().await.unwrap().as_ref(), b"0123456789");
        std::fs::remove_dir_all(dir).ok();
    }
}

#[cfg(test)]
mod range_tests {
    #[test]
    fn caps_youtube_ranges_to_one_chunk() {
        let mb10 = 10 * 1024 * 1024;
        assert_eq!(super::youtube_range(None), format!("bytes=0-{}", mb10 - 1));
        assert_eq!(
            super::youtube_range(Some("bytes=0-")),
            format!("bytes=0-{}", mb10 - 1)
        );
        assert_eq!(
            super::youtube_range(Some("bytes=500-")),
            format!("bytes=500-{}", 500 + mb10 - 1)
        );
        assert_eq!(super::youtube_range(Some("bytes=10-99")), "bytes=10-99");
        assert_eq!(
            super::youtube_range(Some("junk")),
            format!("bytes=0-{}", mb10 - 1)
        );
    }
}

#[cfg(test)]
mod ytdlp_tests {
    use super::*;

    /// Plays a song through a real yt-dlp (its generic extractor, pointed at this
    /// server's own file route). Skipped when yt-dlp isn't on PATH.
    #[tokio::test]
    async fn plays_songs_found_by_ytdlp() {
        let _turn = crate::sources::ytdlp::TEST_LOCK.lock().await;
        let dir = std::env::temp_dir().join(format!("melody-ytdlp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        crate::sources::ytdlp::init(dir.join("tools"), None, None);
        if !crate::sources::ytdlp::available().await {
            eprintln!("yt-dlp not installed; skipping");
            return;
        }
        let song = dir.join("tone.mp3");
        std::fs::write(&song, b"ID3abcdefghijklmnopqrstuvwxyz").unwrap();
        let db = std::sync::Arc::new(std::sync::Mutex::new(crate::db::Db::memory().unwrap()));
        let port = start("tok".into(), dir.clone(), reqwest::Client::new(), db)
            .await
            .unwrap();
        let base = format!("http://127.0.0.1:{port}");
        let page = format!(
            "{base}/file?path={}&t=tok",
            url::form_urlencoded::byte_serialize(song.to_string_lossy().as_bytes())
                .collect::<String>()
        );

        let tracks = crate::sources::ytdlp::open(&page).await.unwrap();
        assert_eq!(tracks.len(), 1);
        let uri = tracks[0].uri.clone();
        assert!(uri.starts_with("ytdlp://"));

        let r = reqwest::Client::new()
            .get(format!("{base}/stream"))
            .query(&[("uri", uri.as_str()), ("t", "tok")])
            .header("Range", "bytes=3-5")
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 206);
        assert_eq!(r.bytes().await.unwrap().as_ref(), b"abc");
        std::fs::remove_dir_all(dir).ok();
    }
}
