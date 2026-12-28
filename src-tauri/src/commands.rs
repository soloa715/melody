//! Commands the frontend calls with `invoke`. Arguments arrive in camelCase from JS.

use crate::db::{Album, Artist, Playlist, Stats, Track};
use crate::lyrics::{self, FoundLyrics};
use crate::scanner::{self, ScanProgress};
use crate::transcribe;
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
pub async fn add_folder(app: AppHandle, state: State<'_, AppState>, path: String) -> Res<()> {
    with_db(&state, move |db| db.add_folder(&path)).await?;
    crate::watcher::restart(&app);
    Ok(())
}

#[tauri::command]
pub async fn remove_folder(app: AppHandle, state: State<'_, AppState>, path: String) -> Res<()> {
    with_db(&state, move |db| db.remove_folder(&path)).await?;
    crate::watcher::restart(&app);
    Ok(())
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

/// New albums and singles by the artists played most.
#[tauri::command]
pub async fn new_releases(state: State<'_, AppState>) -> Res<Vec<Item>> {
    crate::releases::new_releases(&state.db, &state.http)
        .await
        .map_err(err)
}

/// How playlists look and where they are in the list: (playlist id, JSON).
#[tauri::command]
pub async fn get_looks(state: State<'_, AppState>) -> Res<Vec<(String, String)>> {
    with_db(&state, |db| {
        let all = db.marks("look")?;
        Ok(all.into_iter().map(|(id, look, _)| (id, look)).collect())
    })
    .await
}

#[tauri::command]
pub async fn set_look(state: State<'_, AppState>, id: String, look: String) -> Res<()> {
    with_db(&state, move |db| {
        db.set_mark("look", &id, &look, crate::db::now())
    })
    .await?;
    crate::sync::changed();
    Ok(())
}

/// Lyrics in the language `to` and in Latin letters, line by line.
#[tauri::command]
pub async fn translate_lyrics(
    state: State<'_, AppState>,
    lines: Vec<String>,
    to: String,
) -> Res<crate::translate::Translated> {
    if to.len() > 10 || !to.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("Unknown language".into());
    }
    let key = crate::translate::key(&lines, &to);
    let k = key.clone();
    if let Some(kept) = with_db(&state, move |db| db.kv_get(&k)).await? {
        if let Ok(t) = serde_json::from_str(&kept) {
            return Ok(t);
        }
    }
    let t = crate::translate::translate(&state.http, &lines, &to)
        .await
        .map_err(err)?;
    let text = serde_json::to_string(&t).map_err(err)?;
    with_db(&state, move |db| db.kv_set(&key, &text)).await?;
    Ok(t)
}

/// Turns the data saver on or off and answers whether the phone is on mobile data (or
/// another connection that is paid by use). Songs come smaller only while it is.
#[tauri::command]
pub async fn set_data_saver(on: bool) -> Res<bool> {
    #[cfg(target_os = "android")]
    let metered = {
        #[derive(serde::Deserialize)]
        struct Answer {
            metered: bool,
        }
        let a: Answer = tauri_plugin_newpipe::call("network", serde_json::json!({})).await?;
        a.metered
    };
    #[cfg(not(target_os = "android"))]
    let metered = false;
    ytdlp::set_saving_data(on && metered);
    Ok(metered)
}

/// What the tray icon shows.
#[tauri::command]
pub fn tray_song(app: AppHandle, song: String, playing: bool) {
    #[cfg(desktop)]
    crate::tray::set(&app, &song, playing);
    #[cfg(not(desktop))]
    let _ = (app, song, playing);
}

#[derive(Serialize, serde::Deserialize)]
pub struct BackgroundOptions {
    /// When closing the window leaves Melody playing: "playing", "always" or "never".
    close: String,
    /// Melody starts with the computer, in the tray.
    autostart: bool,
}

#[tauri::command]
pub fn background_options(app: AppHandle) -> Res<BackgroundOptions> {
    #[cfg(desktop)]
    {
        use tauri_plugin_autostart::ManagerExt;
        Ok(BackgroundOptions {
            close: crate::tray::mode(&app),
            autostart: app.autolaunch().is_enabled().unwrap_or(false),
        })
    }
    #[cfg(not(desktop))]
    {
        let _ = app;
        Err("Only on computers".into())
    }
}

#[tauri::command]
pub async fn set_background_options(
    app: AppHandle,
    state: State<'_, AppState>,
    options: BackgroundOptions,
) -> Res<()> {
    #[cfg(desktop)]
    {
        use tauri_plugin_autostart::ManagerExt;
        let auto = app.autolaunch();
        if auto.is_enabled().unwrap_or(false) != options.autostart {
            match options.autostart {
                true => auto.enable(),
                false => auto.disable(),
            }
            .map_err(err)?;
        }
    }
    #[cfg(not(desktop))]
    let _ = app;
    with_db(&state, move |db| db.kv_set("close_to_tray", &options.close)).await
}

#[tauri::command]
pub async fn get_favorites(state: State<'_, AppState>) -> Res<Vec<Track>> {
    with_db(&state, |db| db.favorites()).await
}

#[tauri::command]
pub async fn set_favorite(state: State<'_, AppState>, id: String, favorite: bool) -> Res<()> {
    let r = with_db(&state, move |db| db.set_favorite(&id, favorite)).await;
    crate::sync::changed();
    r
}

// ---------- playlists ----------

#[tauri::command]
pub async fn get_playlists(state: State<'_, AppState>) -> Res<Vec<Playlist>> {
    with_db(&state, |db| db.playlists()).await
}

#[tauri::command]
pub async fn create_playlist(state: State<'_, AppState>, name: String) -> Res<Playlist> {
    let r = with_db(&state, move |db| db.create_playlist(&name)).await;
    crate::sync::changed();
    r
}

#[tauri::command]
pub async fn rename_playlist(state: State<'_, AppState>, id: String, name: String) -> Res<()> {
    let r = with_db(&state, move |db| db.rename_playlist(&id, &name)).await;
    crate::sync::changed();
    r
}

#[tauri::command]
pub async fn delete_playlist(state: State<'_, AppState>, id: String) -> Res<()> {
    let r = with_db(&state, move |db| db.delete_playlist(&id)).await;
    crate::sync::changed();
    r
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
    let r = with_db(&state, move |db| db.set_playlist_tracks(&id, &track_ids)).await;
    crate::sync::changed();
    r
}

#[tauri::command]
pub async fn add_to_playlist(
    state: State<'_, AppState>,
    id: String,
    track_ids: Vec<String>,
) -> Res<()> {
    let r = with_db(&state, move |db| db.add_to_playlist(&id, &track_ids)).await;
    crate::sync::changed();
    r
}

// ---------- lyrics ----------

/// Finds lyrics locally, then online when `online` is true. Takes the whole track so
/// online songs (not in the database) work too.
#[tauri::command]
pub async fn get_lyrics(
    state: State<'_, AppState>,
    track: Track,
    online: bool,
) -> Res<Option<FoundLyrics>> {
    if matches!(track.source.as_str(), "radio" | "podcast") {
        return Ok(None);
    }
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

/// LRCLIB results for a typed search, to pick the right lyrics by hand.
#[tauri::command]
pub async fn lyrics_choices(
    state: State<'_, AppState>,
    query: String,
    duration: f64,
) -> Res<Vec<lyrics::LyricsChoice>> {
    lyrics::choices(&state.http, &query, duration)
        .await
        .map_err(err)
}

/// Saves the chosen LRCLIB result as this song's lyrics.
#[tauri::command]
pub async fn choose_lyrics(
    state: State<'_, AppState>,
    track_id: String,
    id: i64,
) -> Res<FoundLyrics> {
    let mut f = lyrics::by_id(&state.http, id).await.map_err(err)?;
    std::fs::write(lyrics::saved_path(&state.lyrics_dir, &track_id), &f.text).map_err(err)?;
    f.source = "saved".into();
    Ok(f)
}

fn speech_dir(state: &State<'_, AppState>) -> std::path::PathBuf {
    state.lyrics_dir.with_file_name("speech-models")
}

/// Speech models Melody can run itself, and which are downloaded. Empty on phones.
#[tauri::command]
pub fn speech_models(state: State<'_, AppState>) -> Vec<transcribe::ModelInfo> {
    transcribe::models(&speech_dir(&state))
}

/// The graphics card the built-in models can use. `again`: use it although Melody closed
/// the last time it did.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[tauri::command]
pub async fn speech_gpu(state: State<'_, AppState>, again: bool) -> Res<crate::gpu::Gpu> {
    let dir = speech_dir(&state);
    tauri::async_runtime::spawn_blocking(move || {
        if again {
            crate::gpu::forgive(&dir);
        }
        crate::gpu::info(&dir)
    })
    .await
    .map_err(err)
}

#[tauri::command]
pub async fn speech_download(app: AppHandle, state: State<'_, AppState>, id: String) -> Res<()> {
    transcribe::download(&speech_dir(&state), &id, |done, total| {
        let _ = app.emit("speech-download", (done * 100 / total.max(1)).min(100));
    })
    .await
    .map_err(err)
}

#[tauri::command]
pub fn speech_stop_download() {
    transcribe::stop_download();
}

#[tauri::command]
pub fn speech_delete(state: State<'_, AppState>, id: String) -> Res<()> {
    transcribe::delete(&speech_dir(&state), &id).map_err(err)
}

#[tauri::command]
pub async fn ollama_models(
    state: State<'_, AppState>,
    address: String,
) -> Res<Vec<transcribe::OllamaModel>> {
    transcribe::ollama_models(&state.http, &address)
        .await
        .map_err(err)
}

/// Makes lyrics from a song's samples (the raw body: 16 kHz mono f32) and saves them,
/// unless it's a draft.
/// The job itself is in the "job" header, as percent-encoded JSON.
#[tauri::command]
pub async fn make_lyrics(
    app: AppHandle,
    state: State<'_, AppState>,
    request: tauri::ipc::Request<'_>,
) -> Res<FoundLyrics> {
    let job = request
        .headers()
        .get("job")
        .and_then(|h| h.to_str().ok())
        .and_then(|h| percent_encoding::percent_decode_str(h).decode_utf8().ok())
        .ok_or("no job")?;
    let job: transcribe::Job = serde_json::from_str(&job).map_err(err)?;
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("no samples".into());
    };
    let samples: Vec<f32> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    let text = transcribe::run(
        &state.http,
        speech_dir(&state),
        &job,
        samples,
        move |percent| {
            let _ = app.emit("speech-progress", percent);
        },
    )
    .await
    .map_err(err)?;
    if !job.draft {
        std::fs::write(lyrics::saved_path(&state.lyrics_dir, &job.track), &text).map_err(err)?;
    }
    Ok(FoundLyrics {
        text,
        synced: true,
        source: "made by speech to text".into(),
    })
}

#[tauri::command]
pub fn stop_lyrics(number: u64) {
    transcribe::stop(number);
}

/// The song's title and artist as a lyrics search would use them.
#[tauri::command]
pub fn lyrics_query(title: String, artist: String) -> String {
    let (t, a) = lyrics::clean_names(&title, &artist);
    format!("{a} {t}").trim().to_string()
}

#[tauri::command]
pub async fn delete_saved_lyrics(state: State<'_, AppState>, track_id: String) -> Res<()> {
    let p = lyrics::saved_path(&state.lyrics_dir, &track_id);
    if p.exists() {
        std::fs::remove_file(p).map_err(err)?;
    }
    Ok(())
}

// ---------- online sources ----------

use crate::sources::{
    self, jellyfin, links, plex, podcasts, radio, somafm, subsonic, webdav, Item, Page,
    SearchResults, Server,
};
use std::collections::HashSet;

/// Marks tracks the user favourited in Melody (online results don't know about it).
async fn mark(state: &State<'_, AppState>, mut tracks: Vec<Track>) -> Res<Vec<Track>> {
    let favs: HashSet<String> = with_db(state, |db| db.favorite_ids())
        .await?
        .into_iter()
        .collect();
    for t in &mut tracks {
        t.favorite = favs.contains(&t.id);
    }
    Ok(tracks)
}

async fn mark_page(state: &State<'_, AppState>, mut p: Page) -> Res<Page> {
    p.tracks = mark(state, std::mem::take(&mut p.tracks)).await?;
    Ok(p)
}

async fn mark_results(state: &State<'_, AppState>, mut r: SearchResults) -> Res<SearchResults> {
    r.tracks = mark(state, std::mem::take(&mut r.tracks)).await?;
    Ok(r)
}

/// Saves online tracks so they can be favourited or put in playlists.
#[tauri::command]
pub async fn import_tracks(state: State<'_, AppState>, tracks: Vec<Track>) -> Res<()> {
    let r = with_db(&state, move |db| db.import_tracks(&tracks)).await;
    crate::sync::changed();
    r
}

/// Counts a play. Online tracks are saved first so they show up in history, and the
/// source is told about the play where it keeps its own counts.
#[tauri::command]
pub async fn record_track_play(state: State<'_, AppState>, track: Track) -> Res<()> {
    let t = track.clone();
    with_db(&state, move |db| {
        if t.source != "local" {
            db.import_tracks(std::slice::from_ref(&t))?;
        }
        db.record_play(&t.id)
    })
    .await?;
    crate::sync::changed();
    if let Some((scheme, rest)) = track.uri.split_once("://") {
        if let Some((sid, id)) = rest.split_once('/') {
            if let Ok(s) = sources::server(&state.db, sid) {
                match scheme {
                    "subsonic" => subsonic::scrobble(&state.http, &s, id).await,
                    "jellyfin" => jellyfin::report_played(&state.http, &s, id).await,
                    "plex" => {
                        if let Some(key) = &track.extra {
                            plex::scrobble(&state.http, &s, key).await
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    let lb = listenbrainz_token(&state).await?;
    sources::listenbrainz::submit(&state.http, &lb, &track, Some(crate::db::now())).await;
    if track.source == "radio" {
        if let Some(uuid) = &track.extra {
            radio::count_click(&state.http, uuid).await;
        }
    }
    Ok(())
}

// radio

#[tauri::command]
pub async fn radio_top(state: State<'_, AppState>) -> Res<Vec<Track>> {
    let t = radio::top(&state.http, 60).await.map_err(err)?;
    mark(&state, t).await
}

#[tauri::command]
pub async fn radio_search(
    state: State<'_, AppState>,
    name: String,
    tag: String,
    country: String,
) -> Res<Vec<Track>> {
    let t = radio::search(&state.http, &name, &tag, &country, 100)
        .await
        .map_err(err)?;
    mark(&state, t).await
}

// podcasts

#[tauri::command]
pub async fn podcast_search(state: State<'_, AppState>, term: String) -> Res<Vec<Item>> {
    podcasts::search(&state.http, &term).await.map_err(err)
}

#[tauri::command]
pub async fn podcast_top(state: State<'_, AppState>) -> Res<Vec<Item>> {
    podcasts::top(&state.http).await.map_err(err)
}

#[tauri::command]
pub async fn podcast_feed(state: State<'_, AppState>, url: String) -> Res<Page> {
    let p = podcasts::feed(&state.http, &url).await.map_err(err)?;
    mark_page(&state, p).await
}

#[tauri::command]
pub async fn podcast_subscriptions(state: State<'_, AppState>) -> Res<Vec<Item>> {
    with_db(&state, |db| db.podcasts()).await
}

#[tauri::command]
pub async fn podcast_subscribe(state: State<'_, AppState>, item: Item) -> Res<()> {
    with_db(&state, move |db| db.subscribe(&item)).await
}

#[tauri::command]
pub async fn podcast_unsubscribe(state: State<'_, AppState>, url: String) -> Res<()> {
    with_db(&state, move |db| db.unsubscribe(&url)).await
}

// personal servers

#[tauri::command]
pub async fn get_servers(state: State<'_, AppState>) -> Res<Vec<Server>> {
    with_db(&state, |db| db.servers()).await
}

#[tauri::command]
pub async fn connect_server(
    state: State<'_, AppState>,
    kind: String,
    name: String,
    url: String,
    username: String,
    password: String,
) -> Res<Server> {
    let url = url.trim().to_string();
    let url = if url.starts_with("http://") || url.starts_with("https://") {
        url
    } else if kind == "plex" {
        // Plex servers on a home network usually speak plain http on port 32400.
        let with_port = if url.contains(':') {
            url
        } else {
            format!("{url}:32400")
        };
        format!("http://{with_port}")
    } else {
        format!("https://{url}")
    };
    let s = match kind.as_str() {
        "subsonic" => {
            subsonic::connect(&state.http, name.trim(), &url, username.trim(), &password).await
        }
        "jellyfin" => {
            jellyfin::connect(&state.http, name.trim(), &url, username.trim(), &password).await
        }
        "plex" => plex::connect(&state.http, name.trim(), &url, username.trim(), &password).await,
        "webdav" => {
            webdav::connect(&state.http, name.trim(), &url, username.trim(), &password).await
        }
        _ => return Err(format!("unknown server type {kind}")),
    }
    .map_err(err)?;
    let saved = s.clone();
    with_db(&state, move |db| db.save_server(&saved)).await?;
    Ok(s)
}

#[tauri::command]
pub async fn remove_server(state: State<'_, AppState>, id: String) -> Res<()> {
    with_db(&state, move |db| db.delete_server(&id)).await
}

#[tauri::command]
pub async fn server_albums(
    state: State<'_, AppState>,
    id: String,
    list: String,
    offset: u32,
) -> Res<Vec<Item>> {
    let s = sources::server(&state.db, &id).map_err(err)?;
    match s.kind.as_str() {
        "jellyfin" => jellyfin::albums(&state.http, &s, &list, offset).await,
        "plex" => plex::albums(&state.http, &s, &list, offset).await,
        "webdav" => Ok(vec![]),
        _ => subsonic::albums(&state.http, &s, &list, offset).await,
    }
    .map_err(err)
}

#[tauri::command]
pub async fn server_artists(state: State<'_, AppState>, id: String) -> Res<Vec<Item>> {
    let s = sources::server(&state.db, &id).map_err(err)?;
    match s.kind.as_str() {
        "jellyfin" => jellyfin::artists(&state.http, &s).await,
        "plex" => plex::artists(&state.http, &s).await,
        "webdav" => Ok(vec![]),
        _ => subsonic::artists(&state.http, &s).await,
    }
    .map_err(err)
}

#[tauri::command]
pub async fn server_playlists(state: State<'_, AppState>, id: String) -> Res<Vec<Item>> {
    let s = sources::server(&state.db, &id).map_err(err)?;
    match s.kind.as_str() {
        "jellyfin" => jellyfin::playlists(&state.http, &s).await,
        "plex" => plex::playlists(&state.http, &s).await,
        "webdav" => Ok(vec![]),
        _ => subsonic::playlists(&state.http, &s).await,
    }
    .map_err(err)
}

#[tauri::command]
pub async fn server_search(
    state: State<'_, AppState>,
    id: String,
    query: String,
) -> Res<SearchResults> {
    let s = sources::server(&state.db, &id).map_err(err)?;
    let r = match s.kind.as_str() {
        "jellyfin" => jellyfin::search(&state.http, &s, &query).await,
        "plex" => plex::search(&state.http, &s, &query).await,
        "webdav" => Ok(SearchResults::default()),
        _ => subsonic::search(&state.http, &s, &query).await,
    }
    .map_err(err)?;
    mark_results(&state, r).await
}

// opening any item (album, artist, playlist, podcast…) from any source

#[tauri::command]
pub async fn open_item(
    state: State<'_, AppState>,
    source: String,
    kind: String,
    id: String,
) -> Res<Page> {
    let p = match source.as_str() {
        "podcast" => podcasts::feed(&state.http, &id).await,
        "catalog" => sources::catalog::open(&state.http, &kind, &id).await,
        sid => {
            let s = sources::server(&state.db, sid).map_err(err)?;
            match s.kind.as_str() {
                "jellyfin" => jellyfin::open(&state.http, &s, &kind, &id).await,
                "plex" => plex::open(&state.http, &s, &kind, &id).await,
                "webdav" => webdav::open(&state.http, &s, &id).await,
                _ => subsonic::open(&state.http, &s, &kind, &id).await,
            }
        }
    }
    .map_err(err)?;
    mark_page(&state, p).await
}

// SomaFM

#[tauri::command]
pub async fn somafm_channels(state: State<'_, AppState>) -> Res<Vec<Track>> {
    let t = somafm::channels(&state.http).await.map_err(err)?;
    mark(&state, t).await
}

// Links and playlist import

#[tauri::command]
pub async fn open_link(state: State<'_, AppState>, url: String) -> Res<Vec<Track>> {
    ytdlp::not_soundcloud(&url).map_err(err)?;
    // Web pages (YouTube, Bandcamp…) go to yt-dlp; audio files and
    // playlists are read directly.
    let t = match links::open_link(&state.http, &url).await {
        Ok(t) => t,
        Err(e) if crate::sources::ytdlp::available().await => crate::sources::ytdlp::open(&url)
            .await
            .map_err(|y| format!("{y} ({e})"))?,
        Err(e) => return Err(err(e)),
    };
    mark(&state, t).await
}

#[derive(serde::Serialize, Clone)]
pub struct ImportProgress {
    pub done: usize,
    pub total: usize,
}

#[derive(serde::Serialize)]
pub struct ImportResult {
    pub playlist: Playlist,
    pub matched: usize,
    pub missing: Vec<String>,
}

/// Finds a playable song for one playlist entry.
async fn match_entry(
    db: &sources::SharedDb,
    http: &reqwest::Client,
    servers: &[Server],
    e: &links::Entry,
) -> Option<Track> {
    use crate::import::{best, query_for};
    if let Some(loc) = &e.location {
        if loc.starts_with("http://") || loc.starts_with("https://") {
            let live = e.duration <= 0.0 && !crate::scanner::is_audio(std::path::Path::new(loc));
            let mut t = links::url_track(loc, Some(e.title.clone()), live);
            if !e.artist.is_empty() {
                t.artist = e.artist.clone();
            }
            t.duration = e.duration.max(0.0);
            return Some(t);
        }
        let id = crate::scanner::track_id(loc);
        if let Ok(Some(t)) = db.lock().unwrap().track(&id) {
            return Some(t);
        }
    }
    if e.title.is_empty() {
        return None;
    }
    let q = query_for(e);
    let local = db.lock().unwrap().search(&q).unwrap_or_default();
    if let Some(t) = best(e, &local) {
        return Some(t.clone());
    }
    for s in servers {
        let r = match s.kind.as_str() {
            "subsonic" => subsonic::search(http, s, &q).await,
            "jellyfin" => jellyfin::search(http, s, &q).await,
            "plex" => plex::search(http, s, &q).await,
            _ => continue,
        };
        if let Ok(r) = r {
            if let Some(t) = best(e, &r.tracks) {
                return Some(t.clone());
            }
        }
    }
    // Last stop: a catalogue song, found on YouTube Music when it's first played.
    if crate::sources::ytdlp::available().await {
        use crate::sources::catalog;
        let w = catalog::Wanted {
            title: e.title.clone(),
            artist: e.artist.clone(),
            album: e.album.clone(),
            duration: e.duration.max(0.0),
            deezer: None,
        };
        return Some(match catalog::lookup(http, &w).await {
            Some(t) => t,
            None => catalog::song(w, None),
        });
    }
    None
}

/// Finds playable songs for playlist entries, telling the screen how far it is.
async fn match_entries(
    app: &AppHandle,
    state: &State<'_, AppState>,
    entries: Vec<links::Entry>,
) -> Res<Vec<(links::Entry, Option<Track>)>> {
    use futures::StreamExt;
    let total = entries.len();
    let servers = with_db(state, |db| db.servers()).await?;
    let db = state.db.clone();
    let http = state.http.clone();
    let done = std::sync::atomic::AtomicUsize::new(0);
    Ok(futures::stream::iter(entries)
        .map(|e| {
            let (db, http, servers, done) = (&db, &http, &servers, &done);
            async move {
                let t = match_entry(db, http, servers, &e).await;
                let n = done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                if n % 10 == 0 || n == total {
                    let _ = app.emit("import-progress", ImportProgress { done: n, total });
                }
                (e, t)
            }
        })
        .buffered(8)
        .collect()
        .await)
}

/// Looks for covers of new catalogue songs in the background.
fn fill_covers_soon(app: &AppHandle, state: &State<'_, AppState>, tracks: &[Track]) {
    if !tracks
        .iter()
        .any(|t| t.source == sources::catalog::SOURCE && t.art.is_none())
    {
        return;
    }
    let (db, http, app) = (state.db.clone(), state.http.clone(), app.clone());
    tauri::async_runtime::spawn(async move {
        if sources::catalog::fill_covers(&db, &http).await > 0 {
            let _ = app.emit("covers-updated", ());
        }
    });
}

async fn import_entries(
    app: &AppHandle,
    state: &State<'_, AppState>,
    name: String,
    entries: Vec<links::Entry>,
) -> Res<ImportResult> {
    if entries.is_empty() {
        return Err("No songs found in that playlist".into());
    }
    let entries: Vec<_> = entries.into_iter().take(5000).collect();
    let results = match_entries(app, state, entries).await?;
    let mut tracks = Vec::new();
    let mut missing = Vec::new();
    for (e, t) in results {
        match t {
            Some(t) => tracks.push(t),
            None => missing.push(crate::import::label(&e)),
        }
    }
    let matched = tracks.len();
    let songs = tracks.clone();
    let playlist = with_db(state, move |db| {
        db.import_tracks(&tracks)?;
        let p = db.create_playlist(&name)?;
        let ids: Vec<String> = tracks.iter().map(|t| t.id.clone()).collect();
        db.set_playlist_tracks(&p.id, &ids)?;
        crate::sync::changed();
        Ok(Playlist {
            track_count: ids.len() as i64,
            ..p
        })
    })
    .await?;
    fill_covers_soon(app, state, &songs);
    Ok(ImportResult {
        playlist,
        matched,
        missing,
    })
}

/// Imports a playlist file exported from another app and makes a Melody playlist of
/// the songs that could be found.
#[tauri::command]
pub async fn import_playlist_file(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Res<ImportResult> {
    let p = std::path::PathBuf::from(&path);
    let bytes = std::fs::read(&p).map_err(err)?;
    if bytes.len() > 20_000_000 {
        return Err("That file is too large to be a playlist".into());
    }
    let base = p
        .parent()
        .map(|d| d.to_string_lossy().into_owned())
        .unwrap_or_default();
    let parsed = links::parse_playlist(&links::decode_text(&bytes), &base);
    let name = parsed.name.unwrap_or_else(|| {
        p.file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Imported playlist".into())
    });
    import_entries(&app, &state, name, parsed.entries).await
}

/// Imports a pasted list of songs ("Artist - Title" per line, or CSV).
#[tauri::command]
pub async fn import_playlist_text(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    text: String,
) -> Res<ImportResult> {
    let parsed = links::parse_playlist(&text, "");
    let name = if name.trim().is_empty() {
        parsed.name.unwrap_or_else(|| "Imported playlist".into())
    } else {
        name.trim().to_string()
    };
    import_entries(&app, &state, name, parsed.entries).await
}

/// Writes a playlist as an extended M3U file.
#[tauri::command]
pub async fn export_playlist(state: State<'_, AppState>, id: String, path: String) -> Res<()> {
    let tracks = with_db(&state, move |db| db.playlist_tracks(&id)).await?;
    let mut out = String::from("#EXTM3U\n");
    for t in tracks {
        // Logical URIs (subsonic://…) only mean something to Melody; skip them.
        if t.source != "local" && !t.uri.starts_with("http") {
            continue;
        }
        out.push_str(&format!(
            "#EXTINF:{},{} - {}\n{}\n",
            t.duration.round() as i64,
            t.artist,
            t.title,
            t.uri
        ));
    }
    std::fs::write(path, out).map_err(err)
}

// ListenBrainz

const LB_TOKEN: &str = "listenbrainz_token";
const LB_USER: &str = "listenbrainz_user";

async fn listenbrainz_token(state: &State<'_, AppState>) -> Res<String> {
    Ok(with_db(state, |db| db.kv_get(LB_TOKEN))
        .await?
        .unwrap_or_default())
}

/// The connected ListenBrainz account name, or an empty string.
#[tauri::command]
pub async fn listenbrainz_user(state: State<'_, AppState>) -> Res<String> {
    Ok(with_db(&state, |db| db.kv_get(LB_USER))
        .await?
        .unwrap_or_default())
}

/// Checks and saves a token (an empty token disconnects). Returns the account name.
#[tauri::command]
pub async fn set_listenbrainz_token(state: State<'_, AppState>, token: String) -> Res<String> {
    let token = token.trim().to_string();
    let user = if token.is_empty() {
        String::new()
    } else {
        sources::listenbrainz::validate(&state.http, &token)
            .await
            .map_err(err)?
    };
    let u = user.clone();
    with_db(&state, move |db| {
        db.kv_set(LB_TOKEN, &token)?;
        db.kv_set(LB_USER, &u)
    })
    .await?;
    Ok(user)
}

/// Tells ListenBrainz what's playing now (shown on the user's profile).
#[tauri::command]
pub async fn now_playing(state: State<'_, AppState>, track: Track) -> Res<()> {
    let lb = listenbrainz_token(&state).await?;
    sources::listenbrainz::submit(&state.http, &lb, &track, None).await;
    Ok(())
}

// Smart playlists

use crate::smart::{Rules, SmartPlaylist};

#[tauri::command]
pub async fn get_smart_playlists(state: State<'_, AppState>) -> Res<Vec<SmartPlaylist>> {
    with_db(&state, |db| db.smart_playlists()).await
}

#[tauri::command]
pub async fn save_smart_playlist(
    state: State<'_, AppState>,
    playlist: SmartPlaylist,
) -> Res<SmartPlaylist> {
    let mut p = playlist;
    if p.id.is_empty() {
        p.id = uuid::Uuid::new_v4().to_string();
    }
    if p.name.trim().is_empty() {
        p.name = "Smart playlist".into();
    }
    let saved = p.clone();
    with_db(&state, move |db| db.save_smart_playlist(&saved)).await?;
    Ok(p)
}

#[tauri::command]
pub async fn delete_smart_playlist(state: State<'_, AppState>, id: String) -> Res<()> {
    with_db(&state, move |db| db.delete_smart_playlist(&id)).await
}

/// The songs matching a set of rules (used for saved playlists and live previews).
#[tauri::command]
pub async fn smart_tracks(state: State<'_, AppState>, rules: Rules) -> Res<Vec<Track>> {
    with_db(&state, move |db| db.smart_tracks(&rules)).await
}

// Library tools

#[tauri::command]
pub async fn find_duplicates(state: State<'_, AppState>) -> Res<Vec<Vec<Track>>> {
    with_db(&state, |db| db.duplicates()).await
}

/// Removes songs from the library without touching the files.
#[tauri::command]
pub async fn remove_from_library(state: State<'_, AppState>, ids: Vec<String>) -> Res<()> {
    with_db(&state, move |db| db.remove_tracks(&ids)).await
}

/// Writes tag changes into local files and refreshes them in the library.
/// Returns the updated songs.
#[tauri::command]
pub async fn edit_tags(
    state: State<'_, AppState>,
    ids: Vec<String>,
    edit: scanner::TagEdit,
) -> Res<Vec<Track>> {
    let art_dir = state.art_dir.clone();
    with_db(&state, move |db| {
        let mut out = Vec::new();
        for id in &ids {
            let Some(t) = db.track(id)? else { continue };
            if t.source != "local" {
                anyhow::bail!(
                    "\"{}\" isn't a file on this computer, so its tags can't be changed",
                    t.title
                );
            }
            let path = std::path::Path::new(&t.uri);
            scanner::write_tags(path, &edit)
                .map_err(|e| anyhow::anyhow!("Couldn't save \"{}\": {e}", t.title))?;
            let fresh = scanner::read_track(path, &art_dir)?;
            let (mtime, size) = scanner::stamp(path);
            db.upsert_track(&fresh, mtime, size)?;
            if let Some(u) = db.track(id)? {
                out.push(u);
            }
        }
        Ok(out)
    })
    .await
}

// Recap & Auto DJ

#[tauri::command]
pub async fn get_recap(
    state: State<'_, AppState>,
    since: i64,
    until: i64,
    utc_offset: i64,
) -> Res<crate::db::Recap> {
    with_db(&state, move |db| db.recap(since, until, utc_offset)).await
}

/// More songs with the mood of the playing one, for when the queue runs out. Offline
/// they come from the library.
#[tauri::command]
pub async fn auto_dj(state: State<'_, AppState>, ask: crate::vibe::Ask) -> Res<Vec<Track>> {
    let found = crate::vibe::next(&state.db, &state.http, &ask).await;
    if !found.is_empty() {
        return Ok(found);
    }
    let exclude: Vec<String> = ask.queue.into_iter().map(|t| t.id).collect();
    let seed = ask.seed;
    with_db(&state, move |db| db.auto_dj(&seed, &exclude, 10)).await
}

// Web remote

/// Starts the phone remote and returns its link.
#[tauri::command]
pub async fn remote_start(app: AppHandle, state: State<'_, AppState>) -> Res<String> {
    if let Some(r) = state.remote.lock().unwrap().as_ref() {
        return Ok(r.url.clone());
    }
    let r = crate::remote::start(app, state.remote_state.clone())
        .await
        .map_err(err)?;
    let url = r.url.clone();
    *state.remote.lock().unwrap() = Some(r);
    Ok(url)
}

#[tauri::command]
pub async fn remote_stop(state: State<'_, AppState>) -> Res<()> {
    if let Some(r) = state.remote.lock().unwrap().take() {
        r.stop();
    }
    Ok(())
}

/// The remote's link while it's running.
#[tauri::command]
pub async fn remote_status(state: State<'_, AppState>) -> Res<Option<String>> {
    Ok(state.remote.lock().unwrap().as_ref().map(|r| r.url.clone()))
}

/// What the remote page should show (title, artist, position, playing, volume…).
#[tauri::command]
pub async fn remote_update(state: State<'_, AppState>, now: serde_json::Value) -> Res<()> {
    *state.remote_state.lock().unwrap() = now;
    Ok(())
}

// ---------- YouTube (official embedded player) ----------

use crate::sources::{spotify, youtube};

const YOUTUBE_KEY: &str = "youtube_api_key";

async fn kv(state: &State<'_, AppState>, key: &'static str) -> Res<String> {
    Ok(with_db(state, move |db| db.kv_get(key))
        .await?
        .unwrap_or_default())
}

async fn set_kv(state: &State<'_, AppState>, key: &'static str, value: String) -> Res<()> {
    with_db(state, move |db| db.kv_set(key, &value)).await
}

#[tauri::command]
pub async fn get_youtube_key(state: State<'_, AppState>) -> Res<String> {
    kv(&state, YOUTUBE_KEY).await
}

#[tauri::command]
pub async fn set_youtube_key(state: State<'_, AppState>, key: String) -> Res<()> {
    set_kv(&state, YOUTUBE_KEY, key.trim().to_string()).await
}

#[tauri::command]
pub async fn youtube_search(state: State<'_, AppState>, query: String) -> Res<Vec<Track>> {
    let key = kv(&state, YOUTUBE_KEY).await?;
    youtube::search(&state.http, &key, &query)
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn youtube_popular(state: State<'_, AppState>, region: String) -> Res<Vec<Track>> {
    let key = kv(&state, YOUTUBE_KEY).await?;
    let t = youtube::popular(&state.http, &key, &region)
        .await
        .map_err(err)?;
    mark(&state, t).await
}

#[tauri::command]
pub async fn youtube_link(state: State<'_, AppState>, url: String) -> Res<Track> {
    let key = kv(&state, YOUTUBE_KEY).await?;
    let t = youtube::by_link(&state.http, &key, &url)
        .await
        .map_err(err)?;
    let mut marked = mark(&state, vec![t]).await?;
    marked
        .pop()
        .ok_or_else(|| "That video isn't available".to_string())
}

// ---------- Spotify (Web API + Spotify Connect remote) ----------

const SPOTIFY_CLIENT: &str = "spotify_client_id";
const SPOTIFY_TOKENS: &str = "spotify_tokens";
const SPOTIFY_USER: &str = "spotify_user";
const SPOTIFY_ACCOUNT: &str = "spotify_account";
const SPOTIFY_AUTO: &str = "spotify_auto";

#[derive(Serialize)]
pub struct SpotifyStatus {
    pub client_id: String,
    pub user: Option<String>,
    pub redirect: String,
}

#[tauri::command]
pub async fn spotify_status(state: State<'_, AppState>) -> Res<SpotifyStatus> {
    let (client_id, user, tokens) = with_db(&state, |db| {
        Ok((
            db.kv_get(SPOTIFY_CLIENT)?.unwrap_or_default(),
            db.kv_get(SPOTIFY_USER)?,
            db.kv_get(SPOTIFY_TOKENS)?,
        ))
    })
    .await?;
    Ok(SpotifyStatus {
        client_id,
        user: user.filter(|_| tokens.is_some_and(|t| !t.is_empty())),
        redirect: spotify::REDIRECT.into(),
    })
}

async fn save_tokens(state: &State<'_, AppState>, t: &spotify::Tokens) -> Res<()> {
    set_kv(
        state,
        SPOTIFY_TOKENS,
        serde_json::to_string(t).map_err(err)?,
    )
    .await
}

async fn spotify_token(state: &State<'_, AppState>) -> Res<String> {
    // Spotify's refresh tokens work once, so two callers must not use the same one.
    static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _one = ONE.lock().await;
    let raw = kv(state, SPOTIFY_TOKENS).await?;
    let t: spotify::Tokens = serde_json::from_str(&raw)
        .map_err(|_| "Sign in to Spotify in Settings first".to_string())?;
    if t.expires > crate::db::now() {
        return Ok(t.access);
    }
    let client = kv(state, SPOTIFY_CLIENT).await?;
    let fresh = spotify::refresh(&state.http, &client, &t)
        .await
        .map_err(err)?;
    save_tokens(state, &fresh).await?;
    Ok(fresh.access)
}

async fn spotify_call(
    state: &State<'_, AppState>,
    method: reqwest::Method,
    path: &str,
    body: Option<serde_json::Value>,
) -> Res<serde_json::Value> {
    let token = spotify_token(state).await?;
    spotify::call(&state.http, &token, method, path, body)
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn spotify_login(
    app: AppHandle,
    state: State<'_, AppState>,
    client_id: String,
) -> Res<String> {
    use tauri_plugin_opener::OpenerExt;
    let client_id = client_id.trim().to_string();
    set_kv(&state, SPOTIFY_CLIENT, client_id.clone()).await?;
    let pending = spotify::start_login(&client_id).await.map_err(err)?;
    app.opener()
        .open_url(pending.url.clone(), None::<&str>)
        .map_err(err)?;
    let tokens = spotify::finish_login(&state.http, pending)
        .await
        .map_err(err)?;
    save_tokens(&state, &tokens).await?;
    let me = spotify::call(
        &state.http,
        &tokens.access,
        reqwest::Method::GET,
        "/me",
        None,
    )
    .await
    .map_err(err)?;
    let name = me["display_name"]
        .as_str()
        .or(me["id"].as_str())
        .unwrap_or("Spotify user")
        .to_string();
    set_kv(&state, SPOTIFY_USER, name.clone()).await?;
    let id = me["id"].as_str().unwrap_or_default().to_string();
    set_kv(&state, SPOTIFY_ACCOUNT, id).await?;
    Ok(name)
}

#[tauri::command]
pub async fn spotify_logout(state: State<'_, AppState>) -> Res<()> {
    set_kv(&state, SPOTIFY_TOKENS, String::new()).await?;
    set_kv(&state, SPOTIFY_ACCOUNT, String::new()).await?;
    set_kv(&state, SPOTIFY_USER, String::new()).await
}

#[tauri::command]
pub async fn spotify_playlists(state: State<'_, AppState>) -> Res<Vec<Item>> {
    let mut out = vec![];
    let mut next = Some("/me/playlists?limit=50".to_string());
    while let Some(url) = next.take() {
        let page = spotify_call(&state, reqwest::Method::GET, &url, None).await?;
        if let Some(items) = page["items"].as_array() {
            out.extend(items.iter().filter_map(spotify::to_playlist));
        }
        if out.len() >= 500 {
            break;
        }
        next = page["next"].as_str().map(String::from);
    }
    Ok(out)
}

#[tauri::command]
pub async fn spotify_playlist_tracks(state: State<'_, AppState>, id: String) -> Res<Vec<Track>> {
    let token = spotify_token(&state).await?;
    let id: String = id.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    spotify::all_tracks(
        &state.http,
        &token,
        &format!("{}/playlists/{id}/items?limit=50", spotify::API),
        1000,
    )
    .await
    .map_err(err)
}

#[tauri::command]
pub async fn spotify_liked(state: State<'_, AppState>) -> Res<Vec<Track>> {
    let token = spotify_token(&state).await?;
    spotify::all_tracks(
        &state.http,
        &token,
        &format!("{}/me/tracks?limit=50", spotify::API),
        1000,
    )
    .await
    .map_err(err)
}

#[tauri::command]
pub async fn spotify_search(state: State<'_, AppState>, query: String) -> Res<Vec<Track>> {
    let q: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
    // Development-mode apps get at most 10 results per request.
    let r = spotify_call(
        &state,
        reqwest::Method::GET,
        &format!("/search?type=track&limit=10&q={q}"),
        None,
    )
    .await?;
    Ok(r["tracks"]["items"]
        .as_array()
        .map(|a| a.iter().filter_map(spotify::to_track).collect())
        .unwrap_or_default())
}

#[tauri::command]
pub async fn spotify_devices(state: State<'_, AppState>) -> Res<Vec<spotify::Device>> {
    let r = spotify_call(&state, reqwest::Method::GET, "/me/player/devices", None).await?;
    Ok(r["devices"]
        .as_array()
        .map(|a| a.iter().map(spotify::to_device).collect())
        .unwrap_or_default())
}

#[tauri::command]
pub async fn spotify_state(state: State<'_, AppState>) -> Res<Option<spotify::PlayState>> {
    let r = spotify_call(&state, reqwest::Method::GET, "/me/player", None).await?;
    Ok(spotify::to_state(&r))
}

fn device_query(device: &Option<String>) -> String {
    match device {
        Some(d) if !d.is_empty() => format!(
            "?device_id={}",
            url::form_urlencoded::byte_serialize(d.as_bytes()).collect::<String>()
        ),
        _ => String::new(),
    }
}

/// Plays a list of Spotify track URIs on a Spotify app, starting at `offset`.
#[tauri::command]
pub async fn spotify_play(
    state: State<'_, AppState>,
    uris: Vec<String>,
    offset: usize,
    device: Option<String>,
) -> Res<()> {
    // The API accepts a limited list, so send a window around the chosen song.
    let start = offset.saturating_sub(10);
    let uris: Vec<String> = uris
        .into_iter()
        .skip(start)
        .take(100)
        .filter(|u| u.starts_with("spotify:track:"))
        .collect();
    let body = serde_json::json!({ "uris": uris, "offset": { "position": offset - start } });
    spotify_call(
        &state,
        reqwest::Method::PUT,
        &format!("/me/player/play{}", device_query(&device)),
        Some(body),
    )
    .await?;
    Ok(())
}

/// Simple remote-control commands: pause, resume, next, previous, seek (seconds),
/// volume (0..1), shuffle (0/1), transfer (to `device`).
#[tauri::command]
pub async fn spotify_cmd(
    state: State<'_, AppState>,
    cmd: String,
    value: Option<f64>,
    device: Option<String>,
) -> Res<()> {
    use reqwest::Method;
    let v = value.unwrap_or(0.0);
    let dq = device_query(&device);
    let (method, path, body) = match cmd.as_str() {
        "pause" => (Method::PUT, format!("/me/player/pause{dq}"), None),
        "resume" => (Method::PUT, format!("/me/player/play{dq}"), None),
        "next" => (Method::POST, format!("/me/player/next{dq}"), None),
        "previous" => (Method::POST, format!("/me/player/previous{dq}"), None),
        "seek" => (
            Method::PUT,
            format!(
                "/me/player/seek?position_ms={}",
                (v.max(0.0) * 1000.0) as u64
            ),
            None,
        ),
        "volume" => (
            Method::PUT,
            format!(
                "/me/player/volume?volume_percent={}",
                (v.clamp(0.0, 1.0) * 100.0).round() as u64
            ),
            None,
        ),
        "shuffle" => (
            Method::PUT,
            format!("/me/player/shuffle?state={}", v > 0.5),
            None,
        ),
        "transfer" => {
            let d = device.clone().ok_or("Pick a device")?;
            (
                Method::PUT,
                "/me/player".into(),
                Some(serde_json::json!({ "device_ids": [d], "play": true })),
            )
        }
        _ => return Err(format!("Unknown command {cmd}")),
    };
    spotify_call(&state, method, &path, body).await?;
    Ok(())
}

// ---------- yt-dlp (YouTube, YouTube Music and more) ----------

use crate::sources::ytdlp;

const YTDLP_PATH: &str = "ytdlp_path";
const DOWNLOAD_DIR: &str = "download_dir";

#[tauri::command]
pub async fn ytdlp_status() -> Res<ytdlp::Status> {
    Ok(ytdlp::status().await)
}

/// Downloads Melody's own yt-dlp and Deno, or updates them.
#[tauri::command]
pub async fn ytdlp_install(state: State<'_, AppState>) -> Res<ytdlp::Status> {
    set_kv(&state, YTDLP_PATH, String::new()).await?;
    ytdlp::install(&state.http).await.map_err(err)
}

/// Updates the yt-dlp in use: re-downloads Melody's copy, or runs `yt-dlp -U` on one the
/// user installed themselves.
#[tauri::command]
pub async fn ytdlp_update(state: State<'_, AppState>) -> Res<String> {
    let s = ytdlp::status().await;
    if s.managed || s.path.is_none() {
        let s = ytdlp::install(&state.http).await.map_err(err)?;
        return Ok(format!(
            "yt-dlp {} is installed",
            s.version.unwrap_or_default()
        ));
    }
    ytdlp::self_update().await.map_err(err)
}

/// Uses a yt-dlp program the user picked; an empty path goes back to automatic.
#[tauri::command]
pub async fn ytdlp_set_path(state: State<'_, AppState>, path: String) -> Res<ytdlp::Status> {
    let path = path.trim().to_string();
    set_kv(&state, YTDLP_PATH, path.clone()).await?;
    ytdlp::set_custom(Some(path));
    let s = ytdlp::status().await;
    if s.path.is_none() {
        return Err("That program doesn't answer like yt-dlp".into());
    }
    Ok(s)
}

#[tauri::command]
pub async fn ytdlp_search(
    state: State<'_, AppState>,
    site: String,
    query: String,
) -> Res<Vec<Track>> {
    let t = ytdlp::search(&site, &query).await.map_err(err)?;
    mark(&state, t).await
}

#[tauri::command]
pub async fn ytdlp_open(state: State<'_, AppState>, url: String) -> Res<Vec<Track>> {
    let t = ytdlp::open(&url).await.map_err(err)?;
    mark(&state, t).await
}

/// Songs like a YouTube song (YouTube's "Mix" for it).
#[tauri::command]
pub async fn ytdlp_radio(state: State<'_, AppState>, uri: String) -> Res<Vec<Track>> {
    let id = uri
        .strip_prefix("youtube:")
        .ok_or_else(|| "Song radio works for YouTube songs".to_string())?;
    let t = ytdlp::radio(id).await.map_err(err)?;
    mark(&state, t).await
}

/// Gets songs ready ahead of time (the next ones in the queue, a hovered result), so
/// they start at once when played. Runs in the background; errors are ignored.
#[tauri::command]
pub fn ytdlp_prefetch(state: State<'_, AppState>, uris: Vec<String>) {
    use crate::sources::catalog;
    let uris = uris
        .into_iter()
        .filter(|u| ytdlp::handles(u) || catalog::is_find(u))
        .filter(|u| crate::downloads::lookup(u).is_none())
        .take(4);
    for uri in uris {
        let (db, http) = (state.db.clone(), state.http.clone());
        tauri::async_runtime::spawn(async move {
            if crate::server::warm_main(&http, &uri).await {
                return;
            }
            let uri = if catalog::is_find(&uri) {
                match catalog::source_for(&db, &uri).await {
                    Ok(u) => u,
                    Err(_) => return,
                }
            } else {
                uri
            };
            if crate::audiocache::lookup(&uri).is_some() {
                return;
            }
            if let Ok(s) = ytdlp::resolve(&uri).await {
                // Save the whole song too, so it starts at once and plays offline.
                if s.direct && s.duration > 0.0 && !ytdlp::saving_data() {
                    crate::audiocache::fill(http, uri, s.url, s.headers, s.ext);
                }
            }
        });
    }
}

/// Spotify-style search: songs, artists and albums from the public catalogue.
#[tauri::command]
pub async fn catalog_search(state: State<'_, AppState>, query: String) -> Res<SearchResults> {
    let r = sources::catalog::search(&state.http, &query)
        .await
        .map_err(err)?;
    mark_results(&state, r).await
}

/// Reads a Spotify list: (name, songs, whether it may be only its first songs).
async fn read_spotify(
    state: &State<'_, AppState>,
    link: &str,
) -> Res<(String, Vec<links::Entry>, bool)> {
    // Signed in to Spotify: the official Web API gives the whole list.
    // Otherwise the public embed page, which stops at 100 songs.
    let token = spotify_token(state).await;
    if link == "spotify:liked" {
        let (name, entries) = spotify_full_list(state, &token?, "liked", "")
            .await
            .map_err(err)?;
        return Ok((name, entries, false));
    }
    if let (Some((kind, id)), Ok(token)) = (sources::spotify_link::parse(link), token) {
        match spotify_full_list(state, &token, kind, &id).await {
            Ok((name, entries)) => return Ok((name, entries, false)),
            // The public page would give only a part of a list that can be read in full
            // a little later.
            Err(e) if spotify::wait_seconds() > 0 => return Err(err(e)),
            Err(_) => {}
        }
    }
    let (name, entries) = sources::spotify_link::fetch(&state.http, link)
        .await
        .map_err(err)?;
    let partial = entries.len() >= 100;
    Ok((name, entries, partial))
}

/// Imports a Spotify playlist, album or the liked songs. Playlists stay linked, so later
/// changes on Spotify come over. `into` links an existing Melody playlist instead of
/// making a new one.
#[tauri::command]
pub async fn import_spotify_link(
    app: AppHandle,
    state: State<'_, AppState>,
    link: String,
    into: Option<String>,
) -> Res<ImportResult> {
    let link = link.trim().to_string();
    let original = match sources::spotify_link::parse(&link) {
        _ if link == "spotify:liked" => Some("liked".to_string()),
        Some(("playlist", id)) => Some(id),
        _ => None,
    };
    let Some(spotify) = original else {
        // Albums don't change.
        if into.is_some() {
            return Err("Paste the link of a Spotify playlist".into());
        }
        let (name, entries, _) = read_spotify(&state, &link).await?;
        return import_entries(&app, &state, name, entries).await;
    };
    let id = spotify.clone();
    let linked = with_db(&state, move |db| {
        Ok(crate::spotify_sync::links(db)
            .into_iter()
            .find(|l| l.spotify == id && into.as_ref().is_none_or(|p| *p == l.playlist))
            .unwrap_or(crate::spotify_sync::Link {
                playlist: into.unwrap_or_default(),
                spotify: id,
                ..Default::default()
            }))
    })
    .await?;
    follow_spotify(&app, &state, linked, None)
        .await
        .map(|r| r.0)
}

/// Brings a linked playlist up to date (making it when it's new). `original` is how the
/// signed-in account lists it. Also answers whether anything changed.
async fn follow_spotify(
    app: &AppHandle,
    state: &State<'_, AppState>,
    link: crate::spotify_sync::Link,
    original: Option<(crate::spotify_sync::Original, String)>,
) -> Res<(ImportResult, bool)> {
    use crate::spotify_sync::{key, known, merge, put, Link, Song};
    // One at a time, so a manual sync and the regular one don't cross.
    static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _one = ONE.lock().await;
    // Another sync may have changed it while this one waited.
    let link = with_db(state, move |db| {
        Ok(crate::spotify_sync::links(db)
            .into_iter()
            .find(|l| {
                l.spotify == link.spotify
                    && (link.playlist.is_empty() || l.playlist == link.playlist)
            })
            .unwrap_or(link))
    })
    .await?;
    let empty = original.as_ref().is_some_and(|(o, _)| o.empty);
    let (mut name, entries, partial) = if empty {
        (String::new(), Vec::new(), false)
    } else {
        read_spotify(state, &link.address()).await?
    };
    if let Some((o, _)) = &original {
        name = o.name.clone();
    }
    if entries.is_empty() && link.songs.is_empty() && !empty {
        return Err("No songs found in that playlist".into());
    }
    let entries: Vec<_> = entries.into_iter().take(5000).collect();
    let before: std::collections::HashMap<&str, &String> = link
        .songs
        .iter()
        .filter_map(|s| Some((s.key.as_str(), s.id.as_ref()?)))
        .collect();
    // Only songs that are new need looking up.
    let fresh: Vec<_> = entries
        .iter()
        .filter(|e| !before.contains_key(key(e).as_str()))
        .cloned()
        .collect();
    let mut found = std::collections::HashMap::new();
    let mut tracks = Vec::new();
    if !fresh.is_empty() {
        for (e, t) in match_entries(app, state, fresh).await? {
            if let Some(t) = t {
                found.insert(key(&e), t.id.clone());
                tracks.push(t);
            }
        }
    }
    let mut missing = Vec::new();
    let read: Vec<Song> = entries
        .iter()
        .map(|e| {
            let key = key(e);
            let id = before
                .get(key.as_str())
                .map(|id| id.to_string())
                .or_else(|| found.get(&key).cloned());
            if id.is_none() {
                missing.push(crate::import::label(e));
            }
            Song { key, id }
        })
        .collect();
    let songs = known(&link.songs, read, partial);
    let matched = songs.iter().filter(|s| s.id.is_some()).count();
    let covers = tracks.clone();
    let (playlist, changed) = with_db(state, move |db| {
        db.import_tracks(&tracks)?;
        let mut list = db.playlists()?.into_iter();
        let (mut p, new) = match list.find(|p| p.id == link.playlist) {
            Some(p) => (p, false),
            None if link.playlist.is_empty() => (db.create_playlist(&name)?, true),
            None if link.songs.is_empty() => (db.create_playlist_as(&link.playlist, &name)?, true),
            // Deleted here since the last look.
            None => {
                crate::spotify_sync::remove(db, &link.playlist)?;
                (db.create_playlist(&name)?, true)
            }
        };
        let here: Vec<String> = db
            .playlist_tracks(&p.id)?
            .into_iter()
            .map(|t| t.id)
            .collect();
        let prev: &[Song] = if new { &[] } else { &link.songs };
        let next = merge(prev, &songs, &here);
        let mut changed = new;
        // Renamed on Spotify, and not renamed here.
        if !new && link.name != name && p.name == link.name {
            db.rename_playlist(&p.id, &name)?;
            p.name = name.clone();
            changed = true;
        }
        if next != here {
            db.set_playlist_tracks(&p.id, &next)?;
            changed = true;
        }
        p.track_count = next.len() as i64;
        let (snapshot, account) = match original {
            Some((o, account)) => (o.snapshot, Some(account)),
            None => (String::new(), link.account.clone()),
        };
        put(
            db,
            Link {
                playlist: p.id.clone(),
                spotify: link.spotify.clone(),
                name,
                songs,
                checked: crate::db::now(),
                error: None,
                partial,
                snapshot,
                read: crate::db::now(),
                account,
                gone: false,
            },
        )?;
        Ok((p, changed))
    })
    .await?;
    if changed {
        crate::sync::changed();
    }
    fill_covers_soon(app, state, &covers);
    Ok((
        ImportResult {
            playlist,
            matched,
            missing,
        },
        changed,
    ))
}

/// Playlists linked to Spotify, without their songs.
#[tauri::command]
pub async fn spotify_links(state: State<'_, AppState>) -> Res<Vec<crate::spotify_sync::Link>> {
    with_db(&state, |db| {
        let mut list = crate::spotify_sync::links(db);
        for l in &mut list {
            l.songs.clear();
        }
        Ok(list)
    })
    .await
}

/// Stops following Spotify; the playlist stays as it is.
#[tauri::command]
pub async fn spotify_unlink(state: State<'_, AppState>, playlist: String) -> Res<()> {
    with_db(&state, move |db| {
        if let Some(l) = crate::spotify_sync::links(db)
            .iter()
            .find(|l| l.playlist == playlist)
        {
            crate::spotify_sync::leave_out(db, &l.spotify)?;
        }
        crate::spotify_sync::remove(db, &playlist)
    })
    .await
}

/// Why the last look at the Spotify account failed.
static SPOTIFY_TROUBLE: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

#[derive(Serialize)]
pub struct SpotifyAuto {
    /// All playlists of the account come over by themselves.
    pub on: bool,
    pub error: Option<String>,
}

#[tauri::command]
pub async fn spotify_auto(state: State<'_, AppState>) -> Res<SpotifyAuto> {
    let on = with_db(&state, |db| db.kv_get(SPOTIFY_AUTO)).await?;
    Ok(SpotifyAuto {
        on: on.as_deref() != Some("0"),
        error: SPOTIFY_TROUBLE.lock().unwrap().clone(),
    })
}

#[tauri::command]
pub async fn set_spotify_auto(state: State<'_, AppState>, on: bool) -> Res<()> {
    set_kv(&state, SPOTIFY_AUTO, if on { "1" } else { "0" }.into()).await
}

/// The signed-in account's playlists and liked songs, or None when signed out.
async fn spotify_account(state: &State<'_, AppState>) -> Res<Option<crate::spotify_sync::Account>> {
    if spotify_status(state.clone()).await?.user.is_none() {
        return Ok(None);
    }
    let get =
        |url: String| async move { spotify_call(state, reqwest::Method::GET, &url, None).await };
    let mut id = with_db(state, |db| db.kv_get(SPOTIFY_ACCOUNT))
        .await?
        .unwrap_or_default();
    if id.is_empty() {
        let me = get("/me".into()).await?;
        id = me["id"]
            .as_str()
            .ok_or("Spotify didn't say which account this is")?
            .to_string();
        set_kv(state, SPOTIFY_ACCOUNT, id.clone()).await?;
    }
    let mut lists = Vec::new();
    let mut complete = true;
    let mut next = Some("/me/playlists?limit=50".to_string());
    while let Some(url) = next.take() {
        let page = get(url).await?;
        let items = page["items"]
            .as_array()
            .ok_or("Spotify's playlists couldn't be read")?;
        // An entry Spotify didn't show could be any playlist.
        complete &= items.iter().all(|v| v["id"].is_string());
        lists.extend(items.iter().filter_map(spotify::to_original));
        next = page["next"].as_str().map(String::from);
        if lists.len() >= 1000 {
            complete &= next.is_none();
            break;
        }
    }
    match get("/me/tracks?limit=1".into()).await {
        Ok(page) => lists.extend(spotify::liked_original(&page)),
        Err(e) => {
            log::info!("spotify liked songs: {e}");
            complete = false;
        }
    }
    Ok(Some(crate::spotify_sync::Account {
        id,
        lists,
        complete,
    }))
}

#[derive(Serialize, Clone)]
struct SpotifyProgress {
    done: usize,
    total: usize,
    name: String,
}

/// Brings playlists (or just one) up to date with Spotify now. Answers how many changed.
#[tauri::command]
pub async fn spotify_sync(app: AppHandle, playlist: Option<String>) -> Res<usize> {
    sync_spotify(&app, playlist, true).await
}

async fn sync_spotify(app: &AppHandle, only: Option<String>, force: bool) -> Res<usize> {
    use crate::spotify_sync as links;
    use tauri::Manager;
    // When reading a playlist last failed, so it isn't tried every time.
    static FAILED: std::sync::Mutex<Option<std::collections::HashMap<String, i64>>> =
        std::sync::Mutex::new(None);
    static RUN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _run = match only {
        Some(_) => None,
        None => Some(RUN.lock().await),
    };
    let state = app.state::<AppState>();
    let account = spotify_account(&state).await;
    let mut trouble = account.as_ref().err().cloned();
    let account = account.ok().flatten();
    *SPOTIFY_TROUBLE.lock().unwrap() = trouble.clone();
    let auto = spotify_auto(state.clone()).await?.on;
    let me = account.as_ref().map(|a| a.id.clone()).unwrap_or_default();
    let one = only.clone();
    let (mut plan, mut changed) = with_db(&state, move |db| {
        let there: HashSet<String> = db.playlists()?.into_iter().map(|p| p.id).collect();
        let mut list = links::links(db);
        for l in list.iter().filter(|l| !there.contains(&l.playlist)) {
            // The user deleted the playlist, so it shouldn't come back.
            links::leave_out(db, &l.spotify)?;
            links::remove(db, &l.playlist)?;
        }
        list.retain(|l| there.contains(&l.playlist));
        if let Some(id) = one {
            let l = list.into_iter().find(|l| l.playlist == id);
            let read = l.map(|l| {
                let lists = account.iter().flat_map(|a| &a.lists);
                let o = lists.into_iter().find(|o| o.id == l.spotify).cloned();
                (l, o)
            });
            let plan = links::Plan {
                read: read.into_iter().collect(),
                ..Default::default()
            };
            return Ok((plan, 0));
        }
        let skip = links::left_out(db)?;
        let now = crate::db::now();
        let plan = links::plan(&list, account.as_ref(), &skip, auto, force, now);
        links::note(db, &plan.same, &plan.missing, now)?;
        for l in &plan.deleted {
            let here: Vec<String> = db
                .playlist_tracks(&l.playlist)?
                .into_iter()
                .map(|t| t.id)
                .collect();
            links::remove(db, &l.playlist)?;
            // One with songs the user added stays, as an ordinary playlist.
            if !links::has_own_songs(l, &here) {
                db.delete_playlist(&l.playlist)?;
            }
        }
        let deleted = plan.deleted.len();
        Ok((plan, deleted))
    })
    .await?;
    if changed > 0 {
        crate::sync::changed();
        let _ = app.emit("library-synced", ());
    }
    if !force {
        let failed = FAILED.lock().unwrap();
        let now = crate::db::now();
        plan.read.retain(|(l, _)| {
            let at = failed.as_ref().and_then(|f| f.get(&l.spotify));
            at.is_none_or(|t| now - t >= 20 * 60)
        });
    }
    let total = plan.read.len();
    for (i, (l, original)) in plan.read.into_iter().enumerate() {
        let new = l.checked == 0;
        let name = match &original {
            Some(o) => o.name.clone(),
            None => l.name.clone(),
        };
        let progress = SpotifyProgress {
            done: i,
            total,
            name: name.clone(),
        };
        let _ = app.emit("spotify-progress", Some(progress));
        let spotify = l.spotify.clone();
        let original = original.map(|o| (o, me.clone()));
        match follow_spotify(app, &state, l.clone(), original).await {
            Ok((_, c)) => {
                FAILED
                    .lock()
                    .unwrap()
                    .get_or_insert_default()
                    .remove(&spotify);
                if c {
                    changed += 1;
                    let _ = app.emit("library-synced", ());
                }
            }
            Err(e) => {
                log::info!("spotify sync of {name}: {e}");
                FAILED
                    .lock()
                    .unwrap()
                    .get_or_insert_default()
                    .insert(spotify, crate::db::now());
                if only.is_some() {
                    trouble = Some(e.clone());
                }
                if !new {
                    let l = links::Link {
                        error: Some(e),
                        ..l
                    };
                    with_db(&state, move |db| links::put(db, l)).await?;
                }
            }
        }
        if new {
            let _ = app.emit("spotify-synced", ());
        }
    }
    let _ = app.emit("spotify-progress", None::<SpotifyProgress>);
    let _ = app.emit("spotify-synced", ());
    match trouble {
        Some(e) => Err(e),
        None => Ok(changed),
    }
}

/// Keeps playlists in step with Spotify while Melody runs. A look is cheap: only
/// playlists that changed are read.
pub async fn follow_spotify_always(app: AppHandle) {
    tokio::time::sleep(std::time::Duration::from_secs(15)).await;
    loop {
        let minutes = match sync_spotify(&app, None, false).await {
            Ok(_) => 5,
            // Offline or signed out by Spotify.
            Err(_) => 10,
        };
        let wait = spotify::wait_seconds().max(minutes * 60);
        tokio::time::sleep(std::time::Duration::from_secs(wait as u64)).await;
    }
}

async fn spotify_full_list(
    state: &State<'_, AppState>,
    token: &str,
    kind: &str,
    id: &str,
) -> anyhow::Result<(String, Vec<sources::links::Entry>)> {
    let http = &state.http;
    let (name, album, first) = if kind == "album" {
        let info = spotify::call(
            http,
            token,
            reqwest::Method::GET,
            &format!("{}/albums/{id}", spotify::API),
            None,
        )
        .await?;
        let name = info["name"].as_str().unwrap_or("Spotify album").to_string();
        (
            name.clone(),
            Some(name),
            format!("{}/albums/{id}/tracks?limit=50", spotify::API),
        )
    } else if kind == "liked" {
        (
            crate::spotify_sync::LIKED_NAME.to_string(),
            None,
            format!("{}/me/tracks?limit=50", spotify::API),
        )
    } else {
        let info = spotify::call(
            http,
            token,
            reqwest::Method::GET,
            &format!("{}/playlists/{id}?fields=name", spotify::API),
            None,
        )
        .await?;
        (
            info["name"]
                .as_str()
                .unwrap_or("Spotify playlist")
                .to_string(),
            None,
            format!("{}/playlists/{id}/items?limit=50", spotify::API),
        )
    };
    let tracks = spotify::all_tracks(http, token, &first, 10_000).await?;
    anyhow::ensure!(!tracks.is_empty(), "no songs");
    let entries = tracks
        .into_iter()
        .map(|t| sources::links::Entry {
            location: None,
            title: t.title,
            artist: t.artist,
            album: album.clone().unwrap_or(t.album),
            duration: t.duration,
        })
        .collect();
    Ok((name, entries))
}

#[derive(serde::Deserialize)]
pub struct CacheSettings {
    pub enabled: bool,
    pub limit_mb: u64,
}

#[tauri::command]
pub fn cache_info() -> crate::audiocache::Info {
    crate::audiocache::info()
}

#[tauri::command]
pub async fn set_cache(state: State<'_, AppState>, settings: CacheSettings) -> Res<()> {
    crate::audiocache::configure(settings.enabled, settings.limit_mb);
    set_kv(
        &state,
        "cache_enabled",
        if settings.enabled { "1" } else { "0" }.into(),
    )
    .await?;
    set_kv(&state, "cache_limit_mb", settings.limit_mb.to_string()).await
}

#[tauri::command]
pub fn clear_cache() {
    crate::audiocache::clear();
}

#[derive(serde::Serialize)]
pub struct Downloads {
    pub tracks: Vec<Track>,
    pub bytes: u64,
}

/// The songs downloaded for playing without internet, the newest first.
#[tauri::command]
pub async fn downloads(state: State<'_, AppState>) -> Res<Downloads> {
    let all = crate::downloads::list();
    let bytes = all.iter().map(|s| s.bytes).sum();
    let tracks = mark(&state, all.into_iter().map(|s| s.track).collect()).await?;
    Ok(Downloads { tracks, bytes })
}

#[derive(Serialize)]
pub struct DownloadTrouble {
    why: String,
    /// Whether other songs wouldn't work either right now: no internet, or YouTube
    /// wants a pause.
    everything: bool,
    /// Whether it is certainly about this song.
    sure: bool,
}

/// Downloads a song for playing without internet; answers when it's done.
#[tauri::command]
pub async fn download_song(
    app: AppHandle,
    state: State<'_, AppState>,
    track: Track,
) -> Result<(), DownloadTrouble> {
    if !ytdlp::from_youtube(&track.uri) {
        return Err(DownloadTrouble {
            why: "Melody only downloads songs from YouTube".into(),
            everything: false,
            sure: true,
        });
    }
    let uri = track.uri.clone();
    let told = std::sync::atomic::AtomicU64::new(0);
    crate::downloads::download(&state.http, &state.db, track, |percent| {
        if told.swap(percent, Ordering::Relaxed) != percent {
            let _ = app.emit("song-download", (&uri, percent));
        }
    })
    .await
    .map_err(|e| DownloadTrouble {
        why: e.to_string(),
        everything: ytdlp::is_general_trouble(&e.to_string()),
        sure: ytdlp::is_song_trouble(&e.to_string()),
    })
}

/// Android: how many songs are left, so that Melody stays awake for them.
#[tauri::command]
pub async fn downloads_left(left: usize) -> Res<()> {
    #[cfg(target_os = "android")]
    tauri_plugin_newpipe::call::<serde_json::Value>(
        "downloading",
        serde_json::json!({ "left": left }),
    )
    .await
    .map(|_| ())?;
    #[cfg(not(target_os = "android"))]
    let _ = left;
    Ok(())
}

#[tauri::command]
pub fn stop_download(uri: String) {
    crate::downloads::stop(&uri);
}

#[tauri::command]
pub async fn remove_downloads(uris: Vec<String>) -> Res<()> {
    tauri::async_runtime::spawn_blocking(move || crate::downloads::remove(&uris))
        .await
        .map_err(err)?
        .map_err(err)
}

/// Checks that a song can be played, and says why not if it can't.
#[tauri::command]
pub async fn ytdlp_check(state: State<'_, AppState>, uri: String) -> Res<()> {
    use crate::sources::catalog;
    let uri = if catalog::is_find(&uri) {
        catalog::source_for(&state.db, &uri).await.map_err(err)?
    } else {
        uri
    };
    ytdlp::resolve(&uri).await.map(|_| ()).map_err(err)
}

#[derive(Serialize)]
pub struct SongTrouble {
    /// Whether it's worth loading the song again.
    playable: bool,
    /// What went wrong, or "" when nobody knows.
    why: String,
    /// YouTube or the internet as a whole, so other songs won't play either.
    everything: bool,
}

/// The player couldn't play a song from the internet: gets another address for it and,
/// if that was tried before (`again`), another recording.
#[tauri::command]
pub async fn song_failed(state: State<'_, AppState>, uri: String, again: bool) -> Res<SongTrouble> {
    use crate::sources::catalog;
    let noted = crate::server::take_trouble(&uri).unwrap_or_default();
    let again_from_main = crate::server::main_failed(&uri);
    if uri.starts_with("main://") {
        return Ok(SongTrouble {
            playable: again_from_main,
            why: noted,
            everything: false,
        });
    }
    if crate::downloads::lookup(&uri).is_some() {
        return Ok(SongTrouble {
            playable: true,
            why: noted,
            everything: false,
        });
    }
    let find = || async {
        if catalog::is_find(&uri) {
            catalog::source_for(&state.db, &uri).await
        } else {
            Ok(uri.clone())
        }
    };
    let got = async {
        let mut source = find().await?;
        crate::audiocache::remove(&source);
        ytdlp::didnt_play(&source);
        if again && catalog::is_find(&uri) {
            catalog::forget(&state.db, &uri, "its audio didn't play");
            source = find().await?;
        }
        ytdlp::resolve(&source).await
    }
    .await;
    Ok(match got {
        Ok(_) => SongTrouble {
            playable: true,
            why: noted,
            everything: false,
        },
        Err(e) => SongTrouble {
            playable: false,
            everything: ytdlp::is_general_trouble(&e.to_string()),
            why: e.to_string(),
        },
    })
}

#[tauri::command]
pub async fn get_download_dir(app: AppHandle, state: State<'_, AppState>) -> Res<String> {
    let dir = kv(&state, DOWNLOAD_DIR).await?;
    if !dir.is_empty() {
        return Ok(dir);
    }
    use tauri::Manager;
    let base = app
        .path()
        .audio_dir()
        .or_else(|_| app.path().app_data_dir())
        .map_err(err)?;
    Ok(base.join("Melody").display().to_string())
}

#[tauri::command]
pub async fn set_download_dir(state: State<'_, AppState>, path: String) -> Res<()> {
    set_kv(&state, DOWNLOAD_DIR, path.trim().to_string()).await
}

/// Saves a YouTube song as a file in the download folder and adds it to the
/// library. Returns the new library track.
#[tauri::command]
pub async fn ytdlp_download(
    app: AppHandle,
    state: State<'_, AppState>,
    track: Track,
) -> Res<Track> {
    let dir = get_download_dir(app.clone(), state.clone()).await?;
    if !ytdlp::from_youtube(&track.uri) {
        return Err("Melody only downloads songs from YouTube".into());
    }
    let source = match sources::catalog::is_find(&track.uri) {
        true => sources::catalog::source_for(&state.db, &track.uri)
            .await
            .map_err(err)?,
        false => track.uri.clone(),
    };
    let path = ytdlp::download(&source, std::path::Path::new(&dir))
        .await
        .map_err(err)?;

    // Without ffmpeg yt-dlp can't tag the file, so Melody does it.
    if !ytdlp::status().await.ffmpeg {
        let edit = scanner::TagEdit {
            title: Some(track.title.clone()),
            artist: Some(track.artist.clone()),
            album: Some(track.album.clone()),
            year: track.year.map(|y| y.to_string()),
            ..Default::default()
        };
        let p = path.clone();
        let tagged =
            tauri::async_runtime::spawn_blocking(move || scanner::write_tags(&p, &edit)).await;
        if let Ok(Err(e)) = tagged {
            log::info!("couldn't tag {}: {e}", path.display());
        }
        if let Some(art) = track.art.as_deref().filter(|a| a.starts_with("https://")) {
            if let Ok(r) = state.http.get(art).send().await {
                if let Ok(bytes) = r.bytes().await {
                    let p = path.clone();
                    let data = bytes.to_vec();
                    let _ = tauri::async_runtime::spawn_blocking(move || {
                        scanner::write_cover(&p, data)
                    })
                    .await;
                }
            }
        }
    }

    let art_dir = state.art_dir.clone();
    let p = path.clone();
    let mut local = tauri::async_runtime::spawn_blocking(move || scanner::read_track(&p, &art_dir))
        .await
        .map_err(err)?
        .map_err(err)?;
    if local.title.is_empty() {
        local.title = track.title.clone();
    }
    if local.artist.is_empty() {
        local.artist = track.artist.clone();
    }
    local.favorite = track.favorite;
    let (mtime, size) = scanner::stamp(&path);
    let folder = dir.clone();
    let saved = local.clone();
    let added_folder = with_db(&state, move |db| {
        db.upsert_track(&saved, mtime, size)?;
        if saved.favorite {
            db.set_favorite(&saved.id, true)?;
        }
        let folders = db.folders()?;
        let inside = folders
            .iter()
            .any(|f| std::path::Path::new(&folder).starts_with(f));
        if !inside {
            db.add_folder(&folder)?;
        }
        Ok(!inside)
    })
    .await?;
    if added_folder {
        crate::watcher::restart(&app);
    }
    Ok(local)
}

// ---------- updating Melody ----------

#[tauri::command]
pub async fn update_check(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Res<crate::updater::UpdateInfo> {
    let current = app.package_info().version.to_string();
    crate::updater::check(&state.http, &current)
        .await
        .map_err(err)
}

/// Installs the newest release and quits, or returns the release page to open when
/// this copy can't update itself.
#[tauri::command]
pub async fn update_install(app: AppHandle, state: State<'_, AppState>) -> Res<Option<String>> {
    let current = app.package_info().version.to_string();
    let page = crate::updater::install(&state.http, &current)
        .await
        .map_err(err)?;
    if page.is_none() {
        app.exit(0);
    }
    Ok(page)
}

// ---------- Discord status ----------

/// True in the Android app, where some desktop features don't exist.
#[tauri::command]
pub fn is_phone() -> bool {
    cfg!(mobile)
}

/// Android: what's playing, for the media notification that keeps music going with
/// the screen off (`stop` removes it).
#[tauri::command]
pub async fn phone_now_playing(now: serde_json::Value) -> Res<()> {
    // Passed through as is: title, artist, playing, stop, art, duration, position.
    #[cfg(target_os = "android")]
    tauri_plugin_newpipe::call::<serde_json::Value>("nowPlaying", now)
        .await
        .map(|_| ())?;
    #[cfg(not(target_os = "android"))]
    let _ = now;
    Ok(())
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub static PLAYER_READY: tokio::sync::Notify = tokio::sync::Notify::const_new();

/// The player listens to `media-key` events from now on.
#[tauri::command]
pub fn player_ready() {
    PLAYER_READY.notify_one();
}

/// Android: the lists Android Auto shows, as JSON.
#[tauri::command]
pub async fn phone_car_library(json: String) -> Res<()> {
    #[cfg(target_os = "android")]
    tauri_plugin_newpipe::call::<serde_json::Value>(
        "carLibrary",
        serde_json::json!({ "json": json }),
    )
    .await
    .map(|_| ())?;
    #[cfg(not(target_os = "android"))]
    let _ = json;
    Ok(())
}

/// Android: the songs a watch can play by itself, as JSON. Adds the YouTube videos that
/// were found already, so the watch needn't look for them.
#[tauri::command]
pub async fn phone_watch_library(
    state: State<'_, AppState>,
    mut library: serde_json::Value,
) -> Res<()> {
    #[cfg(target_os = "android")]
    {
        fn fill(db: &sources::SharedDb, v: &mut serde_json::Value) {
            match v {
                serde_json::Value::Array(a) => a.iter_mut().for_each(|x| fill(db, x)),
                serde_json::Value::Object(o) => {
                    if let Some(uri) = o.get("u").and_then(|u| u.as_str()) {
                        if let Some(id) = sources::catalog::known_video(db, uri) {
                            o.insert("v".into(), id.into());
                        }
                    } else {
                        o.values_mut().for_each(|x| fill(db, x));
                    }
                }
                _ => {}
            }
        }
        fill(&state.db, &mut library);
        tauri_plugin_newpipe::call::<serde_json::Value>(
            "watchLibrary",
            serde_json::json!({ "json": library.to_string() }),
        )
        .await
        .map(|_| ())?;
    }
    #[cfg(not(target_os = "android"))]
    let _ = (state, &mut library);
    Ok(())
}

/// A song as the watch app sends it: uri, title, artist, seconds and cover.
#[derive(serde::Deserialize)]
pub struct WatchSong {
    u: String,
    t: String,
    a: String,
    d: f64,
    #[serde(default)]
    c: Option<String>,
}

/// A song that was found on the watch, as a track that can be saved here.
#[tauri::command]
pub fn track_from_watch(song: WatchSong) -> Res<Track> {
    if !ytdlp::from_youtube(&song.u) {
        return Err("Not a song from YouTube".into());
    }
    let source = match sources::catalog::is_find(&song.u) {
        true => sources::catalog::SOURCE,
        false => "youtube",
    };
    let mut t = sources::new_track(source, song.u, song.t, song.a);
    t.duration = song.d;
    t.art = song.c.filter(|c| c.starts_with("https://"));
    Ok(t)
}

/// Android: whether the car may open Melody. `ask` shows the phone's setting for it.
#[tauri::command]
pub async fn phone_car_start(ask: bool) -> Res<bool> {
    #[cfg(target_os = "android")]
    {
        #[derive(serde::Deserialize)]
        struct Answer {
            allowed: bool,
        }
        let a: Answer =
            tauri_plugin_newpipe::call("carStart", serde_json::json!({ "ask": ask })).await?;
        Ok(a.allowed)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = ask;
        Ok(false)
    }
}

/// Android: asks for access to the phone's music and adds its Music folder.
/// Answers whether access was given.
#[tauri::command]
pub async fn phone_music_access(app: AppHandle, state: State<'_, AppState>) -> Res<bool> {
    #[cfg(target_os = "android")]
    {
        #[derive(serde::Deserialize)]
        struct Answer {
            music: bool,
        }
        let a: Answer = tauri_plugin_newpipe::call("askPermissions", serde_json::json!({})).await?;
        if !a.music {
            return Ok(false);
        }
        let existing = with_db(&state, |db| db.folders()).await?;
        for dir in ["/storage/emulated/0/Music", "/storage/emulated/0/Download"] {
            if std::path::Path::new(dir).is_dir() && !existing.iter().any(|f| f == dir) {
                add_folder(app.clone(), state.clone(), dir.to_string()).await?;
            }
        }
        Ok(true)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, state);
        Ok(false)
    }
}

/// What's playing, for Discord's "Listening to" status (`None` clears it).
#[tauri::command]
pub fn discord_update(presence: Option<crate::discord::Presence>) {
    crate::discord::set(presence);
}

#[tauri::command]
pub async fn get_discord_app_id(state: State<'_, AppState>) -> Res<String> {
    let id = kv(&state, "discord_app_id").await?;
    Ok(if id.is_empty() {
        crate::discord::APP_ID.to_string()
    } else {
        id
    })
}

#[tauri::command]
pub async fn set_discord_app_id(state: State<'_, AppState>, id: String) -> Res<()> {
    let id: String = id.chars().filter(|c| c.is_ascii_digit()).collect();
    set_kv(&state, "discord_app_id", id.clone()).await?;
    crate::discord::set_app_id(if id.is_empty() {
        crate::discord::APP_ID.to_string()
    } else {
        id
    });
    Ok(())
}

// ---------- syncing between devices ----------

fn hub() -> Res<&'static crate::sync::Hub> {
    crate::sync::hub().ok_or_else(|| "Sync isn't running".to_string())
}

#[derive(serde::Serialize)]
pub struct SyncStatus {
    lan: crate::sync::lan::Status,
    drive: crate::sync::drive::Status,
}

#[tauri::command]
pub fn sync_status() -> Res<SyncStatus> {
    let h = hub()?;
    Ok(SyncStatus {
        lan: h.lan.status(),
        drive: h.drive.status(),
    })
}

#[tauri::command]
pub fn sync_set_lan(on: bool) -> Res<()> {
    hub()?.lan.set_enabled(on);
    Ok(())
}

/// Makes this the main device, whose songs the paired ones may play. On Android a
/// notification keeps Melody awake for them.
#[tauri::command]
pub async fn sync_share(on: bool) -> Res<()> {
    hub()?.lan.set_sharing(on);
    #[cfg(target_os = "android")]
    tauri_plugin_newpipe::call::<serde_json::Value>("share", serde_json::json!({ "on": on }))
        .await
        .map(|_| ())?;
    Ok(())
}

/// Plays everything from this paired device, or by itself again (`None`).
#[tauri::command]
pub async fn sync_main(peer_id: Option<String>) -> Res<()> {
    let lan = hub()?.lan.clone();
    #[cfg(target_os = "android")]
    if peer_id.is_some() && lan.sharing() {
        let _ = tauri_plugin_newpipe::call::<serde_json::Value>(
            "share",
            serde_json::json!({ "on": false }),
        )
        .await;
    }
    tauri::async_runtime::spawn_blocking(move || lan.set_main(peer_id))
        .await
        .map_err(err)
}

#[tauri::command]
pub fn sync_set_name(name: String) -> Res<()> {
    hub()?.lan.set_name(&name);
    Ok(())
}

/// What this device is playing (or None), for other devices.
#[tauri::command]
pub fn sync_set_now(now: Option<crate::sync::NowPlaying>) -> Res<()> {
    hub()?.lan.set_now(now);
    Ok(())
}

#[tauri::command]
pub fn sync_pair_code() -> Res<String> {
    Ok(hub()?.lan.new_code())
}

#[tauri::command]
pub async fn sync_pair(peer_id: String, code: String) -> Res<String> {
    hub()?.lan.pair(&peer_id, &code).await.map_err(err)
}

#[tauri::command]
pub async fn sync_unpair(peer_id: String) -> Res<()> {
    hub()?.lan.unpair(&peer_id).await;
    Ok(())
}

#[tauri::command]
pub fn sync_now() -> Res<()> {
    crate::sync::changed();
    Ok(())
}

#[tauri::command]
pub async fn sync_play_on(peer_id: String, now: crate::sync::NowPlaying) -> Res<()> {
    hub()?.lan.play_on(&peer_id, now).await.map_err(err)
}

/// Takes over what another device is playing: returns its queue and pauses it there.
#[tauri::command]
pub async fn sync_take(peer_id: String) -> Res<Option<crate::sync::NowPlaying>> {
    let lan = &hub()?.lan;
    let now = lan.now_on(&peer_id).await.map_err(err)?;
    if now.as_ref().is_some_and(|n| n.playing) {
        let pause = crate::sync::lan::Control {
            c: "pause".into(),
            ..Default::default()
        };
        let _ = lan.control(&peer_id, pause).await;
    }
    Ok(now)
}

#[tauri::command]
pub async fn sync_control(peer_id: String, control: crate::sync::lan::Control) -> Res<()> {
    hub()?.lan.control(&peer_id, control).await.map_err(err)
}

/// Android: the phone's own media volume, 0 to 1, after setting it when `set` is given.
/// Elsewhere `None`: the player's volume is what counts there.
#[tauri::command]
pub async fn phone_volume(set: Option<f64>) -> Res<Option<f64>> {
    #[cfg(target_os = "android")]
    {
        #[derive(serde::Deserialize)]
        struct Level {
            level: f64,
        }
        let l: Level =
            tauri_plugin_newpipe::call("volume", serde_json::json!({ "set": set })).await?;
        Ok(Some(l.level))
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = set;
        Ok(None)
    }
}

/// Starts the Google sign-in in the browser and waits for it to finish.
#[tauri::command]
pub async fn drive_sign_in(app: AppHandle) -> Res<()> {
    use tauri_plugin_opener::OpenerExt;
    let drive = hub()?.drive.clone();
    let login = drive.start_login().await.map_err(err)?;
    app.opener()
        .open_url(&login.url, None::<&str>)
        .map_err(err)?;
    drive.finish_login(login).await.map_err(err)
}

#[tauri::command]
pub fn drive_sign_out() -> Res<()> {
    hub()?.drive.sign_out();
    Ok(())
}

#[tauri::command]
pub async fn drive_sync() -> Res<()> {
    let drive = hub()?.drive.clone();
    drive.sync_now().await.map_err(err)
}

/// Phones: keeps the screen on while the lyrics are open.
#[tauri::command]
pub async fn keep_awake(on: bool) -> Res<()> {
    #[cfg(target_os = "android")]
    tauri_plugin_newpipe::call::<serde_json::Value>("keepAwake", serde_json::json!({ "on": on }))
        .await?;
    #[cfg(not(target_os = "android"))]
    let _ = on;
    Ok(())
}
