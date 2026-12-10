// Typed wrappers around the Rust commands, plus URL builders for the local media server.

import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export interface Track {
  id: string;
  source: string;
  uri: string;
  title: string;
  artist: string;
  album: string;
  album_artist: string | null;
  duration: number;
  track_number: number | null;
  disc_number: number | null;
  year: number | null;
  genre: string | null;
  art: string | null;
  date_added: number;
  play_count: number;
  last_played: number | null;
  favorite: boolean;
}

export interface Album {
  name: string;
  artist: string;
  year: number | null;
  track_count: number;
  art: string | null;
}

export interface Artist {
  name: string;
  album_count: number;
  track_count: number;
  art: string | null;
}

export interface Playlist {
  id: string;
  name: string;
  created_at: number;
  updated_at: number;
  track_count: number;
}

export interface Stats {
  tracks: number;
  albums: number;
  artists: number;
  total_duration: number;
  total_plays: number;
}

export interface Home {
  recently_added: Track[];
  recently_played: Track[];
  most_played: Track[];
  stats: Stats;
}

export interface ScanProgress {
  scanned: number;
  total: number;
  added: number;
  removed: number;
  errors: number;
  done: boolean;
}

export interface FoundLyrics {
  text: string;
  synced: boolean;
  source: string;
}

export const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

let mock: ((cmd: string, args: Record<string, unknown>) => unknown) | null = null;

/** Lets the app run in a normal browser (for UI development and tests) with fake data. */
export function setMock(fn: typeof mock) {
  mock = fn;
}

function call<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (!isTauri && mock) return Promise.resolve(mock(cmd, args) as T);
  return invoke<T>(cmd, args);
}

export function onEvent<T>(name: string, cb: (payload: T) => void): Promise<UnlistenFn> {
  if (!isTauri) return Promise.resolve(() => {});
  return listen<T>(name, (e) => cb(e.payload));
}

let server = { port: 0, token: '' };

export async function initServer() {
  if (isTauri) server = await call<{ port: number; token: string }>('server_info');
}

/** The URL the audio element should play for a track. */
export function streamUrl(t: Track): string {
  if (!isTauri) return t.uri;
  const base = `http://127.0.0.1:${server.port}`;
  if (t.source === 'local') {
    return `${base}/file?path=${encodeURIComponent(t.uri)}&t=${server.token}`;
  }
  return `${base}/proxy?url=${encodeURIComponent(t.uri)}&t=${server.token}`;
}

export function artUrl(art: string | null | undefined): string | null {
  if (!art) return null;
  if (/^(https?:|data:)/.test(art)) return art;
  return isTauri ? `http://127.0.0.1:${server.port}/art/${encodeURIComponent(art)}` : null;
}

export const api = {
  getFolders: () => call<string[]>('get_folders'),
  addFolder: (path: string) => call<void>('add_folder', { path }),
  removeFolder: (path: string) => call<void>('remove_folder', { path }),
  scanLibrary: () => call<ScanProgress>('scan_library'),

  getTracks: () => call<Track[]>('get_tracks'),
  getTrack: (id: string) => call<Track | null>('get_track', { id }),
  search: (query: string) => call<Track[]>('search', { query }),
  getAlbums: () => call<Album[]>('get_albums'),
  getAlbumTracks: (album: string, artist: string) =>
    call<Track[]>('get_album_tracks', { album, artist }),
  getArtists: () => call<Artist[]>('get_artists'),
  getArtistTracks: (artist: string) => call<Track[]>('get_artist_tracks', { artist }),
  getHome: () => call<Home>('get_home'),
  getFavorites: () => call<Track[]>('get_favorites'),
  setFavorite: (id: string, favorite: boolean) => call<void>('set_favorite', { id, favorite }),
  recordPlay: (id: string) => call<void>('record_play', { id }),

  getPlaylists: () => call<Playlist[]>('get_playlists'),
  createPlaylist: (name: string) => call<Playlist>('create_playlist', { name }),
  renamePlaylist: (id: string, name: string) => call<void>('rename_playlist', { id, name }),
  deletePlaylist: (id: string) => call<void>('delete_playlist', { id }),
  getPlaylistTracks: (id: string) => call<Track[]>('get_playlist_tracks', { id }),
  setPlaylistTracks: (id: string, trackIds: string[]) =>
    call<void>('set_playlist_tracks', { id, trackIds }),
  addToPlaylist: (id: string, trackIds: string[]) =>
    call<void>('add_to_playlist', { id, trackIds }),

  getLyrics: (trackId: string, online: boolean) =>
    call<FoundLyrics | null>('get_lyrics', { trackId, online }),
  saveLyrics: (trackId: string, text: string) => call<void>('save_lyrics', { trackId, text }),
  deleteSavedLyrics: (trackId: string) => call<void>('delete_saved_lyrics', { trackId }),
};

export async function pickFolder(): Promise<string | null> {
  if (!isTauri) return null;
  const { open } = await import('@tauri-apps/plugin-dialog');
  const r = await open({ directory: true, multiple: false, title: 'Add a music folder' });
  return typeof r === 'string' ? r : null;
}
