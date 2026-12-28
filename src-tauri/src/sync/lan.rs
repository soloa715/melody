//! Syncing over the home network.
//!
//! * Devices announce themselves with a small UDP broadcast on port [`PORT`] and answer
//!   each other directly, so each one learns the others' addresses.
//! * Pairing: one device shows a six-digit code for five minutes; the other sends it
//!   back with `POST /pair` and both keep a shared random key from then on.
//! * Every request after that carries the key. `POST /exchange` swaps library docs (only
//!   when they changed) and what each device is playing; `/play`, `/now` and `/control`
//!   hand playback over and control the other device.
//! * What plays shows on the other devices at once: each device keeps a `POST /watch`
//!   open to the others, answered when something changes, and sends its own changes with
//!   `POST /state` to devices that aren't watching. One direction is enough for both the
//!   news and the controls, so a computer whose firewall blocks incoming connections
//!   still works: commands for it wait in a mailbox its next `/watch` answer carries.
//! * One device can be the main one, which shares its songs: another device that chose it
//!   asks for its files with `/files` and plays everything through its `/song`.

use super::{build, localize, merge, Doc, NowPlaying, MAIN};
use crate::db::Track;
use crate::db::{now, Db};
use axum::{
    extract::{ConnectInfo, DefaultBodyLimit, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

pub const PORT: u16 = 48766;
const HELLO_EVERY: Duration = Duration::from_secs(5);
const SYNC_EVERY: Duration = Duration::from_secs(15);
const CODE_LIFE: Duration = Duration::from_secs(300);
/// A device not heard from for this long counts as away.
const AWAY: Duration = Duration::from_secs(40);
/// How long a `/watch` stays open without news.
const WATCH: Duration = Duration::from_secs(20);
/// Commands not picked up by then are dropped, so nothing happens out of the blue.
const MAIL_LIFE: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Peer {
    pub id: String,
    pub name: String,
    pub secret: String,
    /// Last known "ip:port".
    #[serde(default)]
    pub addr: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Hello {
    melody: String,
    id: String,
    name: String,
    port: u16,
    #[serde(default)]
    reply: bool,
}

#[derive(Debug, Clone)]
struct Seen {
    name: String,
    addr: String,
    at: Instant,
}

#[derive(Debug, Clone, Serialize)]
pub struct PeerStatus {
    pub id: String,
    pub name: String,
    pub online: bool,
    pub last_sync: Option<i64>,
    pub error: Option<String>,
    pub now: Option<NowPlaying>,
    /// It lets other devices play its songs.
    pub shares: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Nearby {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Status {
    pub enabled: bool,
    pub id: String,
    pub name: String,
    /// This is the main device: others may play its songs.
    pub sharing: bool,
    /// The main device this one plays from.
    pub main: Option<String>,
    pub code: Option<String>,
    pub code_seconds: u64,
    pub peers: Vec<PeerStatus>,
    pub nearby: Vec<Nearby>,
}

#[derive(Default)]
struct PeerState {
    last_sync: Option<i64>,
    error: Option<String>,
    now: Option<NowPlaying>,
    /// Which state of the peer `now` is, and when it arrived.
    rev: u64,
    now_at: Option<Instant>,
    /// Fingerprint of the queue as the peer sent it.
    queue: String,
    /// When anything last came from the peer.
    alive: Option<Instant>,
    /// Open `/watch` requests from the peer.
    watching: usize,
    /// The last request to the peer didn't get through.
    unreachable: bool,
    /// Commands for the peer's next `/watch`.
    mail: Vec<(Instant, Command)>,
    /// Digest of the doc last delivered to this peer.
    sent: Option<String>,
    /// Digest of the peer's doc last merged here.
    got: Option<String>,
    shares: bool,
    /// Digest of the peer's files last taken over here.
    files: Option<String>,
}

/// What's playing here.
struct Mine {
    now: Option<NowPlaying>,
    set: Instant,
}

/// A button press for another device.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Control {
    pub c: String,
    /// Volume (0 to 1), position in seconds, or place in the queue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v: Option<f64>,
    /// Second place in the queue, for `move`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
    /// Title of the queue song meant, in case the queue just changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Songs to queue, for `add` and `add-next`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tracks: Vec<Track>,
}

impl Control {
    fn valid(&self) -> bool {
        let number = self.v.is_some_and(|v| v.is_finite() && v >= 0.0);
        match self.c.as_str() {
            "toggle" | "play" | "pause" | "next" | "prev" | "mute" | "shuffle" | "repeat"
            | "clear" => true,
            "volume" => number && self.v <= Some(1.0),
            "seek" | "jump" | "remove" => number,
            "move" => number && self.to.is_some_and(|v| v.is_finite() && v >= 0.0),
            "add" | "add-next" => !self.tracks.is_empty(),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Command {
    Control(Control),
    Play(NowPlaying),
}

#[derive(Serialize, Deserialize)]
struct StateReq {
    rev: u64,
    now: Option<NowPlaying>,
}

#[derive(Serialize, Deserialize)]
struct WatchReq {
    /// The state this device already has.
    have: u64,
    /// Fingerprint of the queue it already has.
    queue: String,
}

#[derive(Serialize, Deserialize)]
struct WatchRes {
    rev: u64,
    now: Option<NowPlaying>,
    /// `now` came without its queue, which the asking device has.
    same_queue: bool,
    #[serde(default)]
    mail: Vec<Command>,
}

pub struct Lan {
    db: Arc<Mutex<Db>>,
    app: Option<AppHandle>,
    http: reqwest::Client,
    pub id: String,
    name: Mutex<String>,
    port: Mutex<u16>,
    enabled: Mutex<bool>,
    sharing: Mutex<bool>,
    main: Mutex<Option<String>>,
    seen: Mutex<HashMap<String, Seen>>,
    code: Mutex<Option<(String, Instant, u32)>>,
    mine: Mutex<Mine>,
    /// Counts changes of `mine`. Starts at the clock, so it only grows across restarts.
    rev: tokio::sync::watch::Sender<u64>,
    state: Mutex<HashMap<String, PeerState>>,
    poke: tokio::sync::Notify,
}

#[derive(Serialize, Deserialize)]
struct PairReq {
    code: String,
    id: String,
    name: String,
    port: u16,
}

#[derive(Serialize, Deserialize)]
struct PairRes {
    id: String,
    name: String,
    secret: String,
}

#[derive(Serialize, Deserialize)]
struct ExchangeReq {
    name: String,
    port: u16,
    /// Left out when the peer already has this doc.
    doc: Option<Doc>,
    /// Digest of the peer's doc that this device already has.
    have: Option<String>,
    now: Option<NowPlaying>,
    #[serde(default)]
    rev: u64,
    #[serde(default)]
    shares: bool,
    /// Google Drive sign-in to share, so it's set up on one device only.
    #[serde(default)]
    drive: Option<super::drive::Account>,
}

#[derive(Serialize, Deserialize)]
struct ExchangeRes {
    name: String,
    doc: Option<Doc>,
    digest: String,
    now: Option<NowPlaying>,
    #[serde(default)]
    rev: u64,
    #[serde(default)]
    shares: bool,
    #[serde(default)]
    drive: Option<super::drive::Account>,
}

#[derive(Serialize, Deserialize)]
struct FilesReq {
    /// Digest of the list the asking device already has.
    have: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct FilesRes {
    digest: String,
    /// Left out when the asking device has this list.
    tracks: Option<Vec<Track>>,
}

#[derive(Deserialize)]
struct SongReq {
    uri: String,
    /// Names one loading of a song; see `server::Pin`.
    n: Option<String>,
}

fn random_secret() -> String {
    super::lan_random(40)
}

fn peers(db: &Db) -> Vec<Peer> {
    db.kv_get("sync_peers")
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_peers(db: &Db, list: &[Peer]) {
    let _ = db.kv_set(
        "sync_peers",
        &serde_json::to_string(list).unwrap_or_default(),
    );
}

impl Lan {
    pub fn new(db: Arc<Mutex<Db>>, app: Option<AppHandle>, http: reqwest::Client) -> Arc<Self> {
        let (id, name, enabled, sharing, main) = {
            let d = db.lock().unwrap();
            let (id, name) = super::identity(&d).unwrap_or_default();
            let enabled = d.kv_get("sync_lan").ok().flatten().as_deref() != Some("0");
            let sharing = d.kv_get("share_songs").ok().flatten().as_deref() == Some("1");
            let main = d.kv_get("main_device").ok().flatten();
            (id, name, enabled, sharing, main)
        };
        Arc::new(Self {
            db,
            app,
            http,
            id,
            name: Mutex::new(name),
            port: Mutex::new(0),
            enabled: Mutex::new(enabled),
            sharing: Mutex::new(sharing),
            main: Mutex::new(main),
            seen: Default::default(),
            code: Default::default(),
            mine: Mutex::new(Mine {
                now: None,
                set: Instant::now(),
            }),
            rev: tokio::sync::watch::channel(now().max(1) as u64 * 1000).0,
            state: Default::default(),
            poke: tokio::sync::Notify::new(),
        })
    }

    fn peers(&self) -> Vec<Peer> {
        peers(&self.db.lock().unwrap())
    }

    fn peer(&self, id: &str) -> Option<Peer> {
        self.peers().into_iter().find(|p| p.id == id)
    }

    fn update_peer(&self, p: Peer) {
        let db = self.db.lock().unwrap();
        let mut list = peers(&db);
        list.retain(|x| x.id != p.id);
        list.push(p);
        save_peers(&db, &list);
    }

    fn enabled(&self) -> bool {
        *self.enabled.lock().unwrap()
    }

    pub fn set_enabled(&self, on: bool) {
        *self.enabled.lock().unwrap() = on;
        let _ = self
            .db
            .lock()
            .unwrap()
            .kv_set("sync_lan", if on { "1" } else { "0" });
        self.poke.notify_one();
    }

    pub fn set_name(&self, name: &str) {
        let name = name.trim();
        *self.name.lock().unwrap() = if name.is_empty() {
            super::default_name()
        } else {
            name.to_string()
        };
        let _ = self.db.lock().unwrap().kv_set("device_name", name);
    }

    /// Keeps what's playing here, and tells the other devices when it changed.
    pub fn set_now(&self, next: Option<NowPlaying>) {
        let next = next.map(|mut n| {
            n.at = now();
            n
        });
        let changed = {
            let mut m = self.mine.lock().unwrap();
            let before = m.now.take().map(|n| n.later(m.set.elapsed()));
            let changed = match (&before, &next) {
                (Some(a), Some(b)) => a.differs(b),
                (a, b) => a.is_some() != b.is_some(),
            };
            *m = Mine {
                now: next,
                set: Instant::now(),
            };
            changed
        };
        if changed {
            self.rev.send_modify(|r| *r += 1);
        }
    }

    /// What's playing here at this moment.
    pub fn now(&self) -> Option<NowPlaying> {
        let m = self.mine.lock().unwrap();
        m.now.clone().map(|n| n.later(m.set.elapsed()))
    }

    /// Takes in what a peer says it's playing. `same_queue`: it left the queue out
    /// because this device has it.
    fn heard(&self, peer: &str, rev: u64, now: Option<NowPlaying>, same_queue: bool) {
        let key = now.as_ref().map(NowPlaying::queue_key).unwrap_or_default();
        let known = {
            let mut st = self.state.lock().unwrap();
            let s = st.entry(peer.to_string()).or_default();
            s.alive = Some(Instant::now());
            // News can arrive twice, or late (rev 0: a version that doesn't count).
            if rev != 0 && rev <= s.rev {
                return;
            }
            same_queue || s.queue == key
        };
        let mut now = now;
        if let (Some(n), false) = (&mut now, known) {
            localize(&self.db.lock().unwrap(), &mut n.queue);
        }
        {
            let mut st = self.state.lock().unwrap();
            let s = st.entry(peer.to_string()).or_default();
            if let (Some(n), true) = (&mut now, known) {
                n.queue = s.now.take().map(|n| n.queue).unwrap_or_default();
            } else {
                s.queue = key;
            }
            s.now = now;
            s.rev = rev;
            s.now_at = Some(Instant::now());
        }
        self.emit("sync-now", ());
    }

    /// Asks for a sync with every device right away (after a change here).
    pub fn sync_soon(&self) {
        self.poke.notify_one();
    }

    /// Starts showing a pairing code and returns it.
    pub fn new_code(&self) -> String {
        use rand::Rng;
        let code = format!("{:06}", rand::thread_rng().gen_range(0..1_000_000));
        *self.code.lock().unwrap() = Some((code.clone(), Instant::now(), 0));
        code
    }

    pub fn status(&self) -> Status {
        let seen = self.seen.lock().unwrap().clone();
        let state = self.state.lock().unwrap();
        let list = self.peers();
        let code = self
            .code
            .lock()
            .unwrap()
            .clone()
            .filter(|(_, at, _)| at.elapsed() < CODE_LIFE);
        Status {
            enabled: self.enabled(),
            id: self.id.clone(),
            name: self.name.lock().unwrap().clone(),
            sharing: self.sharing(),
            main: self.main_id(),
            code_seconds: code
                .as_ref()
                .map(|(_, at, _)| (CODE_LIFE - at.elapsed()).as_secs())
                .unwrap_or(0),
            code: code.map(|c| c.0),
            peers: list
                .iter()
                .map(|p| {
                    let s = state.get(&p.id);
                    PeerStatus {
                        id: p.id.clone(),
                        name: p.name.clone(),
                        online: seen.get(&p.id).is_some_and(|s| s.at.elapsed() < AWAY)
                            || s.and_then(|s| s.alive).is_some_and(|t| t.elapsed() < AWAY),
                        last_sync: s.and_then(|s| s.last_sync),
                        error: s.and_then(|s| s.error.clone()),
                        shares: s.is_some_and(|s| s.shares),
                        now: s
                            .filter(|s| s.alive.is_some_and(|t| t.elapsed() < AWAY))
                            .and_then(|s| {
                                let by = s.now_at.map(|t| t.elapsed()).unwrap_or_default();
                                s.now.clone().map(|n| n.later(by))
                            }),
                    }
                })
                .collect(),
            nearby: seen
                .iter()
                .filter(|(id, s)| s.at.elapsed() < AWAY && !list.iter().any(|p| &p.id == *id))
                .map(|(id, s)| Nearby {
                    id: id.clone(),
                    name: s.name.clone(),
                })
                .collect(),
        }
    }

    fn addr_of(&self, p: &Peer) -> Option<String> {
        self.seen
            .lock()
            .unwrap()
            .get(&p.id)
            .map(|s| s.addr.clone())
            .or_else(|| p.addr.clone())
    }

    fn emit<S: Serialize + Clone>(&self, event: &str, payload: S) {
        if let Some(app) = &self.app {
            let _ = app.emit(event, payload);
        }
    }

    async fn build_doc(&self) -> anyhow::Result<Doc> {
        let db = self.db.clone();
        let now = self.now();
        tokio::task::spawn_blocking(move || build(&db.lock().unwrap(), now)).await?
    }

    async fn merge_doc(&self, doc: Doc) -> anyhow::Result<()> {
        let db = self.db.clone();
        let ch =
            tokio::task::spawn_blocking(move || merge(&mut db.lock().unwrap(), &doc)).await??;
        if ch.any() {
            log::info!("sync: {ch:?}");
            self.emit("library-synced", ch);
            // Other devices hear about it too.
            self.poke.notify_one();
        }
        Ok(())
    }

    // ---------- pairing ----------

    /// Pairs with a nearby device using the code it shows.
    pub async fn pair(&self, peer_id: &str, code: &str) -> anyhow::Result<String> {
        let addr = self
            .seen
            .lock()
            .unwrap()
            .get(peer_id)
            .map(|s| s.addr.clone())
            .ok_or_else(|| anyhow::anyhow!("That device isn't on this network any more"))?;
        let req = PairReq {
            code: code.trim().to_string(),
            id: self.id.clone(),
            name: self.name.lock().unwrap().clone(),
            port: *self.port.lock().unwrap(),
        };
        let r = self
            .http
            .post(format!("http://{addr}/pair"))
            .timeout(Duration::from_secs(10))
            .json(&req)
            .send()
            .await?;
        if r.status() == StatusCode::FORBIDDEN {
            anyhow::bail!("Wrong or expired code. Check the code on the other device.");
        }
        anyhow::ensure!(r.status().is_success(), "Pairing failed ({})", r.status());
        let res: PairRes = r.json().await?;
        self.update_peer(Peer {
            id: res.id,
            name: res.name.clone(),
            secret: res.secret,
            addr: Some(addr),
        });
        self.poke.notify_one();
        Ok(res.name)
    }

    pub async fn unpair(&self, peer_id: &str) {
        if let Some(p) = self.peer(peer_id) {
            if let Some(addr) = self.addr_of(&p) {
                let _ = self
                    .request(&p, &addr, "/unpair")
                    .timeout(Duration::from_secs(3))
                    .send()
                    .await;
            }
        }
        let db = self.db.lock().unwrap();
        let mut list = peers(&db);
        list.retain(|p| p.id != peer_id);
        save_peers(&db, &list);
        self.state.lock().unwrap().remove(peer_id);
        drop(db);
        if self.main_id().as_deref() == Some(peer_id) {
            self.set_main(None);
        }
    }

    fn request(&self, p: &Peer, addr: &str, path: &str) -> reqwest::RequestBuilder {
        self.http
            .post(format!("http://{addr}{path}"))
            .header("x-melody-device", &self.id)
            .bearer_auth(&p.secret)
    }

    // ---------- syncing ----------

    async fn exchange(&self, p: &Peer) -> anyhow::Result<()> {
        let addr = self
            .addr_of(p)
            .ok_or_else(|| anyhow::anyhow!("not seen on this network yet"))?;
        let doc = self.build_doc().await?;
        let digest = doc.digest();
        let (sent, have) = {
            let st = self.state.lock().unwrap();
            let s = st.get(&p.id);
            (
                s.and_then(|s| s.sent.clone()),
                s.and_then(|s| s.got.clone()),
            )
        };
        let req = ExchangeReq {
            name: self.name.lock().unwrap().clone(),
            port: *self.port.lock().unwrap(),
            rev: *self.rev.borrow(),
            shares: self.sharing(),
            now: self.now(),
            doc: (sent.as_deref() != Some(&digest)).then_some(doc),
            have,
            drive: super::drive::account(&self.db),
        };
        let r = self
            .request(p, &addr, "/exchange")
            .timeout(Duration::from_secs(60))
            .json(&req)
            .send()
            .await?;
        if r.status() == StatusCode::UNAUTHORIZED {
            anyhow::bail!("This device was removed on the other side. Pair again.");
        }
        anyhow::ensure!(r.status().is_success(), "sync failed ({})", r.status());
        let res: ExchangeRes = r.json().await?;
        if let Some(acc) = res.drive {
            super::drive::adopt(&self.db, acc);
        }
        if let Some(doc) = res.doc {
            self.merge_doc(doc).await?;
        }
        self.heard(&p.id, res.rev, res.now, false);
        {
            let mut st = self.state.lock().unwrap();
            let s = st.entry(p.id.clone()).or_default();
            s.sent = Some(digest);
            s.got = Some(res.digest);
            s.shares = res.shares;
            s.last_sync = Some(now());
            s.error = None;
        }
        if res.name != p.name || p.addr.as_deref() != Some(&addr) {
            self.update_peer(Peer {
                name: res.name,
                addr: Some(addr),
                ..p.clone()
            });
        }
        Ok(())
    }

    async fn sync_all(&self) {
        for p in self.peers() {
            if self.addr_of(&p).is_none() {
                continue;
            }
            if let Err(e) = self.exchange(&p).await {
                log::info!("sync with {}: {e}", p.name);
                let mut st = self.state.lock().unwrap();
                let s = st.entry(p.id.clone()).or_default();
                s.error = Some(e.to_string());
                // Send the whole doc next time.
                s.sent = None;
            } else if self.main_id().as_ref() == Some(&p.id) {
                if let Err(e) = self.take_files(&p).await {
                    log::info!("files of {}: {e}", p.name);
                }
            }
        }
    }

    /// Plays this queue on another device.
    pub async fn play_on(&self, peer_id: &str, now: NowPlaying) -> anyhow::Result<()> {
        self.command(peer_id, Command::Play(now)).await
    }

    /// Presses a button (play, volume, seek…) on another device.
    pub async fn control(&self, peer_id: &str, c: Control) -> anyhow::Result<()> {
        anyhow::ensure!(c.valid(), "Unknown command");
        self.command(peer_id, Command::Control(c)).await
    }

    /// Delivers a command: directly, or with the peer's open `/watch` when this device
    /// can't connect to it (a firewall on the computer, usually).
    async fn command(&self, peer_id: &str, cmd: Command) -> anyhow::Result<()> {
        let (p, addr) = self.reach(peer_id)?;
        let blocked = {
            let st = self.state.lock().unwrap();
            st.get(peer_id)
                .is_some_and(|s| s.unreachable && s.watching > 0)
        };
        if blocked {
            self.mail(peer_id, cmd);
            return Ok(());
        }
        let req = match &cmd {
            Command::Play(n) => self.request(&p, &addr, "/play").json(n),
            Command::Control(c) => self.request(&p, &addr, "/control").json(c),
        };
        match req.timeout(Duration::from_secs(4)).send().await {
            Ok(r) => {
                self.reached(peer_id, true);
                match r.status() {
                    s if s.is_success() => Ok(()),
                    StatusCode::UNAUTHORIZED => {
                        anyhow::bail!("{} no longer knows this device. Pair again.", p.name)
                    }
                    StatusCode::BAD_REQUEST => {
                        anyhow::bail!("{} needs the newest Melody for that", p.name)
                    }
                    s => anyhow::bail!("{} didn't answer ({s})", p.name),
                }
            }
            Err(e) => {
                self.reached(peer_id, false);
                let watching = {
                    let st = self.state.lock().unwrap();
                    st.get(peer_id).is_some_and(|s| s.watching > 0)
                };
                // Not after a timeout with a connection: it may have arrived.
                if watching && e.is_connect() {
                    self.mail(peer_id, cmd);
                    return Ok(());
                }
                log::info!("command for {}: {e}", p.name);
                anyhow::bail!("{} can't be reached right now", p.name)
            }
        }
    }

    fn reached(&self, peer_id: &str, yes: bool) {
        let mut st = self.state.lock().unwrap();
        st.entry(peer_id.to_string()).or_default().unreachable = !yes;
    }

    fn mail(&self, peer_id: &str, cmd: Command) {
        {
            let mut st = self.state.lock().unwrap();
            let s = st.entry(peer_id.to_string()).or_default();
            s.mail.push((Instant::now(), cmd));
        }
        // Wakes the open requests; the state itself is the same.
        self.rev.send_modify(|_| {});
    }

    /// Carries out a command from another device.
    fn run(&self, from: &str, cmd: Command) -> bool {
        match cmd {
            Command::Control(mut c) => {
                if !c.valid() {
                    return false;
                }
                localize(&self.db.lock().unwrap(), &mut c.tracks);
                self.emit("remote-command", c);
            }
            Command::Play(mut now) => {
                localize(&self.db.lock().unwrap(), &mut now.queue);
                self.emit("sync-play", serde_json::json!({ "from": from, "now": now }));
            }
        }
        true
    }

    /// What another device is playing right now, with a queue that plays here.
    pub async fn now_on(&self, peer_id: &str) -> anyhow::Result<Option<NowPlaying>> {
        let (p, addr) = self.reach(peer_id)?;
        let r = self
            .request(&p, &addr, "/now")
            .timeout(Duration::from_secs(4))
            .send()
            .await;
        let r = match r {
            Ok(r) => r,
            Err(e) => {
                // What it last told us will do.
                let known = self.status().peers.into_iter().find(|s| s.id == peer_id);
                return match known.and_then(|s| s.now) {
                    Some(n) => Ok(Some(n)),
                    None => Err(e.into()),
                };
            }
        };
        anyhow::ensure!(
            r.status().is_success(),
            "{} didn't answer ({})",
            p.name,
            r.status()
        );
        let mut now: Option<NowPlaying> = r.json().await?;
        if let Some(n) = &mut now {
            localize(&self.db.lock().unwrap(), &mut n.queue);
        }
        Ok(now)
    }

    // ---------- the main device and those that play from it ----------

    pub fn sharing(&self) -> bool {
        *self.sharing.lock().unwrap()
    }

    fn main_id(&self) -> Option<String> {
        self.main.lock().unwrap().clone()
    }

    /// Makes this the main device, whose songs the paired ones may play.
    pub fn set_sharing(&self, on: bool) {
        if on {
            // One that plays from another can't be the main one.
            self.set_main(None);
        }
        *self.sharing.lock().unwrap() = on;
        let db = self.db.lock().unwrap();
        let _ = db.kv_set("share_songs", if on { "1" } else { "" });
        drop(db);
        self.poke.notify_one();
    }

    /// Plays everything from this peer from now on, or by itself again.
    pub fn set_main(&self, peer_id: Option<String>) {
        let before = std::mem::replace(&mut *self.main.lock().unwrap(), peer_id.clone());
        if before == peer_id {
            return;
        }
        if peer_id.is_some() {
            *self.sharing.lock().unwrap() = false;
        }
        {
            let mut db = self.db.lock().unwrap();
            let _ = db.kv_set("main_device", peer_id.as_deref().unwrap_or(""));
            if peer_id.is_some() {
                let _ = db.kv_set("share_songs", "");
            }
            if let Err(e) = set_files(&mut db, &[]) {
                log::warn!("removing the main device's files: {e}");
            }
        }
        for s in self.state.lock().unwrap().values_mut() {
            s.files = None;
        }
        self.emit("library-synced", super::Changes::default());
        self.poke.notify_one();
    }

    /// Takes over the list of the main device's own files, so they show here too.
    async fn take_files(&self, p: &Peer) -> anyhow::Result<()> {
        let addr = self
            .addr_of(p)
            .ok_or_else(|| anyhow::anyhow!("no address"))?;
        let have = {
            let st = self.state.lock().unwrap();
            st.get(&p.id).and_then(|s| s.files.clone())
        };
        let r = self
            .request(p, &addr, "/files")
            .timeout(Duration::from_secs(60))
            .json(&FilesReq { have })
            .send()
            .await?;
        anyhow::ensure!(r.status().is_success(), "{}", r.status());
        let res: FilesRes = r.json().await?;
        let Some(mut tracks) = res.tracks else {
            return Ok(());
        };
        // Only names of its files, whatever it sends.
        tracks.retain(|t| t.source == MAIN && t.uri.starts_with("main://song/"));
        {
            let mut db = self.db.lock().unwrap();
            // Playing from it may have been switched off in the meantime.
            if self.main_id().as_ref() != Some(&p.id) {
                return Ok(());
            }
            set_files(&mut db, &tracks)?;
        }
        {
            let mut st = self.state.lock().unwrap();
            let s = st.entry(p.id.clone()).or_default();
            s.files = Some(res.digest);
            // Its playlists and likes may name these files: look at them again.
            s.got = None;
        }
        self.emit("library-synced", super::Changes::default());
        self.poke.notify_one();
        Ok(())
    }

    /// Where to get a song from the main device: its address and the headers it wants.
    /// None when this device plays by itself or the main one is away.
    pub fn main_song(&self, uri: &str, n: Option<&str>) -> Option<(String, Vec<(String, String)>)> {
        if !self.enabled() {
            return None;
        }
        let id = self.main_id()?;
        let p = self.peer(&id)?;
        if !self.status().peers.iter().any(|p| p.id == id && p.online) {
            return None;
        }
        let addr = self.addr_of(&p)?;
        let mut url = url::Url::parse(&format!("http://{addr}/song")).ok()?;
        url.query_pairs_mut().append_pair("uri", uri);
        if let Some(n) = n {
            url.query_pairs_mut().append_pair("n", n);
        }
        let headers = vec![
            ("x-melody-device".to_string(), self.id.clone()),
            ("authorization".to_string(), format!("Bearer {}", p.secret)),
        ];
        Some((url.into(), headers))
    }

    // ---------- live state ----------

    /// Sends what's playing here to a peer that isn't watching.
    async fn push_state(&self, p: &Peer) -> anyhow::Result<()> {
        let addr = self
            .addr_of(p)
            .ok_or_else(|| anyhow::anyhow!("no address"))?;
        let req = StateReq {
            rev: *self.rev.borrow(),
            now: self.now(),
        };
        let r = self
            .request(p, &addr, "/state")
            .timeout(Duration::from_secs(4))
            .json(&req)
            .send()
            .await;
        self.reached(&p.id, r.is_ok());
        r?;
        Ok(())
    }

    /// Asks a peer for news and waits for it. Answers false when the peer is an older
    /// version without `/watch`.
    async fn watch_once(&self, p: &Peer) -> anyhow::Result<bool> {
        let addr = self
            .addr_of(p)
            .ok_or_else(|| anyhow::anyhow!("no address"))?;
        let req = {
            let st = self.state.lock().unwrap();
            let s = st.get(&p.id);
            WatchReq {
                have: s.map(|s| s.rev).unwrap_or(0),
                queue: s
                    .filter(|s| s.now.is_some())
                    .map(|s| s.queue.clone())
                    .unwrap_or_default(),
            }
        };
        let r = self
            .request(p, &addr, "/watch")
            .timeout(WATCH + Duration::from_secs(8))
            .json(&req)
            .send()
            .await?;
        if r.status() == StatusCode::NOT_FOUND {
            return Ok(false);
        }
        anyhow::ensure!(r.status().is_success(), "watch: {}", r.status());
        let res: WatchRes = r.json().await?;
        self.heard(&p.id, res.rev, res.now, res.same_queue);
        for cmd in res.mail {
            self.run(&p.name, cmd);
        }
        Ok(true)
    }

    /// The peer went away: nothing plays there any more.
    fn gone(&self, peer_id: &str) {
        let had = {
            let mut st = self.state.lock().unwrap();
            let s = st.entry(peer_id.to_string()).or_default();
            // It may come back with the same state.
            s.rev = 0;
            s.now.take().is_some()
        };
        if had {
            self.emit("sync-now", ());
        }
    }

    fn reach(&self, peer_id: &str) -> anyhow::Result<(Peer, String)> {
        let p = self
            .peer(peer_id)
            .ok_or_else(|| anyhow::anyhow!("That device isn't paired"))?;
        let addr = self
            .addr_of(&p)
            .ok_or_else(|| anyhow::anyhow!("{} isn't on this network right now", p.name))?;
        Ok((p, addr))
    }
}

// ---------- server ----------

type Ctx = Arc<Lan>;

fn authed(lan: &Lan, headers: &HeaderMap) -> Option<Peer> {
    let id = headers.get("x-melody-device")?.to_str().ok()?;
    let key = headers
        .get("authorization")?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")?;
    lan.peer(id).filter(|p| {
        // Compare without stopping at the first difference.
        p.secret.len() == key.len()
            && p.secret
                .bytes()
                .zip(key.bytes())
                .fold(0u8, |acc, (a, b)| acc | (a ^ b))
                == 0
    })
}

async fn pair(
    State(lan): State<Ctx>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    Json(req): Json<PairReq>,
) -> Response {
    {
        let mut code = lan.code.lock().unwrap();
        let ok = match code.as_mut() {
            Some((c, at, tries)) if at.elapsed() < CODE_LIFE && *tries < 5 => {
                if *c == req.code {
                    true
                } else {
                    *tries += 1;
                    false
                }
            }
            _ => false,
        };
        if !ok {
            return StatusCode::FORBIDDEN.into_response();
        }
        *code = None;
    }
    let secret = random_secret();
    lan.update_peer(Peer {
        id: req.id.clone(),
        name: req.name.clone(),
        secret: secret.clone(),
        addr: Some(SocketAddr::new(from.ip(), req.port).to_string()),
    });
    lan.emit("sync-paired", req.name);
    Json(PairRes {
        id: lan.id.clone(),
        name: lan.name.lock().unwrap().clone(),
        secret,
    })
    .into_response()
}

async fn exchange(
    State(lan): State<Ctx>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<ExchangeReq>,
) -> Response {
    let Some(p) = authed(&lan, &headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if let Some(acc) = req.drive {
        super::drive::adopt(&lan.db, acc);
    }
    let their_digest = req.doc.as_ref().map(Doc::digest);
    if let Some(doc) = req.doc {
        if let Err(e) = lan.merge_doc(doc).await {
            log::warn!("sync merge: {e}");
            return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response();
        }
    }
    let doc = match lan.build_doc().await {
        Ok(d) => d,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };
    let digest = doc.digest();
    lan.heard(&p.id, req.rev, req.now, false);
    {
        let mut st = lan.state.lock().unwrap();
        let s = st.entry(p.id.clone()).or_default();
        s.last_sync = Some(now());
        s.error = None;
        s.shares = req.shares;
        if their_digest.is_some() {
            s.got = their_digest;
        }
    }
    let addr = SocketAddr::new(from.ip(), req.port).to_string();
    if p.addr.as_deref() != Some(&addr) || p.name != req.name {
        lan.update_peer(Peer {
            addr: Some(addr),
            name: req.name,
            ..p
        });
    }
    Json(ExchangeRes {
        name: lan.name.lock().unwrap().clone(),
        doc: (req.have.as_deref() != Some(&digest)).then_some(doc),
        digest,
        rev: *lan.rev.borrow(),
        shares: lan.sharing(),
        now: lan.now(),
        drive: super::drive::account(&lan.db),
    })
    .into_response()
}

async fn play(State(lan): State<Ctx>, headers: HeaderMap, Json(now): Json<NowPlaying>) -> Response {
    let Some(p) = authed(&lan, &headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    lan.run(&p.name, Command::Play(now));
    StatusCode::NO_CONTENT.into_response()
}

async fn now_playing(State(lan): State<Ctx>, headers: HeaderMap) -> Response {
    if authed(&lan, &headers).is_none() {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    Json(lan.now()).into_response()
}

async fn control(State(lan): State<Ctx>, headers: HeaderMap, Json(c): Json<Control>) -> Response {
    let Some(p) = authed(&lan, &headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if !lan.run(&p.name, Command::Control(c)) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    StatusCode::NO_CONTENT.into_response()
}

async fn state(State(lan): State<Ctx>, headers: HeaderMap, Json(s): Json<StateReq>) -> Response {
    let Some(p) = authed(&lan, &headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    lan.heard(&p.id, s.rev, s.now, false);
    StatusCode::NO_CONTENT.into_response()
}

/// This device's own files, as another device lists them.
fn shared_files(db: &Db) -> anyhow::Result<Vec<Track>> {
    let art = |a: String| match a.contains("://") {
        true => a,
        false => format!("main://art/{a}"),
    };
    Ok(db
        .tracks_by_source("local")?
        .into_iter()
        .map(|t| {
            let uri = format!("main://song/{}", t.id);
            Track {
                id: crate::sources::track_id(&uri),
                source: MAIN.into(),
                uri,
                art: t.art.map(art),
                play_count: 0,
                last_played: None,
                favorite: false,
                extra: None,
                ..t
            }
        })
        .collect())
}

/// Makes these the main device's files in this library.
fn set_files(db: &mut Db, tracks: &[Track]) -> anyhow::Result<()> {
    let keep: std::collections::HashSet<&str> = tracks.iter().map(|t| t.id.as_str()).collect();
    let gone: Vec<String> = db
        .tracks_by_source(MAIN)?
        .into_iter()
        .map(|t| t.id)
        .filter(|id| !keep.contains(id.as_str()))
        .collect();
    db.remove_tracks(&gone)?;
    db.import_tracks(tracks)
}

async fn files(State(lan): State<Ctx>, headers: HeaderMap, Json(req): Json<FilesReq>) -> Response {
    if authed(&lan, &headers).is_none() {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if !lan.sharing() {
        return StatusCode::FORBIDDEN.into_response();
    }
    let db = lan.db.clone();
    let list = tokio::task::spawn_blocking(move || shared_files(&db.lock().unwrap())).await;
    let Ok(Ok(tracks)) = list else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let json = serde_json::to_vec(&tracks).unwrap_or_default();
    let digest = blake3::hash(&json).to_hex()[..20].to_string();
    Json(FilesRes {
        tracks: (req.have.as_deref() != Some(&digest)).then_some(tracks),
        digest,
    })
    .into_response()
}

/// The audio of a song (or a cover), for a device that plays from this one.
async fn song(State(lan): State<Ctx>, headers: HeaderMap, Query(q): Query<SongReq>) -> Response {
    let Some(p) = authed(&lan, &headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if !lan.sharing() {
        return StatusCode::FORBIDDEN.into_response();
    }
    let n = q.n.map(|n| format!("{}:{n}", p.id));
    crate::server::for_peer(&lan.db, &lan.http, &q.uri, n.as_deref(), &headers).await
}

/// Counts an open `/watch`, also when the other side hangs up halfway.
struct Watching(Ctx, String);

impl Watching {
    fn new(lan: &Ctx, id: &str) -> Self {
        let mut st = lan.state.lock().unwrap();
        let s = st.entry(id.to_string()).or_default();
        s.watching += 1;
        s.alive = Some(Instant::now());
        Self(lan.clone(), id.to_string())
    }
}

impl Drop for Watching {
    fn drop(&mut self) {
        if let Some(s) = self.0.state.lock().unwrap().get_mut(&self.1) {
            s.watching = s.watching.saturating_sub(1);
        }
    }
}

async fn watch(State(lan): State<Ctx>, headers: HeaderMap, Json(req): Json<WatchReq>) -> Response {
    let Some(p) = authed(&lan, &headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let _open = Watching::new(&lan, &p.id);
    let mut news = lan.rev.subscribe();
    let until = tokio::time::Instant::now() + WATCH;
    let (rev, mail) = loop {
        let rev = *news.borrow_and_update();
        let mail: Vec<Command> = {
            let mut st = lan.state.lock().unwrap();
            let s = st.entry(p.id.clone()).or_default();
            s.mail
                .drain(..)
                .filter(|(at, _)| at.elapsed() < MAIL_LIFE)
                .map(|(_, c)| c)
                .collect()
        };
        if rev != req.have || !mail.is_empty() {
            break (rev, mail);
        }
        if !matches!(
            tokio::time::timeout_at(until, news.changed()).await,
            Ok(Ok(()))
        ) {
            break (rev, mail);
        }
    };
    let mut now = lan.now();
    let mut same_queue = false;
    if let Some(n) = &mut now {
        if n.queue_key() == req.queue {
            n.queue.clear();
            same_queue = true;
        }
    }
    Json(WatchRes {
        rev,
        now,
        same_queue,
        mail,
    })
    .into_response()
}

async fn unpair(State(lan): State<Ctx>, headers: HeaderMap) -> Response {
    let Some(p) = authed(&lan, &headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let db = lan.db.lock().unwrap();
    let mut list = peers(&db);
    list.retain(|x| x.id != p.id);
    save_peers(&db, &list);
    StatusCode::NO_CONTENT.into_response()
}

fn router(lan: Ctx) -> Router {
    Router::new()
        .route("/pair", post(pair))
        .route("/exchange", post(exchange))
        .route("/play", post(play))
        .route("/now", post(now_playing).get(now_playing))
        .route("/control", post(control))
        .route("/state", post(state))
        .route("/watch", post(watch))
        .route("/unpair", post(unpair))
        .route("/files", post(files))
        .route("/song", get(song))
        .layer(DefaultBodyLimit::max(64 * 1024 * 1024))
        .with_state(lan)
}

async fn serve(lan: Ctx, listener: tokio::net::TcpListener) {
    let _ = axum::serve(
        listener,
        router(lan).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await;
}

// ---------- discovery ----------

/// Broadcast addresses to try: everyone, and this network's own (some routers and
/// Windows setups only pass the second).
fn broadcasts() -> Vec<SocketAddr> {
    let mut out = vec![SocketAddr::from(([255, 255, 255, 255], PORT))];
    if let Ok(std::net::IpAddr::V4(ip)) = crate::remote::lan_ip().parse::<std::net::IpAddr>() {
        let o = ip.octets();
        out.push(SocketAddr::from(([o[0], o[1], o[2], 255], PORT)));
    }
    out
}

async fn discovery(lan: Ctx) {
    let sock = match tokio::net::UdpSocket::bind(("0.0.0.0", PORT)).await {
        Ok(s) => s,
        Err(e) => {
            log::warn!("device discovery off: {e}");
            return;
        }
    };
    let _ = sock.set_broadcast(true);
    let hello = |reply: bool| {
        serde_json::to_vec(&Hello {
            melody: "sync".into(),
            id: lan.id.clone(),
            name: lan.name.lock().unwrap().clone(),
            port: *lan.port.lock().unwrap(),
            reply,
        })
        .unwrap_or_default()
    };
    let mut tick = tokio::time::interval(HELLO_EVERY);
    let mut buf = vec![0u8; 2048];
    loop {
        tokio::select! {
            _ = tick.tick() => {
                if lan.enabled() {
                    let msg = hello(false);
                    for to in broadcasts() {
                        let _ = sock.send_to(&msg, to).await;
                    }
                }
            }
            got = sock.recv_from(&mut buf) => {
                let Ok((n, from)) = got else { continue };
                if !lan.enabled() {
                    continue;
                }
                let Ok(h) = serde_json::from_slice::<Hello>(&buf[..n]) else { continue };
                if h.melody != "sync" || h.id == lan.id {
                    continue;
                }
                let addr = SocketAddr::new(from.ip(), h.port).to_string();
                let new = lan
                    .seen
                    .lock()
                    .unwrap()
                    .insert(
                        h.id.clone(),
                        Seen { name: h.name.clone(), addr, at: Instant::now() },
                    )
                    .is_none();
                if !h.reply {
                    let _ = sock.send_to(&hello(true), from).await;
                }
                if new && lan.peer(&h.id).is_some() {
                    lan.poke.notify_one();
                }
            }
        }
    }
}

/// Keeps a `/watch` open to every paired device on the network.
async fn watch_peers(lan: Ctx) {
    let mut open: HashMap<String, tokio::task::JoinHandle<()>> = HashMap::new();
    let mut tick = tokio::time::interval(Duration::from_secs(2));
    loop {
        tick.tick().await;
        let on = lan.enabled();
        let ids: Vec<String> = lan.peers().into_iter().map(|p| p.id).collect();
        open.retain(|id, task| {
            let keep = on && ids.contains(id);
            if !keep {
                task.abort();
            }
            keep
        });
        if !on {
            continue;
        }
        for id in ids {
            let lan = lan.clone();
            open.entry(id.clone())
                .or_insert_with(|| tokio::spawn(watch_peer(lan, id)));
        }
    }
}

async fn watch_peer(lan: Ctx, id: String) {
    let mut worked = false;
    let mut wait = 1;
    // Looked up every time: the address and the pairing can change.
    while let Some(p) = lan.peer(&id) {
        match lan.watch_once(&p).await {
            Ok(true) => {
                worked = true;
                wait = 1;
                continue;
            }
            Ok(false) => wait = 60,
            Err(e) => {
                let refused = e
                    .downcast_ref::<reqwest::Error>()
                    .is_some_and(reqwest::Error::is_connect);
                if worked && refused {
                    lan.gone(&id);
                    worked = false;
                }
                wait = (wait * 2).min(10);
            }
        }
        tokio::time::sleep(Duration::from_secs(wait)).await;
    }
}

/// Sends changes of what's playing here to devices that aren't watching.
async fn push_changes(lan: Ctx) {
    let mut news = lan.rev.subscribe();
    while news.changed().await.is_ok() {
        // A new song changes several things in a row.
        tokio::time::sleep(Duration::from_millis(80)).await;
        news.borrow_and_update();
        if !lan.enabled() {
            continue;
        }
        for p in lan.peers() {
            let watching = {
                let st = lan.state.lock().unwrap();
                st.get(&p.id).is_some_and(|s| s.watching > 0)
            };
            if watching {
                continue;
            }
            let lan = lan.clone();
            tokio::spawn(async move {
                if let Err(e) = lan.push_state(&p).await {
                    log::debug!("state for {}: {e}", p.name);
                }
            });
        }
    }
}

/// Starts the sync server, discovery and the regular sync.
pub async fn start(lan: Ctx) -> anyhow::Result<()> {
    let listener = match tokio::net::TcpListener::bind(("0.0.0.0", PORT)).await {
        Ok(l) => l,
        Err(_) => tokio::net::TcpListener::bind(("0.0.0.0", 0)).await?,
    };
    *lan.port.lock().unwrap() = listener.local_addr()?.port();
    tokio::spawn(serve(lan.clone(), listener));
    tokio::spawn(discovery(lan.clone()));
    tokio::spawn(watch_peers(lan.clone()));
    tokio::spawn(push_changes(lan.clone()));
    tokio::spawn(async move {
        loop {
            let _ = tokio::time::timeout(SYNC_EVERY, lan.poke.notified()).await;
            // Let a burst of changes settle first.
            tokio::time::sleep(Duration::from_millis(800)).await;
            if lan.enabled() {
                lan.sync_all().await;
            }
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(id: &str) -> Ctx {
        let db = Db::memory().unwrap();
        db.kv_set("device_id", id).unwrap();
        db.kv_set("device_name", id).unwrap();
        Lan::new(Arc::new(Mutex::new(db)), None, reqwest::Client::new())
    }

    async fn serve_local(lan: &Ctx) -> String {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        *lan.port.lock().unwrap() = port;
        tokio::spawn(serve(lan.clone(), l));
        format!("127.0.0.1:{port}")
    }

    fn see(lan: &Ctx, other: &Ctx, addr: &str) {
        lan.seen.lock().unwrap().insert(
            other.id.clone(),
            Seen {
                name: other.id.clone(),
                addr: addr.into(),
                at: Instant::now(),
            },
        );
    }

    #[tokio::test]
    async fn a_second_phone_plays_from_the_main_one() {
        let dir = std::env::temp_dir().join(format!("melody-main-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("song.mp3");
        std::fs::write(&path, b"0123456789").unwrap();

        let main = device("main");
        let second = device("second");
        see(&second, &main, &serve_local(&main).await);
        see(&main, &second, &serve_local(&second).await);
        let code = main.new_code();
        second.pair("main", &code).await.unwrap();
        let list = {
            let mut db = main.db.lock().unwrap();
            let file = Track {
                id: "f1".into(),
                source: "local".into(),
                uri: path.to_string_lossy().into(),
                title: "On the main phone".into(),
                artist: "Band".into(),
                art: Some("cover.jpg".into()),
                ..Default::default()
            };
            db.upsert_track(&file, 0, 0).unwrap();
            let p = db.create_playlist("Drive").unwrap();
            db.set_playlist_tracks(&p.id, &["f1".into()]).unwrap();
            p.id
        };
        let songs = |l: &Ctx| l.db.lock().unwrap().tracks_by_source(MAIN).unwrap();
        let in_list = |l: &Ctx| l.db.lock().unwrap().playlist_tracks(&list).unwrap().len();

        // The playlist arrives, but its song is a file on the other phone.
        second.sync_all().await;
        assert_eq!(in_list(&second), 0);

        // Nothing is shared before the main phone says so.
        second.set_main(Some("main".into()));
        second.sync_all().await;
        assert!(songs(&second).is_empty());
        let (url, headers) = second.main_song("main://song/f1", None).unwrap();
        let get = |url: String, headers: Vec<(String, String)>| {
            let mut r = reqwest::Client::new().get(url).header("Range", "bytes=2-4");
            for (k, v) in headers {
                r = r.header(k, v);
            }
            r.send()
        };
        let r = get(url.clone(), headers.clone()).await.unwrap();
        assert_eq!(r.status(), 403);

        main.set_sharing(true);
        second.sync_all().await;
        assert!(second.status().peers[0].shares);
        let got = songs(&second);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].uri, "main://song/f1");
        assert_eq!(got[0].art.as_deref(), Some("main://art/cover.jpg"));
        // Now the playlist finds it.
        second.sync_all().await;
        assert_eq!(in_list(&second), 1);
        // The files stay out of what this phone tells others.
        assert!(second.build_doc().await.unwrap().tracks.is_empty());

        let r = get(url.clone(), headers.clone()).await.unwrap();
        assert_eq!(r.status(), 206);
        assert_eq!(r.bytes().await.unwrap().as_ref(), b"234");
        // Only with the key, and only songs.
        assert_eq!(get(url, vec![]).await.unwrap().status(), 401);
        for bad in [
            path.to_str().unwrap(),
            "main://song/other",
            "main://art/../library.db",
            "http://127.0.0.1/",
        ] {
            let (url, headers) = second.main_song(bad, None).unwrap();
            assert_eq!(get(url, headers).await.unwrap().status(), 404, "{bad}");
        }

        // The second phone's player gets it through its own server, and is told when the
        // main phone doesn't answer.
        crate::sync::set_test_hub(second.clone(), second.db.clone());
        let port = crate::server::start(
            "tok".into(),
            dir.clone(),
            reqwest::Client::new(),
            second.db.clone(),
        )
        .await
        .unwrap();
        let player = |uri: &str| {
            let q = [("uri", uri), ("t", "tok"), ("n", uri)];
            reqwest::Client::new()
                .get(format!("http://127.0.0.1:{port}/stream"))
                .query(&q)
                .header("Range", "bytes=2-4")
                .send()
        };
        let r = player("main://song/f1").await.unwrap();
        assert_eq!(r.status(), 206);
        assert_eq!(r.bytes().await.unwrap().as_ref(), b"234");
        assert_eq!(player("main://song/x").await.unwrap().status(), 502);
        assert!(crate::server::take_trouble("main://song/x").is_some());

        // Playing by itself again: the files go, the main phone keeps its playlist.
        second.set_main(None);
        assert!(songs(&second).is_empty() && second.main_song("find:x", None).is_none());
        second.sync_all().await;
        assert_eq!(in_list(&main), 1);
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn pairs_with_a_code_and_syncs_both_ways() {
        let pc = device("pc");
        let phone = device("phone");
        let pc_addr = serve_local(&pc).await;
        let phone_addr = serve_local(&phone).await;
        see(&phone, &pc, &pc_addr);
        see(&pc, &phone, &phone_addr);

        // Wrong code, then the right one.
        let code = pc.new_code();
        assert!(phone.pair("pc", "000000x").await.is_err());
        assert_eq!(phone.pair("pc", &code).await.unwrap(), "pc");
        assert_eq!(pc.peers().len(), 1);
        assert_eq!(phone.peers()[0].name, "pc");
        // The code works once.
        assert!(phone.pair("pc", &code).await.is_err());

        // A playlist made on the PC shows up on the phone, and one from the phone on the PC.
        pc.db.lock().unwrap().create_playlist("From PC").unwrap();
        phone
            .db
            .lock()
            .unwrap()
            .create_playlist("From phone")
            .unwrap();
        phone.set_now(Some(NowPlaying {
            playing: true,
            ..Default::default()
        }));
        phone.sync_all().await;
        let names = |l: &Ctx| {
            let mut v: Vec<String> =
                l.db.lock()
                    .unwrap()
                    .playlists()
                    .unwrap()
                    .into_iter()
                    .map(|p| p.name)
                    .collect();
            v.sort();
            v
        };
        assert_eq!(names(&pc), vec!["From PC", "From phone"]);
        assert_eq!(names(&phone), vec!["From PC", "From phone"]);
        // The PC knows the phone is playing.
        let st = pc.status();
        assert!(st.peers[0].now.as_ref().unwrap().playing);
        assert!(phone.status().peers[0].error.is_none());

        // Nothing changed: the next exchange sends no docs.
        phone.sync_all().await;
        assert!(phone.status().peers[0].error.is_none());

        // Removing the pairing on one side stops the other.
        pc.unpair("phone").await;
        assert!(phone.peers().is_empty());
    }

    async fn paired() -> (Ctx, Ctx) {
        let (pc, phone) = (device("pc"), device("phone"));
        let (a, b) = (serve_local(&pc).await, serve_local(&phone).await);
        see(&phone, &pc, &a);
        see(&pc, &phone, &b);
        let code = pc.new_code();
        phone.pair("pc", &code).await.unwrap();
        (pc, phone)
    }

    fn song(title: &str, source: &str) -> Track {
        Track {
            id: format!("{source}-{title}"),
            source: source.into(),
            uri: format!("/phone/{title}.mp3"),
            title: title.into(),
            artist: "Someone".into(),
            ..Default::default()
        }
    }

    fn playing(titles: &[&str]) -> NowPlaying {
        NowPlaying {
            queue: titles.iter().map(|t| song(t, "youtube")).collect(),
            playing: true,
            volume: Some(0.5),
            duration: 200.0,
            ..Default::default()
        }
    }

    fn shown(lan: &Ctx) -> Option<NowPlaying> {
        lan.status().peers[0].now.clone()
    }

    async fn until(what: &str, f: impl Fn() -> bool) {
        for _ in 0..60 {
            if f() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("didn't happen within 3 s: {what}");
    }

    #[tokio::test]
    async fn shows_what_the_other_device_plays_at_once() {
        let (pc, phone) = paired().await;
        for l in [&pc, &phone] {
            tokio::spawn(watch_peers(l.clone()));
            tokio::spawn(push_changes(l.clone()));
        }
        phone.set_now(Some(playing(&["One", "Two"])));
        until("the PC shows the song", || shown(&pc).is_some()).await;
        assert_eq!(shown(&pc).unwrap().queue[0].title, "One");

        // The next song and a new volume, with the queue left out as it's the same.
        phone.set_now(Some(NowPlaying {
            index: 1,
            volume: Some(0.9),
            ..playing(&["One", "Two"])
        }));
        until("the PC shows the next song", || {
            shown(&pc).is_some_and(|n| n.index == 1)
        })
        .await;
        let n = shown(&pc).unwrap();
        assert_eq!((n.queue.len(), n.volume), (2, Some(0.9)));

        // And the other way round, then it stops.
        pc.set_now(Some(playing(&["Three"])));
        until("the phone shows the PC's song", || shown(&phone).is_some()).await;
        pc.set_now(None);
        until("the phone shows it stopped", || shown(&phone).is_none()).await;
    }

    #[tokio::test]
    async fn one_way_is_enough_behind_a_firewall() {
        let (pc, phone) = paired().await;
        // The phone can't connect to the PC: nothing listens there.
        see(&phone, &pc, "127.0.0.1:1");
        let watching = {
            let (pc, p) = (pc.clone(), pc.peer("phone").unwrap());
            tokio::spawn(async move { pc.watch_once(&p).await })
        };
        // The first answer comes right away; the next request waits.
        watching.await.unwrap().unwrap();
        let p = pc.peer("phone").unwrap();
        let waiting = {
            let (pc, p) = (pc.clone(), p.clone());
            tokio::spawn(async move {
                let addr = pc.addr_of(&p).unwrap();
                let req = WatchReq {
                    have: pc.state.lock().unwrap()["phone"].rev,
                    queue: String::new(),
                };
                let r = pc.request(&p, &addr, "/watch").json(&req).send().await;
                r.unwrap().json::<WatchRes>().await.unwrap()
            })
        };
        until("the PC is watching", || {
            phone.state.lock().unwrap()["pc"].watching > 0
        })
        .await;
        let volume = Control {
            c: "volume".into(),
            v: Some(0.3),
            ..Default::default()
        };
        phone.control("pc", volume).await.unwrap();
        let mail = waiting.await.unwrap().mail;
        assert!(matches!(&mail[..], [Command::Control(c)] if c.v == Some(0.3)));

        // Not watching any more: the person hears that it didn't work.
        until("the PC stopped watching", || {
            phone.state.lock().unwrap()["pc"].watching == 0
        })
        .await;
        let next = Control {
            c: "next".into(),
            ..Default::default()
        };
        assert!(phone.control("pc", next).await.is_err());
    }

    #[test]
    fn news_that_comes_late_is_ignored() {
        let pc = device("pc");
        pc.update_peer(Peer {
            id: "phone".into(),
            name: "phone".into(),
            secret: "s".into(),
            addr: None,
        });
        pc.heard("phone", 5, Some(playing(&["New"])), false);
        pc.heard("phone", 4, Some(playing(&["Old"])), false);
        assert_eq!(shown(&pc).unwrap().queue[0].title, "New");
        pc.heard("phone", 6, None, false);
        assert!(shown(&pc).is_none());
    }

    #[test]
    fn only_real_changes_are_news() {
        let pc = device("pc");
        let rev = || *pc.rev.borrow();
        let start = rev();
        pc.set_now(Some(playing(&["One"])));
        assert_eq!(rev(), start + 1);
        // Playing on is no news; a jump and a volume change are.
        pc.set_now(Some(playing(&["One"])));
        assert_eq!(rev(), start + 1);
        pc.set_now(Some(NowPlaying {
            position: 60.0,
            ..playing(&["One"])
        }));
        assert_eq!(rev(), start + 2);
        pc.set_now(Some(NowPlaying {
            position: 60.0,
            volume: Some(0.1),
            ..playing(&["One"])
        }));
        assert_eq!(rev(), start + 3);
    }

    #[test]
    fn files_of_the_other_device_become_playable_here() {
        let pc = device("pc");
        let mut q = vec![song("On the phone", "local"), song("Online", "youtube")];
        localize(&pc.db.lock().unwrap(), &mut q);
        assert!(q[0].uri.starts_with("find:"), "{}", q[0].uri);
        assert_eq!(q[0].title, "On the phone");
        assert_eq!(q[1].uri, "/phone/Online.mp3");
    }

    #[test]
    fn odd_commands_are_refused() {
        let ok = |c: &str, v: Option<f64>| {
            Control {
                c: c.into(),
                v,
                ..Default::default()
            }
            .valid()
        };
        assert!(ok("volume", Some(1.0)) && ok("seek", Some(90.0)) && ok("mute", None));
        assert!(!ok("volume", Some(1.5)) && !ok("volume", None) && !ok("seek", Some(-1.0)));
        assert!(!ok("move", Some(1.0)) && !ok("add", None) && !ok("shutdown", None));
        // What older versions send still works.
        let c: Control = serde_json::from_str(r#"{"c":"toggle"}"#).unwrap();
        assert!(c.valid());
    }

    #[tokio::test]
    async fn refuses_requests_without_the_key() {
        let pc = device("pc");
        let addr = serve_local(&pc).await;
        let r = reqwest::Client::new()
            .post(format!("http://{addr}/control"))
            .header("x-melody-device", "phone")
            .bearer_auth("guess")
            .json(&serde_json::json!({"c": "next"}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 401);
    }
}
