// TypeScript types matching Rust backend

export interface TrackInfo {
  id: string;
  path: string;
  title: string;
  artist: string;
  album: string;
  duration: number;
  track_number?: number;
  disc_number?: number;
  year?: number;
  genre?: string;
  album_art?: number[];
  mime_type?: string;
}

export interface LyricWord {
  text: string;
  start: number;
  end: number;
  color?: string;
  anim?: string;
}

export interface LyricLine {
  words: LyricWord[];
  start: number;
  end: number;
}

export interface LyricMetadata {
  source: string;
  synced_by?: string;
  language?: string;
  format_version: string;
}

export interface Lyrics {
  title?: string;
  artist?: string;
  album?: string;
  duration: number;
  offset: number;
  lines: LyricLine[];
  metadata?: LyricMetadata;
}

export interface AlbumInfo {
  album: string;
  artist: string;
  year?: number;
  track_count: number;
  album_art?: number[];
}

export interface Playlist {
  id: string;
  name: string;
  description?: string;
  created_at: number;
  updated_at: number;
  track_count: number;
}

export type PlaybackState = 'stopped' | 'playing' | 'paused';

export type RepeatMode = 'off' | 'one' | 'all';

export interface ScanResult {
  added: number;
  updated: number;
  errors: number;
}

export interface Settings {
  theme: 'dark' | 'light' | 'system';
  equalizer: number[];
  crossfade: number;
  normalize_volume: boolean;
  gapless_playback: boolean;
  show_lyrics: boolean;
  lyrics_font_size: number;
  lyrics_animation_speed: number;
  background_blur: number;
  auto_fetch_lyrics: boolean;
  lyrics_provider: string;
  last_folder?: string;
  window_state?: WindowState;
}

export interface WindowState {
  x: number;
  y: number;
  width: number;
  height: number;
  maximized: boolean;
}

export interface QueueItem {
  track: TrackInfo;
  added_at: number;
}

// Tauri invoke types
export interface InvokeOptions {
  [key: string]: unknown;
}

// Animation types
export type AnimationType =
  | 'glow'
  | 'bounce'
  | 'shake'
  | 'scale'
  | 'rotate'
  | 'gradient'
  | 'slide'
  | 'wave'
  | 'pulse'
  | 'flip';

export const ANIMATIONS: AnimationType[] = [
  'glow', 'bounce', 'shake', 'scale', 'rotate',
  'gradient', 'slide', 'wave', 'pulse', 'flip'
];

export const COLOR_PRESETS = [
  '#00d9ff', // cyan
  '#ff00aa', // magenta
  '#ffd700', // gold
  '#00ff88', // mint
  '#ff3366', // coral
  '#aa00ff', // purple
  '#ff8800', // orange
  '#00ffaa', // teal
];