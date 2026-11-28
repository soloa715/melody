//! Lyrics Parser - Supports LRC, Enhanced LRC, and JSON formats

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use tracing::{debug, warn};

/// Letter-by-letter lyric word with timing and styling
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LyricWord {
    pub text: String,
    pub start: f64,
    pub end: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anim: Option<String>,
}

/// A line of lyrics composed of words
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LyricLine {
    pub words: Vec<LyricWord>,
    pub start: f64,
    pub end: f64,
}

/// Complete lyric data structure
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Lyrics {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration: f64,
    pub offset: f64, // milliseconds offset
    pub lines: Vec<LyricLine>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<LyricMetadata>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LyricMetadata {
    pub source: String,
    pub synced_by: Option<String>,
    pub language: Option<String>,
    pub format_version: String,
}

impl Default for Lyrics {
    fn default() -> Self {
        Self {
            title: None,
            artist: None,
            album: None,
            duration: 0.0,
            offset: 0.0,
            lines: Vec::new(),
            metadata: None,
        }
    }
}

impl Lyrics {
    /// Get the current line index for a given timestamp
    pub fn get_line_index(&self, time: f64) -> Option<usize> {
        self.lines
            .iter()
            .position(|line| time >= line.start && time <= line.end)
    }

    /// Get the current word index within a line for a given timestamp
    pub fn get_word_index(&self, line_idx: usize, time: f64) -> Option<usize> {
        let line = self.lines.get(line_idx)?;
        line.words
            .iter()
            .position(|word| time >= word.start && time <= word.end)
    }

    /// Get letter progress within a word (0.0 to 1.0)
    pub fn get_letter_progress(&self, line_idx: usize, word_idx: usize, time: f64) -> f64 {
        let line = self.lines.get(line_idx)?;
        let word = line.words.get(word_idx)?;
        let word_duration = word.end - word.start;
        if word_duration <= 0.0 {
            return 1.0;
        }
        let elapsed = time - word.start;
        (elapsed / word_duration).clamp(0.0, 1.0)
    }

    /// Get all lines with their timing for rendering
    pub fn get_visible_lines(&self, time: f64, context: usize) -> Vec<(usize, &LyricLine)> {
        let current = self.get_line_index(time);
        let mut result = Vec::new();

        if let Some(idx) = current {
            let start = idx.saturating_sub(context);
            let end = (idx + context + 1).min(self.lines.len());
            for i in start..end {
                result.push((i, &self.lines[i]));
            }
        }
        result
    }

    /// Save to JSON file
    pub fn save_json(&self, path: &Path) -> Result<()> {
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, json)?;
        Ok(())
    }

    /// Load from JSON file
    pub fn load_json(path: &Path) -> Result<Self> {
        let json = fs::read_to_string(path)?;
        let lyrics: Self = serde_json::from_str(&json)?;
        Ok(lyrics)
    }

    /// Export to enhanced LRC format
    pub fn to_enhanced_lrc(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("[ti:{}]\n", self.title.as_deref().unwrap_or("")));
        out.push_str(&format!("[ar:{}]\n", self.artist.as_deref().unwrap_or("")));
        out.push_str(&format!("[al:{}]\n", self.album.as_deref().unwrap_or("")));
        out.push_str(&format!("[duration:{}]\n", self.duration));
        out.push_str(&format!("[offset:{}]\n", self.offset));
        if let Some(meta) = &self.metadata {
            out.push_str(&format!("[source:{}]\n", meta.source));
        }

        for line in &self.lines {
            let mut line_str = String::new();
            for word in &line.words {
                let mut word_str = format!("<{:.2},{:.2}>", word.start, word.end);
                if let Some(color) = &word.color {
                    word_str.push_str(&format!("[c:{}]", color));
                }
                if let Some(anim) = &word.anim {
                    word_str.push_str(&format!("[a:{}]", anim));
                }
                word_str.push_str(&word.text);
                line_str.push_str(&word_str);
            }
            out.push_str(&format!("[{:.2}]{}\n", line.start, line_str));
        }
        out
    }
}

/// Parse standard LRC format
pub fn parse_lrc(content: &str) -> Result<Lyrics> {
    let mut lyrics = Lyrics::default();
    let mut lines = Vec::new();

    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        // Metadata tags
        if line.starts_with('[') && line.contains(']') {
            if let Some(end) = line.find(']') {
                let tag = &line[1..end];
                let value = line[end + 1..].trim();

                match tag.split(':').next().unwrap_or(tag) {
                    "ti" => lyrics.title = Some(value.to_string()),
                    "ar" => lyrics.artist = Some(value.to_string()),
                    "al" => lyrics.album = Some(value.to_string()),
                    "offset" => lyrics.offset = value.parse().unwrap_or(0.0),
                    "duration" => lyrics.duration = value.parse().unwrap_or(0.0),
                    _ => {}
                }
            }
        }

        // Timed lines: [mm:ss.xx]lyric text
        if let Some(time_end) = line.find(']') {
            if time_end > 1 && line.starts_with('[') {
                let time_str = &line[1..time_end];
                let text = line[time_end + 1..].trim();

                if let Ok(t) = parse_timestamp(time_str) {
                    lines.push((t, text.to_string()));
                }
            }
        }
    }

    // Convert to LyricLine structure (each line as single word for basic LRC)
    lyrics.lines = lines
        .into_iter()
        .map(|(start, text)| {
            let end = start + 3.0; // Default 3s per line
            LyricLine {
                words: vec![LyricWord {
                    text,
                    start,
                    end,
                    color: None,
                    anim: None,
                }],
                start,
                end,
            }
        })
        .collect();

    // Fix end times based on next line start
    for i in 0..lyrics.lines.len() {
        if i + 1 < lyrics.lines.len() {
            lyrics.lines[i].end = lyrics.lines[i + 1].start;
            if let Some(word) = lyrics.lines[i].words.first_mut() {
                word.end = lyrics.lines[i].end;
            }
        }
    }

    Ok(lyrics)
}

/// Parse enhanced LRC with per-word timing and styling
/// Format: [mm:ss.xx]<start,end>[c:color][a:anim]word<start,end>[c:color][a:anim]word...
pub fn parse_enhanced_lrc(content: &str) -> Result<Lyrics> {
    let mut lyrics = Lyrics::default();
    let mut lines = Vec::new();

    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        // Metadata
        if line.starts_with('[') && line.contains(']') && !line.contains('<') {
            if let Some(end) = line.find(']') {
                let tag = &line[1..end];
                let value = line[end + 1..].trim();

                match tag.split(':').next().unwrap_or(tag) {
                    "ti" => lyrics.title = Some(value.to_string()),
                    "ar" => lyrics.artist = Some(value.to_string()),
                    "al" => lyrics.album = Some(value.to_string()),
                    "offset" => lyrics.offset = value.parse().unwrap_or(0.0),
                    "duration" => lyrics.duration = value.parse().unwrap_or(0.0),
                    "source" => {
                        lyrics.metadata = Some(LyricMetadata {
                            source: value.to_string(),
                            synced_by: None,
                            language: None,
                            format_version: "enhanced-lrc-1.0".to_string(),
                        });
                    }
                    _ => {}
                }
            }
        }

        // Enhanced timed line: [mm:ss.xx]<word_timing>word<word_timing>word...
        if let Some(time_end) = line.find(']') {
            if time_end > 1 && line.starts_with('[') {
                let line_time_str = &line[1..time_end];
                let rest = &line[time_end + 1..];

                if let Ok(line_start) = parse_timestamp(line_time_str) {
                    let words = parse_enhanced_words(rest)?;
                    if !words.is_empty() {
                        let line_end = words.last().map(|w| w.end).unwrap_or(line_start + 3.0);
                        lines.push(LyricLine {
                            start: line_start,
                            end: line_end,
                            words,
                        });
                    }
                }
            }
        }
    }

    lyrics.lines = lines;
    Ok(lyrics)
}

/// Parse enhanced word format: <start,end>[c:color][a:anim]word
fn parse_enhanced_words(text: &str) -> Result<Vec<LyricWord>> {
    let mut words = Vec::new();
    let mut remaining = text;

    while !remaining.is_empty() {
        // Find next word timing tag
        if let Some(start) = remaining.find('<') {
            if let Some(end) = remaining[start..].find('>') {
                let tag = &remaining[start + 1..start + end];
                let after_tag = &remaining[start + end + 1..];

                // Parse timing: start,end
                let parts: Vec<&str> = tag.split(',').collect();
                if parts.len() >= 2 {
                    let word_start = parts[0].parse().unwrap_or(0.0);
                    let word_end = parts[1].parse().unwrap_or(word_start + 1.0);

                    // Parse optional color and anim
                    let mut color = None;
                    let mut anim = None;
                    let mut word_text = String::new();

                    let mut parse_pos = 0;
                    let chars: Vec<char> = after_tag.chars().collect();
                    while parse_pos < chars.len() {
                        if chars[parse_pos] == '[' && parse_pos + 1 < chars.len() {
                            // Find closing bracket
                            if let Some(bracket_end) = after_tag[parse_pos..].find(']') {
                                let tag_content =
                                    &after_tag[parse_pos + 1..parse_pos + bracket_end];
                                if tag_content.starts_with("c:") {
                                    color = Some(tag_content[2..].to_string());
                                } else if tag_content.starts_with("a:") {
                                    anim = Some(tag_content[2..].to_string());
                                }
                                parse_pos += bracket_end + 1;
                            } else {
                                break;
                            }
                        } else if chars[parse_pos] == '<' {
                            break;
                        } else {
                            word_text.push(chars[parse_pos]);
                            parse_pos += 1;
                        }
                    }

                    if !word_text.is_empty() {
                        words.push(LyricWord {
                            text: word_text,
                            start: word_start,
                            end: word_end,
                            color,
                            anim,
                        });
                    }

                    remaining = &after_tag[parse_pos..];
                } else {
                    remaining = after_tag;
                }
            } else {
                break;
            }
        } else {
            break;
        }
    }

    Ok(words)
}

/// Parse timestamp string (mm:ss.xx or mm:ss:xx or hh:mm:ss.xx)
fn parse_timestamp(ts: &str) -> Result<f64> {
    let ts = ts.trim();
    let parts: Vec<&str> = ts.split(':').collect();

    match parts.len() {
        2 => {
            let mins: f64 = parts[0].parse()?;
            let secs: f64 = parts[1].parse()?;
            Ok(mins * 60.0 + secs)
        }
        3 => {
            let hours: f64 = parts[0].parse()?;
            let mins: f64 = parts[1].parse()?;
            let secs: f64 = parts[2].parse()?;
            Ok(hours * 3600.0 + mins * 60.0 + secs)
        }
        _ => Err(anyhow::anyhow!("Invalid timestamp format: {}", ts)),
    }
}

/// Auto-detect and parse lyrics from file
pub fn parse_lyrics_file(path: &Path) -> Result<Lyrics> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("Failed to read lyrics file: {}", path.display()))?;

    // Try enhanced LRC first (has < > tags)
    if content.contains('<') && content.contains('>') && content.contains('[') {
        return parse_enhanced_lrc(&content);
    }

    // Try standard LRC
    if content.contains('[') && content.contains(']') {
        return parse_lrc(&content);
    }

    // Try JSON
    if content.trim().starts_with('{') {
        return Ok(Lyrics::load_json(path)?);
    }

    Err(anyhow::anyhow!("Unknown lyrics format"))
}

/// Create enhanced LRC from our Lyrics structure
pub fn create_enhanced_lrc(lyrics: &Lyrics) -> String {
    lyrics.to_enhanced_lrc()
}

/// Animation presets available
pub fn available_animations() -> Vec<&'static str> {
    vec![
        "glow", "bounce", "shake", "scale", "rotate", "gradient", "slide", "wave", "pulse", "flip",
    ]
}

/// Color presets
pub fn color_presets() -> Vec<&'static str> {
    vec![
        "#00d9ff", // cyan
        "#ff00aa", // magenta
        "#ffd700", // gold
        "#00ff88", // mint
        "#ff3366", // coral
        "#aa00ff", // purple
        "#ff8800", // orange
        "#00ffaa", // teal
    ]
}
