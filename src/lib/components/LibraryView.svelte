<!-- LibraryView - Music library browser -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { createEventDispatcher } from 'svelte';
  import {
    tracks,
    artists,
    albums,
    playlists,
    musicFolders,
    filteredTracks,
    tracksByAlbum,
    libraryLoading,
    libraryError,
    searchQuery,
    selectedArtist,
    selectedAlbum,
    viewMode,
    sortBy,
    sortAsc,
    loadLibrary,
    scanLibrary,
    addMusicFolder,
    removeMusicFolder,
    searchLibrary,
    incrementPlayCount,
    getPlaylistTracks,
    createPlaylist,
    deletePlaylist,
    addToPlaylist,
    removeFromPlaylist,
  } from '$stores/library';
  import { formatTime, formatFileSize, formatRelativeTime } from '$utils/format';
  import type { TrackInfo, AlbumInfo, Playlist } from '$lib/types';

  const dispatch = createEventDispatcher<{
    play: TrackInfo;
    playAlbum: AlbumInfo;
    addToQueue: TrackInfo;
    showContextMenu: { track: TrackInfo; x: number; y: number };
  }>();

  // Local state
  let showFolderDialog = false;
  let newFolderPath = '';
  let showPlaylistDialog = false;
  let newPlaylistName = '';
  let newPlaylistDesc = '';
  let contextMenuTrack: TrackInfo | null = null;
  let contextMenuPos = { x: 0, y: 0 };

  onMount(() => {
    loadLibrary();
  });

  function playTrack(track: TrackInfo) {
    incrementPlayCount(track.id);
    dispatch('play', track);
  }

  function playAlbum(album: AlbumInfo) {
    // Find first track of album
    const albumTracks = get(albums).flatMap(a =>
      a.album === album.album && a.artist === album.artist ? getTracksForAlbum(a.album, a.artist) : []
    );
    // Simplified - would need proper implementation
  }

  function getTracksForAlbum(album: string, artist: string) {
    return get(tracks).filter(t => t.album === album && t.artist === artist);
  }

  function handleRowClick(track: TrackInfo, e: MouseEvent) {
    if (e.button === 0 && !e.ctrlKey && !e.metaKey) {
      playTrack(track);
    }
  }

  function handleContextMenu(track: TrackInfo, e: MouseEvent) {
    e.preventDefault();
    contextMenuTrack = track;
    contextMenuPos = { x: e.clientX, y: e.clientY };
  }

  function closeContextMenu() {
    contextMenuTrack = null;
  }

  async function addToQueueAction(track: TrackInfo) {
    dispatch('addToQueue', track);
    closeContextMenu();
  }

  async function addToPlaylistAction(track: TrackInfo, playlistId: string) {
    await addToPlaylist(playlistId, track.id);
    closeContextMenu();
  }

  async function removeTrackAction(track: TrackInfo) {
    // Would remove from library
    closeContextMenu();
  }

  function openFolderDialog() {
    showFolderDialog = true;
  }

  async function selectFolder() {
    // Would use Tauri dialog
  }

  function openPlaylistDialog() {
    showPlaylistDialog = true;
  }

  async function createPlaylistAction() {
    if (!newPlaylistName.trim()) return;
    await createPlaylist(newPlaylistName, newPlaylistDesc || undefined);
    newPlaylistName = '';
    newPlaylistDesc = '';
    showPlaylistDialog = false;
  }

  function formatArtistCount(artist: string) {
    const count = get(tracks).filter(t => t.artist === artist).length;
    return `${count} track${count !== 1 ? 's' : ''}`;
  }

  function formatAlbumCount(album: AlbumInfo) {
    return `${album.track_count} track${album.track_count !== 1 ? 's' : ''}`;
  }

  function getAlbumArtUrl(album: AlbumInfo): string {
    if (album.album_art && album.album_art.length > 0) {
      return `data:image/jpeg;base64,${btoa(String.fromCharCode(...album.album_art))}`;
    }
    return '';
  }
</script>

<style>
  .library-view {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    background: var(--bg, #0d0d1a);
  }

  .toolbar {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 16px;
    background: var(--card, #16162e);
    border-bottom: 1px solid var(--border, #2a2a4a);
    flex-wrap: wrap;
  }

  .search-box {
    flex: 1;
    min-width: 200px;
    position: relative;
  }

  .search-box input {
    width: 100%;
    padding: 8px 12px 8px 36px;
    background: var(--bg, #0d0d1a);
    border: 1px solid var(--border, #2a2a4a);
    border-radius: 8px;
    color: var(--fg, #f0f0f5);
    font-size: 14px;
    outline: none;
  }

  .search-box input:focus {
    border-color: var(--accent, #00d9ff);
  }

  .search-box::before {
    content: '🔍';
    position: absolute;
    left: 10px;
    top: 50%;
    transform: translateY(-50%);
    opacity: 0.5;
    pointer-events: none;
  }

  .view-tabs {
    display: flex;
    gap: 4px;
    background: var(--bg, #0d0d1a);
    border-radius: 8px;
    padding: 4px;
  }

  .view-tab {
    padding: 6px 12px;
    border: none;
    background: transparent;
    color: var(--muted, #6b6b8a);
    border-radius: 6px;
    cursor: pointer;
    font-size: 13px;
    font-weight: 500;
    transition: all 0.15s;
  }

  .view-tab:hover {
    color: var(--fg, #f0f0f5);
  }

  .view-tab.active {
    background: var(--accent, #00d9ff);
    color: #000;
  }

  .sort-controls {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-left: auto;
  }

  .sort-select {
    padding: 6px 10px;
    background: var(--bg, #0d0d1a);
    border: 1px solid var(--border, #2a2a4a);
    border-radius: 6px;
    color: var(--fg, #f0f0f5);
    font-size: 12px;
    cursor: pointer;
  }

  .toolbar-btn {
    padding: 8px 16px;
    background: var(--bg, #0d0d1a);
    border: 1px solid var(--border, #2a2a4a);
    border-radius: 8px;
    color: var(--fg, #f0f0f5);
    cursor: pointer;
    font-size: 13px;
    display: flex;
    align-items: center;
    gap: 6px;
    transition: all 0.15s;
  }

  .toolbar-btn:hover {
    border-color: var(--accent, #00d9ff);
    color: var(--accent, #00d9ff);
  }

  .toolbar-btn.primary {
    background: linear-gradient(135deg, var(--accent, #00d9ff), #0099cc);
    border: none;
    color: #000;
  }

  .toolbar-btn.primary:hover {
    filter: brightness(1.1);
  }

  .content {
    flex: 1;
    overflow: auto;
    padding: 16px;
  }

  .empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    height: 100%;
    min-height: 300px;
    color: var(--muted, #6b6b8a);
    gap: 16px;
    text-align: center;
  }

  .empty-icon {
    font-size: 64px;
    opacity: 0.3;
  }

  .track-list {
    width: 100%;
  }

  .track-header {
    display: grid;
    grid-template-columns: 40px 1fr 2fr 1.5fr 1fr 80px;
    gap: 12px;
    padding: 12px 16px;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--muted, #6b6b8a);
    background: var(--card, #16162e);
    border-radius: 8px 8px 0 0;
    border-bottom: 1px solid var(--border, #2a2a4a);
  }

  .track-row {
    display: grid;
    grid-template-columns: 40px 1fr 2fr 1.5fr 1fr 80px;
    gap: 12px;
    align-items: center;
    padding: 10px 16px;
    border-bottom: 1px solid var(--border, #2a2a4a);
    transition: background 0.15s;
    cursor: pointer;
  }

  .track-row:hover {
    background: rgba(0, 217, 255, 0.05);
  }

  .track-row.playing {
    background: rgba(0, 217, 255, 0.1);
  }

  .track-number {
    text-align: right;
    color: var(--muted, #6b6b8a);
    font-variant-numeric: tabular-nums;
    font-size: 13px;
  }

  .track-info {
    min-width: 0;
  }

  .track-title {
    font-weight: 500;
    font-size: 14px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .track-artist {
    font-size: 12px;
    color: var(--muted, #6b6b8a);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .track-album {
    font-size: 13px;
    color: var(--fg, #f0f0f5);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .track-duration {
    font-variant-numeric: tabular-nums;
    font-size: 13px;
    color: var(--muted, #6b6b8a);
  }

  .track-actions {
    display: flex;
    gap: 4px;
    justify-content: flex-end;
    opacity: 0;
    transition: opacity 0.15s;
  }

  .track-row:hover .track-actions {
    opacity: 1;
  }

  .action-btn {
    width: 32px;
    height: 32px;
    border: none;
    background: transparent;
    border-radius: 6px;
    color: var(--muted, #6b6b8a);
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 14px;
    transition: all 0.15s;
  }

  .action-btn:hover {
    background: var(--border, #2a2a4a);
    color: var(--accent, #00d9ff);
  }

  .album-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
    gap: 16px;
  }

  .album-card {
    background: var(--card, #16162e);
    border: 1px solid var(--border, #2a2a4a);
    border-radius: 12px;
    overflow: hidden;
    transition: all 0.2s;
    cursor: pointer;
  }

  .album-card:hover {
    transform: translateY(-4px);
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.3);
    border-color: var(--accent, #00d9ff);
  }

  .album-art {
    aspect-ratio: 1;
    background: var(--bg, #0d0d1a);
    position: relative;
    overflow: hidden;
  }

  .album-art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .album-art-placeholder {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 48px;
    opacity: 0.3;
  }

  .album-info {
    padding: 12px;
  }

  .album-title {
    font-weight: 600;
    font-size: 14px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .album-artist {
    font-size: 12px;
    color: var(--muted, #6b6b8a);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .album-meta {
    font-size: 11px;
    color: var(--muted, #6b6b8a);
    margin-top: 4px;
  }

  .artist-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .artist-item {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 12px 16px;
    background: var(--card, #16162e);
    border: 1px solid var(--border, #2a2a4a);
    border-radius: 10px;
    cursor: pointer;
    transition: all 0.15s;
  }

  .artist-item:hover {
    border-color: var(--accent, #00d9ff);
    background: rgba(0, 217, 255, 0.05);
  }

  .artist-avatar {
    width: 48px;
    height: 48px;
    border-radius: 50%;
    background: linear-gradient(135deg, var(--accent, #00d9ff), #aa00ff);
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 20px;
    font-weight: 600;
    color: #000;
  }

  .artist-info {
    flex: 1;
    min-width: 0;
  }

  .artist-name {
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .artist-count {
    font-size: 12px;
    color: var(--muted, #6b6b8a);
  }

  .playlist-sidebar {
    width: 280px;
    background: var(--card, #16162e);
    border-right: 1px solid var(--border, #2a2a4a);
    display: flex;
    flex-direction: column;
  }

  .playlist-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 16px;
    border-bottom: 1px solid var(--border, #2a2a4a);
  }

  .playlist-list {
    flex: 1;
    overflow: auto;
    padding: 8px;
  }

  .playlist-item {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: 8px;
    cursor: pointer;
    transition: all 0.15s;
    margin-bottom: 4px;
  }

  .playlist-item:hover {
    background: var(--border, #2a2a4a);
  }

  .playlist-item.active {
    background: rgba(0, 217, 255, 0.1);
    border-left: 3px solid var(--accent, #00d9ff);
  }

  .playlist-icon {
    width: 36px;
    height: 36px;
    border-radius: 8px;
    background: linear-gradient(135deg, var(--accent, #00d9ff), #aa00ff);
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 16px;
    color: #000;
  }

  .playlist-name {
    flex: 1;
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .playlist-count {
    font-size: 11px;
    color: var(--muted, #6b6b8a);
  }

  .modal-overlay {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.7);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 1000;
  }

  .modal {
    background: var(--card, #16162e);
    border: 1px solid var(--border, #2a2a4a);
    border-radius: 16px;
    padding: 24px;
    min-width: 400px;
    max-width: 90vw;
  }

  .modal-title {
    font-size: 18px;
    font-weight: 600;
    margin-bottom: 16px;
  }

  .modal-input {
    width: 100%;
    padding: 10px 12px;
    background: var(--bg, #0d0d1a);
    border: 1px solid var(--border, #2a2a4a);
    border-radius: 8px;
    color: var(--fg, #f0f0f5);
    font-size: 14px;
    margin-bottom: 12px;
    outline: none;
  }

  .modal-input:focus {
    border-color: var(--accent, #00d9ff);
  }

  .modal-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 16px;
  }

  .context-menu {
    position: fixed;
    background: var(--card, #16162e);
    border: 1px solid var(--border, #2a2a4a);
    border-radius: 10px;
    padding: 8px 0;
    min-width: 200px;
    box-shadow: 0 8px 32px rgba(0, 0, 0, 0.4);
    z-index: 1001;
    animation: fadeIn 0.1s ease;
  }

  @keyframes fadeIn {
    from { opacity: 0; transform: scale(0.95); }
    to { opacity: 1; transform: scale(1); }
  }

  .context-menu-item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 16px;
    color: var(--fg, #f0f0f5);
    cursor: pointer;
    transition: background 0.1s;
    font-size: 13px;
  }

  .context-menu-item:hover {
    background: var(--border, #2a2a4a);
  }

  .context-menu-item.danger:hover {
    background: rgba(255, 51, 102, 0.1);
    color: #ff3366;
  }

  .context-menu-divider {
    height: 1px;
    background: var(--border, #2a2a4a);
    margin: 6px 0;
  }

  .loading-indicator {
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 40px;
    color: var(--muted, #6b6b8a);
    gap: 12px;
  }

  .spinner {
    width: 20px;
    height: 20px;
    border: 2px solid var(--border, #2a2a4a);
    border-top-color: var(--accent, #00d9ff);
    border-radius: 50%;
    animation: spin 1s linear infinite;
  }

  @keyframes spin {
    to { transform: rotate(360deg); }
  }

  @media (max-width: 900px) {
    .track-header,
    .track-row {
      grid-template-columns: 32px 1fr 1.5fr 1fr 70px;
      grid-template-areas:
        "num title title album duration"
        "num artist artist artist actions";
    }

    .track-album {
      grid-area: album;
    }

    .track-artist {
      grid-area: artist;
    }
  }

  @media (max-width: 600px) {
    .toolbar {
      flex-direction: column;
      align-items: stretch;
    }

    .search-box {
      min-width: 0;
    }

    .sort-controls {
      margin-left: 0;
      width: 100%;
      justify-content: space-between;
    }

    .album-grid {
      grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
      gap: 12px;
    }
  }
</style>

<div class="library-view">
  <!-- Toolbar -->
  <div class="toolbar">
    <div class="search-box">
      <input
        type="text"
        placeholder="Search tracks, artists, albums..."
        value={$searchQuery}
<<<<<<< Updated upstream
        on:input={(e) => { searchQuery.set(e.target.value); searchLibrary($searchQuery); }}
=======
        on:input={(e) => { searchQuery.set(e.target.value); searchLibrary($searchQuery) }}
>>>>>>> Stashed changes
      />
    </div>

    <div class="view-tabs">
      <button class="view-tab" class:active={$viewMode === 'tracks'} on:click={() => viewMode.set('tracks')}>🎵 Tracks</button>
      <button class="view-tab" class:active={$viewMode === 'albums'} on:click={() => viewMode.set('albums')}>💿 Albums</button>
      <button class="view-tab" class:active={$viewMode === 'artists'} on:click={() => viewMode.set('artists')}>🎤 Artists</button>
      <button class="view-tab" class:active={$viewMode === 'playlists'} on:click={() => viewMode.set('playlists')}>📋 Playlists</button>
    </div>

    <div class="sort-controls">
<<<<<<< Updated upstream
      <select class="sort-select" bind:value={$sortBy}>
=======
      <select class="sort-select" value={$sortBy}>
>>>>>>> Stashed changes
        <option value="title">Title</option>
        <option value="artist">Artist</option>
        <option value="album">Album</option>
        <option value="year">Year</option>
        <option value="track">Track #</option>
        <option value="duration">Duration</option>
      </select>
      <button class="icon-btn" on:click={() => sortAsc.set(!sortAsc)} title="Toggle sort order">
        {sortAsc ? '⬆' : '⬇'}
      </button>
      <button class="toolbar-btn" on:click={scanLibrary} disabled={$libraryLoading}>
        {$libraryLoading ? '⟳ Scanning...' : '🔄 Scan'}
      </button>
      <button class="toolbar-btn" on:click={openFolderDialog}>📁 Add Folder</button>
      <button class="toolbar-btn primary" on:click={openPlaylistDialog}>➕ Playlist</button>
    </div>
  </div>

  <!-- Content -->
  <div class="content">
    {#if libraryLoading && tracks.length === 0}
      <div class="loading-indicator">
        <div class="spinner"></div>
        <span>Loading library...</span>
      </div>
    {:else if libraryError}
      <div class="empty-state">
        <span class="empty-icon">⚠️</span>
        <span>{libraryError}</span>
        <button class="toolbar-btn" on:click={loadLibrary}>Retry</button>
      </div>
    {:else if viewMode === 'tracks'}
      {#if filteredTracks.length === 0}
        <div class="empty-state">
          <span class="empty-icon">🎵</span>
          <span>{searchQuery ? 'No tracks match your search' : 'No tracks in library'}</span>
          {#if !searchQuery}
            <button class="toolbar-btn" on:click={openFolderDialog}>Add Music Folder</button>
          {/if}
        </div>
      {:else}
        <div class="track-list">
          <div class="track-header">
            <span>#</span>
            <span>Title</span>
            <span>Artist</span>
            <span>Album</span>
            <span>Duration</span>
            <span></span>
          </div>
          {#each filteredTracks as track (track.id)}
            <div
              class="track-row"
              role="button"
              tabindex="0"
              on:click={(e) => handleRowClick(track, e)}
              on:contextmenu={(e) => handleContextMenu(track, e)}
              on:keydown={(e) => { if (e.key === 'Enter' || e.key === ' ') handleRowClick(track, e); }}
            >
              <span class="track-number">{track.track_number ?? '—'}</span>
              <div class="track-info">
                <div class="track-title">{track.title}</div>
                <div class="track-artist">{track.artist}</div>
              </div>
              <span class="track-album">{track.album}</span>
              <span class="track-duration">{formatTime(track.duration)}</span>
              <div class="track-actions">
                <button class="action-btn" on:click|stopPropagation={() => addToQueueAction(track)} title="Add to queue">➕</button>
                <button class="action-btn" on:click|stopPropagation={() => dispatch('showContextMenu', { track, x: 0, y: 0 })} title="More">⋯</button>
              </div>
            </div>
          {/each}
        </div>
      {/if}
    {:else if viewMode === 'albums'}
      {#if albums.length === 0}
        <div class="empty-state">
          <span class="empty-icon">💿</span>
          <span>No albums found</span>
        </div>
      {:else}
        <div class="album-grid">
          {#each albums as album (album.album + album.artist)}
            <div class="album-card" role="button" tabindex="0" on:click={() => dispatch('playAlbum', album)} on:keydown={(e) => { if (e.key === 'Enter' || e.key === ' ') dispatch('playAlbum', album); }}>
              <div class="album-art">
                {#if album.album_art && album.album_art.length > 0}
                  <img src={getAlbumArtUrl(album)} alt="" />
                {:else}
                  <div class="album-art-placeholder">💿</div>
                {/if}
              </div>
              <div class="album-info">
                <div class="album-title">{album.album}</div>
                <div class="album-artist">{album.artist}</div>
                <div class="album-meta">{formatAlbumCount(album)} · {album.year ?? 'Unknown year'}</div>
              </div>
            </div>
          {/each}
        </div>
      {/if}
    {:else if viewMode === 'artists'}
      {#if artists.length === 0}
        <div class="empty-state">
          <span class="empty-icon">🎤</span>
          <span>No artists found</span>
        </div>
      {:else}
        <div class="artist-list">
          {#each artists as artist (artist)}
            <div class="artist-item" role="button" tabindex="0" on:click={() => selectedArtist.set(artist)} on:keydown={(e) => { if (e.key === 'Enter' || e.key === ' ') selectedArtist.set(artist); }}>
              <div class="artist-avatar">{artist.charAt(0).toUpperCase()}</div>
              <div class="artist-info">
                <div class="artist-name">{artist}</div>
                <div class="artist-count">{formatArtistCount(artist)}</div>
              </div>
            </div>
          {/each}
        </div>
      {/if}
    {:else if viewMode === 'playlists'}
      <div style="display: flex; height: 100%;">
        <div class="playlist-sidebar">
          <div class="playlist-header">
            <h3 style="font-size: 14px; font-weight: 600;">Playlists</h3>
            <button class="toolbar-btn" style="padding: 6px 10px; font-size: 18px;" on:click={openPlaylistDialog}>+</button>
          </div>
          <div class="playlist-list">
            {#each playlists as playlist (playlist.id)}
              <div class="playlist-item" role="button" tabindex="0" class:active={selectedPlaylist === playlist.id} on:click={() => selectedPlaylist.set(playlist.id)} on:keydown={(e) => { if (e.key === 'Enter' || e.key === ' ') selectedPlaylist.set(playlist.id); }}>
                <div class="playlist-icon">📋</div>
                <div>
                  <div class="playlist-name">{playlist.name}</div>
                  <div class="playlist-count">{playlist.track_count} tracks</div>
                </div>
              </div>
            {/each}
            {#if playlists.length === 0}
              <div style="padding: 20px; text-align: center; color: var(--muted);">
                No playlists yet
              </div>
            {/if}
          </div>
        </div>
        <div style="flex: 1; padding: 16px; overflow: auto;">
          {#if selectedPlaylist}
            {#await getPlaylistTracks(selectedPlaylist) then tracksList}
              {#if tracksList.length === 0}
                <div class="empty-state">
                  <span class="empty-icon">📋</span>
                  <span>This playlist is empty</span>
                </div>
              {:else}
                <div class="track-list">
                  <div class="track-header">
                    <span>#</span>
                    <span>Title</span>
                    <span>Artist</span>
                    <span>Album</span>
                    <span>Duration</span>
                    <span></span>
                  </div>
                  {#each tracksList as track, idx (track.id)}
                    <div
                      class="track-row"
                      on:click={(e) => handleRowClick(track, e)}
                    >
                      <span class="track-number">{idx + 1}</span>
                      <div class="track-info">
                        <div class="track-title">{track.title}</div>
                        <div class="track-artist">{track.artist}</div>
                      </div>
                      <span class="track-album">{track.album}</span>
                      <span class="track-duration">{formatTime(track.duration)}</span>
                      <div class="track-actions">
                        <button class="action-btn" on:click|stopPropagation={() => addToQueueAction(track)} title="Add to queue">➕</button>
                        <button class="action-btn danger" on:click|stopPropagation={() => removeFromPlaylist(selectedPlaylist, track.id)} title="Remove from playlist">🗑</button>
                      </div>
                    </div>
                  {/each}
                </div>
              {/if}
            {/await}
          {:else}
            <div class="empty-state">
              <span class="empty-icon">📋</span>
              <span>Select a playlist or create one</span>
              <button class="toolbar-btn primary" on:click={openPlaylistDialog}>Create Playlist</button>
            </div>
          {/if}
        </div>
      </div>
    {/if}
  </div>

  <!-- Modals -->
  {#if showFolderDialog}
    <div class="modal-overlay" on:click={() => showFolderDialog = false}>
      <div class="modal" on:click|stopPropagation>
        <h3 class="modal-title">Add Music Folder</h3>
        <input class="modal-input" placeholder="Folder path" bind:value={newFolderPath} />
        <div class="modal-actions">
          <button class="toolbar-btn" on:click={() => showFolderDialog = false}>Cancel</button>
          <button class="toolbar-btn primary" on:click={async () => { await addMusicFolder(newFolderPath); newFolderPath = ''; showFolderDialog = false; }}>Add</button>
        </div>
      </div>
    </div>
  {/if}

  {#if showPlaylistDialog}
    <div class="modal-overlay" on:click={() => showPlaylistDialog = false}>
      <div class="modal" on:click|stopPropagation>
        <h3 class="modal-title">Create Playlist</h3>
        <input class="modal-input" placeholder="Playlist name" bind:value={newPlaylistName} />
        <input class="modal-input" placeholder="Description (optional)" bind:value={newPlaylistDesc} />
        <div class="modal-actions">
          <button class="toolbar-btn" on:click={() => showPlaylistDialog = false}>Cancel</button>
          <button class="toolbar-btn primary" on:click={createPlaylistAction} disabled={!newPlaylistName.trim()}>Create</button>
        </div>
      </div>
    </div>
  {/if}

  <!-- Context Menu -->
  {#if contextMenuTrack}
    <div
      class="context-menu"
      style="left: {contextMenuPos.x}px; top: {contextMenuPos.y}px;"
      on:click={closeContextMenu}
    >
      <div class="context-menu-item" on:click|stopPropagation={() => { playTrack(contextMenuTrack!); closeContextMenu(); }}>
        ▶ Play
      </div>
      <div class="context-menu-item" on:click|stopPropagation={() => { addToQueueAction(contextMenuTrack!); }}>
        ➕ Add to Queue
      </div>
      <div class="context-menu-divider"></div>
      <div class="context-menu-item" on:click|stopPropagation={() => { dispatch('showContextMenu', { track: contextMenuTrack!, x: contextMenuPos.x, y: contextMenuPos.y }); }}>
        📋 Add to Playlist
      </div>
      <div class="context-menu-divider"></div>
      <div class="context-menu-item danger" on:click|stopPropagation={() => { removeTrackAction(contextMenuTrack!); }}>
        🗑 Remove from Library
      </div>
    </div>
  {/if}
</div>

<script lang="ts" context="module">
  // Module-level state for selected playlist
  import { writable } from 'svelte/store';
  export const selectedPlaylist = writable<string | null>(null);
</script>