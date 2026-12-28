//! yt-dlp: one engine for YouTube, YouTube Music, Bandcamp, Mixcloud and the other
//! sites yt-dlp understands.
//!
//! yt-dlp runs as a separate program. Melody asks it for search results and playlist
//! contents (`--flat-playlist -J`), and, when a song is played, for the address of the
//! song's audio. The media server then streams that audio into Melody's own player, so
//! these songs get the equaliser, crossfade, visualiser and queue like any other song.
//!
//! Songs are stored with stable URIs, never with the short-lived audio address:
//! * `youtube:<video id>` for YouTube and YouTube Music (the same URI Melody used before),
//! * `ytdlp://<page url>` for every other site.
//!
//! YouTube needs a JavaScript runtime next to yt-dlp (Deno is the one yt-dlp enables by
//! default). Settings can download both into Melody's data folder, checked against the
//! SHA-256 sums the projects publish.

use super::{new_track, youtube};
use crate::db::Track;
use anyhow::{anyhow, bail, Context, Result};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::process::Command;

/// Prefer progressive (seekable) audio. m4a plays in every webview Melody runs in.
pub const AUDIO_FORMAT: &str = "bestaudio[protocol^=http][ext=m4a]/bestaudio[protocol^=http]/\
bestaudio/best[protocol^=http]/best";

/// The same with the smallest file, to save mobile data.
pub const SMALL_FORMAT: &str = "worstaudio[protocol^=http][ext=m4a]/worstaudio[protocol^=http]/\
worstaudio/bestaudio/best";

static SAVE_DATA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether songs should come in lower quality now (mobile data with the data saver on).
pub fn saving_data() -> bool {
    SAVE_DATA.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_saving_data(on: bool) {
    SAVE_DATA.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Songs whose small file didn't play, so they come in normal quality from now on.
fn careful() -> &'static Mutex<std::collections::HashSet<String>> {
    static C: OnceLock<Mutex<std::collections::HashSet<String>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

/// After this many of them, small files are given up until Melody starts again.
const SMALL_FAILURES: usize = 3;

/// A song's audio didn't play: forgets its address and doesn't ask for a small file again.
pub fn didnt_play(uri: &str) {
    forget_stream(uri);
    if saving_data() {
        careful().lock().unwrap().insert(uri.to_string());
    }
}

/// Whether to ask for the small file of a song.
pub fn wants_small(uri: &str) -> bool {
    let c = careful().lock().unwrap();
    saving_data() && c.len() < SMALL_FAILURES && !c.contains(uri)
}

/// yt-dlp releases older than this don't know the JavaScript runtime options.
const EJS_VERSION: &str = "2025.11.12";

/// How long a resolved audio address is reused. YouTube's last about six hours.
const STREAM_TTL: Duration = Duration::from_secs(45 * 60);

/// Tests that change the global tool settings take turns.
#[cfg(test)]
pub static TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

// ---------- finding the programs ----------

#[derive(Debug, Clone, Default)]
struct Tools {
    ytdlp: Option<PathBuf>,
    version: Option<String>,
    deno: Option<PathBuf>,
    node: Option<PathBuf>,
    ffmpeg: Option<PathBuf>,
}

#[derive(Default)]
struct Config {
    /// Melody's own, updatable copies (in the app's data folder).
    dir: PathBuf,
    /// The copies that came inside the installer (read-only, maybe outdated).
    bundled: Option<PathBuf>,
    custom: Option<PathBuf>,
    tools: Option<Tools>,
}

fn config() -> &'static Mutex<Config> {
    static C: OnceLock<Mutex<Config>> = OnceLock::new();
    C.get_or_init(Default::default)
}

/// Where Melody keeps its own copies of yt-dlp and Deno, and where the installer put
/// the bundled ones.
pub fn init(dir: PathBuf, bundled: Option<PathBuf>, custom: Option<String>) {
    let mut c = config().lock().unwrap();
    c.dir = dir;
    c.bundled = bundled.filter(|b| b.is_dir());
    c.custom = custom.filter(|s| !s.trim().is_empty()).map(PathBuf::from);
    c.tools = None;
}

/// Uses a yt-dlp the user picked (an empty path goes back to automatic).
pub fn set_custom(path: Option<String>) {
    let mut c = config().lock().unwrap();
    c.custom = path.filter(|s| !s.trim().is_empty()).map(PathBuf::from);
    c.tools = None;
}

fn exe(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

/// Looks a program up on PATH.
fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join(exe(name)))
        .find(|p| p.is_file())
}

pub(super) fn command(program: &Path) -> Command {
    let mut c = Command::new(program);
    c.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        // No console window flashing up for each search.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

async fn version_of(program: &Path) -> Option<String> {
    let out = tokio::time::timeout(
        Duration::from_secs(20),
        command(program).arg("--version").output(),
    )
    .await
    .ok()?
    .ok()?;
    let v = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !v.is_empty()).then_some(v)
}

/// yt-dlp versions are dates (2026.12.12), so they compare as text.
fn newer(a: &str, b: &str) -> bool {
    let key = |v: &str| {
        v.split(['.', '-'])
            .map(|p| p.parse::<u64>().unwrap_or(0))
            .collect::<Vec<_>>()
    };
    key(a) > key(b)
}

/// The Deno that came with the installer. A universal macOS build ships one per CPU.
fn bundled_deno(bundled: &Path, own: &Path) -> Option<PathBuf> {
    let arch = std::env::consts::ARCH;
    [
        bundled.join(exe(&format!("deno-{arch}"))),
        bundled.join(exe("deno")),
    ]
    .into_iter()
    .find(|p| p.is_file())
    .and_then(|p| runnable(p, &own.join(exe("deno"))))
}

/// Some Linux packages drop the "executable" bit from bundled files. Such a program is
/// copied into Melody's own folder and made executable there.
fn runnable(p: PathBuf, copy_to: &Path) -> Option<PathBuf> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&p).ok()?.permissions().mode();
        if mode & 0o111 == 0 {
            std::fs::create_dir_all(copy_to.parent()?).ok()?;
            std::fs::copy(&p, copy_to).ok()?;
            std::fs::set_permissions(copy_to, std::fs::Permissions::from_mode(0o755)).ok()?;
            return Some(copy_to.to_path_buf());
        }
    }
    let _ = copy_to;
    Some(p)
}

async fn tools() -> Tools {
    let (dir, bundled, custom, cached) = {
        let c = config().lock().unwrap();
        (
            c.dir.clone(),
            c.bundled.clone(),
            c.custom.clone(),
            c.tools.clone(),
        )
    };
    if let Some(t) = cached {
        return t;
    }
    let mut t = Tools::default();
    let found = |p: PathBuf, v: String, t: &mut Tools| {
        if t.version.as_deref().is_none_or(|old| newer(&v, old)) {
            t.ytdlp = Some(p);
            t.version = Some(v);
        }
    };
    if let Some(p) = custom.filter(|p| p.is_file()) {
        if let Some(v) = version_of(&p).await {
            t.ytdlp = Some(p);
            t.version = Some(v);
        }
    }
    if t.ytdlp.is_none() {
        // Melody's updated copies or the bundled one, whichever is newest.
        for p in own_candidates(&dir, bundled.as_deref()) {
            if let Some(v) = version_of(&p).await {
                found(p, v, &mut t);
            }
        }
    }
    if t.ytdlp.is_none() {
        if let Some(p) = which("yt-dlp") {
            if let Some(v) = version_of(&p).await {
                found(p, v, &mut t);
            }
        }
    }
    t.deno = Some(dir.join(exe("deno")))
        .filter(|p| p.is_file())
        .or_else(|| bundled.as_deref().and_then(|b| bundled_deno(b, &dir)))
        .or_else(|| which("deno"));
    t.node = which("node");
    t.ffmpeg = which("ffmpeg");
    config().lock().unwrap().tools = Some(t.clone());
    t
}

/// yt-dlp's unpacked ("onedir") build: a folder with the program and an `_internal`
/// folder. It starts several times faster than the single-file build, which unpacks
/// itself to a temporary folder on every run.
fn program_in(folder: &Path) -> Option<PathBuf> {
    std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .find(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            name.starts_with("yt-dlp") && (!cfg!(windows) || name.ends_with(".exe"))
        })
}

/// Every yt-dlp Melody could use from its own folder or the installer: updated
/// folders (`yt-dlp-<version>/`), the bundled folder, and the single-file program
/// older versions of Melody used.
fn own_candidates(dir: &Path, bundled: Option<&Path>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if p.is_dir() && name.starts_with("yt-dlp-") && !name.ends_with(".part") {
                out.extend(program_in(&p));
            }
        }
    }
    if let Some(b) = bundled {
        let copy = dir.join("yt-dlp-bundled");
        if let Some(p) = program_in(&b.join("yt-dlp")) {
            out.extend(runnable_dir(p, &copy));
        } else if let Some(p) = unpack_bundled(&b.join("yt-dlp.zip"), &copy) {
            out.push(p);
        }
    }
    let single = dir.join(exe("yt-dlp"));
    if single.is_file() {
        out.push(single);
    }
    out
}

/// On Linux the installer carries yt-dlp's unpacked build as a zip (the AppImage
/// bundler rejects its Python libraries). It is unpacked into Melody's folder the first
/// time, and again whenever an update brings a different zip.
fn unpack_bundled(zip: &Path, to: &Path) -> Option<PathBuf> {
    let meta = std::fs::metadata(zip).ok()?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let stamp = format!("{} {}", meta.len(), mtime);
    let stamp_file = to.join(".from-zip");
    if std::fs::read_to_string(&stamp_file).ok().as_deref() != Some(stamp.as_str()) {
        let data = std::fs::read(zip).ok()?;
        let part = to.with_extension("part");
        let _ = std::fs::remove_dir_all(&part);
        unzip_all(&data, &part).ok()?;
        let program = program_in(&part)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).ok()?;
        }
        std::fs::write(part.join(".from-zip"), &stamp).ok()?;
        let _ = std::fs::remove_dir_all(to);
        std::fs::rename(&part, to).ok()?;
    }
    program_in(to)
}

/// Like `runnable`, for the unpacked build: if the bundled program lost its executable
/// bit, the whole folder is copied into Melody's folder and fixed there.
fn runnable_dir(program: PathBuf, copy_to: &Path) -> Option<PathBuf> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&program).ok()?.permissions().mode();
        if mode & 0o111 == 0 {
            let name = program.file_name()?.to_owned();
            let target = copy_to.join(&name);
            if !target.is_file() {
                copy_dir(program.parent()?, copy_to).ok()?;
                std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755)).ok()?;
            }
            return Some(target);
        }
    }
    let _ = copy_to;
    Some(program)
}

#[cfg(unix)]
fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &target)?;
        } else {
            std::fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}

/// Removes yt-dlp folders that a newer one replaced (best effort: one still running
/// on Windows stays until next time).
fn clean_old(dir: &Path, keep: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if p.is_dir()
            && name.starts_with("yt-dlp-")
            && name != "yt-dlp-bundled"
            && !keep.starts_with(&p)
        {
            let _ = std::fs::remove_dir_all(&p);
        }
    }
    let single = dir.join(exe("yt-dlp"));
    if single.is_file() && single != keep {
        let _ = std::fs::remove_file(single);
    }
}

fn forget_tools() {
    config().lock().unwrap().tools = None;
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Status {
    /// Path of the yt-dlp in use, if one was found.
    pub path: Option<String>,
    pub version: Option<String>,
    /// "deno", "node" or none: YouTube needs one of them.
    pub js_runtime: Option<String>,
    pub ffmpeg: bool,
    /// Whether the yt-dlp in use is Melody's own copy (so "Update" re-downloads it).
    pub managed: bool,
    /// Whether this system can download yt-dlp and Deno automatically.
    pub can_install: bool,
    /// Melody is downloading yt-dlp or Deno right now.
    pub installing: bool,
}

static INSTALLING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Marks a download in progress for as long as it lives.
struct Installing;
impl Installing {
    fn start() -> Self {
        INSTALLING.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Installing
    }
}
impl Drop for Installing {
    fn drop(&mut self) {
        INSTALLING.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

pub async fn status() -> Status {
    if cfg!(target_os = "android") {
        // On Android, NewPipeExtractor (built into the app) does yt-dlp's job.
        return Status {
            path: Some("NewPipeExtractor".into()),
            version: Some("built in".into()),
            js_runtime: Some("built in".into()),
            managed: true,
            ..Default::default()
        };
    }
    let t = tools().await;
    let (dir, bundled) = {
        let c = config().lock().unwrap();
        (c.dir.clone(), c.bundled.clone())
    };
    Status {
        managed: t.ytdlp.as_ref().is_some_and(|p| {
            p.starts_with(&dir) || bundled.as_ref().is_some_and(|b| p.starts_with(b))
        }),
        path: t.ytdlp.map(|p| p.display().to_string()),
        version: t.version,
        js_runtime: if t.deno.is_some() {
            Some("deno".into())
        } else if t.node.is_some() {
            Some("node".into())
        } else {
            None
        },
        ffmpeg: t.ffmpeg.is_some(),
        can_install: assets().is_some(),
        installing: INSTALLING.load(std::sync::atomic::Ordering::SeqCst) > 0,
    }
}

pub async fn available() -> bool {
    if cfg!(target_os = "android") {
        return true;
    }
    tools().await.ytdlp.is_some()
}

/// A yt-dlp command with Melody's usual options.
async fn ytdlp() -> Result<Command> {
    if cfg!(target_os = "android") {
        bail!("This isn't available on Android yet");
    }
    let t = tools().await;
    let Some(path) = &t.ytdlp else {
        bail!("yt-dlp isn't installed yet. Install it in Settings → Updates & playback.");
    };
    let mut c = command(path);
    c.args(["--no-warnings", "--no-progress", "--encoding", "utf-8"]);
    if t.version.as_deref().is_some_and(|v| v >= EJS_VERSION) {
        if let Some(deno) = &t.deno {
            c.arg("--js-runtimes")
                .arg(format!("deno:{}", deno.display()));
        } else if let Some(node) = &t.node {
            c.arg("--js-runtimes")
                .arg(format!("node:{}", node.display()));
        }
        // Lets yt-dlp fetch its YouTube challenge solver when it isn't bundled
        // (pip and distro packages); the official builds already include it.
        c.args(["--remote-components", "ejs:github"]);
    }
    Ok(c)
}

/// Turns yt-dlp's error output into one readable sentence.
pub fn friendly_error(stderr: &str) -> String {
    let line = stderr
        .lines()
        .rev()
        .find(|l| l.starts_with("ERROR:"))
        .or_else(|| stderr.lines().rev().find(|l| !l.trim().is_empty()))
        .unwrap_or("yt-dlp stopped without saying why")
        .trim_start_matches("ERROR:")
        .trim();
    // Drop the "[youtube] abc123: " prefix.
    let msg = match line.strip_prefix('[').and_then(|r| r.split_once("] ")) {
        Some((_, m)) => match m.split_once(": ") {
            Some((id, rest)) if !id.contains(' ') => rest,
            _ => m,
        },
        None => line,
    };
    let lower = msg.to_lowercase();
    if lower.contains("confirm your age") {
        "That video is age-restricted and needs a signed-in YouTube account".into()
    } else if lower.contains("not a bot") || lower.contains("sign in to confirm") {
        "YouTube wants a sign-in check for this computer right now. Try again later, or update yt-dlp in Settings.".into()
    } else if lower.contains("javascript runtime") || lower.contains("js runtime") {
        "yt-dlp needs Deno for YouTube. Click Install in Settings → Updates & playback.".into()
    } else if lower.contains("unsupported url") {
        "yt-dlp doesn't know how to play that link".into()
    } else if lower.contains("private video") {
        "That video is private".into()
    } else if lower.contains("video unavailable") || lower.contains("not available") {
        "That song isn't available (removed, private or blocked in your country)".into()
    } else if lower.contains("age") && lower.contains("confirm") {
        "That video is age-restricted and needs a signed-in YouTube account".into()
    } else {
        msg.to_string()
    }
}

/// Whether an error is about YouTube, yt-dlp or the connection as a whole, rather than
/// about the one song that was asked for.
pub fn is_general_trouble(e: &str) -> bool {
    let e = e.to_lowercase();
    [
        "sign-in check",
        "isn't a bot",
        "needs deno",
        "isn't installed",
        "took too long",
        "internet connection",
        "too many requests",
        "http error 429",
        "unable to download webpage",
        "unable to download api page",
        "urlopen error",
        "getaddrinfo",
        "name resolution",
        "timed out",
        "timeout",
        "unreachable",
        "failed to connect",
        "error sending request",
        "temporarily blocked",
        "needs to be reloaded",
        "connection",
    ]
    .iter()
    .any(|t| e.contains(t))
}

/// Whether an error says that YouTube answered, but doesn't have this song for us.
pub fn is_song_trouble(e: &str) -> bool {
    ["Couldn't find \"", "age-restricted", "isn't available"]
        .iter()
        .any(|t| e.contains(t))
}

async fn run_json(args: &[String], limit: Duration) -> Result<Value> {
    let mut c = ytdlp().await?;
    c.args(args);
    let out = tokio::time::timeout(limit, c.output())
        .await
        .map_err(|_| anyhow!("yt-dlp took too long to answer"))??;
    if !out.status.success() {
        bail!(friendly_error(&String::from_utf8_lossy(&out.stderr)));
    }
    serde_json::from_slice(&out.stdout).context("yt-dlp gave an answer Melody couldn't read")
}

// ---------- turning yt-dlp's answers into tracks ----------

fn s<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn first_of<'a>(v: &'a Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter().find_map(|k| s(v, k))
}

/// A readable site name for yt-dlp's extractor key.
pub fn site_name(key: &str) -> String {
    let base = key.split([':', '_']).next().unwrap_or(key);
    let lower = base.to_ascii_lowercase();
    const KNOWN: &[(&str, &str)] = &[
        ("youtube", "YouTube"),
        ("bandcamp", "Bandcamp"),
        ("mixcloud", "Mixcloud"),
        ("vimeo", "Vimeo"),
        ("audiomack", "Audiomack"),
        ("bilibili", "Bilibili"),
        ("niconico", "Niconico"),
        ("nicovideo", "Niconico"),
        ("twitch", "Twitch"),
        ("deezer", "Deezer"),
        ("tiktok", "TikTok"),
    ];
    if let Some((_, name)) = KNOWN.iter().find(|(k, _)| lower.starts_with(k)) {
        return name.to_string();
    }
    if lower == "generic" || lower.is_empty() {
        "Web".into()
    } else {
        base.to_string()
    }
}

fn source_key(site: &str) -> String {
    let k: String = site
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase();
    if k.is_empty() {
        "web".into()
    } else {
        k
    }
}

fn art_of(v: &Value) -> Option<String> {
    let ok = |u: &str| u.starts_with("https://");
    if let Some(t) = s(v, "thumbnail").filter(|u| ok(u)) {
        return Some(t.to_string());
    }
    // Thumbnail lists are ordered worst to best.
    v.get("thumbnails")?
        .as_array()?
        .iter()
        .rev()
        .filter_map(|t| s(t, "url"))
        .find(|u| ok(u))
        .map(String::from)
}

/// Builds a track from one yt-dlp result (a flat playlist entry or a full video).
pub fn to_track(v: &Value) -> Option<Track> {
    let key = first_of(v, &["ie_key", "extractor_key"]).unwrap_or("");
    // Entries that are themselves playlists or channels aren't songs.
    if key.ends_with("Tab") || key.ends_with("Playlist") || s(v, "_type") == Some("playlist") {
        return None;
    }
    let page = first_of(v, &["webpage_url", "original_url", "url"])?;
    let id = s(v, "id").unwrap_or("");
    let yt_id = youtube::video_id(page).or_else(|| {
        (key.starts_with("Youtube")
            && id.len() == 11
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .then(|| id.to_string())
    });
    let raw_title = s(v, "title")?;
    let uploader = first_of(v, &["channel", "uploader", "creator"]).unwrap_or("");
    let artist_field = first_of(v, &["artist", "creator"])
        .map(String::from)
        .or_else(|| {
            v.get("artists")?
                .as_array()?
                .first()?
                .as_str()
                .map(String::from)
        });
    let live =
        s(v, "live_status") == Some("is_live") || v.get("is_live") == Some(&Value::Bool(true));

    let mut t = if let Some(yid) = yt_id {
        let (artist, title) = match (&artist_field, s(v, "track")) {
            (Some(a), track) => (a.clone(), track.unwrap_or(raw_title).to_string()),
            (None, _) => youtube::split_title(raw_title, uploader),
        };
        let mut t = new_track("youtube", format!("youtube:{yid}"), title, artist);
        t.album = "YouTube".into();
        t.art = Some(format!("https://i.ytimg.com/vi/{yid}/hqdefault.jpg"));
        t
    } else {
        let page = if page.starts_with("http://") || page.starts_with("https://") {
            page
        } else {
            return None;
        };
        let site = site_name(key);
        let artist = artist_field.unwrap_or_else(|| uploader.to_string());
        let title = s(v, "track").unwrap_or(raw_title).to_string();
        let mut t = new_track(&source_key(&site), format!("ytdlp://{page}"), title, artist);
        t.album = site;
        t.art = art_of(v);
        t
    };
    if let Some(album) = s(v, "album") {
        t.album = album.to_string();
    }
    t.duration = v.get("duration").and_then(Value::as_f64).unwrap_or(0.0);
    if live {
        t.duration = 0.0;
        t.extra = Some("live".into());
    }
    t.year = v
        .get("release_year")
        .and_then(Value::as_i64)
        .map(|y| y as i32)
        .or_else(|| s(v, "upload_date")?.get(..4)?.parse().ok());
    t.genre = v
        .get("genres")
        .and_then(Value::as_array)
        .and_then(|g| g.first())
        .and_then(Value::as_str)
        .map(String::from);
    Some(t)
}

/// All songs in a yt-dlp answer: a playlist's entries, or the one video.
pub fn tracks_of(v: &Value) -> Vec<Track> {
    match v.get("entries").and_then(Value::as_array) {
        Some(entries) => entries
            .iter()
            .flat_map(|e| {
                // Some sites nest playlists (a channel's tabs, an artist's albums).
                if e.get("entries").is_some() {
                    tracks_of(e)
                } else {
                    to_track(e).into_iter().collect()
                }
            })
            .collect(),
        None => to_track(v).into_iter().collect(),
    }
}

// ---------- search, links, radio ----------

/// Search sites: "youtube" or "music" (YouTube Music songs).
pub async fn search(site: &str, query: &str) -> Result<Vec<Track>> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(vec![]);
    }
    #[cfg(target_os = "android")]
    {
        let v = android("search", serde_json::json!({ "site": site, "query": q })).await?;
        return Ok(tracks_of(&v));
    }
    #[allow(unreachable_code)]
    let target = match site {
        "music" => format!(
            "https://music.youtube.com/search?q={}#songs",
            url::form_urlencoded::byte_serialize(q.as_bytes()).collect::<String>()
        ),
        _ => format!("ytsearch30:{q}"),
    };
    let v = run_json(
        &[
            "-J".into(),
            "--flat-playlist".into(),
            "--playlist-end".into(),
            "30".into(),
            "--".into(),
            target,
        ],
        Duration::from_secs(60),
    )
    .await?;
    Ok(tracks_of(&v))
}

/// The songs behind any link yt-dlp understands: a song, album, playlist or channel.
pub async fn open(url: &str) -> Result<Vec<Track>> {
    open_max(url, 1000).await
}

async fn open_max(url: &str, max: usize) -> Result<Vec<Track>> {
    let url = url.trim();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        bail!("Paste a web address that starts with http:// or https://");
    }
    not_soundcloud(url)?;
    #[cfg(target_os = "android")]
    {
        let v = android("open", serde_json::json!({ "url": url, "max": max })).await?;
        let tracks = tracks_of(&v);
        if tracks.is_empty() {
            bail!("No songs found at that link");
        }
        return Ok(tracks);
    }
    #[allow(unreachable_code)]
    let v = run_json(
        &[
            "-J".into(),
            "--flat-playlist".into(),
            "--playlist-end".into(),
            max.to_string(),
            "--".into(),
            url.into(),
        ],
        Duration::from_secs(120),
    )
    .await?;
    let tracks = tracks_of(&v);
    if tracks.is_empty() {
        bail!("No songs found at that link");
    }
    Ok(tracks)
}

/// YouTube's endless "Mix" for a song: similar songs, picked by YouTube.
pub async fn radio(video_id: &str) -> Result<Vec<Track>> {
    if video_id.len() != 11 {
        bail!("Song radio works for YouTube songs");
    }
    let mut t = open_max(
        &format!("https://www.youtube.com/watch?v={video_id}&list=RD{video_id}"),
        50,
    )
    .await?;
    t.truncate(50);
    Ok(t)
}

/// The web page behind a track URI, if yt-dlp handles it.
pub fn page_url(uri: &str) -> Option<String> {
    if let Some(id) = uri.strip_prefix("youtube:") {
        return Some(format!("https://www.youtube.com/watch?v={id}"));
    }
    uri.strip_prefix("ytdlp://")
        .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
        .filter(|u| !on_soundcloud(u))
        .map(String::from)
}

/// Whether an address is on SoundCloud, which Melody no longer uses.
fn on_soundcloud(url: &str) -> bool {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
        .is_some_and(|h| h == "soundcloud.com" || h.ends_with(".soundcloud.com"))
}

pub fn not_soundcloud(url: &str) -> Result<()> {
    if on_soundcloud(url.trim()) {
        bail!("Melody doesn't play SoundCloud links. Search for the song instead");
    }
    Ok(())
}

/// A song saved from SoundCloud by an older version. Its YouTube recording plays instead.
pub fn was_soundcloud(uri: &str) -> bool {
    uri.strip_prefix("ytdlp://").is_some_and(on_soundcloud)
}

/// Whether a song's audio comes from YouTube; only those can be downloaded.
pub fn from_youtube(uri: &str) -> bool {
    uri.starts_with("youtube:") || super::catalog::is_find(uri)
}

pub fn handles(uri: &str) -> bool {
    page_url(uri).is_some()
}

// ---------- playing ----------

/// Where a song's audio is right now.
#[derive(Debug, Clone)]
pub struct Stream {
    pub url: String,
    /// Headers yt-dlp says the audio server expects (User-Agent, Referer, cookies).
    pub headers: Vec<(String, String)>,
    /// False for HLS/DASH streams, which yt-dlp itself has to download.
    pub direct: bool,
    pub format_id: String,
    pub mime: &'static str,
    pub page: String,
    /// File extension of the audio (m4a, webm…), used to name cached copies.
    pub ext: String,
    /// Seconds, 0 when unknown; used to check that a found song is the right one.
    pub duration: f64,
    /// Found by the quick way (see quick.rs), which yt-dlp can still do over.
    pub quick: bool,
}

pub fn mime_for(ext: &str) -> &'static str {
    match ext {
        "m4a" | "mp4" | "m4b" => "audio/mp4",
        "webm" | "weba" => "audio/webm",
        "opus" | "ogg" | "oga" => "audio/ogg",
        "mp3" => "audio/mpeg",
        "aac" => "audio/aac",
        "flac" => "audio/flac",
        "wav" => "audio/wav",
        _ => "application/octet-stream",
    }
}

/// Reads the chosen format out of `yt-dlp -J -f …`.
pub fn stream_of(v: &Value, page: &str) -> Result<Stream> {
    let url = s(v, "url").ok_or_else(|| anyhow!("yt-dlp found no playable audio"))?;
    let protocol = s(v, "protocol").unwrap_or("https");
    let headers = v
        .get("http_headers")
        .and_then(Value::as_object)
        .map(|h| {
            h.iter()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                .collect()
        })
        .unwrap_or_default();
    Ok(Stream {
        url: url.to_string(),
        headers,
        direct: matches!(protocol, "http" | "https"),
        format_id: s(v, "format_id").unwrap_or("bestaudio").to_string(),
        mime: mime_for(s(v, "ext").unwrap_or("")),
        page: page.to_string(),
        ext: s(v, "ext").unwrap_or("bin").to_string(),
        duration: v.get("duration").and_then(Value::as_f64).unwrap_or(0.0),
        quick: false,
    })
}

type Slot = Arc<tokio::sync::OnceCell<std::result::Result<(Stream, Instant), String>>>;

/// By track URI and whether it's the small file.
type Streams = HashMap<(String, bool), Slot>;

fn streams() -> &'static Mutex<Streams> {
    static S: OnceLock<Mutex<Streams>> = OnceLock::new();
    S.get_or_init(Default::default)
}

/// Finds the audio for a track URI. Answers are cached for a while, and requests for
/// the same song at the same moment (preloading, seeking) share one yt-dlp run.
pub async fn resolve(uri: &str) -> Result<Stream> {
    resolve_as(uri, wants_small(uri)).await
}

/// The same for the `small` file or the normal one. A song that is playing has to stay
/// with the one it began with.
pub async fn resolve_as(uri: &str, small: bool) -> Result<Stream> {
    let page = page_url(uri).ok_or_else(|| anyhow!("not a yt-dlp song"))?;
    loop {
        let slot = {
            let mut map = streams().lock().unwrap();
            map.retain(|_, s| match s.get() {
                Some(Ok((_, at))) => at.elapsed() < STREAM_TTL,
                Some(Err(_)) => false,
                None => true,
            });
            map.entry((uri.to_string(), small)).or_default().clone()
        };
        let got = slot
            .get_or_init(|| async {
                #[cfg(target_os = "android")]
                {
                    let v = android("resolve", serde_json::json!({ "url": page, "low": small }))
                        .await
                        .map_err(|e| e.to_string())?;
                    let stream = stream_of(&v, &page).map_err(|e| e.to_string())?;
                    return Ok((stream, Instant::now()));
                }
                #[cfg(not(target_os = "android"))]
                if let Some(stream) = super::quick::resolve(uri, &page, small).await {
                    return Ok((stream, Instant::now()));
                }
                #[allow(unreachable_code)]
                let v = run_json(
                    &[
                        "-J".into(),
                        "--no-playlist".into(),
                        // The audio files Melody plays are listed without the DASH
                        // manifest, so don't spend a request on it.
                        "--extractor-args".into(),
                        "youtube:skip=dash,translated_subs".into(),
                        "-f".into(),
                        if small { SMALL_FORMAT } else { AUDIO_FORMAT }.into(),
                        "--".into(),
                        page.clone(),
                    ],
                    Duration::from_secs(90),
                )
                .await
                .map_err(|e| e.to_string())?;
                let stream = stream_of(&v, &page).map_err(|e| e.to_string())?;
                Ok((stream, Instant::now()))
            })
            .await;
        match got {
            Ok((s, at)) if at.elapsed() < STREAM_TTL => return Ok(s.clone()),
            Ok(_) => forget_stream(uri),
            Err(e) => {
                let e = e.clone();
                forget_stream(uri);
                bail!(e);
            }
        }
    }
}

/// Asks the Android plugin (NewPipeExtractor) for a yt-dlp-shaped answer.
#[cfg(target_os = "android")]
async fn android(command: &str, args: Value) -> Result<Value> {
    tauri_plugin_newpipe::json(command, args)
        .await
        .map_err(|e| anyhow!(friendly_android_error(&e)))
}

/// Turns NewPipeExtractor's exception text into something a person can act on.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn friendly_android_error(e: &str) -> String {
    let l = e.to_lowercase();
    if l.contains("confirm your age") {
        "This video is age-restricted, so Melody can't play it.".into()
    } else if l.contains("sign in to confirm") || l.contains("recaptcha") {
        "YouTube wants to check this phone isn't a bot. Try again in a few minutes.".into()
    } else if l.contains("age") && l.contains("restrict") {
        "This video is age-restricted, so Melody can't play it.".into()
    } else if l.contains("unavailable") || l.contains("private") {
        "This song isn't available on YouTube anymore.".into()
    } else if l.contains("unable to resolve host") || l.contains("unknownhost") {
        "No internet connection.".into()
    } else {
        e.to_string()
    }
}

/// Drops a cached address (it expired or the server refused it).
pub fn forget_stream(uri: &str) {
    streams().lock().unwrap().retain(|(u, _), _| u != uri);
}

/// Streams a song that isn't a plain file (HLS, live) through yt-dlp itself.
pub async fn pipe(stream: &Stream) -> Result<tokio::process::Child> {
    let mut c = ytdlp().await?;
    c.args([
        "--quiet",
        "--no-part",
        "--no-playlist",
        "-f",
        &stream.format_id,
        "-o",
        "-",
        "--",
        &stream.page,
    ]);
    c.stderr(std::process::Stdio::null());
    Ok(c.spawn()?)
}

// ---------- saving songs ----------

/// Downloads a song's audio into `dir` and returns the file's path.
pub async fn download(uri: &str, dir: &Path) -> Result<PathBuf> {
    let page =
        page_url(uri).ok_or_else(|| anyhow!("Only YouTube and yt-dlp songs can be saved"))?;
    std::fs::create_dir_all(dir)?;
    let template = dir.join("%(artist,uploader,channel)s - %(track,title)s [%(id)s].%(ext)s");
    let mut c = ytdlp().await?;
    c.args([
        "--no-playlist",
        "--windows-filenames",
        "--no-mtime",
        "-f",
        "bestaudio[ext=m4a]/bestaudio[ext=mp3]/bestaudio/best",
        "--no-simulate",
        "--print",
        "after_move:filepath",
        "-o",
    ])
    .arg(template)
    .args(["--", &page]);
    if tools().await.ffmpeg.is_some() {
        // With ffmpeg, yt-dlp can write tags and cover art into the file itself.
        c.args(["--embed-metadata", "--embed-thumbnail"]);
    }
    let out = tokio::time::timeout(Duration::from_secs(30 * 60), c.output())
        .await
        .map_err(|_| anyhow!("The download took too long"))??;
    if !out.status.success() {
        bail!(friendly_error(&String::from_utf8_lossy(&out.stderr)));
    }
    let path = String::from_utf8_lossy(&out.stdout)
        .lines()
        .rev()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| anyhow!("yt-dlp didn't say where it saved the song"))?;
    if !path.is_file() {
        bail!("yt-dlp didn't save the song");
    }
    Ok(path)
}

// ---------- installing ----------

struct Assets {
    /// yt-dlp's unpacked build, zipped.
    ytdlp: &'static str,
    deno: &'static str,
}

fn assets() -> Option<Assets> {
    let (ytdlp, deno) = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => ("yt-dlp_win.zip", "x86_64-pc-windows-msvc"),
        ("windows", "aarch64") => ("yt-dlp_win_arm64.zip", "aarch64-pc-windows-msvc"),
        ("linux", "x86_64") => ("yt-dlp_linux.zip", "x86_64-unknown-linux-gnu"),
        ("linux", "aarch64") => ("yt-dlp_linux_aarch64.zip", "aarch64-unknown-linux-gnu"),
        ("macos", "x86_64") => ("yt-dlp_macos.zip", "x86_64-apple-darwin"),
        ("macos", "aarch64") => ("yt-dlp_macos.zip", "aarch64-apple-darwin"),
        _ => return None,
    };
    Some(Assets { ytdlp, deno })
}

/// Finds the SHA-256 for `name` in a checksum file (either "hash  name" lines or
/// PowerShell's "Hash : …" layout for a single file).
pub fn checksum_for(sums: &str, name: &str) -> Option<String> {
    let is_hash = |w: &str| w.len() == 64 && w.chars().all(|c| c.is_ascii_hexdigit());
    let lines: Vec<&str> = sums.lines().collect();
    let named = lines.iter().find_map(|l| {
        let mut words = l.split_whitespace();
        let h = words.next()?;
        let n = words.next()?.trim_start_matches('*');
        (is_hash(h) && n == name).then(|| h.to_ascii_lowercase())
    });
    named.or_else(|| {
        let hashes: Vec<&str> = sums.split_whitespace().filter(|w| is_hash(w)).collect();
        (hashes.len() == 1).then(|| hashes[0].to_ascii_lowercase())
    })
}

fn sha256_hex(data: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

async fn fetch(http: &reqwest::Client, url: &str) -> Result<Vec<u8>> {
    let r = http
        .get(url)
        .timeout(Duration::from_secs(15 * 60))
        .send()
        .await?;
    if !r.status().is_success() {
        bail!("GitHub answered {} for {url}", r.status());
    }
    Ok(r.bytes().await?.to_vec())
}

async fn fetch_verified(
    http: &reqwest::Client,
    url: &str,
    sums_url: &str,
    name: &str,
) -> Result<Vec<u8>> {
    let sums = String::from_utf8_lossy(&fetch(http, sums_url).await?).to_string();
    let want =
        checksum_for(&sums, name).ok_or_else(|| anyhow!("No checksum published for {name}"))?;
    let data = fetch(http, url).await?;
    if sha256_hex(&data) != want {
        bail!("The download of {name} was damaged (checksum mismatch). Try again.");
    }
    Ok(data)
}

fn write_executable(path: &Path, data: &[u8]) -> Result<()> {
    let tmp = path.with_extension("part");
    std::fs::write(&tmp, data)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))?;
    }
    if path.exists() {
        std::fs::remove_file(path).ok();
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn unzip_one(zip: &[u8], name: &str) -> Result<Vec<u8>> {
    use std::io::Read;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip))?;
    let mut file = archive
        .by_name(name)
        .map_err(|_| anyhow!("{name} wasn't in the download"))?;
    let mut out = Vec::new();
    file.read_to_end(&mut out)?;
    Ok(out)
}

fn no_assets() -> anyhow::Error {
    anyhow!("Automatic install isn't available on this system. Install yt-dlp yourself and pick it in Settings.")
}

/// The Deno that runs Melody's YouTube script, and the script itself, which came inside
/// the installer.
#[cfg(not(target_os = "android"))]
pub async fn quick_tools() -> Option<(PathBuf, PathBuf)> {
    let deno = tools().await.deno?;
    let c = config().lock().unwrap();
    let script = c
        .bundled
        .iter()
        .chain([&c.dir])
        .map(|d| d.join("youtube.js"))
        .find(|p| p.is_file())?;
    Some((deno, script))
}

fn own_dir() -> Result<PathBuf> {
    let dir = config().lock().unwrap().dir.clone();
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

const YT_RELEASES: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download";

async fn install_ytdlp(http: &reqwest::Client) -> Result<()> {
    let _busy = Installing::start();
    let a = assets().ok_or_else(no_assets)?;
    let data = fetch_verified(
        http,
        &format!("{YT_RELEASES}/{}", a.ytdlp),
        &format!("{YT_RELEASES}/SHA2-256SUMS"),
        a.ytdlp,
    )
    .await?;
    let dir = own_dir()?;
    let unpack = dir.join(format!("yt-dlp-{}.part", std::process::id()));
    let _ = std::fs::remove_dir_all(&unpack);
    let to = unpack.clone();
    tokio::task::spawn_blocking(move || unzip_all(&data, &to)).await??;
    let program = program_in(&unpack).ok_or_else(|| anyhow!("yt-dlp wasn't in the download"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755))?;
    }
    let version = version_of(&program)
        .await
        .ok_or_else(|| anyhow!("The downloaded yt-dlp doesn't start"))?;
    let folder = dir.join(format!("yt-dlp-{version}"));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::rename(&unpack, &folder)?;
    clean_old(&dir, &folder);
    forget_tools();
    streams().lock().unwrap().clear();
    Ok(())
}

/// Unpacks a whole zip into `to`, keeping Unix permissions and refusing paths that
/// would land outside it.
fn unzip_all(zip: &[u8], to: &Path) -> Result<()> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip))?;
    for i in 0..archive.len() {
        let mut f = archive.by_index(i)?;
        let Some(rel) = f.enclosed_name() else {
            bail!("The download contains an unsafe path");
        };
        let path = to.join(rel);
        if f.is_dir() {
            std::fs::create_dir_all(&path)?;
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = std::fs::File::create(&path)?;
        std::io::copy(&mut f, &mut out)?;
        #[cfg(unix)]
        if let Some(mode) = f.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode & 0o777))?;
        }
    }
    Ok(())
}

async fn install_deno(http: &reqwest::Client) -> Result<()> {
    let _busy = Installing::start();
    const DENO: &str = "https://github.com/denoland/deno/releases/latest/download";
    let a = assets().ok_or_else(no_assets)?;
    let zip_name = format!("deno-{}.zip", a.deno);
    let zip = fetch_verified(
        http,
        &format!("{DENO}/{zip_name}"),
        &format!("{DENO}/{zip_name}.sha256sum"),
        &zip_name,
    )
    .await?;
    let deno = tokio::task::spawn_blocking(move || unzip_one(&zip, &exe("deno"))).await??;
    write_executable(&own_dir()?.join(exe("deno")), &deno)?;
    forget_tools();
    Ok(())
}

/// Downloads (or updates) Melody's own yt-dlp and Deno from their GitHub releases.
pub async fn install(http: &reqwest::Client) -> Result<Status> {
    if cfg!(target_os = "android") {
        return Ok(status().await);
    }
    let _busy = Installing::start();
    install_ytdlp(http).await?;
    install_deno(http).await?;
    // Go back to automatic discovery so the fresh copy is used.
    set_custom(None);
    Ok(status().await)
}

/// The newest yt-dlp version on GitHub.
async fn latest_ytdlp(http: &reqwest::Client) -> Result<String> {
    #[derive(serde::Deserialize)]
    struct Release {
        tag_name: String,
    }
    let r: Release = super::get_json(
        http.get("https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest")
            .header("Accept", "application/vnd.github+json")
            .timeout(Duration::from_secs(20)),
    )
    .await?;
    Ok(r.tag_name)
}

/// Runs in the background when Melody starts, so nobody has to set anything up:
/// gets yt-dlp and Deno if this copy of Melody came without them, and keeps
/// Melody's yt-dlp current (YouTube changes often, and old versions stop working).
/// Checks for a new yt-dlp at most once a day.
pub async fn keep_ready(http: &reqwest::Client) {
    if cfg!(target_os = "android") {
        return;
    }
    let s = status().await;
    if assets().is_none() {
        return;
    }
    if s.path.is_none() {
        log::info!("yt-dlp not found; downloading it");
        if let Err(e) = install(http).await {
            log::warn!("couldn't install yt-dlp: {e}");
        }
        return;
    }
    if s.js_runtime.is_none() {
        if let Err(e) = install_deno(http).await {
            log::warn!("couldn't install Deno: {e}");
        }
    }
    if !s.managed {
        return;
    }
    let stamp = match own_dir() {
        Ok(d) => d.join("last-update-check"),
        Err(_) => return,
    };
    let fresh = std::fs::metadata(&stamp)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < Duration::from_secs(24 * 3600));
    if fresh {
        return;
    }
    match latest_ytdlp(http).await {
        Ok(latest) => {
            let _ = std::fs::write(&stamp, &latest);
            if s.version.as_deref().is_some_and(|v| newer(&latest, v)) {
                log::info!("updating yt-dlp to {latest}");
                if let Err(e) = install_ytdlp(http).await {
                    log::warn!("couldn't update yt-dlp: {e}");
                }
            }
        }
        Err(e) => log::info!("couldn't check for a new yt-dlp: {e}"),
    }
}

/// Updates a yt-dlp that Melody didn't install (asks yt-dlp to update itself).
pub async fn self_update() -> Result<String> {
    let mut c = ytdlp().await?;
    c.arg("-U");
    let out = c.output().await?;
    forget_tools();
    let text =
        String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        bail!(friendly_error(&text));
    }
    Ok(text
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("yt-dlp is up to date")
        .trim()
        .to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn tells_song_trouble_from_general_trouble() {
        let age = friendly_error("ERROR: [youtube] x: Sign in to confirm your age.");
        assert!(age.contains("age-restricted"));
        let gone = friendly_error("ERROR: [youtube] x: Video unavailable");
        assert!(!is_general_trouble(&age) && !is_general_trouble(&gone));
        assert!(is_song_trouble(&age) && is_song_trouble(&gone));
        let bot = friendly_error("ERROR: [youtube] x: Sign in to confirm you’re not a bot.");
        assert!(is_general_trouble(&bot));
        for e in [
            "Sign in to confirm that you're not a bot",
            "reCaptcha Challenge requested",
            "Unable to resolve host \"www.youtube.com\"",
            "failed to connect to www.youtube.com/1.2.3.4",
            "timeout",
        ] {
            assert!(is_general_trouble(&friendly_android_error(e)), "{e}");
        }
        assert!(!is_general_trouble(&friendly_android_error(
            "This video is private"
        )));
        assert!(is_general_trouble("yt-dlp took too long to answer"));
    }

    #[test]
    fn youtube_search_entries_keep_youtube_uris() {
        let v = json!({"_type":"playlist","entries":[
            {"ie_key":"Youtube","id":"dQw4w9WgXcQ","url":"https://www.youtube.com/watch?v=dQw4w9WgXcQ",
             "title":"Rick Astley - Never Gonna Give You Up (Official Video)","channel":"Rick Astley","duration":213.0},
            {"ie_key":"YoutubeTab","id":"UCxyz","url":"https://www.youtube.com/channel/UCxyz","title":"A channel"}
        ]});
        let t = tracks_of(&v);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].uri, "youtube:dQw4w9WgXcQ");
        assert_eq!(t[0].source, "youtube");
        assert_eq!(
            (t[0].artist.as_str(), t[0].title.as_str()),
            ("Rick Astley", "Never Gonna Give You Up")
        );
        assert_eq!(t[0].duration, 213.0);
        assert!(t[0].art.as_deref().unwrap().contains("dQw4w9WgXcQ"));
    }

    #[test]
    fn music_entries_use_artist_fields() {
        let v = json!({"ie_key":"Youtube","id":"abcdefghijk","url":"https://music.youtube.com/watch?v=abcdefghijk",
            "title":"Song","artists":["Band","Guest"],"album":"Record","release_year":2020});
        let t = to_track(&v).unwrap();
        assert_eq!(
            (t.artist.as_str(), t.title.as_str(), t.album.as_str()),
            ("Band", "Song", "Record")
        );
        assert_eq!(t.year, Some(2020));
    }

    #[test]
    fn other_sites_get_ytdlp_uris() {
        let v = json!({"entries":[{"ie_key":"Bandcamp","id":"123","url":"https://artist.bandcamp.com/track/tune?id=123",
            "webpage_url":"https://artist.bandcamp.com/track/tune","title":"Tune","uploader":"artist",
            "duration":181.5,"thumbnails":[{"url":"https://i1.sndcdn.com/small.jpg"},{"url":"https://i1.sndcdn.com/big.jpg"}],
            "upload_date":"20190102"}]});
        let t = tracks_of(&v).remove(0);
        assert_eq!(t.uri, "ytdlp://https://artist.bandcamp.com/track/tune");
        assert_eq!(t.source, "bandcamp");
        assert_eq!(t.album, "Bandcamp");
        assert_eq!(t.art.as_deref(), Some("https://i1.sndcdn.com/big.jpg"));
        assert_eq!(t.year, Some(2019));
        assert_eq!(
            page_url(&t.uri).as_deref(),
            Some("https://artist.bandcamp.com/track/tune")
        );
    }

    #[test]
    fn soundcloud_is_gone() {
        for link in [
            "https://soundcloud.com/artist/tune",
            "https://on.soundcloud.com/x",
        ] {
            assert!(not_soundcloud(link).is_err());
            let old = format!("ytdlp://{link}");
            assert!(!handles(&old) && was_soundcloud(&old) && from_youtube(&old));
        }
        assert!(not_soundcloud("https://example.com/soundcloud.com/").is_ok());
        assert!(from_youtube("youtube:dQw4w9WgXcQ") && from_youtube("find:t=x"));
        assert!(!from_youtube(
            "ytdlp://https://artist.bandcamp.com/track/tune"
        ));
        assert!(!from_youtube("https://example.com/episode.mp3"));
    }

    #[test]
    fn live_streams_are_marked() {
        let v = json!({"extractor_key":"Youtube","id":"jfKfPfyJRdk","webpage_url":"https://www.youtube.com/watch?v=jfKfPfyJRdk",
            "title":"lofi radio","channel":"Lofi Girl","live_status":"is_live","duration":null});
        let t = to_track(&v).unwrap();
        assert_eq!(t.extra.as_deref(), Some("live"));
        assert_eq!(t.duration, 0.0);
    }

    #[test]
    fn reads_the_chosen_stream() {
        let v = json!({"url":"https://rr1.googlevideo.com/x","protocol":"https","ext":"m4a","format_id":"140",
            "http_headers":{"User-Agent":"UA","Accept":"*/*"}});
        let s = stream_of(&v, "https://www.youtube.com/watch?v=x").unwrap();
        assert!(s.direct);
        assert_eq!(s.mime, "audio/mp4");
        assert_eq!(s.format_id, "140");
        assert!(s.headers.contains(&("User-Agent".into(), "UA".into())));
        let hls = json!({"url":"https://x/playlist.m3u8","protocol":"m3u8_native","ext":"mp3","format_id":"hls_mp3"});
        assert!(!stream_of(&hls, "p").unwrap().direct);
    }

    #[test]
    fn errors_read_well() {
        assert_eq!(
            friendly_error("WARNING: x\nERROR: [youtube] abc: Private video. Sign in if you've been granted access"),
            "That video is private"
        );
        assert_eq!(
            friendly_error("ERROR: Unsupported URL: https://example.com"),
            "yt-dlp doesn't know how to play that link"
        );
        assert_eq!(
            friendly_error("ERROR: [generic] something odd"),
            "something odd"
        );
    }

    #[test]
    fn checksums() {
        let sums = "64dc23fcd1838b1c085d20b4e60c63add7d8847f93348f58f28dc91ddf9a07cf  yt-dlp\n\
                    4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6  yt-dlp.exe\n";
        assert_eq!(
            checksum_for(sums, "yt-dlp.exe").unwrap(),
            "4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6"
        );
        let ps = "\nAlgorithm : SHA256\nHash      : EFDEB5D780FABA02B4AF2DDDAAAE6B360C188F97F0E43774DF56E0240B7AEADE\nPath : C:\\a\\deno.zip\n";
        assert_eq!(
            checksum_for(ps, "deno-x86_64-pc-windows-msvc.zip").unwrap(),
            "efdeb5d780faba02b4af2dddaaae6b360c188f97f0e43774df56e0240b7aeade"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn versions_compare() {
        assert!(newer("2026.12.12", "2026.11.3"));
        assert!(!newer("2026.01.02", "2026.1.2"));
        assert!(newer("2026.1.2.1", "2026.1.2"));
    }

    #[test]
    fn site_names() {
        assert_eq!(site_name("BandcampAlbum"), "Bandcamp");
        assert_eq!(site_name("youtube:tab"), "YouTube");
        assert_eq!(site_name("Generic"), "Web");
        assert_eq!(source_key("YouTube"), "youtube");
    }
}

#[cfg(test)]
mod install_tests {
    /// Downloads the real yt-dlp and Deno. Run with `cargo test -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn installs_from_github() {
        let _turn = super::TEST_LOCK.lock().await;
        let dir = std::env::temp_dir().join(format!("melody-install-{}", std::process::id()));
        super::init(dir.clone(), None, None);
        // Behind an intercepting proxy, trust its CA (set MELODY_TEST_CA to the bundle).
        let mut http = reqwest::Client::builder();
        if let Ok(ca) = std::env::var("MELODY_TEST_CA") {
            for c in reqwest::Certificate::from_pem_bundle(&std::fs::read(ca).unwrap()).unwrap() {
                http = http.add_root_certificate(c);
            }
        }
        let s = super::install(&http.build().unwrap()).await.unwrap();
        assert!(s.managed, "{s:?}");
        assert!(s.version.is_some());
        assert_eq!(s.js_runtime.as_deref(), Some("deno"));
        std::fs::remove_dir_all(dir).ok();
    }
}

#[cfg(all(test, unix))]
mod discovery_tests {
    use std::os::unix::fs::PermissionsExt;

    fn fake(path: &std::path::Path, version: &str, mode: u32) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, format!("#!/bin/sh\necho {version}\n")).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    /// The installer's copy is used until Melody's own copy is newer, and a bundled
    /// file that lost its executable bit still works.
    #[tokio::test]
    async fn prefers_the_newest_of_bundled_and_own() {
        let _turn = super::TEST_LOCK.lock().await;
        let root = std::env::temp_dir().join(format!("melody-disc-{}", std::process::id()));
        let (own, bundled) = (root.join("own"), root.join("bundled"));
        fake(
            &bundled.join("yt-dlp").join("yt-dlp_linux"),
            "2026.01.01",
            0o644,
        );
        std::fs::create_dir_all(bundled.join("yt-dlp").join("_internal")).unwrap();
        fake(&bundled.join("deno"), "deno 2", 0o755);
        super::init(own.clone(), Some(bundled.clone()), None);
        let s = super::status().await;
        assert_eq!(s.version.as_deref(), Some("2026.01.01"));
        assert!(s.managed);
        assert_eq!(s.js_runtime.as_deref(), Some("deno"));

        fake(&own.join("yt-dlp"), "2026.12.01", 0o755);
        super::init(own.clone(), Some(bundled), None);
        let s = super::status().await;
        assert_eq!(s.version.as_deref(), Some("2026.12.01"));
        assert_eq!(
            s.path.as_deref(),
            Some(own.join("yt-dlp").to_str().unwrap())
        );
        std::fs::remove_dir_all(root).ok();
    }

    /// On Linux the installer ships yt-dlp zipped; it is unpacked once and again only
    /// when the zip changes.
    #[tokio::test]
    async fn unpacks_the_bundled_zip_once() {
        use std::io::Write;
        let root = std::env::temp_dir().join(format!("melody-zip-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let make = |version: &str| {
            let mut buf = std::io::Cursor::new(Vec::new());
            let mut z = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default().unix_permissions(0o644);
            z.start_file("yt-dlp_linux", opts).unwrap();
            write!(z, "#!/bin/sh\necho {version}\n").unwrap();
            z.start_file("_internal/lib.so", opts).unwrap();
            z.finish().unwrap();
            std::fs::write(root.join("yt-dlp.zip"), buf.into_inner()).unwrap();
        };
        make("2026.01.01");
        let to = root.join("yt-dlp-bundled");
        let p = super::unpack_bundled(&root.join("yt-dlp.zip"), &to).unwrap();
        assert_eq!(p, to.join("yt-dlp_linux"));
        let mode = std::fs::metadata(&p).unwrap().permissions().mode();
        assert_eq!(mode & 0o755, 0o755);
        assert!(to.join("_internal/lib.so").is_file());
        assert!(super::version_of(&p).await.unwrap().contains("2026.01.01"));

        std::fs::write(to.join("marker"), "").unwrap();
        super::unpack_bundled(&root.join("yt-dlp.zip"), &to).unwrap();
        assert!(
            to.join("marker").is_file(),
            "unchanged zip is not unpacked again"
        );

        make("2026.02.02.1");
        super::unpack_bundled(&root.join("yt-dlp.zip"), &to).unwrap();
        assert!(!to.join("marker").exists());
        assert!(super::version_of(&p)
            .await
            .unwrap()
            .contains("2026.02.02.1"));
        std::fs::remove_dir_all(root).ok();
    }
}
