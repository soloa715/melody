//! Melody's Android side. Rust calls into the Kotlin plugin for YouTube (NewPipeExtractor)
//! and for the media notification; nothing here is reachable from the web view.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::Wry;

#[cfg(target_os = "android")]
static HANDLE: OnceLock<tauri::plugin::PluginHandle<Wry>> = OnceLock::new();
#[cfg(not(target_os = "android"))]
static HANDLE: OnceLock<()> = OnceLock::new();

pub fn init() -> TauriPlugin<Wry> {
    Builder::new("newpipe")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            {
                let h = _api.register_android_plugin("com.melody.newpipe", "NewPipePlugin")?;
                let _ = HANDLE.set(h);
            }
            Ok(())
        })
        .build()
}

/// Calls a command of the Kotlin plugin.
pub async fn call<T: DeserializeOwned>(command: &str, args: impl Serialize) -> Result<T, String> {
    #[cfg(target_os = "android")]
    {
        let h = HANDLE.get().ok_or("Android plugin not ready")?;
        h.run_mobile_plugin_async::<T>(command, args)
            .await
            .map_err(|e| match e {
                tauri::plugin::mobile::PluginInvokeError::InvokeRejected(r) => {
                    r.message.unwrap_or_else(|| "failed".into())
                }
                other => other.to_string(),
            })
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (command, args, &HANDLE);
        Err("only on Android".into())
    }
}

#[derive(Deserialize)]
struct Json {
    json: String,
}

/// Calls a command that answers with a JSON string (shaped like yt-dlp's output).
pub async fn json(command: &str, args: impl Serialize) -> Result<serde_json::Value, String> {
    let out: Json = call(command, args).await?;
    serde_json::from_str(&out.json).map_err(|e| e.to_string())
}
