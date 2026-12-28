//! The icon in the tray (menu bar on Macs): Melody keeps playing there when its window is
//! closed.

use crate::AppState;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};

/// Given to Melody when the system starts it: stay in the tray.
pub const HIDDEN: &str = "--hidden";

struct Tray {
    icon: TrayIcon<Wry>,
    song: MenuItem<Wry>,
    toggle: MenuItem<Wry>,
}

#[derive(Default)]
pub struct State {
    tray: Mutex<Option<Tray>>,
    playing: AtomicBool,
}

pub fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn build(app: &AppHandle) -> tauri::Result<Tray> {
    let song = MenuItem::with_id(app, "song", "Nothing playing", false, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Play", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &song,
            &toggle,
            &MenuItem::with_id(app, "next", "Next", true, None::<&str>)?,
            &MenuItem::with_id(app, "previous", "Previous", true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "show", "Open Melody", true, None::<&str>)?,
            &MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?,
        ],
    )?;
    let mut b = TrayIconBuilder::with_id("melody")
        .tooltip("Melody")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id().as_ref() {
            "show" => show(app),
            "quit" => app.exit(0),
            key @ ("toggle" | "next" | "previous") => {
                let _ = app.emit("media-key", key);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = e
            {
                show(tray.app_handle());
            }
        });
    if let Some(i) = app.default_window_icon() {
        b = b.icon(i.clone());
    }
    Ok(Tray {
        icon: b.build(app)?,
        song,
        toggle,
    })
}

pub fn start(app: &AppHandle) {
    app.manage(State::default());
    // Without the tray library some Linux desktops lack, making one panics.
    let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| build(app)));
    match made {
        Ok(Ok(t)) => *app.state::<State>().tray.lock().unwrap() = Some(t),
        Ok(Err(e)) => log::warn!("no tray icon: {e}"),
        Err(_) => log::warn!("no tray icon: this system has no support for it"),
    }
    if std::env::args().any(|a| a == HIDDEN) && ready(app) {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.hide();
        }
    }
}

fn ready(app: &AppHandle) -> bool {
    app.state::<State>().tray.lock().unwrap().is_some()
}

/// Shows the song in the tray and remembers whether music plays.
pub fn set(app: &AppHandle, song: &str, playing: bool) {
    let state = app.state::<State>();
    state.playing.store(playing, Ordering::Relaxed);
    let tray = state.tray.lock().unwrap();
    let Some(t) = tray.as_ref() else { return };
    let name = if song.is_empty() {
        "Nothing playing"
    } else {
        song
    };
    // Windows allows 127 characters in a tooltip.
    let short: String = name.chars().take(100).collect();
    let _ = t.song.set_text(&short);
    let _ = t.toggle.set_text(if playing { "Pause" } else { "Play" });
    let _ = t
        .icon
        .set_tooltip(Some(if song.is_empty() { "Melody" } else { &short }));
}

/// When closing the window should leave Melody running: "playing" (while music plays),
/// "always" or "never".
pub fn mode(app: &AppHandle) -> String {
    app.state::<AppState>()
        .db
        .lock()
        .ok()
        .and_then(|db| db.kv_get("close_to_tray").ok().flatten())
        .unwrap_or_else(|| {
            // Some Linux desktops show no tray icons, and don't say so.
            if cfg!(target_os = "linux") {
                "never".into()
            } else {
                "playing".into()
            }
        })
}

fn stays(mode: &str, playing: bool, tray: bool) -> bool {
    tray && (mode == "always" || (mode == "playing" && playing))
}

/// The window is being closed. Answers whether it was only hidden.
pub fn closing(app: &AppHandle) -> bool {
    let playing = app.state::<State>().playing.load(Ordering::Relaxed);
    if !stays(&mode(app), playing, ready(app)) {
        return false;
    }
    app.get_webview_window("main")
        .is_some_and(|w| w.hide().is_ok())
}

#[cfg(test)]
mod tests {
    #[test]
    fn hides_only_when_asked_and_possible() {
        use super::stays;
        assert!(stays("playing", true, true));
        assert!(!stays("playing", false, true));
        assert!(stays("always", false, true));
        assert!(!stays("never", true, true));
        // Without a tray icon there'd be no way back.
        assert!(!stays("always", true, false));
    }
}
