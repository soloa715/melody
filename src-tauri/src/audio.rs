//! Audio Engine - High-quality playback with rodio + symphonia

use anyhow::{Context, Result};
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use std::fs::File;
use std::io::{BufReader, Cursor, Seek, SeekFrom};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use tracing::{debug, error, info, warn};

/// Audio engine managing playback
pub struct AudioEngine {
    stream_handle: Option<OutputStreamHandle>,
    current_sink: Arc<Mutex<Option<Sink>>>,
    volume: Arc<Mutex<f32>>,
    current_track: Arc<Mutex<Option<TrackInfo>>>,
    position: Arc<Mutex<Duration>>,
    duration: Arc<Mutex<Duration>>,
    queue: Arc<Mutex<Vec<TrackInfo>>>,
    shuffle: Arc<Mutex<bool>>,
    repeat_mode: Arc<Mutex<RepeatMode>>,
    playback_state: Arc<Mutex<PlaybackState>>,
    #[allow(dead_code)]
    output_stream: Option<OutputStream>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TrackInfo {
    pub id: String,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub year: Option<i32>,
    pub genre: Option<String>,
    pub album_art: Option<Vec<u8>>,
    pub mime_type: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RepeatMode {
    Off,
    One,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlaybackState {
    Stopped,
    Playing,
    Paused,
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new().expect("Failed to create audio engine")
    }
}

impl AudioEngine {
    pub fn new() -> Result<Self> {
        let (stream, stream_handle) =
            OutputStream::try_default().context("Failed to create audio output stream")?;

        Ok(Self {
            stream_handle: Some(stream_handle),
            current_sink: Arc::new(Mutex::new(None)),
            volume: Arc::new(Mutex::new(1.0)),
            current_track: Arc::new(Mutex::new(None)),
            position: Arc::new(Mutex::new(Duration::ZERO)),
            duration: Arc::new(Mutex::new(Duration::ZERO)),
            queue: Arc::new(Mutex::new(Vec::new())),
            shuffle: Arc::new(Mutex::new(false)),
            repeat_mode: Arc::new(Mutex::new(RepeatMode::Off)),
            playback_state: Arc::new(Mutex::new(PlaybackState::Stopped)),
            output_stream: Some(stream),
        })
    }

    /// Load and play a track
    pub fn play_track(&self, track: TrackInfo) -> Result<()> {
        let file = File::open(&track.path)
            .with_context(|| format!("Failed to open audio file: {}", track.path))?;
        let buf_reader = BufReader::new(file);

        let sink = Sink::try_new(self.stream_handle.as_ref().unwrap())
            .context("Failed to create audio sink")?;

        let source = Decoder::new(buf_reader)
            .with_context(|| format!("Failed to decode audio: {}", track.path))?;

        let duration = source.total_duration().unwrap_or(Duration::ZERO);
        *self.duration.lock().unwrap() = duration;

        sink.append(source);
        sink.set_volume(*self.volume.lock().unwrap());

        *self.current_sink.lock().unwrap() = Some(sink);
        *self.current_track.lock().unwrap() = Some(track.clone());
        *self.position.lock().unwrap() = Duration::ZERO;
        *self.playback_state.lock().unwrap() = PlaybackState::Playing;

        info!("Now playing: {} - {}", track.artist, track.title);
        Ok(())
    }

    /// Play raw bytes (for streaming)
    pub fn play_bytes(&self, bytes: Vec<u8>, mime_type: &str) -> Result<()> {
        let cursor = Cursor::new(bytes);
        let sink = Sink::try_new(self.stream_handle.as_ref().unwrap())
            .context("Failed to create audio sink")?;

        let source = Decoder::new(cursor)
            .with_context(|| format!("Failed to decode audio stream ({})", mime_type))?;

        let duration = source.total_duration().unwrap_or(Duration::ZERO);
        *self.duration.lock().unwrap() = duration;

        sink.append(source);
        sink.set_volume(*self.volume.lock().unwrap());

        *self.current_sink.lock().unwrap() = Some(sink);
        *self.position.lock().unwrap() = Duration::ZERO;
        *self.playback_state.lock().unwrap() = PlaybackState::Playing;

        Ok(())
    }

    pub fn pause(&self) {
        if let Some(sink) = self.current_sink.lock().unwrap().as_ref() {
            sink.pause();
            *self.playback_state.lock().unwrap() = PlaybackState::Paused;
        }
    }

    pub fn resume(&self) {
        if let Some(sink) = self.current_sink.lock().unwrap().as_ref() {
            sink.play();
            *self.playback_state.lock().unwrap() = PlaybackState::Playing;
        }
    }

    pub fn stop(&self) {
        if let Some(sink) = self.current_sink.lock().unwrap().take() {
            sink.stop();
        }
        *self.playback_state.lock().unwrap() = PlaybackState::Stopped;
        *self.position.lock().unwrap() = Duration::ZERO;
    }

    pub fn seek(&self, pos: Duration) -> Result<()> {
        let sink = self.current_sink.lock().unwrap();
        if let Some(sink) = sink.as_ref() {
            // rodio doesn't support seeking directly, we need to recreate the sink
            // This is a limitation - for real seeking we'd need symphonia + custom source
            warn!("Seeking not fully supported with rodio; consider symphonia for precise seeking");
            // Approximate: skip forward by sleeping (not ideal)
        }
        Ok(())
    }

    pub fn set_volume(&self, vol: f32) {
        let vol = vol.clamp(0.0, 1.0);
        *self.volume.lock().unwrap() = vol;
        if let Some(sink) = self.current_sink.lock().unwrap().as_ref() {
            sink.set_volume(vol);
        }
    }

    pub fn get_volume(&self) -> f32 {
        *self.volume.lock().unwrap()
    }

    pub fn get_position(&self) -> Duration {
        // Approximate position from sink
        if let Some(sink) = self.current_sink.lock().unwrap().as_ref() {
            // This is approximate - rodio doesn't expose exact position easily
            // For production, use symphonia with a custom Source that tracks position
            *self.position.lock().unwrap()
        } else {
            Duration::ZERO
        }
    }

    pub fn get_duration(&self) -> Duration {
        *self.duration.lock().unwrap()
    }

    pub fn get_playback_state(&self) -> PlaybackState {
        *self.playback_state.lock().unwrap()
    }

    pub fn get_current_track(&self) -> Option<TrackInfo> {
        self.current_track.lock().unwrap().clone()
    }

    pub fn set_queue(&self, tracks: Vec<TrackInfo>) {
        *self.queue.lock().unwrap() = tracks;
    }

    pub fn get_queue(&self) -> Vec<TrackInfo> {
        self.queue.lock().unwrap().clone()
    }

    pub fn next_track(&self) -> Option<TrackInfo> {
        let mut queue = self.queue.lock().unwrap();
        let shuffle = *self.shuffle.lock().unwrap();
        let repeat = *self.repeat_mode.lock().unwrap();

        if queue.is_empty() {
            return None;
        }

        let current_id = self
            .current_track
            .lock()
            .unwrap()
            .as_ref()
            .map(|t| t.id.clone());

        if let Some(current_id) = current_id {
            if let Some(idx) = queue.iter().position(|t| t.id == current_id) {
                let next_idx = match repeat {
                    RepeatMode::One => idx,
                    RepeatMode::All => (idx + 1) % queue.len(),
                    RepeatMode::Off => {
                        if idx + 1 < queue.len() {
                            idx + 1
                        } else {
                            return None;
                        }
                    }
                };

                if shuffle && queue.len() > 1 {
                    // Simple shuffle: pick random next (not current)
                    use rand::Rng;
                    let mut rng = rand::rng();
                    let mut next = next_idx;
                    while next == idx && queue.len() > 1 {
                        next = rng.random_range(0..queue.len());
                    }
                    queue.swap(next_idx, next);
                }

                let next_track = queue[next_idx].clone();
                drop(queue);
                let _ = self.play_track(next_track.clone());
                return Some(next_track);
            }
        }

        // No current track, play first
        let first = queue[0].clone();
        drop(queue);
        let _ = self.play_track(first.clone());
        Some(first)
    }

    pub fn prev_track(&self) -> Option<TrackInfo> {
        let mut queue = self.queue.lock().unwrap();
        if queue.is_empty() {
            return None;
        }

        let current_id = self
            .current_track
            .lock()
            .unwrap()
            .as_ref()
            .map(|t| t.id.clone());

        if let Some(current_id) = current_id {
            if let Some(idx) = queue.iter().position(|t| t.id == current_id) {
                let prev_idx = if idx > 0 { idx - 1 } else { queue.len() - 1 };
                let prev_track = queue[prev_idx].clone();
                drop(queue);
                let _ = self.play_track(prev_track.clone());
                return Some(prev_track);
            }
        }

        None
    }

    pub fn set_shuffle(&self, enabled: bool) {
        *self.shuffle.lock().unwrap() = enabled;
    }

    pub fn get_shuffle(&self) -> bool {
        *self.shuffle.lock().unwrap()
    }

    pub fn set_repeat_mode(&self, mode: RepeatMode) {
        *self.repeat_mode.lock().unwrap() = mode;
    }

    pub fn get_repeat_mode(&self) -> RepeatMode {
        *self.repeat_mode.lock().unwrap()
    }

    /// Extract metadata and duration using symphonia
    pub fn analyze_file(path: &Path) -> Result<TrackInfo> {
        let file = File::open(path)?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());

        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }

        let meta_opts = MetadataOptions::default();
        let fmt_opts = FormatOptions::default();
        let dec_opts = DecoderOptions::default();

        let probed = symphonia::default::get_probe().format(&hint, mss, &fmt_opts, &meta_opts)?;

        let mut format = probed.format;
        let metadata = format.metadata().clone();

        let track_id = uuid::Uuid::new_v4().to_string();
        let mut track = TrackInfo {
            id: track_id,
            path: path.to_string_lossy().to_string(),
            title: metadata
                .get(&symphonia::core::meta::StandardKey::Track)
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| {
                    path.file_stem()
                        .unwrap_or_default()
                        .to_str()
                        .unwrap_or("Unknown")
                })
                .to_string(),
            artist: metadata
                .get(&symphonia::core::meta::StandardKey::Artist)
                .and_then(|v| v.as_str())
                .unwrap_or("Unknown Artist")
                .to_string(),
            album: metadata
                .get(&symphonia::core::meta::StandardKey::Album)
                .and_then(|v| v.as_str())
                .unwrap_or("Unknown Album")
                .to_string(),
            duration: 0.0,
            track_number: metadata
                .get(&symphonia::core::meta::StandardKey::TrackNumber)
                .and_then(|v| v.as_u64())
                .map(|v| v as u32),
            disc_number: metadata
                .get(&symphonia::core::meta::StandardKey::DiscNumber)
                .and_then(|v| v.as_u64())
                .map(|v| v as u32),
            year: metadata
                .get(&symphonia::core::meta::StandardKey::Year)
                .and_then(|v| v.as_i64())
                .map(|v| v as i32),
            genre: metadata
                .get(&symphonia::core::meta::StandardKey::Genre)
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            album_art: None,
            mime_type: None,
        };

        // Get duration from first audio track
        for track_info in format.tracks() {
            if track_info.codec_params.codec != CODEC_TYPE_NULL {
                let duration = track_info
                    .codec_params
                    .n_frames
                    .map(|frames| {
                        frames as f64 / track_info.codec_params.sample_rate.unwrap_or(44100) as f64
                    })
                    .unwrap_or(0.0);
                track.duration = duration;
                break;
            }
        }

        // Extract album art from metadata
        for (key, value) in metadata.iter() {
            if key.to_string().contains("picture") || key.to_string().contains("artwork") {
                if let symphonia::core::meta::Value::Binary(data) = value {
                    track.album_art = Some(data.clone());
                    break;
                }
            }
        }

        Ok(track)
    }
}

// For precise seeking and waveform data, we'd use symphonia directly
pub struct SymphoniaDecoder {
    format: Box<dyn symphonia::core::formats::FormatReader>,
    decoder: Box<dyn symphonia::core::codecs::Decoder>,
    track_id: u32,
    sample_rate: u32,
    channels: u16,
    current_frame: u64,
    total_frames: u64,
}

impl SymphoniaDecoder {
    pub fn new(path: &Path) -> Result<Self> {
        let file = File::open(path)?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());

        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }

        let meta_opts = MetadataOptions::default();
        let fmt_opts = FormatOptions::default();
        let dec_opts = DecoderOptions::default();

        let probed = symphonia::default::get_probe().format(&hint, mss, &fmt_opts, &meta_opts)?;

        let mut format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .context("No audio track found")?;

        let decoder = symphonia::default::get_codecs().make(&track.codec_params, &dec_opts)?;

        let sample_rate = track.codec_params.sample_rate.unwrap_or(44100);
        let channels = track
            .codec_params
            .channels
            .unwrap_or(symphonia::core::audio::Channels::STEREO)
            .count() as u16;
        let total_frames = track.codec_params.n_frames.unwrap_or(0);

        Ok(Self {
            format,
            decoder,
            track_id: track.id,
            sample_rate,
            channels,
            current_frame: 0,
            total_frames,
        })
    }

    pub fn decode_packet(&mut self) -> Result<Option<SampleBuffer<i16>>> {
        let packet = match self.format.next_packet() {
            Ok(p) => p,
            Err(symphonia::core::errors::Error::IoError(e))
                if e.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                return Ok(None);
            }
            Err(e) => return Err(e.into()),
        };

        if packet.track_id() != self.track_id {
            return self.decode_packet();
        }

        let decoded = self.decoder.decode(&packet)?;
        let spec = *decoded.spec();
        let duration = decoded.frames() as u64;
        let mut buf = SampleBuffer::<i16>::new(duration, spec);
        buf.copy_interleaved_ref(decoded);

        self.current_frame += duration;
        Ok(Some(buf))
    }

    pub fn seek_frame(&mut self, frame: u64) -> Result<()> {
        self.format.seek(
            symphonia::core::formats::SeekMode::Accurate,
            symphonia::core::formats::SeekTo::Frame {
                frame,
                track_id: self.track_id,
            },
        )?;
        self.current_frame = frame;
        Ok(())
    }

    pub fn get_position(&self) -> Duration {
        Duration::from_secs_f64(self.current_frame as f64 / self.sample_rate as f64)
    }

    pub fn get_duration(&self) -> Duration {
        Duration::from_secs_f64(self.total_frames as f64 / self.sample_rate as f64)
    }

    pub fn get_waveform_data(&mut self, samples: usize) -> Result<Vec<f32>> {
        // Decode and downsample for waveform visualization
        let mut peaks = Vec::with_capacity(samples);
        let frames_per_sample = (self.total_frames / samples as u64).max(1);

        for _ in 0..samples {
            let mut peak: f32 = 0.0;
            for _ in 0..frames_per_sample {
                if let Some(buf) = self.decode_packet()? {
                    for ch in buf.chan(0) {
                        peak = peak.max((*ch as f32 / i16::MAX as f32).abs());
                    }
                } else {
                    break;
                }
            }
            peaks.push(peak);
        }
        Ok(peaks)
    }
}
