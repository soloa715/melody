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
    self, archive, audius, jellyfin, podcasts, radio, subsonic, Item, Page, SearchResults, Server,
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
    with_db(&state, move |db| db.import_tracks(&tracks)).await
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
    if let Some((scheme, rest)) = track.uri.split_once("://") {
        if let Some((sid, id)) = rest.split_once('/') {
            if let Ok(s) = sources::server(&state.db, sid) {
                match scheme {
                    "subsonic" => subsonic::scrobble(&state.http, &s, id).await,
                    "jellyfin" => jellyfin::report_played(&state.http, &s, id).await,
                    _ => {}
                }
            }
        }
    }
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
        _ => subsonic::albums(&state.http, &s, &list, offset).await,
    }
    .map_err(err)
}

#[tauri::command]
pub async fn server_artists(state: State<'_, AppState>, id: String) -> Res<Vec<Item>> {
    let s = sources::server(&state.db, &id).map_err(err)?;
    match s.kind.as_str() {
        "jellyfin" => jellyfin::artists(&state.http, &s).await,
        _ => subsonic::artists(&state.http, &s).await,
    }
    .map_err(err)
}

#[tauri::command]
pub async fn server_playlists(state: State<'_, AppState>, id: String) -> Res<Vec<Item>> {
    let s = sources::server(&state.db, &id).map_err(err)?;
    match s.kind.as_str() {
        "jellyfin" => jellyfin::playlists(&state.http, &s).await,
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
        "archive" => archive::open(&state.http, &id).await,
        "audius" => audius::playlist(&state.http, &id).await,
        sid => {
            let s = sources::server(&state.db, sid).map_err(err)?;
            match s.kind.as_str() {
                "jellyfin" => jellyfin::open(&state.http, &s, &kind, &id).await,
                _ => subsonic::open(&state.http, &s, &kind, &id).await,
            }
        }
    }
    .map_err(err)?;
    mark_page(&state, p).await
}

// Audius

#[tauri::command]
pub async fn audius_trending(
    state: State<'_, AppState>,
    genre: String,
    time: String,
) -> Res<Vec<Track>> {
    let t = audius::trending(&state.http, &genre, &time)
        .await
        .map_err(err)?;
    mark(&state, t).await
}

#[tauri::command]
pub async fn audius_search(state: State<'_, AppState>, query: String) -> Res<SearchResults> {
    let r = audius::search(&state.http, &query).await.map_err(err)?;
    mark_results(&state, r).await
}

// Internet Archive

#[tauri::command]
pub async fn archive_search(
    state: State<'_, AppState>,
    query: String,
    collection: String,
    page: u32,
) -> Res<Vec<Item>> {
    archive::search(&state.http, &query, &collection, page)
        .await
        .map_err(err)
}
