//! Tauri Commands - Bridge between Rust backend and Svelte frontend

use crate::audio::{AudioEngine, PlaybackState, RepeatMode, TrackInfo};
use crate::library::Library;
use crate::lyrics::{
    available_animations, color_presets, create_enhanced_lrc, parse_enhanced_lrc, parse_lrc,
    parse_lyrics_file, Lyrics,
};
use crate::metadata::{
    extract_album_art_base64, get_embedded_lyrics, read_metadata, save_lyrics_to_file,
};
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State};
use tracing::{error, info};

// ============================================
// Audio Commands
// ============================================

#[tauri::command]
pub async fn play(audio: State<'_, AudioEngine>, track: TrackInfo) -> Result<(), String> {
    audio.play_track(track).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn pause(audio: State<'_, AudioEngine>) -> Result<(), String> {
    audio.pause();
    Ok(())
}

#[tauri::command]
pub async fn stop(audio: State<'_, AudioEngine>) -> Result<(), String> {
    audio.stop();
    Ok(())
}

#[tauri::command]
pub async fn seek(audio: State<'_, AudioEngine>, position: f64) -> Result<(), String> {
    use std::time::Duration;
    audio
        .seek(Duration::from_secs_f64(position))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_volume(audio: State<'_, AudioEngine>, volume: f32) -> Result<(), String> {
    audio.set_volume(volume);
    Ok(())
}

#[tauri::command]
pub async fn get_volume(audio: State<'_, AudioEngine>) -> Result<f32, String> {
    Ok(audio.get_volume())
}

#[tauri::command]
pub async fn get_position(audio: State<'_, AudioEngine>) -> Result<f64, String> {
    Ok(audio.get_position().as_secs_f64())
}

#[tauri::command]
pub async fn get_duration(audio: State<'_, AudioEngine>) -> Result<f64, String> {
    Ok(audio.get_duration().as_secs_f64())
}

#[tauri::command]
pub async fn get_playback_state(audio: State<'_, AudioEngine>) -> Result<PlaybackState, String> {
    Ok(audio.get_playback_state())
}

#[tauri::command]
pub async fn get_current_track(audio: State<'_, AudioEngine>) -> Result<Option<TrackInfo>, String> {
    Ok(audio.get_current_track())
}

#[tauri::command]
pub async fn set_queue(
    audio: State<'_, AudioEngine>,
    tracks: Vec<TrackInfo>,
) -> Result<(), String> {
    audio.set_queue(tracks);
    Ok(())
}

#[tauri::command]
pub async fn get_queue(audio: State<'_, AudioEngine>) -> Result<Vec<TrackInfo>, String> {
    Ok(audio.get_queue())
}

#[tauri::command]
pub async fn next_track(audio: State<'_, AudioEngine>) -> Result<Option<TrackInfo>, String> {
    Ok(audio.next_track())
}

#[tauri::command]
pub async fn prev_track(audio: State<'_, AudioEngine>) -> Result<Option<TrackInfo>, String> {
    Ok(audio.prev_track())
}

#[tauri::command]
pub async fn set_shuffle(audio: State<'_, AudioEngine>, enabled: bool) -> Result<(), String> {
    audio.set_shuffle(enabled);
    Ok(())
}

#[tauri::command]
pub async fn get_shuffle(audio: State<'_, AudioEngine>) -> Result<bool, String> {
    Ok(audio.get_shuffle())
}

#[tauri::command]
pub async fn set_repeat_mode(
    audio: State<'_, AudioEngine>,
    mode: RepeatMode,
) -> Result<(), String> {
    audio.set_repeat_mode(mode);
    Ok(())
}

#[tauri::command]
pub async fn get_repeat_mode(audio: State<'_, AudioEngine>) -> Result<RepeatMode, String> {
    Ok(audio.get_repeat_mode())
}

// ============================================
// Library Commands
// ============================================

#[tauri::command]
pub async fn scan_folder(
    library: State<'_, Library>,
    path: String,
) -> Result<crate::library::ScanResult, String> {
    let path = PathBuf::from(path);
    library
        .add_music_folder(path.clone())
        .await
        .map_err(|e| e.to_string())?;
    library.scan_folder(&path).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn scan_library(
    library: State<'_, Library>,
) -> Result<crate::library::ScanResult, String> {
    library.scan().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_tracks(
    library: State<'_, Library>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<Vec<TrackInfo>, String> {
    library
        .get_tracks(limit, offset)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_track(
    library: State<'_, Library>,
    id: String,
) -> Result<Option<TrackInfo>, String> {
    library.get_track(&id).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn search(
    library: State<'_, Library>,
    query: String,
    limit: Option<i64>,
) -> Result<Vec<TrackInfo>, String> {
    library
        .search(&query, limit)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_artists(library: State<'_, Library>) -> Result<Vec<String>, String> {
    library.get_artists().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_albums(
    library: State<'_, Library>,
    artist: Option<String>,
) -> Result<Vec<crate::library::AlbumInfo>, String> {
    library
        .get_albums(artist.as_deref())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_album_tracks(
    library: State<'_, Library>,
    album: String,
    artist: Option<String>,
) -> Result<Vec<TrackInfo>, String> {
    library
        .get_album_tracks(&album, artist.as_deref())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_recently_played(
    library: State<'_, Library>,
    limit: i64,
) -> Result<Vec<TrackInfo>, String> {
    library
        .get_recently_played(limit)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_most_played(
    library: State<'_, Library>,
    limit: i64,
) -> Result<Vec<TrackInfo>, String> {
    library
        .get_most_played(limit)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn increment_play_count(
    library: State<'_, Library>,
    track_id: String,
) -> Result<(), String> {
    library
        .increment_play_count(&track_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_music_folders(library: State<'_, Library>) -> Result<Vec<String>, String> {
    let folders = library.get_music_folders().await;
    Ok(folders
        .into_iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect())
}

#[tauri::command]
pub async fn add_music_folder(library: State<'_, Library>, path: String) -> Result<(), String> {
    library
        .add_music_folder(PathBuf::from(path))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn remove_music_folder(library: State<'_, Library>, path: String) -> Result<(), String> {
    library
        .remove_music_folder(&PathBuf::from(path))
        .await
        .map_err(|e| e.to_string())
}

// ============================================
// Playlist Commands
// ============================================

#[tauri::command]
pub async fn get_playlists(
    library: State<'_, Library>,
) -> Result<Vec<crate::library::Playlist>, String> {
    library.get_playlists().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn create_playlist(
    library: State<'_, Library>,
    name: String,
    description: Option<String>,
) -> Result<crate::library::Playlist, String> {
    library
        .create_playlist(&name, description.as_deref())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_playlist(library: State<'_, Library>, id: String) -> Result<(), String> {
    library
        .delete_playlist(&id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_playlist_tracks(
    library: State<'_, Library>,
    playlist_id: String,
) -> Result<Vec<TrackInfo>, String> {
    library
        .get_playlist_tracks(&playlist_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_to_playlist(
    library: State<'_, Library>,
    playlist_id: String,
    track_id: String,
) -> Result<(), String> {
    library
        .add_to_playlist(&playlist_id, &track_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn remove_from_playlist(
    library: State<'_, Library>,
    playlist_id: String,
    track_id: String,
) -> Result<(), String> {
    library
        .remove_from_playlist(&playlist_id, &track_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn reorder_playlist(
    library: State<'_, Library>,
    playlist_id: String,
    track_ids: Vec<String>,
) -> Result<(), String> {
    library
        .reorder_playlist(&playlist_id, track_ids)
        .await
        .map_err(|e| e.to_string())
}

// ============================================
// Lyrics Commands
// ============================================

#[tauri::command]
pub async fn get_lyrics(app: AppHandle, track_id: String) -> Result<Option<Lyrics>, String> {
    let lyrics_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("lyrics");
    let path = lyrics_dir.join(format!("{}.json", track_id));
    if path.exists() {
        Ok(Some(Lyrics::load_json(&path).map_err(|e| e.to_string())?))
    } else {
        // Try LRC file
        let lrc_path = lyrics_dir.join(format!("{}.lrc", track_id));
        if lrc_path.exists() {
            Ok(Some(
                parse_lyrics_file(&lrc_path).map_err(|e| e.to_string())?,
            ))
        } else {
            Ok(None)
        }
    }
}

#[tauri::command]
pub async fn save_lyrics(app: AppHandle, track_id: String, lyrics: Lyrics) -> Result<(), String> {
    let lyrics_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("lyrics");
    std::fs::create_dir_all(&lyrics_dir).map_err(|e| e.to_string())?;
    let path = lyrics_dir.join(format!("{}.json", track_id));
    lyrics.save_json(&path).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn parse_lrc_command(content: String) -> Result<Lyrics, String> {
    parse_lrc(&content).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn parse_enhanced_lrc_command(content: String) -> Result<Lyrics, String> {
    parse_enhanced_lrc(&content).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn download_lyrics(
    app: AppHandle,
    track_id: String,
    artist: String,
    title: String,
) -> Result<Option<Lyrics>, String> {
    // This would integrate with a lyrics API (Musixmatch, Genius, LRCLIB, etc.)
    // For now, return None - implement with your preferred lyrics provider
    let _ = (app, track_id, artist, title);
    Ok(None)
}

#[tauri::command]
pub async fn get_available_animations() -> Result<Vec<String>, String> {
    Ok(available_animations()
        .into_iter()
        .map(|s| s.to_string())
        .collect())
}

#[tauri::command]
pub async fn get_color_presets() -> Result<Vec<String>, String> {
    Ok(color_presets().into_iter().map(|s| s.to_string()).collect())
}

// ============================================
// Metadata Commands
// ============================================

#[tauri::command]
pub async fn get_album_art(app: AppHandle, track_id: String) -> Result<Option<String>, String> {
    let library = app.state::<Library>();
    let track = library
        .get_track(&track_id)
        .await
        .map_err(|e| e.to_string())?;
    if let Some(track) = track {
        extract_album_art_base64(&PathBuf::from(&track.path)).map_err(|e| e.to_string())
    } else {
        Ok(None)
    }
}

#[tauri::command]
pub async fn get_embedded_lyrics(path: String) -> Result<Option<String>, String> {
    get_embedded_lyrics(&PathBuf::from(path)).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn save_lyrics_to_file(path: String, lyrics: String, synced: bool) -> Result<(), String> {
    save_lyrics_to_file(&PathBuf::from(path), &lyrics, synced).map_err(|e| e.to_string())
}

// ============================================
// Settings Commands
// ============================================

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct Settings {
    pub theme: String,       // "dark", "light", "system"
    pub equalizer: Vec<f32>, // 10-band EQ
    pub crossfade: f64,      // seconds
    pub normalize_volume: bool,
    pub gapless_playback: bool,
    pub show_lyrics: bool,
    pub lyrics_font_size: f32,
    pub lyrics_animation_speed: f32,
    pub background_blur: f32,
    pub auto_fetch_lyrics: bool,
    pub lyrics_provider: String,
    pub last_folder: Option<String>,
    pub window_state: Option<WindowState>,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct WindowState {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub maximized: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "system".to_string(),
            equalizer: vec![0.0; 10],
            crossfade: 0.0,
            normalize_volume: false,
            gapless_playback: true,
            show_lyrics: true,
            lyrics_font_size: 1.0,
            lyrics_animation_speed: 1.0,
            background_blur: 0.5,
            auto_fetch_lyrics: true,
            lyrics_provider: "lrclib".to_string(),
            last_folder: None,
            window_state: None,
        }
    }
}

#[tauri::command]
pub async fn get_settings(app: AppHandle) -> Result<Settings, String> {
    let store = tauri_plugin_store::StoreBuilder::new("settings.json").build(&app);
    let settings = store.get("settings").await.map_err(|e| e.to_string())?;
    Ok(serde_json::from_value(settings).unwrap_or_default())
}

#[tauri::command]
pub async fn set_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    let store = tauri_plugin_store::StoreBuilder::new("settings.json").build(&app);
    store
        .set(
            "settings",
            serde_json::to_value(settings).map_err(|e| e.to_string()),
        )
        .await
        .map_err(|e| e.to_string())?;
    store.save().await.map_err(|e| e.to_string())
}

// ============================================
// System Commands
// ============================================

#[tauri::command]
pub async fn open_external(url: String) -> Result<(), String> {
    tauri_plugin_opener::open_url(url, None::<String>).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn pick_folder(app: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let folder = app
        .dialog()
        .file()
        .pick_folder()
        .await
        .map_err(|e| e.to_string())?;
    Ok(folder.map(|p| p.to_string_lossy().to_string()))
}

#[tauri::command]
pub async fn pick_file(app: AppHandle, filters: Vec<FileFilter>) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let mut dialog = app.dialog().file();
    for filter in filters {
        dialog = dialog.add_filter(filter.name, &filter.extensions);
    }
    let file = dialog.pick_file().await.map_err(|e| e.to_string())?;
    Ok(file.map(|p| p.to_string_lossy().to_string()))
}

#[derive(serde::Deserialize)]
pub struct FileFilter {
    pub name: String,
    pub extensions: Vec<String>,
}

#[tauri::command]
pub async fn show_notification(app: AppHandle, title: String, body: String) -> Result<(), String> {
    use tauri_plugin_notification::NotificationExt;
    app.notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_app_version() -> Result<String, String> {
    Ok(env!("CARGO_PKG_VERSION").to_string())
}

#[tauri::command]
pub async fn check_updates(app: AppHandle) -> Result<bool, String> {
    use tauri_plugin_updater::UpdaterExt;
    let update = app.updater().check().await.map_err(|e| e.to_string())?;
    Ok(update.is_some())
}
