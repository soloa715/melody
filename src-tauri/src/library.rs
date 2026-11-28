//! Music Library - Scanning, indexing, and management

use anyhow::{Context, Result};
use sqlx::{sqlite::SqlitePoolOptions, Pool, Row, Sqlite};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::AppHandle;
use tracing::{debug, info, warn};
use uuid::Uuid;
use walkdir::WalkDir;

use crate::audio::TrackInfo;

/// Music library manager
pub struct Library {
    pool: Pool<Sqlite>,
    app_handle: AppHandle,
    music_folders: Arc<tokio::sync::RwLock<Vec<PathBuf>>>,
}

/// Result of indexing a track
enum TrackIndexResult {
    Added,
    Updated,
    Unchanged,
}

impl Library {
    pub fn new(app_handle: AppHandle) -> Result<Self> {
        let db_path = app_handle
            .path()
            .app_data_dir()
            .context("Failed to get app data dir")?
            .join("library.db");

        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let db_url = format!("sqlite://{}?mode=rwc", db_path.display());
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_lazy(&db_url)?;

        let lib = Self {
            pool,
            app_handle,
            music_folders: Arc::new(tokio::sync::RwLock::new(Vec::new())),
        };

        // Initialize database
        tauri::async_runtime::block_on(async {
            lib.init_db().await?;
            lib.load_music_folders().await?;
            Ok::<(), anyhow::Error>(())
        })?;

        Ok(lib)
    }

    async fn init_db(&self) -> Result<()> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS tracks (
                id TEXT PRIMARY KEY,
                path TEXT NOT NULL UNIQUE,
                title TEXT NOT NULL,
                artist TEXT NOT NULL,
                album TEXT NOT NULL,
                duration REAL NOT NULL,
                track_number INTEGER,
                disc_number INTEGER,
                year INTEGER,
                genre TEXT,
                album_art BLOB,
                mime_type TEXT,
                date_added INTEGER NOT NULL,
                play_count INTEGER DEFAULT 0,
                last_played INTEGER
            )
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS playlists (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS playlist_tracks (
                playlist_id TEXT NOT NULL,
                track_id TEXT NOT NULL,
                position INTEGER NOT NULL,
                added_at INTEGER NOT NULL,
                PRIMARY KEY (playlist_id, track_id),
                FOREIGN KEY (playlist_id) REFERENCES playlists(id) ON DELETE CASCADE,
                FOREIGN KEY (track_id) REFERENCES tracks(id) ON DELETE CASCADE
            )
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS music_folders (
                path TEXT PRIMARY KEY,
                enabled INTEGER NOT NULL DEFAULT 1,
                last_scanned INTEGER
            )
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE INDEX IF NOT EXISTS idx_tracks_artist ON tracks(artist)
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE INDEX IF NOT EXISTS idx_tracks_album ON tracks(album)
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE INDEX IF NOT EXISTS idx_tracks_title ON tracks(title)
            "#,
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    async fn load_music_folders(&self) -> Result<()> {
        let rows = sqlx::query("SELECT path FROM music_folders WHERE enabled = 1")
            .fetch_all(&self.pool)
            .await?;

        let mut folders = self.music_folders.write().await;
        *folders = rows
            .into_iter()
            .map(|row| PathBuf::from(row.get::<String, _>("path")))
            .collect();

        Ok(())
    }

    /// Add a folder to watch
    pub async fn add_music_folder(&self, path: PathBuf) -> Result<()> {
        let path_str = path.to_string_lossy().to_string();
        sqlx::query(
            "INSERT OR REPLACE INTO music_folders (path, enabled, last_scanned) VALUES (?, 1, 0)",
        )
        .bind(&path_str)
        .execute(&self.pool)
        .await?;

        self.music_folders.write().await.push(path);
        Ok(())
    }

    /// Remove a folder
    pub async fn remove_music_folder(&self, path: &Path) -> Result<()> {
        let path_str = path.to_string_lossy().to_string();
        sqlx::query("DELETE FROM music_folders WHERE path = ?")
            .bind(&path_str)
            .execute(&self.pool)
            .await?;

        self.music_folders.write().await.retain(|p| p != path);
        Ok(())
    }

    /// Get all music folders
    pub async fn get_music_folders(&self) -> Vec<PathBuf> {
        self.music_folders.read().await.clone()
    }

    /// Scan all music folders for audio files
    pub async fn scan(&self) -> Result<ScanResult> {
        let folders = self.get_music_folders().await;
        if folders.is_empty() {
            return Ok(ScanResult::default());
        }

        let mut added = 0;
        let mut updated = 0;
        let mut errors = 0;

        for folder in folders {
            match self.scan_folder(&folder).await {
                Ok(result) => {
                    added += result.added;
                    updated += result.updated;
                    errors += result.errors;
                }
                Err(e) => {
                    warn!("Failed to scan folder {}: {}", folder.display(), e);
                    errors += 1;
                }
            }
        }

        Ok(ScanResult {
            added,
            updated,
            errors,
        })
    }

    async fn scan_folder(&self, folder: &Path) -> Result<ScanResult> {
        let mut added = 0;
        let mut updated = 0;
        let mut errors = 0;

        let audio_extensions = [
            "mp3", "flac", "ogg", "wav", "m4a", "aac", "opus", "wma", "mp4",
        ];

        for entry in WalkDir::new(folder).into_iter().filter_map(|e| e.ok()) {
            if !entry.file_type().is_file() {
                continue;
            }

            let path = entry.path();
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if !audio_extensions.contains(&ext.to_lowercase().as_str()) {
                    continue;
                }
            } else {
                continue;
            }

            match self.index_track(path).await {
                Ok(TrackIndexResult::Added) => added += 1,
                Ok(TrackIndexResult::Updated) => updated += 1,
                Ok(TrackIndexResult::Unchanged) => {}
                Err(e) => {
                    debug!("Failed to index {}: {}", path.display(), e);
                    errors += 1;
                }
            }
        }

        // Update last scanned time
        let path_str = folder.to_string_lossy().to_string();
        let now = chrono::Utc::now().timestamp();
        sqlx::query("UPDATE music_folders SET last_scanned = ? WHERE path = ?")
            .bind(now)
            .bind(&path_str)
            .execute(&self.pool)
            .await?;

        Ok(ScanResult {
            added,
            updated,
            errors,
        })
    }

    async fn index_track(&self, path: &Path) -> Result<TrackIndexResult> {
        let path_str = path.to_string_lossy().to_string();
        let modified = std::fs::metadata(path)?.modified()?.elapsed()?.as_secs();

        // Check if track exists and is up to date
        let existing = sqlx::query("SELECT id, date_added FROM tracks WHERE path = ?")
            .bind(&path_str)
            .fetch_optional(&self.pool)
            .await?;

        if let Some(row) = existing {
            let db_modified: i64 = row.get("date_added");
            if db_modified >= modified as i64 {
                return Ok(TrackIndexResult::Unchanged);
            }
        }

        // Analyze file
        let track = crate::audio::AudioEngine::analyze_file(path)?;

        if existing.is_some() {
            sqlx::query(
                r#"
                UPDATE tracks SET
                    title = ?, artist = ?, album = ?, duration = ?,
                    track_number = ?, disc_number = ?, year = ?, genre = ?,
                    album_art = ?, mime_type = ?, date_added = ?
                WHERE path = ?
                "#,
            )
            .bind(&track.title)
            .bind(&track.artist)
            .bind(&track.album)
            .bind(track.duration)
            .bind(track.track_number)
            .bind(track.disc_number)
            .bind(track.year)
            .bind(&track.genre)
            .bind(&track.album_art)
            .bind(&track.mime_type)
            .bind(modified as i64)
            .bind(&path_str)
            .execute(&self.pool)
            .await?;
            Ok(TrackIndexResult::Updated)
        } else {
            sqlx::query(
                r#"
                INSERT INTO tracks (
                    id, path, title, artist, album, duration,
                    track_number, disc_number, year, genre,
                    album_art, mime_type, date_added, play_count
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0)
                "#,
            )
            .bind(&track.id)
            .bind(&path_str)
            .bind(&track.title)
            .bind(&track.artist)
            .bind(&track.album)
            .bind(track.duration)
            .bind(track.track_number)
            .bind(track.disc_number)
            .bind(track.year)
            .bind(&track.genre)
            .bind(&track.album_art)
            .bind(&track.mime_type)
            .bind(modified as i64)
            .execute(&self.pool)
            .await?;
            Ok(TrackIndexResult::Added)
        }
    }

    /// Get all tracks
    pub async fn get_tracks(
        &self,
        limit: Option<i64>,
        offset: Option<i64>,
    ) -> Result<Vec<TrackInfo>> {
        let limit = limit.unwrap_or(1000);
        let offset = offset.unwrap_or(0);

        let rows = sqlx::query(
            r#"
            SELECT * FROM tracks
            ORDER BY artist, album, track_number, title
            LIMIT ? OFFSET ?
            "#,
        )
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(row_to_track).collect())
    }

    /// Get track by ID
    pub async fn get_track(&self, id: &str) -> Result<Option<TrackInfo>> {
        let row = sqlx::query("SELECT * FROM tracks WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;

        Ok(row.map(row_to_track))
    }

    /// Search tracks
    pub async fn search(&self, query: &str, limit: Option<i64>) -> Result<Vec<TrackInfo>> {
        let limit = limit.unwrap_or(100);
        let pattern = format!("%{}%", query.to_lowercase());

        let rows = sqlx::query(
            r#"
            SELECT * FROM tracks
            WHERE LOWER(title) LIKE ?
               OR LOWER(artist) LIKE ?
               OR LOWER(album) LIKE ?
               OR LOWER(genre) LIKE ?
            ORDER BY
                CASE WHEN LOWER(title) = ? THEN 0
                     WHEN LOWER(title) LIKE ? THEN 1
                     WHEN LOWER(artist) = ? THEN 2
                     WHEN LOWER(artist) LIKE ? THEN 3
                     ELSE 4 END,
                artist, album, track_number, title
            LIMIT ?
            "#,
        )
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .bind(&query.to_lowercase())
        .bind(&format!("{}%", query.to_lowercase()))
        .bind(&query.to_lowercase())
        .bind(&format!("{}%", query.to_lowercase()))
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(row_to_track).collect())
    }

    /// Get all artists
    pub async fn get_artists(&self) -> Result<Vec<String>> {
        let rows = sqlx::query("SELECT DISTINCT artist FROM tracks ORDER BY artist")
            .fetch_all(&self.pool)
            .await?;
        Ok(rows.into_iter().map(|r| r.get("artist")).collect())
    }

    /// Get albums for artist
    pub async fn get_albums(&self, artist: Option<&str>) -> Result<Vec<AlbumInfo>> {
        let query = if let Some(artist) = artist {
            sqlx::query(
                r#"
                SELECT album, artist, MIN(year) as year, COUNT(*) as track_count,
                       MAX(album_art) as album_art
                FROM tracks
                WHERE artist = ?
                GROUP BY album, artist
                ORDER BY year DESC, album
                "#,
            )
            .bind(artist)
        } else {
            sqlx::query(
                r#"
                SELECT album, artist, MIN(year) as year, COUNT(*) as track_count,
                       MAX(album_art) as album_art
                FROM tracks
                GROUP BY album, artist
                ORDER BY year DESC, album
                "#,
            )
        };

        let rows = query.fetch_all(&self.pool).await?;
        Ok(rows.into_iter().map(row_to_album).collect())
    }

    /// Get tracks for album
    pub async fn get_album_tracks(
        &self,
        album: &str,
        artist: Option<&str>,
    ) -> Result<Vec<TrackInfo>> {
        let (query, params): (&str, Vec<&str>) = if let Some(artist) = artist {
            (
                "SELECT * FROM tracks WHERE album = ? AND artist = ? ORDER BY disc_number, track_number",
                vec![album, artist],
            )
        } else {
            (
                "SELECT * FROM tracks WHERE album = ? ORDER BY artist, disc_number, track_number",
                vec![album],
            )
        };

        let mut q = sqlx::query(query);
        for param in params {
            q = q.bind(param);
        }

        let rows = q.fetch_all(&self.pool).await?;
        Ok(rows.into_iter().map(row_to_track).collect())
    }

    /// Increment play count
    pub async fn increment_play_count(&self, track_id: &str) -> Result<()> {
        let now = chrono::Utc::now().timestamp();
        sqlx::query("UPDATE tracks SET play_count = play_count + 1, last_played = ? WHERE id = ?")
            .bind(now)
            .bind(track_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Get recently played
    pub async fn get_recently_played(&self, limit: i64) -> Result<Vec<TrackInfo>> {
        let rows = sqlx::query(
            "SELECT * FROM tracks WHERE last_played IS NOT NULL ORDER BY last_played DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(row_to_track).collect())
    }

    /// Get most played
    pub async fn get_most_played(&self, limit: i64) -> Result<Vec<TrackInfo>> {
        let rows = sqlx::query(
            "SELECT * FROM tracks WHERE play_count > 0 ORDER BY play_count DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(row_to_track).collect())
    }

    // Playlist management
    pub async fn get_playlists(&self) -> Result<Vec<Playlist>> {
        let rows = sqlx::query("SELECT * FROM playlists ORDER BY created_at DESC")
            .fetch_all(&self.pool)
            .await?;
        Ok(rows.into_iter().map(row_to_playlist).collect())
    }

    pub async fn create_playlist(&self, name: &str, description: Option<&str>) -> Result<Playlist> {
        let id = Uuid::new_v4().to_string();
        let now = chrono::Utc::now().timestamp();

        sqlx::query(
            "INSERT INTO playlists (id, name, description, created_at, updated_at) VALUES (?, ?, ?, ?, ?)"
        )
        .bind(&id)
        .bind(name)
        .bind(description)
        .bind(now)
        .bind(now)
        .execute(&self.pool)
        .await?;

        Ok(Playlist {
            id,
            name: name.to_string(),
            description: description.map(|s| s.to_string()),
            created_at: now,
            updated_at: now,
            track_count: 0,
        })
    }

    pub async fn delete_playlist(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM playlists WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn get_playlist_tracks(&self, playlist_id: &str) -> Result<Vec<TrackInfo>> {
        let rows = sqlx::query(
            r#"
            SELECT t.* FROM tracks t
            JOIN playlist_tracks pt ON t.id = pt.track_id
            WHERE pt.playlist_id = ?
            ORDER BY pt.position
            "#,
        )
        .bind(playlist_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(row_to_track).collect())
    }

    pub async fn add_to_playlist(&self, playlist_id: &str, track_id: &str) -> Result<()> {
        let position = sqlx::query_scalar::<_, i64>(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM playlist_tracks WHERE playlist_id = ?",
        )
        .bind(playlist_id)
        .fetch_one(&self.pool)
        .await?;

        let now = chrono::Utc::now().timestamp();
        sqlx::query(
            "INSERT OR REPLACE INTO playlist_tracks (playlist_id, track_id, position, added_at) VALUES (?, ?, ?, ?)"
        )
        .bind(playlist_id)
        .bind(track_id)
        .bind(position)
        .bind(now)
        .execute(&self.pool)
        .await?;

        // Update playlist updated_at
        sqlx::query("UPDATE playlists SET updated_at = ? WHERE id = ?")
            .bind(now)
            .bind(playlist_id)
            .execute(&self.pool)
            .await?;

        Ok(())
    }

    pub async fn remove_from_playlist(&self, playlist_id: &str, track_id: &str) -> Result<()> {
        sqlx::query("DELETE FROM playlist_tracks WHERE playlist_id = ? AND track_id = ?")
            .bind(playlist_id)
            .bind(track_id)
            .execute(&self.pool)
            .await?;

        let now = chrono::Utc::now().timestamp();
        sqlx::query("UPDATE playlists SET updated_at = ? WHERE id = ?")
            .bind(now)
            .bind(playlist_id)
            .execute(&self.pool)
            .await?;

        Ok(())
    }

    pub async fn reorder_playlist(&self, playlist_id: &str, track_ids: Vec<String>) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        for (pos, track_id) in track_ids.into_iter().enumerate() {
            sqlx::query(
                "UPDATE playlist_tracks SET position = ? WHERE playlist_id = ? AND track_id = ?",
            )
            .bind(pos as i64)
            .bind(playlist_id)
            .bind(&track_id)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

#[derive(Debug, Default, serde::Serialize)]
pub struct ScanResult {
    pub added: usize,
    pub updated: usize,
    pub errors: usize,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct AlbumInfo {
    pub album: String,
    pub artist: String,
    pub year: Option<i32>,
    pub track_count: i64,
    pub album_art: Option<Vec<u8>>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub track_count: usize,
}

fn row_to_track(row: sqlx::sqlite::SqliteRow) -> TrackInfo {
    TrackInfo {
        id: row.get("id"),
        path: row.get("path"),
        title: row.get("title"),
        artist: row.get("artist"),
        album: row.get("album"),
        duration: row.get("duration"),
        track_number: row.get("track_number"),
        disc_number: row.get("disc_number"),
        year: row.get("year"),
        genre: row.get("genre"),
        album_art: row.get("album_art"),
        mime_type: row.get("mime_type"),
    }
}

fn row_to_album(row: sqlx::sqlite::SqliteRow) -> AlbumInfo {
    AlbumInfo {
        album: row.get("album"),
        artist: row.get("artist"),
        year: row.get("year"),
        track_count: row.get("track_count"),
        album_art: row.get("album_art"),
    }
}

fn row_to_playlist(row: sqlx::sqlite::SqliteRow) -> Playlist {
    Playlist {
        id: row.get("id"),
        name: row.get("name"),
        description: row.get("description"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        track_count: 0, // Will be populated separately if needed
    }
}
