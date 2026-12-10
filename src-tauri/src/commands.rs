//! Commands the frontend calls with `invoke`. Arguments arrive in camelCase from JS.

use crate::db::{Album, Artist, Playlist, Stats, Track};
use crate::lyrics::{self, FoundLyrics};
use crate::scanner::{self, ScanProgress};
use crate::AppState;
use serde::Serialize;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, State};

type Res<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Runs a database closure on a blocking thread.
async fn with_db<T: Send + 'static>(
    state: &State<'_, AppState>,
    f: impl FnOnce(&mut crate::db::Db) -> anyhow::Result<T> + Send + 'static,
) -> Res<T> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut db = db.lock().map_err(err)?;
        f(&mut db).map_err(err)
    })
    .await
    .map_err(err)?
}

#[derive(Serialize)]
pub struct ServerInfo {
    port: u16,
    token: String,
}

#[tauri::command]
pub fn server_info(state: State<'_, AppState>) -> ServerInfo {
    ServerInfo {
        port: state.port,
        token: state.token.clone(),
    }
}

// ---------- folders & scanning ----------

#[tauri::command]
pub async fn get_folders(state: State<'_, AppState>) -> Res<Vec<String>> {
    with_db(&state, |db| db.folders()).await
}

#[tauri::command]
pub async fn add_folder(state: State<'_, AppState>, path: String) -> Res<()> {
    with_db(&state, move |db| db.add_folder(&path)).await
}

#[tauri::command]
pub async fn remove_folder(state: State<'_, AppState>, path: String) -> Res<()> {
    with_db(&state, move |db| db.remove_folder(&path)).await
}

/// Rescans every folder, emitting `scan-progress` events along the way.
#[tauri::command]
pub async fn scan_library(app: AppHandle, state: State<'_, AppState>) -> Res<ScanProgress> {
    if state.scanning.swap(true, Ordering::SeqCst) {
        return Err("A scan is already running".into());
    }
    let folders = with_db(&state, |db| db.folders()).await;
    let db = state.db.clone();
    let art_dir = state.art_dir.clone();
    let scanning = state.scanning.clone();
    let result = match folders {
        Ok(folders) => tauri::async_runtime::spawn_blocking(move || {
            scanner::scan(&db, &folders, &art_dir, |p| {
                let _ = app.emit("scan-progress", p);
            })
            .map_err(err)
        })
        .await
        .map_err(err)
        .and_then(|r| r),
        Err(e) => Err(e),
    };
    scanning.store(false, Ordering::SeqCst);
    result
}

// ---------- library ----------

#[tauri::command]
pub async fn get_tracks(state: State<'_, AppState>) -> Res<Vec<Track>> {
    with_db(&state, |db| db.tracks()).await
}

#[tauri::command]
pub async fn get_track(state: State<'_, AppState>, id: String) -> Res<Option<Track>> {
    with_db(&state, move |db| db.track(&id)).await
}

#[tauri::command]
pub async fn search(state: State<'_, AppState>, query: String) -> Res<Vec<Track>> {
    with_db(&state, move |db| db.search(&query)).await
}

#[tauri::command]
pub async fn get_albums(state: State<'_, AppState>) -> Res<Vec<Album>> {
    with_db(&state, |db| db.albums()).await
}

#[tauri::command]
pub async fn get_album_tracks(
    state: State<'_, AppState>,
    album: String,
    artist: String,
) -> Res<Vec<Track>> {
    with_db(&state, move |db| db.album_tracks(&album, &artist)).await
}

#[tauri::command]
pub async fn get_artists(state: State<'_, AppState>) -> Res<Vec<Artist>> {
    with_db(&state, |db| db.artists()).await
}

#[tauri::command]
pub async fn get_artist_tracks(state: State<'_, AppState>, artist: String) -> Res<Vec<Track>> {
    with_db(&state, move |db| db.artist_tracks(&artist)).await
}

#[derive(Serialize)]
pub struct Home {
    recently_added: Vec<Track>,
    recently_played: Vec<Track>,
    most_played: Vec<Track>,
    stats: Stats,
}

#[tauri::command]
pub async fn get_home(state: State<'_, AppState>) -> Res<Home> {
    with_db(&state, |db| {
        Ok(Home {
            recently_added: db.recently_added(24)?,
            recently_played: db.recently_played(24)?,
            most_played: db.most_played(24)?,
            stats: db.stats()?,
        })
    })
    .await
}

#[tauri::command]
pub async fn get_favorites(state: State<'_, AppState>) -> Res<Vec<Track>> {
    with_db(&state, |db| db.favorites()).await
}

#[tauri::command]
pub async fn set_favorite(state: State<'_, AppState>, id: String, favorite: bool) -> Res<()> {
    with_db(&state, move |db| db.set_favorite(&id, favorite)).await
}

#[tauri::command]
pub async fn record_play(state: State<'_, AppState>, id: String) -> Res<()> {
    with_db(&state, move |db| db.record_play(&id)).await
}

// ---------- playlists ----------

#[tauri::command]
pub async fn get_playlists(state: State<'_, AppState>) -> Res<Vec<Playlist>> {
    with_db(&state, |db| db.playlists()).await
}

#[tauri::command]
pub async fn create_playlist(state: State<'_, AppState>, name: String) -> Res<Playlist> {
    with_db(&state, move |db| db.create_playlist(&name)).await
}

#[tauri::command]
pub async fn rename_playlist(state: State<'_, AppState>, id: String, name: String) -> Res<()> {
    with_db(&state, move |db| db.rename_playlist(&id, &name)).await
}

#[tauri::command]
pub async fn delete_playlist(state: State<'_, AppState>, id: String) -> Res<()> {
    with_db(&state, move |db| db.delete_playlist(&id)).await
}

#[tauri::command]
pub async fn get_playlist_tracks(state: State<'_, AppState>, id: String) -> Res<Vec<Track>> {
    with_db(&state, move |db| db.playlist_tracks(&id)).await
}

#[tauri::command]
pub async fn set_playlist_tracks(
    state: State<'_, AppState>,
    id: String,
    track_ids: Vec<String>,
) -> Res<()> {
    with_db(&state, move |db| db.set_playlist_tracks(&id, &track_ids)).await
}

#[tauri::command]
pub async fn add_to_playlist(
    state: State<'_, AppState>,
    id: String,
    track_ids: Vec<String>,
) -> Res<()> {
    with_db(&state, move |db| db.add_to_playlist(&id, &track_ids)).await
}

// ---------- lyrics ----------

/// Finds lyrics locally, then online when `online` is true.
#[tauri::command]
pub async fn get_lyrics(
    state: State<'_, AppState>,
    track_id: String,
    online: bool,
) -> Res<Option<FoundLyrics>> {
    let Some(track) = with_db(&state, move |db| db.track(&track_id)).await? else {
        return Ok(None);
    };
    let dir = state.lyrics_dir.clone();
    let t = track.clone();
    let local = tauri::async_runtime::spawn_blocking(move || lyrics::find_local(&t, &dir))
        .await
        .map_err(err)?;
    if local.is_some() || !online {
        return Ok(local);
    }
    let fetched = lyrics::fetch_online(&state.http, &track)
        .await
        .map_err(err)?;
    // Cache online results so they work offline and load instantly next time.
    if let Some(f) = &fetched {
        if !f.text.is_empty() {
            let _ = std::fs::write(lyrics::saved_path(&state.lyrics_dir, &track.id), &f.text);
        }
    }
    Ok(fetched)
}

#[tauri::command]
pub async fn save_lyrics(state: State<'_, AppState>, track_id: String, text: String) -> Res<()> {
    std::fs::write(lyrics::saved_path(&state.lyrics_dir, &track_id), text).map_err(err)
}

#[tauri::command]
pub async fn delete_saved_lyrics(state: State<'_, AppState>, track_id: String) -> Res<()> {
    let p = lyrics::saved_path(&state.lyrics_dir, &track_id);
    if p.exists() {
        std::fs::remove_file(p).map_err(err)?;
    }
    Ok(())
}
