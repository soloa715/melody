// Library Store - Music library management

import { writable, derived, get } from 'svelte/store';
import { invoke } from '$utils/tauri';
import type {
  TrackInfo,
  AlbumInfo,
  Playlist,
  ScanResult,
  Artist
} from '$lib/types';

// Library state
export const tracks = writable<TrackInfo[]>([]);
export const artists = writable<string[]>([]);
export const albums = writable<AlbumInfo[]>([]);
export const playlists = writable<Playlist[]>([]);
export const musicFolders = writable<string[]>([]);

// UI state
export const libraryLoading = writable(false);
export const libraryError = writable<string | null>(null);
export const scanProgress = writable<ScanResult | null>(null);
export const searchQuery = writable('');
export const selectedArtist = writable<string | null>(null);
export const selectedAlbum = writable<string | null>(null);
export const viewMode = writable<'tracks' | 'artists' | 'albums' | 'playlists'>('tracks');
export const sortBy = writable<'title' | 'artist' | 'album' | 'year' | 'track' | 'duration'>('artist');
export const sortAsc = writable(true);

// Filtered tracks based on search/selection
export const filteredTracks = derived(
  [tracks, searchQuery, selectedArtist, selectedAlbum, sortBy, sortAsc],
  ([$tracks, $query, $artist, $album, $sortBy, $asc]) => {
    let result = [...$tracks];

    // Search filter
    if ($query) {
      const q = $query.toLowerCase();
      result = result.filter(t =>
        t.title.toLowerCase().includes(q) ||
        t.artist.toLowerCase().includes(q) ||
        t.album.toLowerCase().includes(q) ||
        t.genre?.toLowerCase().includes(q)
      );
    }

    // Artist filter
    if ($artist) {
      result = result.filter(t => t.artist === $artist);
    }

    // Album filter
    if ($album) {
      result = result.filter(t => t.album === $album && (!$artist || t.artist === $artist));
    }

    // Sort
    result.sort((a, b) => {
      let cmp = 0;
      switch ($sortBy) {
        case 'title':
          cmp = a.title.localeCompare(b.title);
          break;
        case 'artist':
          cmp = a.artist.localeCompare(b.artist) || a.title.localeCompare(b.title);
          break;
        case 'album':
          cmp = a.album.localeCompare(b.album) || (a.track_number ?? 0) - (b.track_number ?? 0);
          break;
        case 'year':
          cmp = (a.year ?? 0) - (b.year ?? 0);
          break;
        case 'track':
          cmp = (a.track_number ?? 0) - (b.track_number ?? 0);
          break;
        case 'duration':
          cmp = a.duration - b.duration;
          break;
      }
      return $asc ? cmp : -cmp;
    });

    return result;
  }
);

// Group tracks by album for album view
export const tracksByAlbum = derived(
  [filteredTracks],
  ([$tracks]) => {
    const map = new Map<string, TrackInfo[]>();
    for (const track of $tracks) {
      const key = `${track.artist}::${track.album}`;
      if (!map.has(key)) map.set(key, []);
      map.get(key)!.push(track);
    }
    // Sort tracks within each album by track number
    for (const [, tracks] of map) {
      tracks.sort((a, b) => (a.track_number ?? 0) - (b.track_number ?? 0));
    }
    return map;
  }
);

// Actions
export async function loadLibrary() {
  libraryLoading.set(true);
  libraryError.set(null);
  try {
    const [allTracks, allArtists, allAlbums, allPlaylists, folders] = await Promise.all([
      invoke<TrackInfo[]>('get_tracks', { limit: 5000, offset: 0 }),
      invoke<string[]>('get_artists'),
      invoke<AlbumInfo[]>('get_albums', { artist: null }),
      invoke<Playlist[]>('get_playlists'),
      invoke<string[]>('get_music_folders'),
    ]);
    tracks.set(allTracks);
    artists.set(allArtists);
    albums.set(allAlbums);
    playlists.set(allPlaylists);
    musicFolders.set(folders);
  } catch (e) {
    libraryError.set(e instanceof Error ? e.message : 'Failed to load library');
  } finally {
    libraryLoading.set(false);
  }
}

export async function scanLibrary() {
  libraryLoading.set(true);
  scanProgress.set({ added: 0, updated: 0, errors: 0 });
  try {
    const result = await invoke<ScanResult>('scan_library');
    scanProgress.set(result);
    await loadLibrary(); // Refresh after scan
    return result;
  } catch (e) {
    libraryError.set(e instanceof Error ? e.message : 'Scan failed');
    throw e;
  } finally {
    libraryLoading.set(false);
  }
}

export async function scanFolder(path: string) {
  try {
    const result = await invoke<ScanResult>('scan_folder', { path });
    await loadLibrary();
    return result;
  } catch (e) {
    libraryError.set(e instanceof Error ? e.message : 'Folder scan failed');
    throw e;
  }
}

export async function searchLibrary(query: string, limit = 100) {
  if (!query.trim()) return get(tracks);
  try {
    return await invoke<TrackInfo[]>('search', { query, limit });
  } catch (e) {
    libraryError.set(e instanceof Error ? e.message : 'Search failed');
    return [];
  }
}

export async function addMusicFolder(path: string) {
  try {
    await invoke('add_music_folder', { path });
    musicFolders.update(f => [...f, path]);
    await scanFolder(path);
  } catch (e) {
    libraryError.set(e instanceof Error ? e.message : 'Failed to add folder');
    throw e;
  }
}

export async function removeMusicFolder(path: string) {
  try {
    await invoke('remove_music_folder', { path });
    musicFolders.update(f => f.filter(p => p !== path));
    // Optionally remove tracks from this folder
    tracks.update(t => t.filter(tr => !tr.path.startsWith(path)));
  } catch (e) {
    libraryError.set(e instanceof Error ? e.message : 'Failed to remove folder');
    throw e;
  }
}

export async function incrementPlayCount(trackId: string) {
  try {
    await invoke('increment_play_count', { track_id: trackId });
    tracks.update(t => t.map(tr =>
      tr.id === trackId ? { ...tr, play_count: (tr as any).play_count + 1 } : tr
    ));
  } catch (e) {
    console.error('Failed to increment play count:', e);
  }
}

export async function getRecentlyPlayed(limit = 20) {
  try {
    return await invoke<TrackInfo[]>('get_recently_played', { limit });
  } catch (e) {
    console.error('Failed to get recently played:', e);
    return [];
  }
}

export async function getMostPlayed(limit = 20) {
  try {
    return await invoke<TrackInfo[]>('get_most_played', { limit });
  } catch (e) {
    console.error('Failed to get most played:', e);
    return [];
  }
}

// Playlist actions
export async function loadPlaylists() {
  try {
    const pl = await invoke<Playlist[]>('get_playlists');
    playlists.set(pl);
  } catch (e) {
    console.error('Failed to load playlists:', e);
  }
}

export async function createPlaylist(name: string, description?: string) {
  try {
    const playlist = await invoke<Playlist>('create_playlist', { name, description });
    playlists.update(p => [playlist, ...p]);
    return playlist;
  } catch (e) {
    libraryError.set(e instanceof Error ? e.message : 'Failed to create playlist');
    throw e;
  }
}

export async function deletePlaylist(id: string) {
  try {
    await invoke('delete_playlist', { id });
    playlists.update(p => p.filter(pl => pl.id !== id));
  } catch (e) {
    libraryError.set(e instanceof Error ? e.message : 'Failed to delete playlist');
    throw e;
  }
}

export async function getPlaylistTracks(playlistId: string) {
  try {
    return await invoke<TrackInfo[]>('get_playlist_tracks', { playlist_id: playlistId });
  } catch (e) {
    console.error('Failed to get playlist tracks:', e);
    return [];
  }
}

export async function addToPlaylist(playlistId: string, trackId: string) {
  try {
    await invoke('add_to_playlist', { playlist_id: playlistId, track_id: trackId });
  } catch (e) {
    console.error('Failed to add to playlist:', e);
    throw e;
  }
}

export async function removeFromPlaylist(playlistId: string, trackId: string) {
  try {
    await invoke('remove_from_playlist', { playlist_id: playlistId, track_id: trackId });
  } catch (e) {
    console.error('Failed to remove from playlist:', e);
    throw e;
  }
}

export async function reorderPlaylist(playlistId: string, trackIds: string[]) {
  try {
    await invoke('reorder_playlist', { playlist_id: playlistId, track_ids: trackIds });
  } catch (e) {
    console.error('Failed to reorder playlist:', e);
    throw e;
  }
}