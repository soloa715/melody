//! Discord Rich Presence: shows "Listening to <song>" on the user's Discord profile,
//! with the artist, cover art and a progress bar. Talks to the Discord app running on
//! the same computer over its local IPC socket; nothing is sent anywhere else, and if
//! Discord isn't running Melody quietly tries again later.
// Phones have no Discord app to talk to, so most of this goes unused there.
#![cfg_attr(mobile, allow(dead_code, unused_imports))]

use serde::Deserialize;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The Discord application Melody's presence belongs to (its name and icon come from
/// there). Settings can override it.
pub const APP_ID: &str = "1052611023280017468";

/// Where the "Get Melody" button on the status leads.
const GITHUB: &str = "https://github.com/soloa715/melody";

/// What the player is doing, as the frontend reports it.
#[derive(Debug, Clone, Deserialize, PartialEq, Default)]
pub struct Presence {
    pub title: String,
    pub artist: String,
    pub album: String,
    /// An https image (online covers); local covers can't be shown.
    pub art: Option<String>,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    pub live: bool,
    /// A page to link to ("Open on YouTube").
    pub url: Option<String>,
    pub url_label: Option<String>,
}

enum Msg {
    Set(Option<Presence>),
    AppId(String),
}

fn sender() -> &'static Mutex<Option<Sender<Msg>>> {
    static S: OnceLock<Mutex<Option<Sender<Msg>>>> = OnceLock::new();
    S.get_or_init(Default::default)
}

/// Starts the background thread that owns the Discord connection.
pub fn start(app_id: String) {
    let (tx, rx) = channel::<Msg>();
    *sender().lock().unwrap() = Some(tx);
    std::thread::Builder::new()
        .name("discord-presence".into())
        .spawn(move || run(rx, app_id))
        .ok();
}

pub fn set(p: Option<Presence>) {
    if let Some(tx) = sender().lock().unwrap().as_ref() {
        let _ = tx.send(Msg::Set(p));
    }
}

pub fn set_app_id(id: String) {
    if let Some(tx) = sender().lock().unwrap().as_ref() {
        let _ = tx.send(Msg::AppId(id));
    }
}

fn clip(s: &str, max: usize) -> String {
    // Discord rejects texts under 2 or over 128 characters.
    let mut out: String = s.chars().take(max).collect();
    while out.chars().count() < 2 {
        out.push(' ');
    }
    out
}

fn now_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Start and end times for Discord's progress bar.
pub fn timestamps(p: &Presence, now: f64) -> Option<(i64, i64)> {
    if !p.playing || p.live || p.duration <= 0.0 {
        return None;
    }
    let start = now - p.position.max(0.0);
    Some((start.round() as i64, (start + p.duration).round() as i64))
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn run(rx: std::sync::mpsc::Receiver<Msg>, mut app_id: String) {
    use discord_rich_presence::activity::{
        Activity, ActivityType, Assets, Button, StatusDisplayType, Timestamps,
    };
    use discord_rich_presence::{DiscordIpc, DiscordIpcClient};

    let mut client: Option<DiscordIpcClient> = None;
    let mut wanted: Option<Presence> = None;
    let mut dirty = false;
    let mut next_try = Instant::now();
    loop {
        match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Msg::Set(p)) => {
                if p != wanted {
                    wanted = p;
                    dirty = true;
                }
            }
            Ok(Msg::AppId(id)) => {
                if id != app_id {
                    app_id = id;
                    if let Some(mut c) = client.take() {
                        let _ = c.close();
                    }
                    next_try = Instant::now();
                    dirty = true;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if app_id.trim().is_empty() {
            continue;
        }
        if client.is_none() {
            if wanted.is_none() || Instant::now() < next_try {
                continue;
            }
            let mut c = DiscordIpcClient::new(app_id.trim());
            if c.connect().is_err() {
                // Discord isn't running; look again in a bit.
                next_try = Instant::now() + Duration::from_secs(20);
                continue;
            }
            client = Some(c);
            dirty = true;
        }
        if !dirty {
            continue;
        }
        let Some(c) = client.as_mut() else { continue };
        let result = match &wanted {
            None => c.clear_activity(),
            Some(p) => {
                let details = clip(&p.title, 128);
                let state = clip(
                    &if p.playing {
                        p.artist.clone()
                    } else {
                        format!("Paused · {}", p.artist)
                    },
                    128,
                );
                let album = clip(
                    if p.album.is_empty() {
                        &p.title
                    } else {
                        &p.album
                    },
                    128,
                );
                let image = p
                    .art
                    .as_deref()
                    .filter(|a| a.starts_with("https://") && a.len() <= 256)
                    .unwrap_or("melody");
                let mut a = Activity::new()
                    .name("Melody")
                    .activity_type(ActivityType::Listening)
                    .status_display_type(StatusDisplayType::Details)
                    .details(details.as_str())
                    .state(state.as_str())
                    .assets(Assets::new().large_image(image).large_text(album.as_str()));
                if let Some((start, end)) = timestamps(p, now_secs()) {
                    a = a.timestamps(Timestamps::new().start(start).end(end));
                }
                let label;
                let mut buttons = Vec::new();
                if let (Some(url), Some(l)) = (&p.url, &p.url_label) {
                    label = clip(l, 32);
                    buttons.push(Button::new(label.as_str(), url.as_str()));
                }
                buttons.push(Button::new("Get Melody", GITHUB));
                a = a.buttons(buttons);
                c.set_activity(a)
            }
        };
        if result.is_err() {
            // Discord closed; reconnect on the next change.
            let _ = client.take().map(|mut c| c.close());
            next_try = Instant::now() + Duration::from_secs(5);
        } else {
            dirty = false;
        }
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn run(rx: std::sync::mpsc::Receiver<Msg>, _app_id: String) {
    while rx.recv().is_ok() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_bar_times() {
        let p = Presence {
            playing: true,
            position: 30.0,
            duration: 200.0,
            ..Default::default()
        };
        assert_eq!(timestamps(&p, 1000.0), Some((970, 1170)));
        let paused = Presence {
            playing: false,
            ..p.clone()
        };
        assert_eq!(timestamps(&paused, 1000.0), None);
        let live = Presence { live: true, ..p };
        assert_eq!(timestamps(&live, 1000.0), None);
    }

    #[test]
    fn texts_fit_discord_limits() {
        assert_eq!(clip("a", 128), "a ");
        assert_eq!(clip(&"x".repeat(300), 128).len(), 128);
    }
}
