//! Syncing over the home network.
//!
//! * Devices announce themselves with a small UDP broadcast on port [`PORT`] and answer
//!   each other directly, so each one learns the others' addresses.
//! * Pairing: one device shows a six-digit code for five minutes; the other sends it
//!   back with `POST /pair` and both keep a shared random key from then on.
//! * Every request after that carries the key. `POST /exchange` swaps library docs (only
//!   when they changed) and what each device is playing; `/play`, `/now` and `/control`
//!   hand playback over and control the other device.

use super::{build, merge, Doc, NowPlaying};
use crate::db::{now, Db};
use axum::{
    extract::{ConnectInfo, DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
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
    /// Digest of the doc last delivered to this peer.
    sent: Option<String>,
    /// Digest of the peer's doc last merged here.
    got: Option<String>,
}

pub struct Lan {
    db: Arc<Mutex<Db>>,
    app: Option<AppHandle>,
    http: reqwest::Client,
    pub id: String,
    name: Mutex<String>,
    port: Mutex<u16>,
    enabled: Mutex<bool>,
    seen: Mutex<HashMap<String, Seen>>,
    code: Mutex<Option<(String, Instant, u32)>>,
    now: Mutex<Option<NowPlaying>>,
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
    drive: Option<super::drive::Account>,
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
        let (id, name, enabled) = {
            let d = db.lock().unwrap();
            let (id, name) = super::identity(&d).unwrap_or_default();
            let enabled = d.kv_get("sync_lan").ok().flatten().as_deref() != Some("0");
            (id, name, enabled)
        };
        Arc::new(Self {
            db,
            app,
            http,
            id,
            name: Mutex::new(name),
            port: Mutex::new(0),
            enabled: Mutex::new(enabled),
            seen: Default::default(),
            code: Default::default(),
            now: Default::default(),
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

    pub fn set_now(&self, now: Option<NowPlaying>) {
        *self.now.lock().unwrap() = now.map(|mut n| {
            n.at = crate::db::now();
            n
        });
    }

    pub fn now(&self) -> Option<NowPlaying> {
        self.now.lock().unwrap().clone()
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
                            || s.and_then(|s| s.last_sync)
                                .is_some_and(|t| now() - t < AWAY.as_secs() as i64),
                        last_sync: s.and_then(|s| s.last_sync),
                        error: s.and_then(|s| s.error.clone()),
                        now: s.and_then(|s| s.now.clone()),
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
        let now = self.now.lock().unwrap().clone();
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
            now: self.now.lock().unwrap().clone(),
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
        {
            let mut st = self.state.lock().unwrap();
            let s = st.entry(p.id.clone()).or_default();
            s.sent = Some(digest);
            s.got = Some(res.digest);
            s.now = res.now;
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
            }
        }
    }

    /// Plays this queue on another device.
    pub async fn play_on(&self, peer_id: &str, now: NowPlaying) -> anyhow::Result<()> {
        let (p, addr) = self.reach(peer_id)?;
        let r = self
            .request(&p, &addr, "/play")
            .timeout(Duration::from_secs(10))
            .json(&now)
            .send()
            .await?;
        anyhow::ensure!(
            r.status().is_success(),
            "{} didn't answer ({})",
            p.name,
            r.status()
        );
        Ok(())
    }

    /// What another device is playing right now.
    pub async fn now_on(&self, peer_id: &str) -> anyhow::Result<Option<NowPlaying>> {
        let (p, addr) = self.reach(peer_id)?;
        let r = self
            .request(&p, &addr, "/now")
            .timeout(Duration::from_secs(10))
            .send()
            .await?;
        anyhow::ensure!(
            r.status().is_success(),
            "{} didn't answer ({})",
            p.name,
            r.status()
        );
        Ok(r.json().await?)
    }

    /// Play/pause, next, previous or pause on another device.
    pub async fn control(&self, peer_id: &str, c: &str) -> anyhow::Result<()> {
        let (p, addr) = self.reach(peer_id)?;
        let r = self
            .request(&p, &addr, "/control")
            .timeout(Duration::from_secs(10))
            .json(&serde_json::json!({ "c": c }))
            .send()
            .await?;
        anyhow::ensure!(
            r.status().is_success(),
            "{} didn't answer ({})",
            p.name,
            r.status()
        );
        // Show the new state soon.
        self.poke.notify_one();
        Ok(())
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
    {
        let mut st = lan.state.lock().unwrap();
        let s = st.entry(p.id.clone()).or_default();
        s.now = req.now;
        s.last_sync = Some(now());
        s.error = None;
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
        now: lan.now.lock().unwrap().clone(),
        drive: super::drive::account(&lan.db),
    })
    .into_response()
}

async fn play(State(lan): State<Ctx>, headers: HeaderMap, Json(now): Json<NowPlaying>) -> Response {
    let Some(p) = authed(&lan, &headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    lan.emit(
        "sync-play",
        serde_json::json!({ "from": p.name, "now": now }),
    );
    StatusCode::NO_CONTENT.into_response()
}

async fn now_playing(State(lan): State<Ctx>, headers: HeaderMap) -> Response {
    if authed(&lan, &headers).is_none() {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    Json(lan.now.lock().unwrap().clone()).into_response()
}

#[derive(Deserialize)]
struct Control {
    c: String,
}

async fn control(State(lan): State<Ctx>, headers: HeaderMap, Json(c): Json<Control>) -> Response {
    if authed(&lan, &headers).is_none() {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if !matches!(c.c.as_str(), "toggle" | "next" | "prev" | "pause") {
        return StatusCode::BAD_REQUEST.into_response();
    }
    lan.emit("remote-command", serde_json::json!({ "c": c.c }));
    StatusCode::NO_CONTENT.into_response()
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
        .route("/unpair", post(unpair))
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

/// Starts the sync server, discovery and the regular sync.
pub async fn start(lan: Ctx) -> anyhow::Result<()> {
    let listener = match tokio::net::TcpListener::bind(("0.0.0.0", PORT)).await {
        Ok(l) => l,
        Err(_) => tokio::net::TcpListener::bind(("0.0.0.0", 0)).await?,
    };
    *lan.port.lock().unwrap() = listener.local_addr()?.port();
    tokio::spawn(serve(lan.clone(), listener));
    tokio::spawn(discovery(lan.clone()));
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
