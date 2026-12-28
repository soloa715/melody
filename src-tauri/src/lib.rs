//! Melody – music client with letter-by-letter lyric rendering.

mod audiocache;
mod commands;
mod db;
mod discord;
mod downloads;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod gpu;
mod import;
mod lyrics;
mod names;
mod releases;
mod remote;
mod scanner;
mod server;
mod smart;
mod sources;
mod spotify_sync;
mod sync;
mod transcribe;
mod translate;
#[cfg(desktop)]
mod tray;
mod updater;
mod vibe;
mod watcher;

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use tauri::Manager;

pub struct AppState {
    pub db: Arc<Mutex<db::Db>>,
    pub art_dir: PathBuf,
    pub lyrics_dir: PathBuf,
    pub http: reqwest::Client,
    pub port: u16,
    pub token: String,
    pub scanning: Arc<AtomicBool>,
    pub watcher: Mutex<Option<watcher::Handle>>,
    pub remote: Mutex<Option<remote::Remote>>,
    pub remote_state: remote::Shared,
}

fn random_token() -> String {
    use rand::Rng;
    rand::thread_rng()
        .sample_iter(&rand::distributions::Alphanumeric)
        .take(32)
        .map(char::from)
        .collect()
}

fn init_state(app: &tauri::App) -> anyhow::Result<AppState> {
    let data = app.path().app_data_dir()?;
    let cache = app.path().app_cache_dir()?;
    let art_dir = cache.join("art");
    let lyrics_dir = data.join("lyrics");
    for d in [&data, &art_dir, &lyrics_dir] {
        std::fs::create_dir_all(d)?;
    }
    let db = Arc::new(Mutex::new(db::Db::open(&data.join("library.db"))?));
    let ytdlp_path = db.lock().unwrap().kv_get("ytdlp_path").ok().flatten();
    let discord_id = db
        .lock()
        .unwrap()
        .kv_get("discord_app_id")
        .ok()
        .flatten()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| discord::APP_ID.to_string());
    discord::start(discord_id);
    {
        let db = db.lock().unwrap();
        let get = |k: &str| db.kv_get(k).ok().flatten().unwrap_or_default();
        audiocache::init(
            cache.join("audio"),
            get("cache_enabled") != "0",
            get("cache_limit_mb")
                .parse()
                .unwrap_or(audiocache::DEFAULT_LIMIT_MB),
        );
    }
    downloads::init(data.join("downloads"));
    let bundled = app.path().resource_dir().ok().map(|r| r.join("tools"));
    sources::ytdlp::init(data.join("tools"), bundled, ytdlp_path);
    let http = reqwest::Client::builder()
        .user_agent(concat!(
            "Melody/",
            env!("CARGO_PKG_VERSION"),
            " (+https://github.com/soloa715/melody)"
        ))
        .build()?;
    let token = random_token();
    let port = tauri::async_runtime::block_on(server::start(
        token.clone(),
        art_dir.clone(),
        http.clone(),
        db.clone(),
    ))?;
    log::info!("media server on 127.0.0.1:{port}");
    Ok(AppState {
        db,
        art_dir,
        lyrics_dir,
        http,
        port,
        token,
        scanning: Arc::new(AtomicBool::new(false)),
        watcher: Mutex::new(None),
        remote: Mutex::new(None),
        remote_state: Default::default(),
    })
}

#[cfg(desktop)]
const MEDIA_KEYS: [(tauri_plugin_global_shortcut::Code, &str); 4] = {
    use tauri_plugin_global_shortcut::Code;
    [
        (Code::MediaPlayPause, "toggle"),
        (Code::MediaTrackNext, "next"),
        (Code::MediaTrackPrevious, "previous"),
        (Code::MediaStop, "stop"),
    ]
};

/// Forwards hardware media keys to the frontend as `media-key` events.
#[cfg(desktop)]
fn media_keys_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    use tauri::Emitter;
    use tauri_plugin_global_shortcut::ShortcutState;
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state() != ShortcutState::Pressed {
                return;
            }
            if let Some((_, action)) = MEDIA_KEYS.iter().find(|(c, _)| shortcut.key == *c) {
                let _ = app.emit("media-key", *action);
            }
        })
        .build()
}

/// Registers each media key separately: some systems don't have every key, and one
/// missing key must not stop the app from starting.
#[cfg(desktop)]
fn register_media_keys(app: &tauri::App) {
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};
    for (code, _) in MEDIA_KEYS {
        if let Err(e) = app.global_shortcut().register(Shortcut::new(None, code)) {
            log::info!("media key {code:?} unavailable: {e}");
        }
    }
}

/// Android: passes presses in the media notification (and on headsets) to the frontend
/// as the same `media-key` events desktop media keys send.
#[cfg(target_os = "android")]
fn phone_buttons(app: tauri::AppHandle) {
    use tauri::Emitter;
    #[derive(serde::Deserialize)]
    struct Press {
        action: String,
    }
    tauri::async_runtime::spawn(async move {
        // A press that opened Melody waits until the player can hear it.
        commands::PLAYER_READY.notified().await;
        loop {
            match tauri_plugin_newpipe::call::<Press>("nextAction", serde_json::json!({})).await {
                Ok(p) => {
                    let _ = app.emit("media-key", p.action);
                }
                Err(e) => {
                    log::warn!("media buttons: {e}");
                    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                }
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("melody_lib=info"))
        .init();

    let mut builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init());

    #[cfg(target_os = "android")]
    {
        builder = builder.plugin(tauri_plugin_newpipe::init());
    }

    #[cfg(desktop)]
    {
        use tauri_plugin_window_state::StateFlags;
        builder = builder
            // A second start only brings the window back.
            .plugin(tauri_plugin_single_instance::init(|app, args, _| {
                if !args.iter().any(|a| a == tray::HIDDEN) {
                    tray::show(app);
                }
            }))
            .plugin(tauri_plugin_autostart::init(
                tauri_plugin_autostart::MacosLauncher::LaunchAgent,
                Some(vec![tray::HIDDEN]),
            ))
            .plugin(
                tauri_plugin_window_state::Builder::default()
                    // Quitting from the tray must not make the next start invisible.
                    .with_state_flags(StateFlags::all() & !StateFlags::VISIBLE)
                    .build(),
            )
            .on_window_event(|w, e| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                    if tray::closing(w.app_handle()) {
                        api.prevent_close();
                    }
                }
            })
            .plugin(media_keys_plugin());
    }

    builder
        .setup(|app| {
            let state = init_state(app).map_err(|e| e.to_string())?;
            let http = state.http.clone();
            app.manage(state);
            // yt-dlp ready without any setup, and kept up to date.
            let handle = app.handle().clone();
            let (db, http2) = (app.state::<AppState>().db.clone(), http.clone());
            tauri::async_runtime::spawn(async move {
                use tauri::Emitter;
                sources::ytdlp::keep_ready(&http).await;
                let _ = handle.emit("ytdlp-changed", ());
            });
            // Covers for imported songs that didn't get one yet.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                use tauri::Emitter;
                if sources::catalog::fill_covers(&db, &http2).await > 0 {
                    let _ = handle.emit("covers-updated", ());
                }
            });
            sync::start(
                app.state::<AppState>().db.clone(),
                app.handle().clone(),
                app.state::<AppState>().http.clone(),
            );
            tauri::async_runtime::spawn(commands::follow_spotify_always(app.handle().clone()));
            #[cfg(target_os = "android")]
            phone_buttons(app.handle().clone());
            #[cfg(desktop)]
            watcher::restart(app.handle());
            #[cfg(desktop)]
            register_media_keys(app);
            #[cfg(desktop)]
            tray::start(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::server_info,
            commands::get_folders,
            commands::add_folder,
            commands::remove_folder,
            commands::scan_library,
            commands::get_tracks,
            commands::get_track,
            commands::search,
            commands::get_albums,
            commands::get_album_tracks,
            commands::get_artists,
            commands::get_artist_tracks,
            commands::get_home,
            commands::new_releases,
            commands::get_looks,
            commands::set_look,
            commands::translate_lyrics,
            commands::set_data_saver,
            commands::player_ready,
            commands::phone_car_library,
            commands::phone_watch_library,
            commands::track_from_watch,
            commands::phone_car_start,
            commands::tray_song,
            commands::background_options,
            commands::set_background_options,
            commands::get_favorites,
            commands::set_favorite,
            commands::get_playlists,
            commands::create_playlist,
            commands::rename_playlist,
            commands::delete_playlist,
            commands::get_playlist_tracks,
            commands::set_playlist_tracks,
            commands::add_to_playlist,
            commands::get_lyrics,
            commands::save_lyrics,
            commands::delete_saved_lyrics,
            commands::lyrics_choices,
            commands::choose_lyrics,
            commands::speech_models,
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            commands::speech_gpu,
            commands::speech_download,
            commands::speech_stop_download,
            commands::speech_delete,
            commands::ollama_models,
            commands::make_lyrics,
            commands::stop_lyrics,
            commands::lyrics_query,
            commands::keep_awake,
            commands::phone_volume,
            commands::sync_status,
            commands::sync_set_lan,
            commands::sync_set_name,
            commands::sync_share,
            commands::sync_main,
            commands::sync_set_now,
            commands::sync_pair_code,
            commands::sync_pair,
            commands::sync_unpair,
            commands::sync_now,
            commands::sync_play_on,
            commands::sync_take,
            commands::sync_control,
            commands::drive_sign_in,
            commands::drive_sign_out,
            commands::drive_sync,
            commands::import_tracks,
            commands::record_track_play,
            commands::radio_top,
            commands::radio_search,
            commands::podcast_search,
            commands::podcast_top,
            commands::podcast_feed,
            commands::podcast_subscriptions,
            commands::podcast_subscribe,
            commands::podcast_unsubscribe,
            commands::get_servers,
            commands::connect_server,
            commands::remove_server,
            commands::server_albums,
            commands::server_artists,
            commands::server_playlists,
            commands::server_search,
            commands::open_item,
            commands::get_youtube_key,
            commands::set_youtube_key,
            commands::youtube_search,
            commands::youtube_popular,
            commands::youtube_link,
            commands::discord_update,
            commands::is_phone,
            commands::phone_now_playing,
            commands::phone_music_access,
            commands::get_discord_app_id,
            commands::set_discord_app_id,
            commands::update_check,
            commands::update_install,
            commands::ytdlp_status,
            commands::ytdlp_install,
            commands::ytdlp_update,
            commands::ytdlp_set_path,
            commands::ytdlp_search,
            commands::ytdlp_open,
            commands::ytdlp_radio,
            commands::ytdlp_check,
            commands::song_failed,
            commands::ytdlp_prefetch,
            commands::catalog_search,
            commands::import_spotify_link,
            commands::spotify_links,
            commands::spotify_unlink,
            commands::spotify_sync,
            commands::spotify_auto,
            commands::set_spotify_auto,
            commands::cache_info,
            commands::set_cache,
            commands::clear_cache,
            commands::downloads,
            commands::download_song,
            commands::downloads_left,
            commands::stop_download,
            commands::remove_downloads,
            commands::ytdlp_download,
            commands::get_download_dir,
            commands::set_download_dir,
            commands::spotify_status,
            commands::spotify_login,
            commands::spotify_logout,
            commands::spotify_playlists,
            commands::spotify_playlist_tracks,
            commands::spotify_liked,
            commands::spotify_search,
            commands::spotify_devices,
            commands::spotify_state,
            commands::spotify_play,
            commands::spotify_cmd,
            commands::somafm_channels,
            commands::open_link,
            commands::import_playlist_file,
            commands::import_playlist_text,
            commands::export_playlist,
            commands::listenbrainz_user,
            commands::set_listenbrainz_token,
            commands::now_playing,
            commands::get_smart_playlists,
            commands::save_smart_playlist,
            commands::delete_smart_playlist,
            commands::smart_tracks,
            commands::find_duplicates,
            commands::remove_from_library,
            commands::edit_tags,
            commands::get_recap,
            commands::auto_dj,
            commands::remote_start,
            commands::remote_stop,
            commands::remote_status,
            commands::remote_update,
        ])
        .build(tauri::generate_context!())
        .expect("error while running Melody")
        .run(|_app, _event| {
            // Closing Melody in the middle of a song is no crash of the graphics card.
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            if let tauri::RunEvent::Exit = _event {
                gpu::done();
            }
            // Clicking Melody in the Dock brings the hidden window back.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                tray::show(_app);
            }
        });
}
