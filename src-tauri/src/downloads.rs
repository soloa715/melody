//! Songs the user downloaded to play without internet. Unlike the song cache, these stay
//! until the user removes them. Each song is two files in Melody's data folder: its
//! audio, and a .json with the song's details.

use crate::db::Track;
use crate::sources::{catalog, ytdlp, SharedDb};
use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Duration;

/// A downloaded song, as its .json holds it.
#[derive(Clone, Serialize, Deserialize)]
pub struct Saved {
    pub track: Track,
    /// Name of the audio file.
    file: String,
    pub bytes: u64,
    /// When it was downloaded, in seconds since 1970.
    pub at: u64,
}

#[derive(Default)]
struct Store {
    dir: PathBuf,
    songs: HashMap<String, Saved>,
    /// Songs being downloaded that should stop.
    stopped: HashSet<String>,
    busy: HashSet<String>,
}

fn store() -> MutexGuard<'static, Store> {
    static S: OnceLock<Mutex<Store>> = OnceLock::new();
    S.get_or_init(Default::default).lock().unwrap()
}

fn read(dir: &Path) -> HashMap<String, Saved> {
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten();
    files
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .filter_map(|p| {
            let s: Saved = serde_json::from_slice(&std::fs::read(p).ok()?).ok()?;
            dir.join(&s.file)
                .is_file()
                .then(|| (s.track.uri.clone(), s))
        })
        .collect()
}

pub fn init(dir: PathBuf) {
    let _ = std::fs::create_dir_all(&dir);
    // Left over when Melody was closed in the middle of a download.
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        if e.path().extension().is_some_and(|e| e == "part") {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let songs = read(&dir);
    *store() = Store {
        dir,
        songs,
        ..Default::default()
    };
}

/// The downloaded audio of a song, if there is any.
pub fn lookup(uri: &str) -> Option<PathBuf> {
    let s = store();
    let path = s.dir.join(&s.songs.get(uri)?.file);
    path.is_file().then_some(path)
}

/// All downloaded songs, the newest first.
pub fn list() -> Vec<Saved> {
    let mut all: Vec<Saved> = store().songs.values().cloned().collect();
    all.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.track.uri.cmp(&b.track.uri)));
    all
}

pub fn remove(uris: &[String]) -> Result<()> {
    let mut s = store();
    for uri in uris {
        let Some(song) = s.songs.get(uri) else {
            continue;
        };
        let audio = s.dir.join(&song.file);
        let gone = std::fs::remove_file(&audio);
        if gone.is_err() && audio.exists() {
            bail!(
                "\"{}\" can't be removed while it's playing",
                song.track.title
            );
        }
        let _ = std::fs::remove_file(audio.with_extension("json"));
        s.songs.remove(uri);
    }
    Ok(())
}

pub fn stop(uri: &str) {
    let mut s = store();
    if s.busy.contains(uri) {
        s.stopped.insert(uri.to_string());
    }
}

/// Downloads a song unless it's there already. `progress` gets percent.
pub async fn download(
    http: &reqwest::Client,
    db: &SharedDb,
    track: Track,
    progress: impl Fn(u64) + Send + Sync,
) -> Result<()> {
    let uri = track.uri.clone();
    if lookup(&uri).is_some() {
        return Ok(());
    }
    let part = {
        let mut s = store();
        if !s.busy.insert(uri.clone()) {
            bail!("This song is already downloading");
        }
        s.dir
            .join(format!("{}.part", crate::audiocache::key(&track.uri)))
    };
    let stopped = async {
        while !store().stopped.contains(&uri) {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    let got = tokio::select! {
        r = fetch(http, db, &uri, &part, &progress) => r,
        _ = stopped => Err(anyhow!("Stopped")),
    };
    let kept = got.and_then(|ext| keep(track, &part, &ext));
    if kept.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    let mut s = store();
    s.busy.remove(&uri);
    s.stopped.remove(&uri);
    kept
}

/// Makes a finished download count.
fn keep(track: Track, part: &Path, ext: &str) -> Result<()> {
    let bytes = std::fs::metadata(part)?.len();
    if bytes == 0 {
        bail!("The download was empty");
    }
    let audio = part.with_extension(ext);
    std::fs::rename(part, &audio)?;
    let saved = Saved {
        file: audio
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
        bytes,
        at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs(),
        track,
    };
    std::fs::write(audio.with_extension("json"), serde_json::to_vec(&saved)?)?;
    store().songs.insert(saved.track.uri.clone(), saved);
    Ok(())
}

/// Puts a song's audio in `part` and returns its file extension.
async fn fetch(
    http: &reqwest::Client,
    db: &SharedDb,
    uri: &str,
    part: &Path,
    progress: &(impl Fn(u64) + Send + Sync),
) -> Result<String> {
    let told = |done: u64, total: Option<u64>| {
        if let Some(t) = total.filter(|t| *t > 0) {
            progress((done * 100 / t).min(100));
        }
    };
    if !ytdlp::handles(uri) && !catalog::is_find(uri) {
        let url = crate::sources::resolve(db, http, uri).await?;
        let mime = crate::audiocache::download(http, &url, &[], part, told).await?;
        if mime.starts_with("text/") || mime.contains("json") || mime.contains("xml") {
            bail!("The server didn't send any audio");
        }
        return Ok(ext_for(&mime, &url));
    }
    let mut last = anyhow!("This song couldn't be downloaded");
    for turn in 0..3 {
        // A catalogue song: find a recording of it first.
        let source = match catalog::is_find(uri) {
            true => catalog::source_for(db, uri).await?,
            false => uri.to_string(),
        };
        if let Some(copy) = crate::audiocache::lookup(&source) {
            tokio::fs::copy(&copy, part).await?;
            return Ok(extension(&copy).unwrap_or("bin".into()));
        }
        let s = match ytdlp::resolve(&source).await {
            Ok(s) => s,
            Err(e) => {
                // That recording is gone: look for another one.
                let why = e.to_string();
                if !catalog::is_find(uri) || ytdlp::is_general_trouble(&why) {
                    return Err(e);
                }
                catalog::forget(db, uri, &why);
                last = e;
                continue;
            }
        };
        if s.direct {
            match crate::audiocache::download(http, &s.url, &s.headers, part, told).await {
                Ok(_) => return Ok(s.ext),
                Err(e) => {
                    log::info!("{uri}: {e}");
                    last = e;
                }
            }
            // The address may have run out; the next time gets a new one.
            ytdlp::forget_stream(&source);
            #[cfg(not(target_os = "android"))]
            if s.quick {
                crate::sources::quick::refused(&source);
            }
            // Android has no yt-dlp to take over.
            if turn == 0 || cfg!(target_os = "android") {
                continue;
            }
        }
        let mut child = ytdlp::pipe(&s).await?;
        let mut out = child.stdout.take().ok_or_else(|| anyhow!("no output"))?;
        let mut file = tokio::fs::File::create(part).await?;
        tokio::io::copy(&mut out, &mut file).await?;
        if child.wait().await?.success() {
            return Ok(s.ext);
        }
        bail!("The audio couldn't be downloaded");
    }
    Err(last)
}

fn extension(p: &Path) -> Option<String> {
    let e = p.extension()?.to_str()?.to_ascii_lowercase();
    ((2..=5).contains(&e.len()) && e.chars().all(|c| c.is_ascii_alphanumeric())).then_some(e)
}

/// The extension for audio of a type, or else the one in its address.
fn ext_for(mime: &str, url: &str) -> String {
    let known = match mime.split(';').next().unwrap_or("").trim() {
        "audio/mpeg" | "audio/mp3" => "mp3",
        "audio/mp4" | "audio/m4a" | "audio/x-m4a" | "video/mp4" => "m4a",
        "audio/webm" | "video/webm" => "webm",
        "audio/ogg" | "application/ogg" | "audio/opus" => "ogg",
        "audio/flac" | "audio/x-flac" => "flac",
        "audio/wav" | "audio/x-wav" | "audio/wave" => "wav",
        "audio/aac" | "audio/aacp" => "aac",
        _ => "",
    };
    if !known.is_empty() {
        return known.into();
    }
    url::Url::parse(url)
        .ok()
        .and_then(|u| extension(Path::new(u.path())))
        .filter(|e| e != "json" && e != "part")
        .unwrap_or("bin".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One test, because the store is shared.
    #[tokio::test]
    async fn downloads_stop_and_go() {
        use axum::{http::header, routing::get, Router};
        let app = Router::new()
            .route(
                "/song",
                get(|| async { ([(header::CONTENT_TYPE, "audio/mpeg")], vec![7u8; 300_000]) }),
            )
            .route("/page.mp3", get(|| async { "please sign in" }))
            .route(
                "/slow",
                get(|| async {
                    tokio::time::sleep(Duration::from_secs(60)).await;
                }),
            );
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(l, app).await });
        let dir = std::env::temp_dir().join(format!("melody-downloads-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        init(dir.clone());
        let http = reqwest::Client::new();
        let db: SharedDb = std::sync::Arc::new(Mutex::new(crate::db::Db::memory().unwrap()));
        let song = |path: &str| -> Track {
            let uri = format!("{base}{path}");
            serde_json::from_value(serde_json::json!({
                "id": uri, "source": "podcast", "uri": uri, "title": "T", "artist": "A",
                "album": "", "duration": 1.0, "date_added": 0, "play_count": 0,
                "favorite": false
            }))
            .unwrap()
        };

        let last = std::sync::atomic::AtomicU64::new(0);
        let tell = |p| last.store(p, std::sync::atomic::Ordering::Relaxed);
        download(&http, &db, song("/song"), tell).await.unwrap();
        assert_eq!(last.into_inner(), 100);
        let uri = song("/song").uri;
        let file = lookup(&uri).unwrap();
        assert_eq!(file.extension().unwrap(), "mp3");
        assert_eq!(std::fs::read(&file).unwrap().len(), 300_000);

        // An error page is no song.
        assert!(download(&http, &db, song("/page.mp3"), |_| {})
            .await
            .is_err());

        let slow = song("/slow");
        let (r, _) = tokio::join!(download(&http, &db, slow.clone(), |_| {}), async {
            tokio::time::sleep(Duration::from_millis(200)).await;
            stop(&slow.uri);
        });
        assert_eq!(r.unwrap_err().to_string(), "Stopped");

        // Only the song is left, also after a restart.
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        init(dir.clone());
        assert_eq!(list().len(), 1);
        assert_eq!(list()[0].bytes, 300_000);
        remove(std::slice::from_ref(&uri)).unwrap();
        assert!(lookup(&uri).is_none());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn names_files_by_their_type() {
        assert_eq!(
            ext_for("audio/mpeg; charset=x", "https://a/b?format=raw"),
            "mp3"
        );
        assert_eq!(
            ext_for("application/octet-stream", "https://a/b.OPUS?x=1"),
            "opus"
        );
        assert_eq!(ext_for("", "https://a/stream"), "bin");
    }
}
