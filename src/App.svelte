<!-- Main App Component -->
<script lang="ts">
  // @ts-ignore - AlbumArt used in NowPlaying child component
  import AlbumArt from '$components/AlbumArt.svelte';
  import { onMount, onDestroy } from 'svelte';
<<<<<<< Updated upstream
  import { tracks, artists } from '$stores/library';
  import LibraryView from '$components/LibraryView.svelte';
  import NowPlaying from './lib/components/NowPlaying.svelte';
  import PlayerControls from '$components/PlayerControls.svelte';
  import { currentTrack, playbackState, position, duration, queue, queueIndex, shuffle, repeatMode, volume, initPlayer, startPositionPolling, stopPositionPolling } from '$stores/player';
  import { loadLibrary } from '$stores/library';
  import { loadSettings } from '$stores/settings';
=======
import { get } from 'svelte/store';
  import LibraryView from '$components/LibraryView.svelte';
  import NowPlaying from '$components/NowPlaying.svelte';
    import { currentTrack, playbackState, position, duration, play, pause, seek, shuffle, toggleShuffle, setVolume, toggleMute, nextTrack, prevTrack, cycleRepeatMode as cycleRepeat, repeatMode, volume, initPlayer, startPositionPolling, stopPositionPolling } from '$stores/player';
  import { tracks, artists } from '$stores/library';
  import { loadSettings } from '$stores/settings';
  import { loadLibrary } from '$stores/library';
>>>>>>> Stashed changes
  import { invoke } from '$utils/tauri';
  
  // State
  let showNowPlaying = false;
  let sidebarCollapsed = false;
  let currentView: 'library' | 'nowplaying' | 'artists' | 'albums' | 'playlists' = 'library';

  // Initialize
  onMount(async () => {
    await Promise.all([
      loadSettings(),
      loadLibrary(),
      initPlayer(),
    ]);
    startPositionPolling(500);

    // Listen for Tauri events
    // window.__TAURI__.event.listen('track-changed', handleTrackChange);
  });

  onDestroy(() => {
    stopPositionPolling();
  });

  function handlePlayTrack(_track: any) {
    showNowPlaying = true;
    currentView = 'nowplaying';
  }

  function handleAddToQueue(_track: any) {
    // Add to queue
  }

  function closeNowPlaying() {
    showNowPlaying = false;
    currentView = 'library';
  }

  function toggleSidebar() {
    sidebarCollapsed = !sidebarCollapsed;
<<<<<<< Updated upstream
=======
    sidebarOpen.set(!get(sidebarOpen));
>>>>>>> Stashed changes
  }
</script>

<style>
  :global(*) {
    box-sizing: border-box;
  }

  :global(html, body) {
    margin: 0;
    padding: 0;
    height: 100%;
    background: var(--bg, #0d0d1a);
    color: var(--fg, #f0f0f5);
    font-family: 'Segoe UI', system-ui, -apple-system, sans-serif;
  }

  :global(body) {
    -webkit-font-smoothing: antialiased;
    -moz-osx-font-smoothing: grayscale;
  }

  .app {
    display: flex;
    flex-direction: column;
    height: 100vh;
    min-height: 100vh;
    background: var(--bg, #0d0d1a);
  }

  /* Header / Title Bar */
  .titlebar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 40px;
    padding: 0 16px;
    background: var(--card, #16162e);
    border-bottom: 1px solid var(--border, #2a2a4a);
    user-select: none;
    -webkit-app-region: drag;
  }

  .titlebar-left {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .app-icon {
    width: 28px;
    height: 28px;
    border-radius: 6px;
    background: linear-gradient(135deg, var(--accent, #00d9ff), #aa00ff);
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 14px;
    color: #000;
  }

  .app-title {
    font-weight: 600;
    font-size: 14px;
    letter-spacing: -0.01em;
  }

  .window-controls {
    display: flex;
    gap: 4px;
    -webkit-app-region: no-drag;
  }

  .window-btn {
    width: 36px;
    height: 36px;
    border: none;
    background: transparent;
    border-radius: 8px;
    color: var(--muted, #6b6b8a);
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 14px;
    transition: all 0.15s;
  }

  .window-btn:hover {
    background: var(--border, #2a2a4a);
    color: var(--fg, #f0f0f5);
  }

  .window-btn.close:hover {
    background: #ff3366;
    color: #fff;
  }

  /* Main Layout */
  .main {
    display: flex;
    flex: 1;
    overflow: hidden;
    position: relative;
  }

  /* Sidebar */
  .sidebar {
    width: 280px;
    flex-shrink: 0;
    background: var(--card, #16162e);
    border-right: 1px solid var(--border, #2a2a4a);
    display: flex;
    flex-direction: column;
    transition: width 0.2s ease, opacity 0.2s ease;
    overflow: hidden;
  }

  .sidebar.collapsed {
    width: 64px;
  }

  .sidebar-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 16px;
    border-bottom: 1px solid var(--border, #2a2a4a);
  }

  .sidebar.collapsed .sidebar-label {
    display: none;
  }

  .nav-list {
    flex: 1;
    overflow: auto;
    padding: 8px;
  }

  .nav-item {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: 8px;
    color: var(--fg, #f0f0f5);
    cursor: pointer;
    transition: all 0.15s;
    margin-bottom: 4px;
    text-decoration: none;
    border: none;
    background: transparent;
    width: 100%;
    text-align: left;
    font-size: 14px;
    font-family: inherit;
  }

  .nav-item:hover {
    background: var(--border, #2a2a4a);
  }

  .nav-item.active {
    background: rgba(0, 217, 255, 0.1);
    color: var(--accent, #00d9ff);
  }

  .nav-icon {
    width: 24px;
    height: 24px;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 18px;
    flex-shrink: 0;
  }

  .sidebar.collapsed .nav-label {
    display: none;
  }

  .sidebar-footer {
    padding: 12px 16px;
    border-top: 1px solid var(--border, #2a2a4a);
  }

  /* Content Area */
  .content-area {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    min-width: 0;
  }

  .view {
    display: none;
    flex: 1;
    overflow: hidden;
  }

  .view.active {
    display: flex;
    flex-direction: column;
  }

  /* Mini Player Bar */
  .mini-player {
    display: flex;
    align-items: center;
    gap: 16px;
    height: 72px;
    padding: 0 16px;
    background: var(--card, #16162e);
    border-top: 1px solid var(--border, #2a2a4a);
    position: relative;
    z-index: 100;
  }

  .mini-player.hidden {
    display: none;
  }

  .mini-art {
    width: 56px;
    height: 56px;
    border-radius: 8px;
    overflow: hidden;
    flex-shrink: 0;
    background: var(--bg, #0d0d1a);
  }

  .mini-info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .mini-title {
    font-weight: 500;
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .mini-artist {
    font-size: 11px;
    color: var(--muted, #6b6b8a);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .mini-progress {
    flex: 1;
    max-width: 300px;
    height: 3px;
    background: var(--border, #2a2a4a);
    border-radius: 1.5px;
    cursor: pointer;
    position: relative;
  }

  .mini-progress-fill {
    height: 100%;
    background: var(--accent, #00d9ff);
    border-radius: 1.5px;
    transition: width 0.1s linear;
  }

  .mini-controls {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .mini-btn {
    width: 32px;
    height: 32px;
    border: none;
    background: transparent;
    border-radius: 6px;
    color: var(--fg, #f0f0f5);
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 16px;
    transition: all 0.15s;
  }

  .mini-btn:hover {
    background: var(--border, #2a2a4a);
    color: var(--accent, #00d9ff);
  }

  .mini-btn.main {
    width: 40px;
    height: 40px;
    font-size: 18px;
    background: linear-gradient(135deg, var(--accent, #00d9ff), #0099cc);
    border-radius: 50%;
    color: #000;
  }

  .mini-volume {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-left: 16px;
    padding-left: 16px;
    border-left: 1px solid var(--border, #2a2a4a);
  }

  .mini-volume-slider {
    width: 80px;
    -webkit-appearance: none;
    appearance: none;
    height: 3px;
    background: var(--border, #2a2a4a);
    border-radius: 1.5px;
    outline: none;
  }

  .mini-volume-slider::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 10px;
    height: 10px;
    background: var(--accent, #00d9ff);
    border-radius: 50%;
    cursor: pointer;
  }

  /* Now Playing Overlay */
  .now-playing-overlay {
    position: fixed;
    inset: 0;
    z-index: 1000;
    display: flex;
    flex-direction: column;
  }

  /* Mobile Responsive */
  @media (max-width: 900px) {
    .sidebar {
      position: fixed;
      left: 0;
      top: 40px;
      bottom: 72px;
      z-index: 200;
      transform: translateX(-100%);
      box-shadow: 0 0 40px rgba(0, 0, 0, 0.5);
    }

    .sidebar.open {
      transform: translateX(0);
    }

    .sidebar-overlay {
      display: none;
      position: fixed;
      inset: 40px 0 72px 0;
      background: rgba(0, 0, 0, 0.5);
      z-index: 150;
    }

    .sidebar-overlay.open {
      display: block;
    }

    .menu-btn {
      display: flex !important;
    }
  }

  @media (min-width: 901px) {
    .menu-btn {
      display: none !important;
    }

    .sidebar-overlay {
      display: none !important;
    }
  }

  .menu-btn {
    display: none;
    width: 36px;
    height: 36px;
    border: none;
    background: transparent;
    border-radius: 8px;
    color: var(--fg, #f0f0f5);
    cursor: pointer;
    align-items: center;
    justify-content: center;
    font-size: 18px;
    -webkit-app-region: no-drag;
  }

  .menu-btn:hover {
    background: var(--border, #2a2a4a);
  }

  /* Scrollbar */
  ::-webkit-scrollbar {
    width: 8px;
    height: 8px;
  }

  ::-webkit-scrollbar-track {
    background: transparent;
  }

  ::-webkit-scrollbar-thumb {
    background: var(--border, #2a2a4a);
    border-radius: 4px;
    border: 2px solid transparent;
    background-clip: content-box;
  }

  ::-webkit-scrollbar-thumb:hover {
    background: var(--muted, #6b6b8a);
    background-clip: content-box;
  }
</style>

<div class="app">
  <!-- Title Bar -->
  <div class="titlebar">
    <div class="titlebar-left">
      <button class="menu-btn" on:click={() => sidebarOpen.update(v => !v)} aria-label="Menu">☰</button>
      <div class="app-icon">🎵</div>
      <span class="app-title">Melody</span>
    </div>
    <div class="window-controls">
      <button class="window-btn" on:click={() => invoke('minimize_window')} title="Minimize">─</button>
      <button class="window-btn" on:click={() => invoke('maximize_window')} title="Maximize">□</button>
      <button class="window-btn close" on:click={() => invoke('close_window')} title="Close">✕</button>
    </div>
  </div>

  <!-- Sidebar Overlay (Mobile) -->
<<<<<<< Updated upstream
  <div class="sidebar-overlay" role="button" class:open={sidebarOpen} on:click={() => sidebarOpen.set(false)} on:keydown={(e) => e.key === 'Enter' || e.key === 'Space' && sidebarOpen.set(false)}></div>
=======
  <div class="sidebar-overlay" role="button" tabindex="0" class:open={sidebarOpen} on:click={() => sidebarOpen.set(false)} on:keydown={(e) => { if (e.key === 'Enter' || e.key === ' ') sidebarOpen.set(false); }}></div>
>>>>>>> Stashed changes

  <!-- Main Layout -->
  <div class="main">
    <!-- Sidebar -->
    <aside class="sidebar" class:collapsed={sidebarCollapsed} class:open={sidebarOpen}>
      <div class="sidebar-header">
        <span class="sidebar-label">Library</span>
        <button class="icon-btn" on:click={toggleSidebar} aria-label="Collapse sidebar">
          {sidebarCollapsed ? '→' : '←'}
        </button>
      </div>

      <nav class="nav-list">
        <button class="nav-item" class:active={currentView === 'library'} on:click={() => { currentView = 'library'; sidebarOpen.set(false); }}>
          <span class="nav-icon">🎵</span>
          <span class="nav-label">Tracks</span>
        </button>
        <button class="nav-item" class:active={currentView === 'artists'} on:click={() => { currentView = 'artists'; sidebarOpen.set(false); }}>
          <span class="nav-icon">🎤</span>
          <span class="nav-label">Artists</span>
        </button>
        <button class="nav-item" class:active={currentView === 'albums'} on:click={() => { currentView = 'albums'; sidebarOpen.set(false); }}>
          <span class="nav-icon">💿</span>
          <span class="nav-label">Albums</span>
        </button>
        <button class="nav-item" class:active={currentView === 'playlists'} on:click={() => { currentView = 'playlists'; sidebarOpen.set(false); }}>
          <span class="nav-icon">📋</span>
          <span class="nav-label">Playlists</span>
        </button>
      </nav>

      <div class="sidebar-footer">
        <div style="display: flex; align-items: center; justify-content: space-between; font-size: 12px; color: var(--muted);">
          <span>{$tracks.length} tracks</span>
          <span>{$artists.length} artists</span>
        </div>
      </div>
    </aside>

    <!-- Content Area -->
    <main class="content-area">
      <!-- Library View -->
      <div class="view" class:active={currentView === 'library' && !showNowPlaying}>
        <LibraryView
          on:play={handlePlayTrack}
          on:addToQueue={handleAddToQueue}
        />
      </div>

      <!-- Now Playing Full Screen -->
      {#if showNowPlaying}
        <div class="now-playing-overlay">
          <NowPlaying
            track={$currentTrack}
            on:close={closeNowPlaying}
          />
        </div>
      {/if}
    </main>
  </div>

  <!-- Mini Player Bar -->
  <div class="mini-player" class:hidden={!currentTrack || showNowPlaying}>
    {#if $currentTrack}
      <div class="mini-art">
        <AlbumArt trackId={$currentTrack.id} size={56} />
      </div>
      <div class="mini-info">
        <span class="mini-title">{$currentTrack.title}</span>
        <span class="mini-artist">{$currentTrack.artist}</span>
      </div>
<<<<<<< Updated upstream
      <div class="mini-progress" role="button" on:click={(e) => {
=======
      <div class="mini-progress" role="button" tabindex="0" on:click={(e) => {
>>>>>>> Stashed changes
        const rect = e.currentTarget.getBoundingClientRect();
        const pos = (e.clientX - rect.left) / rect.width * $duration;
        seek(pos);
<<<<<<< Updated upstream
      }} on:keydown={(e) => e.key === 'Enter' || e.key === 'Space' && (e => { const rect = e.currentTarget.getBoundingClientRect(); const pos = (e.clientX - rect.left) / rect.width * duration; seek(pos); })()}>
        <div class="mini-progress-fill" style="width: ((position / (duration || 1)) * 100)%"></div>
=======
      }}>
        <div class="mini-progress-fill" style="width: {($position / ($duration || 1)) * 100}%"></div>
>>>>>>> Stashed changes
      </div>
      <div class="mini-controls">
        <button class="mini-btn" on:click={toggleShuffle} class:active={$shuffle === 'playing' || $shuffle === true} title="Shuffle">🔀</button>
        <button class="mini-btn" on:click={prevTrack} title="Previous">⏮</button>
        <button class="mini-btn main" on:click={$playbackState === 'playing' ? pause : play} title={$playbackState === 'playing' ? 'Pause' : 'Play'}>
          { $playbackState === 'playing' ? '⏸' : '▶' }
        </button>
        <button class="mini-btn" on:click={nextTrack} title="Next">⏭</button>
        <button class="mini-btn" class:active={$repeatMode !== 'off'} on:click={cycleRepeat} title="Repeat">🔁</button>
      </div>
      <div class="mini-volume">
        <button class="mini-btn" on:click={toggleMute} class:active={$volume === 0} title="Mute">{$volume === 0 ? '🔇' : '🔊'}</button>
        <input type="range" class="mini-volume-slider" min="0" max="1" step="0.01" value={$volume} on:input={(e) => setVolume(parseFloat(e.target.value))} />
      </div>
    {/if}
  </div>
</div>

<script lang="ts" context="module">
  import { writable } from 'svelte/store';
  export const sidebarOpen = writable(false);
</script>