//! Metadata Reader - ID3, MP4, Vorbis comments, album art extraction

use anyhow::{Context, Result};
use lofty::{Accessor, Probe, TaggedFileExt};
use std::path::Path;
use tracing::{debug, warn};

/// Extended metadata extracted from audio files
#[derive(Debug, Clone, Default)]
pub struct AudioMetadata {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub track_number: Option<u32>,
    pub track_total: Option<u32>,
    pub disc_number: Option<u32>,
    pub disc_total: Option<u32>,
    pub year: Option<i32>,
    pub genre: Option<String>,
    pub composer: Option<String>,
    pub comment: Option<String>,
    pub lyrics: Option<String>,
    pub duration: Option<std::time::Duration>,
    pub sample_rate: Option<u32>,
    pub bitrate: Option<u32>,
    pub channels: Option<u16>,
    pub codec: Option<String>,
    pub album_art: Option<Vec<u8>>,
    pub album_art_mime: Option<String>,
    pub pictures: Vec<Picture>,
    pub raw_tags: std::collections::HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct Picture {
    pub mime_type: String,
    pub picture_type: lofty::PictureType,
    pub description: String,
    pub data: Vec<u8>,
}

/// Read all metadata from an audio file
pub fn read_metadata(path: &Path) -> Result<AudioMetadata> {
    let tagged_file = Probe::open(path)?.read()?;
    let properties = tagged_file.properties();
    let tag = tagged_file
        .primary_tag()
        .or_else(|| tagged_file.first_tag());

    let mut metadata = AudioMetadata {
        duration: Some(properties.duration()),
        sample_rate: Some(properties.sample_rate()),
        bitrate: properties.bitrate(),
        channels: Some(properties.channels() as u16),
        codec: Some(format!("{:?}", properties.codec())),
        ..Default::default()
    };

    if let Some(tag) = tag {
        // Standard fields
        metadata.title = tag.title().map(|s| s.to_string());
        metadata.artist = tag.artist().map(|s| s.to_string());
        metadata.album = tag.album().map(|s| s.to_string());
        metadata.album_artist = tag.album_artist().map(|s| s.to_string());
        metadata.track_number = tag.track();
        metadata.track_total = tag.track_total();
        metadata.disc_number = tag.disc();
        metadata.disc_total = tag.disc_total();
        metadata.year = tag.year().map(|y| y as i32);
        metadata.genre = tag.genre().map(|s| s.to_string());
        metadata.composer = tag.composer().map(|s| s.to_string());
        metadata.comment = tag
            .get_string(&lofty::ItemKey::Comment)
            .map(|s| s.to_string());
        metadata.lyrics = tag
            .get_string(&lofty::ItemKey::Lyrics)
            .map(|s| s.to_string());

        // Extract all raw tags
        for item in tag.items() {
            metadata
                .raw_tags
                .insert(item.key().to_string(), item.value().to_string());
        }

        // Extract pictures
        for picture in tag.pictures() {
            let pic = Picture {
                mime_type: picture.mime_type().to_string(),
                picture_type: picture.pic_type(),
                description: picture.description().to_string(),
                data: picture.data().to_vec(),
            };

            // Use front cover as main album art
            if matches!(picture.pic_type(), lofty::PictureType::CoverFront)
                && metadata.album_art.is_none()
            {
                metadata.album_art = Some(picture.data().to_vec());
                metadata.album_art_mime = Some(picture.mime_type().to_string());
            }

            metadata.pictures.push(pic);
        }

        // If no front cover, use first picture
        if metadata.album_art.is_none() && !metadata.pictures.is_empty() {
            let first = &metadata.pictures[0];
            metadata.album_art = Some(first.data.clone());
            metadata.album_art_mime = Some(first.mime_type.clone());
        }
    }

    // Also try to read from first tag if primary didn't have all info
    if metadata.title.is_none() || metadata.artist.is_none() {
        if let Some(first_tag) = tagged_file.first_tag() {
            if metadata.title.is_none() {
                metadata.title = first_tag.title().map(|s| s.to_string());
            }
            if metadata.artist.is_none() {
                metadata.artist = first_tag.artist().map(|s| s.to_string());
            }
            if metadata.album.is_none() {
                metadata.album = first_tag.album().map(|s| s.to_string());
            }
            if metadata.album_art.is_none() {
                for picture in first_tag.pictures() {
                    if matches!(picture.pic_type(), lofty::PictureType::CoverFront) {
                        metadata.album_art = Some(picture.data().to_vec());
                        metadata.album_art_mime = Some(picture.mime_type().to_string());
                        break;
                    }
                }
            }
        }
    }

    Ok(metadata)
}

/// Write metadata to an audio file
pub fn write_metadata(path: &Path, metadata: &AudioMetadata) -> Result<()> {
    let mut tagged_file = Probe::open(path)?.read()?;

    if let Some(tag) = tagged_file
        .primary_tag_mut()
        .or_else(|| tagged_file.first_tag_mut())
    {
        if let Some(title) = &metadata.title {
            tag.set_title(title);
        }
        if let Some(artist) = &metadata.artist {
            tag.set_artist(artist);
        }
        if let Some(album) = &metadata.album {
            tag.set_album(album);
        }
        if let Some(album_artist) = &metadata.album_artist {
            tag.set_album_artist(album_artist);
        }
        if let Some(track) = metadata.track_number {
            tag.set_track(track);
        }
        if let Some(total) = metadata.track_total {
            tag.set_track_total(total);
        }
        if let Some(disc) = metadata.disc_number {
            tag.set_disc(disc);
        }
        if let Some(total) = metadata.disc_total {
            tag.set_disc_total(total);
        }
        if let Some(year) = metadata.year {
            tag.set_year(year as u32);
        }
        if let Some(genre) = &metadata.genre {
            tag.set_genre(genre);
        }
        if let Some(composer) = &metadata.composer {
            tag.set_composer(composer);
        }

        // Clear existing pictures and add new one
        if let Some(art) = &metadata.album_art {
            tag.remove_all_pictures();
            let mime = metadata.album_art_mime.as_deref().unwrap_or("image/jpeg");
            let picture = lofty::Picture::new(lofty::PictureType::CoverFront, mime, art.clone());
            tag.push_picture(picture);
        }
    }

    tagged_file.save_to_path(path)?;
    Ok(())
}

/// Extract album art as base64 for web display
pub fn extract_album_art_base64(path: &Path) -> Result<Option<String>> {
    let metadata = read_metadata(path)?;
    Ok(metadata.album_art.map(|data| {
        let mime = metadata
            .album_art_mime
            .unwrap_or_else(|| "image/jpeg".to_string());
        format!("data:{};base64,{}", mime, base64::encode(&data))
    }))
}

/// Get embedded lyrics from file
pub fn get_embedded_lyrics(path: &Path) -> Result<Option<String>> {
    let metadata = read_metadata(path)?;
    Ok(metadata.lyrics)
}

/// Save lyrics to file (as ID3 SYLT or USLT)
pub fn save_lyrics_to_file(path: &Path, lyrics: &str, synced: bool) -> Result<()> {
    let mut tagged_file = Probe::open(path)?.read()?;

    if let Some(tag) = tagged_file
        .primary_tag_mut()
        .or_else(|| tagged_file.first_tag_mut())
    {
        if synced {
            tag.insert(lofty::ItemKey::SyncedLyrics, lyrics);
        } else {
            tag.insert(lofty::ItemKey::Lyrics, lyrics);
        }
    }

    tagged_file.save_to_path(path)?;
    Ok(())
}

/// Batch read metadata for multiple files
pub fn read_metadata_batch(paths: &[impl AsRef<Path>]) -> Vec<(PathBuf, Result<AudioMetadata>)> {
    paths
        .iter()
        .map(|p| {
            let path = p.as_ref().to_path_buf();
            let result = read_metadata(&path)
                .with_context(|| format!("Failed to read metadata for {}", path.display()));
            (path, result)
        })
        .collect()
}

/// Convert AudioMetadata to TrackInfo
impl From<AudioMetadata> for crate::audio::TrackInfo {
    fn from(meta: AudioMetadata) -> Self {
        let id = uuid::Uuid::new_v4().to_string();
        Self {
            id,
            path: String::new(), // Set by caller
            title: meta.title.unwrap_or_else(|| "Unknown".to_string()),
            artist: meta.artist.unwrap_or_else(|| "Unknown Artist".to_string()),
            album: meta.album.unwrap_or_else(|| "Unknown Album".to_string()),
            duration: meta.duration.map(|d| d.as_secs_f64()).unwrap_or(0.0),
            track_number: meta.track_number,
            disc_number: meta.disc_number,
            year: meta.year,
            genre: meta.genre,
            album_art: meta.album_art,
            mime_type: meta.album_art_mime,
        }
    }
}
