<!-- NowPlaying - Full-screen now playing view with lyrics -->
<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import LyricRenderer from './LyricRenderer.svelte';
  import { currentTrack, playbackState, position, duration, volume, queue, queueIndex } from '$stores/player';
  import { play, pause, stop, nextTrack, prevTrack, seek, setVolume, toggleMute, toggleShuffle, setRepeatMode } from '$stores/player';
  import { formatTime } from '$utils/format';
  import { getAlbumArt } from '$utils/tauri';
  import type { TrackInfo } from '$lib/types';

  // Props
  export let track: TrackInfo | null = null;
  export let showLyrics = true;

  // Local state
  let albumArtUrl = '';
  let isFullscreen = false;
  let showQueue = false;
  let lyricsSize = 1;

  // Load album art when track changes
  $: if (track?.id) {
    loadAlbumArt(track.id);
  }

  async function loadAlbumArt(trackId: string) {
    try {
      const art = await getAlbumArt(trackId);
      albumArtUrl = art || '';
    } catch {
      albumArtUrl = '';
    }
  }

  function togglePlayPause() {
    if ($playbackState === 'playing') {
      pause();
    } else {
      play();
    }
  }

  function handleSeek(e: Event) {
    const target = e.target as HTMLInputElement;
    seek(parseFloat(target.value));
  }

  function handleVolumeChange(e: Event) {
    const target = e.target as HTMLInputElement;
    setVolume(parseFloat(target.value));
  }

  function cycleRepeat() {
    const modes: ('off' | 'one' | 'all')[] = ['off', 'all', 'one'];
    // Would need repeatMode store
  }

  function getRepeatIcon(mode: string): string {
    switch (mode) {
      case 'off': return '🔁';
      case 'all': return '🔂';
      case 'one': return '🔂';
    }
  }

  function closeNowPlaying() {
    // Handled by parent
  }
</script>

<style>
  .now-playing {
    position: relative;
    width: 100%;
    height: 100%;
    min-height: 100vh;
    background: var(--bg, #0d0d1a);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .now-playing.fullscreen {
    position: fixed;
    inset: 0;
    z-index: 1000;
  }

  /* Background with album art blur */
  .bg-layer {
    position: absolute;
    inset: 0;
    z-index: 0;
    background-size: cover;
    background-position: center;
    filter: blur(80px) brightness(0.4);
    opacity: 0.8;
    transition: opacity 0.5s ease, background-image 0.5s ease;
  }

  .bg-overlay {
    position: absolute;
    inset: 0;
    background: linear-gradient(180deg, rgba(13, 13, 26, 0.9) 0%, rgba(13, 13, 26, 0.6) 50%, rgba(13, 13, 26, 0.9) 100%);
    z-index: 1;
  }

  .content {
    position: relative;
    z-index: 2;
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 40px 20px;
    overflow: auto;
  }

  .album-art-container {
    position: relative;
    width: 320px;
    height: 320px;
    margin-bottom: 32px;
    border-radius: 20px;
    overflow: hidden;
    box-shadow: 0 20px 60px rgba(0, 0, 0, 0.5), 0 0 0 1px rgba(255, 255, 255, 0.05);
  }

  .album-art {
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
    font-size: 80px;
    background: linear-gradient(135deg, #1a1a2e 0%, #16213e 100%);
    color: var(--muted, #6b6b8a);
  }

  .track-info {
    text-align: center;
    margin-bottom: 32px;
    max-width: 600px;
  }

  .track-title {
    font-size: clamp(28px, 5vw, 42px);
    font-weight: 700;
    letter-spacing: -0.02em;
    margin-bottom: 8px;
    background: linear-gradient(135deg, var(--fg, #f0f0f5) 0%, var(--accent, #00d9ff) 100%);
    -webkit-background-clip: text;
    -webkit-text-fill-color: transparent;
    background-clip: text;
  }

  .track-artist {
    font-size: clamp(16px, 2.5vw, 20px);
    color: var(--muted, #6b6b8a);
    font-weight: 400;
  }

  .track-album {
    font-size: 14px;
    color: var(--muted, #6b6b8a);
    margin-top: 4px;
  }

  /* Progress Bar */
  .progress-section {
    width: 100%;
    max-width: 600px;
    margin-bottom: 24px;
  }

  .progress-bar {
    height: 6px;
    background: var(--border, #2a2a4a);
    border-radius: 3px;
    cursor: pointer;
    position: relative;
    overflow: hidden;
  }

  .progress-fill {
    height: 100%;
    background: linear-gradient(90deg, var(--accent, #00d9ff), var(--accent2, #ff00aa));
    border-radius: 3px;
    transition: width 0.1s linear;
    position: relative;
  }

  .progress-fill::after {
    content: '';
    position: absolute;
    right: -6px;
    top: 50%;
    transform: translateY(-50%);
    width: 14px;
    height: 14px;
    background: var(--accent, #00d9ff);
    border-radius: 50%;
    box-shadow: 0 2px 8px rgba(0, 217, 255, 0.5);
    opacity: 0;
    transition: opacity 0.15s;
  }

  .progress-bar:hover .progress-fill::after {
    opacity: 1;
  }

  .progress-times {
    display: flex;
    justify-content: space-between;
    margin-top: 8px;
    font-size: 12px;
    color: var(--muted, #6b6b8a);
    font-variant-numeric: tabular-nums;
  }

  /* Controls */
  .controls {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 24px;
    margin-bottom: 32px;
    flex-wrap: wrap;
  }

  .control-btn {
    width: 56px;
    height: 56px;
    border: none;
    border-radius: 50%;
    background: var(--card, #16162e);
    color: var(--fg, #f0f0f5);
    font-size: 22px;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: all 0.2s ease;
    border: 1px solid var(--border, #2a2a4a);
  }

  .control-btn:hover {
    background: var(--border, #2a2a4a);
    color: var(--accent, #00d9ff);
    transform: scale(1.05);
  }

  .control-btn:active {
    transform: scale(0.95);
  }

  .control-btn.main {
    width: 72px;
    height: 72px;
    font-size: 28px;
    background: linear-gradient(135deg, var(--accent, #00d9ff), #0099cc);
    border: none;
    color: #000;
    box-shadow: 0 8px 32px rgba(0, 217, 255, 0.4);
  }

  .control-btn.main:hover {
    transform: scale(1.08);
    box-shadow: 0 12px 40px rgba(0, 217, 255, 0.5);
  }

  .control-btn.active {
    color: var(--accent, #00d9ff);
    border-color: var(--accent, #00d9ff);
  }

  /* Secondary controls */
  .secondary-controls {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 16px;
    margin-bottom: 24px;
    flex-wrap: wrap;
  }

  .secondary-btn {
    width: 40px;
    height: 40px;
    border: none;
    border-radius: 50%;
    background: var(--card, #16162e);
    color: var(--muted, #6b6b8a);
    font-size: 16px;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: all 0.15s;
    border: 1px solid var(--border, #2a2a4a);
  }

  .secondary-btn:hover {
    background: var(--border, #2a2a4a);
    color: var(--fg, #f0f0f5);
  }

  .secondary-btn.active {
    color: var(--accent, #00d9ff);
    border-color: var(--accent, #00d9ff);
  }

  /* Volume */
  .volume-control {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 24px;
    max-width: 300px;
    width: 100%;
  }

  .volume-slider {
    flex: 1;
    -webkit-appearance: none;
    appearance: none;
    height: 4px;
    background: var(--border, #2a2a4a);
    border-radius: 2px;
    outline: none;
  }

  .volume-slider::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 14px;
    height: 14px;
    background: var(--accent, #00d9ff);
    border-radius: 50%;
    cursor: pointer;
  }

  /* Lyrics Section */
  .lyrics-section {
    flex: 1;
    width: 100%;
    max-width: 800px;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .lyrics-toggle {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 8px 16px;
    background: var(--card, #16162e);
    border: 1px solid var(--border, #2a2a4a);
    border-radius: 20px;
    color: var(--fg, #f0f0f5);
    font-size: 13px;
    cursor: pointer;
    margin: 0 auto 16px;
    transition: all 0.15s;
  }

  .lyrics-toggle:hover {
    border-color: var(--accent, #00d9ff);
  }

  .queue-toggle {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 16px;
    background: var(--card, #16162e);
    border: 1px solid var(--border, #2a2a4a);
    border-radius: 20px;
    color: var(--fg, #f0f0f5);
    font-size: 13px;
    cursor: pointer;
    margin: 0 auto 16px;
    transition: all 0.15s;
  }

  .queue-toggle:hover {
    border-color: var(--accent, #00d9ff);
  }

  /* Mobile adjustments */
  @media (max-width: 600px) {
    .album-art-container {
      width: 240px;
      height: 240px;
    }

    .control-btn {
      width: 48px;
      height: 48px;
      font-size: 20px;
    }

    .control-btn.main {
      width: 64px;
      height: 64px;
      font-size: 24px;
    }

    .secondary-btn {
      width: 36px;
      height: 36px;
      font-size: 14px;
    }

    .content {
      padding: 20px 16px;
    }
  }
</style>

<div class="now-playing" class:fullscreen={isFullscreen}>
  <!-- Background -->
  {#if albumArtUrl}
    <div class="bg-layer" style="background-image: url({albumArtUrl});"></div>
  {/if}
  <div class="bg-overlay"></div>

  <!-- Content -->
  <div class="content">
    <!-- Album Art -->
    <div class="album-art-container">
      {#if albumArtUrl}
        <img class="album-art" src={albumArtUrl} alt="" />
      {:else}
        <div class="album-art-placeholder">🎵</div>
      {/if}
    </div>

    <!-- Track Info -->
    <div class="track-info">
      <h1 class="track-title">{track?.title ?? 'Unknown Track'}</h1>
      <p class="track-artist">{track?.artist ?? 'Unknown Artist'}</p>
      {#if track?.album}
        <p class="track-album">{track.album}</p>
      {/if}
    </div>

    <!-- Progress -->
    <div class="progress-section">
      <div class="progress-bar" on:click={handleSeek}>
        <div class="progress-fill" style="width: {($position / ($duration || 1)) * 100}%"></div>
      </div>
      <div class="progress-times">
        <span>{formatTime($position)}</span>
        <span>{formatTime($duration - $position)}</span>
      </div>
    </div>

    <!-- Main Controls -->
    <div class="controls">
      <button class="control-btn secondary-btn" on:click={toggleShuffle} class:active={$shuffle} title="Shuffle">🔀</button>
      <button class="control-btn" on:click={prevTrack} title="Previous">⏮</button>
      <button class="control-btn main" on:click={togglePlayPause} aria-label={$playbackState === 'playing' ? 'Pause' : 'Play'}>
        {$playbackState === 'playing' ? '⏸' : '▶'}
      </button>
      <button class="control-btn" on:click={nextTrack} title="Next">⏭</button>
      <button class="control-btn secondary-btn" class:active={$repeatMode !== 'off'} on:click={cycleRepeat} title="Repeat">🔁</button>
    </div>

    <!-- Secondary Controls -->
    <div class="secondary-controls">
      <button class="secondary-btn" on:click={stop} title="Stop">⏹</button>
      <button class="secondary-btn" on:click={toggleMute} class:active={$volume === 0} title="Mute">{$volume === 0 ? '🔇' : '🔊'}</button>
      <button class="secondary-btn" title="Lyrics">📝</button>
      <button class="secondary-btn" title="Queue">📋</button>
    </div>

    <!-- Volume -->
    <div class="volume-control">
      <input
        type="range"
        class="volume-slider"
        min="0"
        max="1"
        step="0.01"
        value={$volume}
        on:input={handleVolumeChange}
      />
    </div>

    <!-- Lyrics -->
    {#if showLyrics && track}
      <div class="lyrics-section">
        <button class="lyrics-toggle" on:click={() => showLyrics = !showLyrics}>
          📝 Lyrics {showLyrics ? '▲' : '▼'}
        </button>
        {#if showLyrics}
          <LyricRenderer trackId={track.id} autoLoad={true} />
        {/if}
      </div>
    {/if}
  </div>
</div>