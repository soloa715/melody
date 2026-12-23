//! Makes lyrics from the singing itself, on this computer: with a Whisper model that
//! Melody downloads and runs (whisper.cpp), or with a model in the user's Ollama. The
//! webview decodes the song to 16 kHz mono samples; nothing is sent anywhere else.

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

pub const RATE: usize = 16_000;
/// Starts the lyrics Melody made itself, so they can be told from found ones.
pub const MARK: &str = "[by:Melody speech to text]";

/// Whisper runs inside Melody on computers; phones can use Ollama on a computer.
pub const BUILT_IN: bool = cfg!(not(any(target_os = "android", target_os = "ios")));

struct Model {
    id: &'static str,
    name: &'static str,
    about: &'static str,
    file: &'static str,
    mb: u32,
}

/// Whisper models in whisper.cpp's format, smallest first.
const MODELS: &[Model] = &[
    Model {
        id: "base",
        name: "Small download",
        about: "Quick, but misses many words",
        file: "ggml-base-q5_1.bin",
        mb: 60,
    },
    Model {
        id: "small",
        name: "Balanced",
        about: "Good for clear singing",
        file: "ggml-small-q5_1.bin",
        mb: 190,
    },
    Model {
        id: "turbo",
        name: "Best",
        about: "Best with singing and with Arabic, Hebrew and other languages; slower",
        file: "ggml-large-v3-turbo-q5_0.bin",
        mb: 574,
    },
];

const HOST: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";

fn model(id: &str) -> Result<&'static Model> {
    MODELS
        .iter()
        .find(|m| m.id == id)
        .ok_or_else(|| anyhow!("Pick a speech model in Settings → Lyrics first"))
}

#[derive(Serialize)]
pub struct ModelInfo {
    id: &'static str,
    name: &'static str,
    about: &'static str,
    mb: u32,
    ready: bool,
}

pub fn models(dir: &Path) -> Vec<ModelInfo> {
    if !BUILT_IN {
        return vec![];
    }
    MODELS
        .iter()
        .map(|m| ModelInfo {
            id: m.id,
            name: m.name,
            about: m.about,
            mb: m.mb,
            ready: dir.join(m.file).is_file(),
        })
        .collect()
}

pub fn delete(dir: &Path, id: &str) -> Result<()> {
    std::fs::remove_file(dir.join(model(id)?.file))?;
    Ok(())
}

static STOP_DOWNLOAD: AtomicBool = AtomicBool::new(false);
/// The job being worked on, and the last one that was stopped. Later jobs have higher
/// numbers, so stopping one can't touch the next, even while it still winds down.
static CURRENT: AtomicU64 = AtomicU64::new(1);
static STOPPED: AtomicU64 = AtomicU64::new(0);

pub fn stop_download() {
    STOP_DOWNLOAD.store(true, Ordering::Relaxed);
}

/// Stops a job, also one that hasn't started yet.
pub fn stop(number: u64) {
    STOPPED.fetch_max(number, Ordering::Relaxed);
}

fn stopped() -> bool {
    CURRENT.load(Ordering::Relaxed) <= STOPPED.load(Ordering::Relaxed)
}

/// Downloads a model; `progress` gets (bytes so far, bytes in all).
pub async fn download(dir: &Path, id: &str, progress: impl Fn(u64, u64)) -> Result<()> {
    use futures::StreamExt;
    use sha2::{Digest, Sha256};
    use tokio::io::AsyncWriteExt;
    static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _one = ONE
        .try_lock()
        .map_err(|_| anyhow!("Another model is downloading"))?;
    STOP_DOWNLOAD.store(false, Ordering::Relaxed);
    let m = model(id)?;
    let url = format!("{HOST}/{}", m.file);
    // The first answer points to the file and names its SHA-256.
    let direct = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let head = direct.head(&url).send().await?;
    let sum = head
        .headers()
        .get("x-linked-etag")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.trim_matches('"').to_lowercase())
        .filter(|v| v.len() == 64)
        .ok_or_else(|| anyhow!("The model site didn't say what the file should look like"))?;
    let r = reqwest::Client::new()
        .get(&url)
        .send()
        .await?
        .error_for_status()?;
    let total = r.content_length().unwrap_or(m.mb as u64 * 1_000_000);
    tokio::fs::create_dir_all(dir).await?;
    let part = dir.join(format!("{}.part", m.file));
    let fetched = async {
        let mut file = tokio::fs::File::create(&part).await?;
        let mut hash = Sha256::new();
        let mut done = 0u64;
        let mut told = 0u64;
        let mut body = r.bytes_stream();
        loop {
            let next = tokio::time::timeout(Duration::from_secs(60), body.next()).await;
            let Some(chunk) = next.map_err(|_| anyhow!("The download stopped"))? else {
                break;
            };
            if STOP_DOWNLOAD.load(Ordering::Relaxed) {
                bail!("Download cancelled");
            }
            let chunk = chunk?;
            hash.update(&chunk);
            file.write_all(&chunk).await?;
            done += chunk.len() as u64;
            if done - told > 2_000_000 {
                told = done;
                progress(done, total);
            }
        }
        file.flush().await?;
        let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if got != sum {
            bail!("The download was damaged. Try again.");
        }
        Ok(())
    }
    .await;
    if let Err(e) = fetched {
        let _ = tokio::fs::remove_file(&part).await;
        return Err(e);
    }
    tokio::fs::rename(&part, dir.join(m.file)).await?;
    Ok(())
}

// ---------- lines ----------

#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub text: String,
    pub start: f64,
    pub end: f64,
}

/// Things speech models write when nobody sings: notes about the sound, and phrases
/// from the end of videos they learned from.
fn is_noise(line: &str) -> bool {
    let t = line.trim();
    if !t.chars().any(char::is_alphanumeric) {
        return true;
    }
    let wrapped = [('[', ']'), ('(', ')'), ('*', '*')]
        .iter()
        .any(|(a, b)| t.starts_with(*a) && t.ends_with(*b));
    if wrapped {
        return true;
    }
    let low = t.to_lowercase();
    [
        "thanks for watching",
        "thank you for watching",
        "subtitles by",
        "subtitled by",
        "amara.org",
        "subscribe to",
        "ترجمة نانسي",
        "اشتركوا في القناة",
        "תודה שצפיתם",
        "ご視聴ありがとう",
    ]
    .iter()
    .any(|n| low.contains(n))
}

/// Splits the words of one stretch of singing into lines of a readable length, at
/// pauses and commas where it can.
fn split_lines(words: Vec<Word>) -> Vec<Vec<Word>> {
    let mut out: Vec<Vec<Word>> = Vec::new();
    let mut line: Vec<Word> = Vec::new();
    let mut len = 0;
    for w in words {
        if let Some(last) = line.last() {
            let pause = w.start - last.end;
            let comma = last
                .text
                .ends_with([',', '.', '!', '?', ';', '،', '؟', '。', '、']);
            if (pause > 0.9 && line.len() > 1) || (len > 28 && comma) || len > 52 {
                out.push(std::mem::take(&mut line));
                len = 0;
            }
        }
        len += w.text.chars().count() + 1;
        line.push(w);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

/// Puts a line of one word in front of the next line when nothing separates them.
fn join_strays(lines: Vec<Vec<Word>>) -> Vec<Vec<Word>> {
    let mut out: Vec<Vec<Word>> = Vec::new();
    for l in lines {
        match out.last_mut() {
            Some(p) if p.len() == 1 && l.len() > 1 && l[0].start - p[0].end < 0.3 => p.extend(l),
            _ => out.push(l),
        }
    }
    out
}

fn text_of(line: &[Word]) -> String {
    let t: Vec<&str> = line.iter().map(|w| w.text.as_str()).collect();
    t.join(" ")
}

fn stamp(t: f64) -> String {
    let cs = (t.max(0.0) * 100.0).round() as u64;
    format!("{:02}:{:02}.{:02}", cs / 6000, cs / 100 % 60, cs % 100)
}

#[derive(Debug)]
struct NoWords;

impl std::fmt::Display for NoWords {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("The model heard no words in this song")
    }
}

impl std::error::Error for NoWords {}

/// Writes the lines as LRC, with word times when the model gave them.
fn to_lrc(lines: &[Vec<Word>], word_times: bool) -> Result<String> {
    let mut out = vec![MARK.to_string()];
    let mut before = String::new();
    let mut again = 0;
    for l in lines {
        // These characters mean something in LRC.
        let clean = |s: &str| s.replace(['<', '>', '[', ']'], "");
        let text = clean(&text_of(l)).trim().to_string();
        if is_noise(&text_of(l)) || text.is_empty() {
            continue;
        }
        // A model that got stuck writes the same line forever.
        again = if text == before { again + 1 } else { 0 };
        if again >= 4 {
            continue;
        }
        let start = stamp(l[0].start);
        // Languages without spaces come as one long word.
        let spaced = l.len() > 1 || text.chars().count() < 12;
        if word_times && spaced {
            let words: Vec<String> = l
                .iter()
                .map(|w| {
                    let end = w.end.max(w.start + 0.05);
                    format!("<{},{}>{}", stamp(w.start), stamp(end), clean(&w.text))
                })
                .collect();
            out.push(format!("[{start}]{}", words.join(" ")));
        } else {
            out.push(format!("[{start}]{text}"));
        }
        before = text;
    }
    if out.len() == 1 {
        return Err(NoWords.into());
    }
    Ok(out.join("\n"))
}

// ---------- Whisper in Melody ----------

/// Turns samples into lyrics with a downloaded model. Takes a while; run it on a
/// blocking thread. `progress` gets percent.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn whisper(
    dir: &Path,
    id: &str,
    language: &str,
    use_gpu: bool,
    samples: &[f32],
    progress: impl Fn(i32) + 'static,
) -> Result<String> {
    #[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
    if !(std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma")) {
        bail!("This computer's processor is too old for the built-in model. Use Ollama instead.");
    }
    let path = dir.join(model(id)?.file);
    if !path.is_file() {
        bail!("Download the speech model in Settings → Lyrics first");
    }
    let progress = std::rc::Rc::new(progress);
    if let Some(card) = use_gpu.then(|| crate::gpu::pick(dir)).flatten() {
        let told = progress.clone();
        let made = {
            let _in_use = crate::gpu::InUse::new(dir)?;
            whisper_file(&path, language, Some(card), samples, move |p| told(p))
        };
        match made {
            // Too little memory on the card, for example.
            Err(e) if !stopped() && !e.is::<NoWords>() => {
                eprintln!("the graphics card couldn't write the lyrics: {e:#}");
                progress(0);
            }
            made => return made,
        }
    }
    whisper_file(&path, language, None, samples, move |p| progress(p))
}

#[cfg(any(target_os = "android", target_os = "ios"))]
pub fn whisper(
    _: &Path,
    _: &str,
    _: &str,
    _: bool,
    _: &[f32],
    _: impl Fn(i32) + 'static,
) -> Result<String> {
    bail!("On phones, lyrics can be made with Ollama on your computer")
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn whisper_file(
    path: &Path,
    language: &str,
    card: Option<i32>,
    samples: &[f32],
    progress: impl Fn(i32) + 'static,
) -> Result<String> {
    use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};
    unsafe extern "C" fn abort(_: *mut std::ffi::c_void) -> bool {
        stopped()
    }
    static LOGS: std::sync::Once = std::sync::Once::new();
    LOGS.call_once(whisper_rs::install_logging_hooks);

    let mut params = WhisperContextParameters::default();
    params.use_gpu(card.is_some()).gpu_device(card.unwrap_or(0));
    let ctx = WhisperContext::new_with_params(path, params)
        .context("The speech model couldn't be opened. Delete it and download it again.")?;
    let mut state = ctx.create_state()?;
    if stopped() {
        bail!("Stopped");
    }
    let mut p = FullParams::new(SamplingStrategy::BeamSearch {
        beam_size: 5,
        patience: -1.0,
    });
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let threads = (cores / 2).clamp(2, 8);
    p.set_n_threads(threads as i32);
    // Songs often start without singing, so the language is heard a third of the way in.
    let heard = if language.is_empty() {
        let from = samples.len() / 3;
        let part = &samples[from..samples.len().min(from + 30 * RATE)];
        state
            .pcm_to_mel(part, threads)
            .and_then(|_| state.lang_detect(0, threads))
            .ok()
            .and_then(|(id, _)| whisper_rs::get_lang_str(id))
    } else {
        Some(language)
    };
    if stopped() {
        bail!("Stopped");
    }
    p.set_language(Some(heard.unwrap_or("auto")));
    p.set_token_timestamps(true);
    // Text carried over from before makes the model repeat itself in songs.
    p.set_no_context(true);
    p.set_suppress_nst(true);
    p.set_print_progress(false);
    p.set_print_realtime(false);
    p.set_print_timestamps(false);
    p.set_print_special(false);
    p.set_progress_callback_safe(progress);
    // SAFETY: `abort` only reads a static and ignores its argument.
    unsafe { p.set_abort_callback(Some(abort)) };
    let r = state.full(p, samples);
    if stopped() {
        bail!("Stopped");
    }
    r.context("The speech model couldn't read this song")?;

    let end_of_text = ctx.token_eot();
    let mut lines = Vec::new();
    for segment in state.as_iter() {
        let tokens = (0..segment.n_tokens()).filter_map(|i| segment.get_token(i));
        let tokens = tokens.filter(|t| t.token_id() < end_of_text);
        let pieces: Vec<(Vec<u8>, f64, f64)> = tokens
            .filter_map(|t| {
                let d = t.token_data();
                let bytes = t.to_bytes().ok()?.to_vec();
                Some((bytes, d.t0 as f64 / 100.0, d.t1 as f64 / 100.0))
            })
            .collect();
        lines.extend(split_lines(words_of(&pieces)));
    }
    to_lrc(&join_strays(lines), true)
}

/// Joins a model's tokens into words. Tokens can hold a part of a word or even of one
/// letter; a new word starts with a space.
fn words_of(pieces: &[(Vec<u8>, f64, f64)]) -> Vec<Word> {
    let mut out: Vec<(Vec<u8>, f64, f64)> = Vec::new();
    for (bytes, start, end) in pieces {
        match out.last_mut() {
            Some(w) if bytes.first() != Some(&b' ') => {
                w.0.extend(bytes);
                w.2 = end.max(w.2);
            }
            _ => out.push((bytes.clone(), *start, *end)),
        }
    }
    // The first word is given all of the music before it.
    if let Some(w) = out.first_mut().filter(|w| w.2 - w.1 > 3.0) {
        w.1 = w.2 - 0.8;
    }
    out.into_iter()
        .map(|(b, start, end)| Word {
            text: String::from_utf8_lossy(&b)
                .replace('\u{fffd}', "")
                .trim()
                .to_string(),
            start,
            end,
        })
        .filter(|w| !w.text.is_empty())
        .collect()
}

// ---------- Ollama ----------

/// "localhost:11434/" and the like as a base address.
fn ollama_base(address: &str) -> Result<String> {
    let a = address.trim().trim_end_matches('/');
    let a = if a.is_empty() { "localhost:11434" } else { a };
    let a = if a.contains("://") {
        a.to_string()
    } else {
        format!("http://{a}")
    };
    let u = url::Url::parse(&a).map_err(|_| anyhow!("That isn't an Ollama address"))?;
    if !matches!(u.scheme(), "http" | "https") {
        bail!("The Ollama address must start with http:// or https://");
    }
    Ok(a)
}

fn no_ollama(base: &str) -> anyhow::Error {
    anyhow!("Ollama doesn't answer at {base}. Is it running?")
}

#[derive(Serialize, Debug, PartialEq)]
pub struct OllamaModel {
    pub name: String,
    /// Whether Ollama says the model can listen.
    pub audio: bool,
}

/// The models installed in Ollama, the ones that can listen first.
pub async fn ollama_models(http: &reqwest::Client, address: &str) -> Result<Vec<OllamaModel>> {
    #[derive(Deserialize)]
    struct Tags {
        models: Vec<Tag>,
    }
    #[derive(Deserialize)]
    struct Tag {
        name: String,
    }
    #[derive(Deserialize, Default)]
    struct Show {
        #[serde(default)]
        capabilities: Vec<String>,
    }
    let base = ollama_base(address)?;
    let wait = Duration::from_secs(8);
    let tags: Tags = http
        .get(format!("{base}/api/tags"))
        .timeout(wait)
        .send()
        .await
        .map_err(|_| no_ollama(&base))?
        .error_for_status()?
        .json()
        .await
        .context("That address isn't Ollama")?;
    let mut out = Vec::new();
    for t in tags.models {
        let show = http
            .post(format!("{base}/api/show"))
            .timeout(wait)
            .json(&serde_json::json!({ "model": t.name }))
            .send()
            .await;
        let show: Show = match show {
            Ok(r) => r.json().await.unwrap_or_default(),
            Err(_) => Show::default(),
        };
        out.push(OllamaModel {
            audio: show.capabilities.iter().any(|c| c == "audio"),
            name: t.name,
        });
    }
    out.sort_by_key(|m| !m.audio);
    Ok(out)
}

fn loudness(s: &[f32]) -> f32 {
    (s.iter().map(|x| x * x).sum::<f32>() / s.len().max(1) as f32).sqrt()
}

/// Cuts a song into pieces of 6 to 14 seconds at its quietest moments, as (from, to) in
/// samples. Ollama gives one time per piece, so short ones keep the lyrics in step.
fn pieces(samples: &[f32]) -> Vec<(usize, usize)> {
    const STEP: usize = RATE / 10;
    let mut out = Vec::new();
    let mut from = 0;
    while samples.len() - from > 14 * RATE {
        let cut = (from + 6 * RATE..from + 14 * RATE)
            .step_by(STEP)
            .min_by(|a, b| {
                let at = |i: usize| loudness(&samples[i..i + STEP]);
                at(*a).total_cmp(&at(*b))
            })
            .unwrap_or(from + 14 * RATE)
            + STEP / 2;
        out.push((from, cut));
        from = cut;
    }
    if from < samples.len() {
        out.push((from, samples.len()));
    }
    out
}

fn wav(samples: &[f32]) -> Vec<u8> {
    let data = samples.len() as u32 * 2;
    let rate = RATE as u32;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend(b"RIFF");
    out.extend((36 + data).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    // PCM, one channel, 16 bits.
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * 2).to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(data.to_le_bytes());
    for s in samples {
        out.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    out
}

/// Spreads a piece's text over its time by the length of the words.
fn spread(text: &str, from: f64, to: f64) -> Vec<Word> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let all: usize = words.iter().map(|w| w.chars().count() + 1).sum();
    let mut at = from;
    words
        .into_iter()
        .map(|w| {
            let start = at;
            at += (to - from) * (w.chars().count() + 1) as f64 / all as f64;
            Word {
                text: w.into(),
                start,
                end: at,
            }
        })
        .collect()
}

/// Turns samples into lyrics with a model in Ollama. `progress` gets percent.
pub async fn ollama(
    http: &reqwest::Client,
    address: &str,
    model: &str,
    language: &str,
    samples: &[f32],
    progress: impl Fn(i32),
) -> Result<String> {
    if model.is_empty() {
        bail!("Pick an Ollama model in Settings → Lyrics first");
    }
    let base = ollama_base(address)?;
    let cuts = pieces(samples);
    let total = cuts.len();
    let mut lines = Vec::new();
    for (i, (a, b)) in cuts.into_iter().enumerate() {
        if stopped() {
            bail!("Stopped");
        }
        progress((i * 100 / total) as i32);
        let part = &samples[a..b];
        if loudness(part) < 0.003 {
            continue;
        }
        let file = reqwest::multipart::Part::bytes(wav(part))
            .file_name("song.wav")
            .mime_str("audio/wav")?;
        let mut form = reqwest::multipart::Form::new()
            .text("model", model.to_string())
            .text("response_format", "json")
            .part("file", file);
        if !language.is_empty() {
            form = form.text("language", language.to_string());
        }
        let answer = http
            .post(format!("{base}/v1/audio/transcriptions"))
            // The first piece waits for Ollama to load the model.
            .timeout(Duration::from_secs(300))
            .multipart(form)
            .send();
        let stop = async {
            while !stopped() {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        };
        // Hanging up makes Ollama stop as well.
        let r = tokio::select! {
            r = answer => r,
            _ = stop => bail!("Stopped"),
        }
        .map_err(|e| match e.is_timeout() {
            true => anyhow!("Ollama took too long. Try a smaller model."),
            false => no_ollama(&base),
        })?;
        let status = r.status();
        let body: serde_json::Value = r.json().await.unwrap_or_default();
        if !status.is_success() {
            let why = body["error"]["message"].as_str().or(body["error"].as_str());
            bail!(match (why, status.as_u16()) {
                (Some(w), _) => format!("Ollama: {w}"),
                (None, 404) => "This Ollama is too old to listen to audio. Update it.".into(),
                (None, s) => format!("Ollama answered {s}"),
            });
        }
        let text = body["text"].as_str().unwrap_or("");
        let text: Vec<&str> = text.lines().filter(|l| !is_noise(l)).collect();
        let (from, to) = (a as f64 / RATE as f64, b as f64 / RATE as f64);
        lines.extend(split_lines(spread(&text.join(" "), from, to)));
    }
    if stopped() {
        bail!("Stopped");
    }
    to_lrc(&lines, false)
}

#[derive(Deserialize)]
pub struct Job {
    pub track: String,
    /// "melody" or "ollama".
    pub engine: String,
    pub model: String,
    #[serde(default)]
    pub address: String,
    /// "en", "ar"… or empty to let the model tell.
    #[serde(default)]
    pub language: String,
    /// Whether the built-in model may use the graphics card.
    #[serde(default)]
    pub gpu: bool,
    /// Only listen: the result times other lyrics and isn't saved.
    #[serde(default)]
    pub draft: bool,
    /// Counts up with every job, to stop the right one.
    pub number: u64,
}

/// Runs a job, one at a time, and returns the lyrics as LRC.
pub async fn run(
    http: &reqwest::Client,
    dir: PathBuf,
    job: &Job,
    samples: Vec<f32>,
    progress: impl Fn(i32) + Send + 'static,
) -> Result<String> {
    static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    // A stopped job needs a moment to end: a model can't be interrupted within a step.
    let _one = ONE.lock().await;
    CURRENT.store(job.number, Ordering::Relaxed);
    if stopped() {
        bail!("Stopped");
    }
    let progress = move |percent| {
        if !stopped() {
            progress(percent);
        }
    };
    if samples.len() < RATE {
        bail!("This song's audio couldn't be read");
    }
    if job.engine == "ollama" {
        return ollama(
            http,
            &job.address,
            &job.model,
            &job.language,
            &samples,
            progress,
        )
        .await;
    }
    let (id, language) = (job.model.clone(), job.language.clone());
    let gpu = job.gpu;
    tokio::task::spawn_blocking(move || whisper(&dir, &id, &language, gpu, &samples, progress))
        .await?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(text: &str, start: f64, end: f64) -> Word {
        Word {
            text: text.into(),
            start,
            end,
        }
    }

    #[test]
    fn tokens_become_words() {
        // "حب" cut in the middle of a letter.
        let b = "حب".as_bytes();
        let pieces = vec![
            (b" Hel".to_vec(), 1.0, 1.2),
            (b"lo".to_vec(), 1.2, 1.5),
            ([b" ", &b[..1]].concat(), 1.6, 1.7),
            (b[1..].to_vec(), 1.7, 2.0),
        ];
        assert_eq!(words_of(&pieces), [w("Hello", 1.0, 1.5), w("حب", 1.6, 2.0)]);
    }

    #[test]
    fn an_intro_is_not_part_of_the_first_word() {
        let pieces = [(b" And".to_vec(), 0.0, 12.5), (b" so".to_vec(), 12.6, 12.9)];
        assert!((words_of(&pieces)[0].start - 11.7).abs() < 0.01);
        let lines = vec![
            vec![w("ask", 1.0, 1.3)],
            vec![w("what", 1.4, 1.6), w("now", 1.6, 2.0)],
        ];
        assert_eq!(join_strays(lines).len(), 1);
    }

    #[test]
    fn writes_lines_with_word_times() {
        let lines = split_lines(vec![
            w("Hello", 1.0, 1.5),
            w("you", 1.5, 2.0),
            w("Bye", 4.0, 4.5),
        ]);
        assert_eq!(
            to_lrc(&lines, true).unwrap(),
            format!("{MARK}\n[00:01.00]<00:01.00,00:01.50>Hello <00:01.50,00:02.00>you\n[00:04.00]<00:04.00,00:04.50>Bye")
        );
        assert!(to_lrc(&lines, false)
            .unwrap()
            .contains("[00:01.00]Hello you"));
        assert_eq!(stamp(61.999), "01:02.00");
    }

    #[test]
    fn leaves_out_what_nobody_sang() {
        for n in ["[Music]", "(upbeat music)", "♪ ♪", "Thanks for watching!"] {
            assert!(is_noise(n), "{n}");
        }
        assert!(!is_noise("Oh (oh) yeah"));
        assert!(to_lrc(&[vec![w("[Music]", 0.0, 9.0)]], true).is_err());
        let stuck: Vec<_> = (0..20)
            .map(|i| vec![w("la", i as f64, i as f64 + 0.5)])
            .collect();
        assert_eq!(to_lrc(&stuck, true).unwrap().lines().count(), 5);
    }

    #[test]
    fn cuts_songs_at_quiet_moments() {
        let mut s = vec![0.5f32; 30 * RATE];
        s[10 * RATE..10 * RATE + RATE / 5].fill(0.0);
        let p = pieces(&s);
        assert!((p[0].1 as f64 / RATE as f64 - 10.0).abs() < 0.3);
        assert_eq!(p.last().unwrap().1, s.len());
        assert!(p.windows(2).all(|x| x[0].1 == x[1].0));
    }

    #[test]
    fn ollama_addresses() {
        assert_eq!(ollama_base("").unwrap(), "http://localhost:11434");
        assert_eq!(
            ollama_base("10.0.0.5:11434/").unwrap(),
            "http://10.0.0.5:11434"
        );
        assert!(ollama_base("file:///etc").is_err());
    }

    /// A stand-in for Ollama that hears "one two" in every piece.
    #[tokio::test]
    async fn asks_ollama() {
        use axum::{routing, Json, Router};
        use serde_json::json;
        let app = Router::new()
            .route(
                "/api/tags",
                routing::get(|| async { Json(json!({"models":[{"name":"llama"},{"name":"gemma4:e2b"}]})) }),
            )
            .route(
                "/api/show",
                routing::post(|Json(v): Json<serde_json::Value>| async move {
                    let audio = v["model"] == "gemma4:e2b";
                    Json(json!({"capabilities": if audio { vec!["completion", "audio"] } else { vec!["completion"] }}))
                }),
            )
            .route(
                "/v1/audio/transcriptions",
                routing::post(|body: axum::body::Bytes| async move {
                    let has = |s: &[u8]| body.windows(s.len()).any(|w| w == s);
                    if has(b"slow") {
                        tokio::time::sleep(Duration::from_secs(60)).await;
                    }
                    let ok = has(b"RIFF") && has(b"gemma4:e2b") && has(b"name=\"language\"");
                    Json(json!({ "text": if ok { "one two\n[Music]" } else { "bad request" } }))
                }),
            )
            .layer(axum::extract::DefaultBodyLimit::disable());
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = l.local_addr().unwrap().to_string();
        tokio::spawn(async move { axum::serve(l, app).await });
        let http = reqwest::Client::new();
        let m = ollama_models(&http, &address).await.unwrap();
        assert!(m[0].audio && m[0].name == "gemma4:e2b" && !m[1].audio);
        let s = vec![0.3f32; 20 * RATE];
        let t = ollama(&http, &address, "gemma4:e2b", "en", &s, |_| {})
            .await
            .unwrap();
        assert_eq!(
            t.lines().filter(|l| l.ends_with("]one two")).count(),
            2,
            "{t}"
        );

        // Stopping ends a job in the middle of a request, and one still waiting for its
        // turn, but not the one after them.
        let job = |model: &str, number| {
            let v = json!({"track": "t", "engine": "ollama", "model": model,
                "address": address, "language": "en", "number": number});
            serde_json::from_value::<Job>(v).unwrap()
        };
        let (a, b, c) = (job("slow", 10), job("slow", 11), job("gemma4:e2b", 12));
        let go = |j| run(&http, PathBuf::new(), j, s.clone(), |_| {});
        let at = std::time::Instant::now();
        let (a, b, c, _) = tokio::join!(go(&a), go(&b), go(&c), async {
            tokio::time::sleep(Duration::from_millis(300)).await;
            stop(11);
        });
        assert_eq!(a.unwrap_err().to_string(), "Stopped");
        assert_eq!(b.unwrap_err().to_string(), "Stopped");
        assert!(c.unwrap().contains("one two"));
        assert!(at.elapsed() < Duration::from_secs(5));
    }

    /// MELODY_TEST_WHISPER=model.bin MELODY_TEST_PCM=song.f32 cargo test -- --ignored hears
    #[test]
    #[ignore]
    fn hears() {
        let var = |k| std::env::var(k).unwrap();
        let pcm: Vec<f32> = std::fs::read(var("MELODY_TEST_PCM"))
            .unwrap()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        let dir = std::env::temp_dir().join("melody-gpu-live");
        println!("{:?}", crate::gpu::info(&dir));
        for card in [crate::gpu::pick(&dir), None] {
            let at = std::time::Instant::now();
            let model = var("MELODY_TEST_WHISPER");
            let t = whisper_file(Path::new(&model), "", card, &pcm, |_| {});
            println!("card {card:?}, {:.1?}\n{}", at.elapsed(), t.unwrap());
        }
    }
}
