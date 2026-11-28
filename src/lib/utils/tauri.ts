// Tauri Invoke Helpers - Type-safe command invocation

import { invoke } from '@tauri-apps/api/core';

// Generic invoke with better error handling
export async function invokeCmd<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    console.error(`Tauri command "${command}" failed:`, message);
    throw new Error(message);
  }
}

// Typed invoke functions for each command category
// Audio
export const play = (track: any) => invokeCmd('play', { track });
export const pause = () => invokeCmd('pause');
export const stop = () => invokeCmd('stop');
export const seek = (position: number) => invokeCmd('seek', { position });
export const setVolume = (volume: number) => invokeCmd('set_volume', { volume });
export const getVolume = () => invokeCmd<number>('get_volume');
export const getPosition = () => invokeCmd<number>('get_position');
export const getDuration = () => invokeCmd<number>('get_duration');
export const getPlaybackState = () => invokeCmd<'stopped' | 'playing' | 'paused'>('get_playback_state');
export const getCurrentTrack = () => invokeCmd<any | null>('get_current_track');
export const setQueue = (tracks: any[]) => invokeCmd('set_queue', { tracks });
export const getQueue = () => invokeCmd<any[]>('get_queue');
export const nextTrack = () => invokeCmd<any | null>('next_track');
export const prevTrack = () => invokeCmd<any | null>('prev_track');
export const setShuffle = (enabled: boolean) => invokeCmd('set_shuffle', { enabled });
export const getShuffle = () => invokeCmd<boolean>('get_shuffle');
export const setRepeatMode = (mode: 'off' | 'one' | 'all') => invokeCmd('set_repeat_mode', { mode });
export const getRepeatMode = () => invokeCmd<'off' | 'one' | 'all'>('get_repeat_mode');

// Library
export const scanFolder = (path: string) => invokeCmd<any>('scan_folder', { path });
export const scanLibrary = () => invokeCmd<any>('scan_library');
export const getTracks = (limit?: number, offset?: number) => invokeCmd<any[]>('get_tracks', { limit, offset });
export const getTrack = (id: string) => invokeCmd<any | null>('get_track', { id });
export const searchLibrary = (query: string, limit?: number) => invokeCmd<any[]>('search', { query, limit });
export const getArtists = () => invokeCmd<string[]>('get_artists');
export const getAlbums = (artist?: string) => invokeCmd<any[]>('get_albums', { artist });
export const getAlbumTracks = (album: string, artist?: string) => invokeCmd<any[]>('get_album_tracks', { album, artist });
export const getRecentlyPlayed = (limit: number) => invokeCmd<any[]>('get_recently_played', { limit });
export const getMostPlayed = (limit: number) => invokeCmd<any[]>('get_most_played', { limit });
export const getMusicFolders = () => invokeCmd<string[]>('get_music_folders');
export const addMusicFolder = (path: string) => invokeCmd('add_music_folder', { path });
export const removeMusicFolder = (path: string) => invokeCmd('remove_music_folder', { path });
export const incrementPlayCount = (trackId: string) => invokeCmd('increment_play_count', { track_id: trackId });

// Playlists
export const getPlaylists = () => invokeCmd<any[]>('get_playlists');
export const createPlaylist = (name: string, description?: string) => invokeCmd<any>('create_playlist', { name, description });
export const deletePlaylist = (id: string) => invokeCmd('delete_playlist', { id });
export const getPlaylistTracks = (playlistId: string) => invokeCmd<any[]>('get_playlist_tracks', { playlist_id: playlistId });
export const addToPlaylist = (playlistId: string, trackId: string) => invokeCmd('add_to_playlist', { playlist_id: playlistId, track_id: trackId });
export const removeFromPlaylist = (playlistId: string, trackId: string) => invokeCmd('remove_from_playlist', { playlist_id: playlistId, track_id: trackId });
export const reorderPlaylist = (playlistId: string, trackIds: string[]) => invokeCmd('reorder_playlist', { playlist_id: playlistId, track_ids: trackIds });

// Lyrics
export const getLyrics = (trackId: string) => invokeCmd<any | null>('get_lyrics', { track_id: trackId });
export const saveLyrics = (trackId: string, lyrics: any) => invokeCmd('save_lyrics', { track_id: trackId, lyrics });
export const parseLrc = (content: string) => invokeCmd<any>('parse_lrc_command', { content });
export const parseEnhancedLrc = (content: string) => invokeCmd<any>('parse_enhanced_lrc_command', { content });
export const downloadLyrics = (trackId: string, artist: string, title: string) => invokeCmd<any | null>('download_lyrics', { track_id: trackId, artist, title });
export const getAvailableAnimations = () => invokeCmd<string[]>('get_available_animations');
export const getColorPresets = () => invokeCmd<string[]>('get_color_presets');

// Metadata
export const getAlbumArt = (trackId: string) => invokeCmd<string | null>('get_album_art', { track_id: trackId });
export const getEmbeddedLyrics = (path: string) => invokeCmd<string | null>('get_embedded_lyrics', { path });
export const saveLyricsToFile = (path: string, lyrics: string, synced: boolean) => invokeCmd('save_lyrics_to_file', { path, lyrics, synced });

// Settings
export const getSettings = () => invokeCmd<any>('get_settings');
export const setSettings = (settings: any) => invokeCmd('set_settings', { settings });

// System
export const openExternal = (url: string) => invokeCmd('open_external', { url });
export const pickFolder = () => invokeCmd<string | null>('pick_folder');
export const pickFile = (filters: Array<{ name: string; extensions: string[] }>) => invokeCmd<string | null>('pick_file', { filters });
export const showNotification = (title: string, body: string) => invokeCmd('show_notification', { title, body });
export const getAppVersion = () => invokeCmd<string>('get_app_version');
export const checkUpdates = () => invokeCmd<boolean>('check_updates');

// Export the raw invoke for custom commands
export { invoke };