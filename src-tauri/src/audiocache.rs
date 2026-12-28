//! Keeps copies of streamed songs on disk so they start instantly next time (and the
//! next songs in the queue start instantly too, since they're fetched ahead).
//! Oldest-played copies are removed once the cache passes its size limit.

use anyhow::{anyhow, Result};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

/// What YouTube's audio host serves per request.
const CHUNK: u64 = 10 * 1024 * 1024;
pub const DEFAULT_LIMIT_MB: u64 = 2048;

struct Config {
    dir: PathBuf,
    enabled: bool,
    limit: u64,
}

fn config() -> &'static Mutex<Option<Config>> {
    static C: OnceLock<Mutex<Option<Config>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

fn filling() -> &'static Mutex<HashSet<String>> {
    static F: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    F.get_or_init(Default::default)
}

pub fn init(dir: PathBuf, enabled: bool, limit_mb: u64) {
    let _ = std::fs::create_dir_all(&dir);
    *config().lock().unwrap() = Some(Config {
        dir,
        enabled,
        limit: limit_mb.max(100) * 1024 * 1024,
    });
}

pub fn configure(enabled: bool, limit_mb: u64) {
    if let Some(c) = config().lock().unwrap().as_mut() {
        c.enabled = enabled;
        c.limit = limit_mb.max(100) * 1024 * 1024;
    }
    trim();
}

fn dir() -> Option<PathBuf> {
    config()
        .lock()
        .unwrap()
        .as_ref()
        .filter(|c| c.enabled)
        .map(|c| c.dir.clone())
}

pub fn key(uri: &str) -> String {
    let h = Sha256::digest(uri.as_bytes());
    h.iter().take(16).map(|b| format!("{b:02x}")).collect()
}

/// The cached copy of a song, if there is one. Playing it counts as a use, so it
/// stays longer.
pub fn lookup(uri: &str) -> Option<PathBuf> {
    let dir = dir()?;
    let k = key(uri);
    for e in std::fs::read_dir(&dir).ok()?.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with(&k) && !name.ends_with(".part") {
            let p = e.path();
            if let Ok(f) = std::fs::File::options().append(true).open(&p) {
                let _ = f.set_modified(SystemTime::now());
            }
            return Some(p);
        }
    }
    None
}

/// Drops the copy of a song that didn't play.
pub fn remove(uri: &str) {
    if let Some(p) = lookup(uri) {
        let _ = std::fs::remove_file(p);
    }
}

/// Saves a song in the background, once, unless it's already cached.
pub fn fill(
    http: reqwest::Client,
    uri: String,
    url: String,
    headers: Vec<(String, String)>,
    ext: String,
) {
    let Some(dir) = dir() else { return };
    if lookup(&uri).is_some() || !filling().lock().unwrap().insert(uri.clone()) {
        return;
    }
    tokio::spawn(async move {
        let ext: String = ext
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(5)
            .collect();
        let target = dir.join(format!(
            "{}.{}",
            key(&uri),
            if ext.is_empty() { "bin" } else { &ext }
        ));
        let part = target.with_extension("part");
        let got = match download(&http, &url, &headers, &part, |_, _| {}).await {
            Ok(_) => tokio::fs::rename(&part, &target).await.map_err(Into::into),
            Err(e) => Err(e),
        };
        if let Err(e) = got {
            log::info!("couldn't cache {uri}: {e}");
            let _ = tokio::fs::remove_file(&part).await;
        }
        filling().lock().unwrap().remove(&uri);
        trim();
    });
}

/// Writes what an address serves to `target` and returns its type. `progress` gets the
/// bytes so far and, if known, in all.
const QUIET: std::time::Duration = std::time::Duration::from_secs(45);

pub async fn download(
    http: &reqwest::Client,
    url: &str,
    headers: &[(String, String)],
    target: &Path,
    progress: impl Fn(u64, Option<u64>),
) -> Result<String> {
    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;
    let mut out = tokio::fs::File::create(target).await?;
    let mut at = 0u64;
    loop {
        let mut req = http
            .get(url)
            .header("Range", format!("bytes={at}-{}", at + CHUNK - 1));
        for (k, v) in headers {
            req = req.header(k.as_str(), v.as_str());
        }
        // A connection that says nothing any more would hold up the other songs.
        let quiet = |_| anyhow!("The connection timed out");
        let r = tokio::time::timeout(QUIET, req.send())
            .await
            .map_err(quiet)??
            .error_for_status()
            .map_err(|e| anyhow!("The server refused the song ({e})", e = e.without_url()))?;
        let total = r
            .headers()
            .get("content-range")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit('/').next())
            .and_then(|v| v.parse::<u64>().ok());
        let partial = r.status().as_u16() == 206;
        let mime = r
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string();
        let total = total.or(r.content_length().map(|l| at + l));
        let from = at;
        let mut body = r.bytes_stream();
        while let Some(bytes) = tokio::time::timeout(QUIET, body.next())
            .await
            .map_err(quiet)?
        {
            let bytes = bytes?;
            out.write_all(&bytes).await?;
            at += bytes.len() as u64;
            if at > 500 * 1024 * 1024 {
                return Err(anyhow!("too large"));
            }
            progress(at, total);
        }
        if partial && at > from && total.is_some_and(|t| at < t) {
            continue;
        }
        out.flush().await?;
        return match at {
            0 => Err(anyhow!("empty download")),
            _ => Ok(mime),
        };
    }
}

fn files(dir: &Path) -> Vec<(PathBuf, u64, SystemTime)> {
    std::fs::read_dir(dir)
        .map(|r| {
            r.flatten()
                .filter_map(|e| {
                    let m = e.metadata().ok()?;
                    let name = e.file_name();
                    (m.is_file() && !name.to_string_lossy().ends_with(".part")).then(|| {
                        (
                            e.path(),
                            m.len(),
                            m.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                        )
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Removes the least recently played copies until the cache fits its limit.
pub fn trim() {
    let (dir, limit) = match config().lock().unwrap().as_ref() {
        Some(c) => (c.dir.clone(), if c.enabled { c.limit } else { 0 }),
        None => return,
    };
    let mut all = files(&dir);
    let mut used: u64 = all.iter().map(|f| f.1).sum();
    all.sort_by_key(|f| f.2);
    for (p, size, _) in all {
        if used <= limit {
            break;
        }
        if std::fs::remove_file(&p).is_ok() {
            used -= size;
        }
    }
}

#[derive(serde::Serialize)]
pub struct Info {
    pub enabled: bool,
    pub limit_mb: u64,
    pub used_bytes: u64,
    pub songs: usize,
}

pub fn info() -> Info {
    let c = config().lock().unwrap();
    let (enabled, limit, dir) = c
        .as_ref()
        .map(|c| (c.enabled, c.limit, Some(c.dir.clone())))
        .unwrap_or((false, DEFAULT_LIMIT_MB * 1024 * 1024, None));
    drop(c);
    let all = dir.map(|d| files(&d)).unwrap_or_default();
    Info {
        enabled,
        limit_mb: limit / 1024 / 1024,
        used_bytes: all.iter().map(|f| f.1).sum(),
        songs: all.len(),
    }
}

pub fn clear() {
    let dir = config().lock().unwrap().as_ref().map(|c| c.dir.clone());
    if let Some(dir) = dir {
        for (p, _, _) in files(&dir) {
            let _ = std::fs::remove_file(p);
        }
    }
}

pub fn mime_of(path: &Path) -> &'static str {
    crate::sources::ytdlp::mime_for(
        path.extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_recent_songs_within_the_limit() {
        let dir = std::env::temp_dir().join(format!("melody-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        init(dir.clone(), true, 100);
        let mb = 1024 * 1024;
        for (i, name) in ["a", "b", "c"].iter().enumerate() {
            let p = dir.join(format!("{}.m4a", key(name)));
            std::fs::write(&p, vec![0u8; 40 * mb]).unwrap();
            let f = std::fs::File::options().append(true).open(&p).unwrap();
            f.set_modified(
                SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1000 + i as u64),
            )
            .unwrap();
        }
        // "a" was played most recently, so "b" is the oldest now.
        assert!(lookup("a").is_some());
        trim();
        assert!(lookup("a").is_some());
        assert!(lookup("b").is_none());
        assert!(lookup("c").is_some());
        assert_eq!(info().songs, 2);
        clear();
        assert_eq!(info().songs, 0);
        std::fs::remove_dir_all(dir).ok();
    }
}
