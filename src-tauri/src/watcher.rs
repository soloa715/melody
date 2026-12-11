//! Watches the music folders and rescans (quietly) a few seconds after files change,
//! so songs copied into a folder show up without pressing Rescan.

use crate::{scanner, AppState};
use notify_debouncer_mini::{new_debouncer, notify::RecursiveMode, DebounceEventResult};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

pub type Handle =
    notify_debouncer_mini::Debouncer<notify_debouncer_mini::notify::RecommendedWatcher>;

/// True when a changed path could affect the library: an audio file, a cover, or a folder.
pub fn relevant(p: &Path) -> bool {
    if scanner::is_audio(p) {
        return true;
    }
    match p.extension().and_then(|e| e.to_str()) {
        // Folder renames/deletes arrive without an extension.
        None => true,
        Some(e) => matches!(
            e.to_ascii_lowercase().as_str(),
            "jpg" | "jpeg" | "png" | "webp"
        ),
    }
}

fn rescan(app: &AppHandle) {
    let state = app.state::<AppState>();
    if state.scanning.swap(true, Ordering::SeqCst) {
        return;
    }
    let folders = state
        .db
        .lock()
        .map(|db| db.folders())
        .ok()
        .and_then(|r| r.ok());
    if let Some(folders) = folders {
        match scanner::scan(&state.db, &folders, &state.art_dir, |_| {}) {
            Ok(p) if p.added > 0 || p.removed > 0 || p.errors > 0 => {
                let _ = app.emit("library-changed", &p);
            }
            Ok(_) => {}
            Err(e) => log::warn!("folder watch rescan failed: {e}"),
        }
    }
    state.scanning.store(false, Ordering::SeqCst);
}

/// (Re)starts watching every library folder. Call after folders are added or removed.
pub fn restart(app: &AppHandle) {
    let state = app.state::<AppState>();
    let folders = match state.db.lock().map(|db| db.folders()) {
        Ok(Ok(f)) => f,
        _ => return,
    };
    let mut slot = state.watcher.lock().unwrap();
    *slot = None;
    if folders.is_empty() {
        return;
    }
    let handle = app.clone();
    let debouncer = new_debouncer(Duration::from_secs(3), move |res: DebounceEventResult| {
        if let Ok(events) = res {
            if events.iter().any(|e| relevant(&e.path)) {
                rescan(&handle);
            }
        }
    });
    let mut debouncer = match debouncer {
        Ok(d) => d,
        Err(e) => {
            log::warn!("can't watch folders: {e}");
            return;
        }
    };
    for f in &folders {
        if let Err(e) = debouncer
            .watcher()
            .watch(Path::new(f), RecursiveMode::Recursive)
        {
            log::info!("not watching {f}: {e}");
        }
    }
    *slot = Some(debouncer);
}

#[cfg(test)]
mod tests {
    use super::relevant;
    use std::path::Path;

    #[test]
    fn only_reacts_to_music_changes() {
        assert!(relevant(Path::new("/m/a/song.FLAC")));
        assert!(relevant(Path::new("/m/a/cover.jpg")));
        assert!(relevant(Path::new("/m/new folder")));
        assert!(!relevant(Path::new("/m/a/notes.txt")));
        assert!(!relevant(Path::new("/m/a/.song.mp3.part")));
    }
}
