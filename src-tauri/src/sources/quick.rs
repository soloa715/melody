//! The quick way to a YouTube song's audio: YouTube.js in a Deno that stays running (see
//! scripts/youtube.mjs). It answers in a fraction of a second, where yt-dlp takes a few.
//!
//! It is only ever a shortcut. An address counts after the audio host really sent
//! something for it; in every other case the caller gets nothing and asks yt-dlp, which
//! also has the better words for what's wrong with a song.

use super::ytdlp::{self, Stream};
use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin};
use tokio::sync::oneshot;

const PATIENCE: Duration = Duration::from_secs(6);
/// The helper goes away after this long without a song.
const IDLE: Duration = Duration::from_secs(15 * 60);
/// After this many failures in a row, yt-dlp does it alone for a while.
const MAX_FAILURES: u32 = 4;
const PAUSE: Duration = Duration::from_secs(20 * 60);

type Waiting = Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>;

struct Helper {
    child: Child,
    input: ChildStdin,
    waiting: Waiting,
    used: Instant,
}

fn helper() -> &'static tokio::sync::Mutex<Option<Helper>> {
    static H: OnceLock<tokio::sync::Mutex<Option<Helper>>> = OnceLock::new();
    H.get_or_init(Default::default)
}

#[derive(Default)]
struct Trouble {
    failures: u32,
    until: Option<Instant>,
    /// Songs whose quick address was refused later on.
    refused: HashSet<String>,
}

fn trouble() -> &'static Mutex<Trouble> {
    static T: OnceLock<Mutex<Trouble>> = OnceLock::new();
    T.get_or_init(Default::default)
}

/// The audio host refused an address from here: yt-dlp finds this song from now on.
pub fn refused(uri: &str) {
    let mut t = trouble().lock().unwrap();
    if t.refused.len() > 500 {
        t.refused.clear();
    }
    t.refused.insert(uri.to_string());
}

fn start(deno: &Path, script: &Path) -> Result<Helper> {
    let mut c = ytdlp::command(deno);
    // It may talk to YouTube and do nothing else.
    c.args([
        "run",
        "--quiet",
        "--no-prompt",
        "--no-remote",
        "--no-npm",
        "--no-config",
        "--allow-net=www.youtube.com,youtubei.googleapis.com",
    ])
    .arg(script)
    .env("DENO_NO_UPDATE_CHECK", "1")
    .stdin(std::process::Stdio::piped())
    .stderr(std::process::Stdio::null());
    let mut child = c.spawn()?;
    let input = child.stdin.take().ok_or_else(|| anyhow!("no input"))?;
    let output = child.stdout.take().ok_or_else(|| anyhow!("no output"))?;
    let waiting = Waiting::default();
    let answers = waiting.clone();
    tokio::spawn(async move {
        let mut lines = BufReader::new(output).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let Ok(v) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            let to = v["id"]
                .as_u64()
                .and_then(|id| answers.lock().unwrap().remove(&id));
            if let Some(to) = to {
                let _ = to.send(v);
            }
        }
        // It ended: whoever still waits hears so at once.
        answers.lock().unwrap().clear();
    });
    Ok(Helper {
        child,
        input,
        waiting,
        used: Instant::now(),
    })
}

/// Ends the helper once nothing was asked of it for a while.
fn watch_idle() {
    static WATCHING: OnceLock<()> = OnceLock::new();
    if WATCHING.set(()).is_err() {
        return;
    }
    tokio::spawn(async {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            let mut h = helper().lock().await;
            if h.as_ref().is_some_and(|h| h.used.elapsed() > IDLE) {
                *h = None;
            }
        }
    });
}

async fn ask(deno: &Path, script: &Path, video: &str, low: bool) -> Result<Value> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = oneshot::channel();
    {
        let mut slot = helper().lock().await;
        let gone = match slot.as_mut() {
            Some(h) => h.child.try_wait().map_or(true, |s| s.is_some()),
            None => true,
        };
        if gone {
            *slot = Some(start(deno, script)?);
            watch_idle();
        }
        let h = slot.as_mut().ok_or_else(|| anyhow!("not running"))?;
        h.used = Instant::now();
        h.waiting.lock().unwrap().insert(id, tx);
        let line = json!({ "id": id, "video": video, "low": low }).to_string() + "\n";
        h.input.write_all(line.as_bytes()).await?;
        h.input.flush().await?;
    }
    match tokio::time::timeout(PATIENCE, rx).await {
        Ok(Ok(v)) => Ok(v),
        Ok(Err(_)) => bail!("the YouTube helper stopped"),
        Err(_) => {
            // Stuck, or the connection is: start over next time.
            *helper().lock().await = None;
            bail!("the YouTube helper took too long")
        }
    }
}

fn stream_of(v: &Value, page: &str) -> Result<Stream> {
    if let Some(e) = v["error"].as_str() {
        bail!("{e}");
    }
    let url = v["url"].as_str().unwrap_or_default();
    let ours = url::Url::parse(url).is_ok_and(|u| {
        u.scheme() == "https"
            && u.host_str()
                .is_some_and(|h| h.ends_with(".googlevideo.com"))
    });
    if !ours {
        bail!("no address");
    }
    Ok(Stream {
        url: url.into(),
        headers: v["agent"]
            .as_str()
            .map(|a| vec![("User-Agent".into(), a.into())])
            .unwrap_or_default(),
        direct: true,
        format_id: v["format_id"].as_str().unwrap_or("bestaudio").into(),
        mime: ytdlp::mime_for("m4a"),
        page: page.into(),
        ext: "m4a".into(),
        duration: v["duration"].as_f64().unwrap_or(0.0),
        quick: true,
    })
}

/// Asks the audio host for the first bytes.
async fn plays(s: &Stream) -> Result<()> {
    static HTTP: OnceLock<reqwest::Client> = OnceLock::new();
    let mut r = HTTP
        .get_or_init(reqwest::Client::new)
        .get(&s.url)
        .header("Range", "bytes=0-1")
        .timeout(PATIENCE);
    for (k, v) in &s.headers {
        r = r.header(k.as_str(), v.as_str());
    }
    let status = r.send().await?.status();
    if !status.is_success() {
        bail!("the audio host answered {status}");
    }
    Ok(())
}

/// The audio of a YouTube song, or nothing when yt-dlp should look for it.
pub async fn resolve(uri: &str, page: &str) -> Option<Stream> {
    let video = uri.strip_prefix("youtube:")?;
    {
        let mut t = trouble().lock().unwrap();
        if t.refused.contains(uri) || t.until.is_some_and(|u| u > Instant::now()) {
            return None;
        }
        t.until = None;
    }
    let (deno, script) = ytdlp::quick_tools().await?;
    let began = Instant::now();
    let got = async {
        let v = ask(&deno, &script, video, ytdlp::saving_data()).await?;
        let s = stream_of(&v, page)?;
        plays(&s).await?;
        Ok::<_, anyhow::Error>(s)
    }
    .await;
    let mut t = trouble().lock().unwrap();
    match got {
        Ok(s) => {
            t.failures = 0;
            log::info!("{uri} found in {} ms", began.elapsed().as_millis());
            Some(s)
        }
        Err(e) => {
            log::info!("{uri} not found the quick way ({e}); asking yt-dlp");
            t.failures += 1;
            if t.failures >= MAX_FAILURES {
                t.failures = 0;
                t.until = Some(Instant::now() + PAUSE);
            }
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_only_addresses_of_the_audio_host() {
        let ok = json!({ "url": "https://rr1---sn-x.googlevideo.com/videoplayback?a=1",
            "format_id": "140", "duration": 213, "agent": "UA" });
        let s = stream_of(&ok, "https://www.youtube.com/watch?v=x").unwrap();
        assert_eq!((s.ext.as_str(), s.duration, s.quick), ("m4a", 213.0, true));
        assert_eq!(
            s.headers,
            vec![("User-Agent".to_string(), "UA".to_string())]
        );
        for bad in [
            json!({ "url": "https://example.com/googlevideo.com" }),
            json!({ "url": "http://rr1.googlevideo.com/a" }),
            json!({ "error": "This video is unavailable" }),
            json!({}),
        ] {
            assert!(stream_of(&bad, "").is_err());
        }
    }

    /// The helper answers, survives junk, and starts again after it was stopped.
    /// Needs a Deno: MELODY_TEST_DENO=<path> cargo test quick -- --ignored
    #[tokio::test]
    #[ignore]
    async fn talks_to_the_helper() {
        let deno = std::path::PathBuf::from(std::env::var("MELODY_TEST_DENO").unwrap());
        let script = std::env::temp_dir().join(format!("melody-quick-{}.js", std::process::id()));
        std::fs::write(
            &script,
            "let rest='';for await(const c of Deno.stdin.readable.pipeThrough(new TextDecoderStream())){
             const l=(rest+c).split('\\n');rest=l.pop();for(const x of l){const a=JSON.parse(x);
             if(a.video==='die')Deno.exit(1);console.log('junk');
             console.log(JSON.stringify({id:a.id,url:a.video,low:a.low}))}}",
        )
        .unwrap();
        let (a, b) = tokio::join!(
            ask(&deno, &script, "one", false),
            ask(&deno, &script, "two", true)
        );
        assert_eq!(a.unwrap()["url"], "one");
        assert_eq!(b.unwrap()["low"], true);
        assert!(ask(&deno, &script, "die", false).await.is_err());
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(
            ask(&deno, &script, "three", false).await.unwrap()["url"],
            "three"
        );
        std::fs::remove_file(script).ok();
    }
}
