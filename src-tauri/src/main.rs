//! Melody - Music Client with Custom Lyric Rendering
//!
//!      ♫  M E L O D Y  ♫
//!    ┏━━━━━━━━━━━━━━━━━━━┓
//!    ┃  ███╗   ███╗ ██████╗ ┃
//!    ┃  ████╗ ████║██╔═══██╗┃
//!    ┃  ██╔████╔██║██║   ██║┃
//!    ┃  ██║╚██╔╝██║██║   ██║┃
//!    ┃  ██║ ╚═╝ ██║╚██████╔╝┃
//!    ┃  ╚═╝     ╚═╝ ╚═════╝ ┃
//!    ┗━━━━━━━━━━━━━━━━━━━┛

mod audio;
mod commands;
mod library;
mod lyrics;
mod metadata;

use anyhow::Result;
use tauri::Manager;
use tracing_subscriber::{fmt, EnvFilter};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() -> Result<()> {
    // Initialize logging
    fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("melody=debug".parse()?))
        .init();

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_window_state::Builder::new().build())
        .setup(|app| {
            // Initialize audio engine
            let audio_engine = audio::AudioEngine::new()?;
            app.manage(audio_engine);

            // Initialize library
            let library = library::Library::new(app.handle().clone())?;
            app.manage(library);

            // Set up global shortcuts
            #[cfg(desktop)]
            {
                use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};
                app.global_shortcut().register(Shortcut::new("Space")?)?;
                app.global_shortcut()
                    .register(Shortcut::new("MediaPlayPause")?)?;
                app.global_shortcut()
                    .register(Shortcut::new("MediaNextTrack")?)?;
                app.global_shortcut()
                    .register(Shortcut::new("MediaPreviousTrack")?)?;
                app.global_shortcut()
                    .register(Shortcut::new("MediaStop")?)?;
            }

            // Mobile lifecycle handling
            #[cfg(mobile)]
            {
                use tauri::RunEvent;
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    // Handle Android lifecycle events
                });
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Audio commands
            commands::audio::play,
            commands::audio::pause,
            commands::audio::stop,
            commands::audio::seek,
            commands::audio::set_volume,
            commands::audio::get_position,
            commands::audio::get_duration,
            commands::audio::set_queue,
            commands::audio::next_track,
            commands::audio::prev_track,
            commands::audio::shuffle,
            commands::audio::repeat_mode,
            // Library commands
            commands::library::scan_folder,
            commands::library::get_tracks,
            commands::library::get_track,
            commands::library::search,
            commands::library::get_playlists,
            commands::library::create_playlist,
            commands::library::add_to_playlist,
            commands::library::remove_from_playlist,
            commands::library::get_album_art,
            // Lyrics commands
            commands::lyrics::get_lyrics,
            commands::lyrics::save_lyrics,
            commands::lyrics::parse_lrc,
            commands::lyrics::parse_enhanced_lrc,
            commands::lyrics::download_lyrics,
            // Settings commands
            commands::settings::get_settings,
            commands::settings::set_settings,
        ])
        .build(tauri::generate_context!())?;

    builder.run(|_app_handle, event| {
        #[cfg(mobile)]
        {
            use tauri::RunEvent;
            match event {
                RunEvent::ExitRequested { api, .. } => {
                    api.prevent_exit();
                }
                RunEvent::WindowEvent { label, event, .. } => {
                    if label == "main" {
                        match event {
                            tauri::WindowEvent::CloseRequested { api, .. } => {
                                api.prevent_close();
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
    });

    Ok(())
}
