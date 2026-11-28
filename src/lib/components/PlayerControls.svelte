<!-- PlayerControls - Media playback controls -->
<script lang="ts">
  import { createEventDispatcher } from 'svelte';
  import { position, duration, playbackState, volume, shuffle, repeatMode, queue, queueIndex } from '$stores/player';
  import { play, pause, stop, seek, setVolume, nextTrack, prevTrack, toggleShuffle, setRepeatMode, toggleMute } from '$stores/player';
  import { formatTime } from '$utils/format';

  const dispatch = createEventDispatcher<{
    play: void;
    pause: void;
    stop: void;
    next: void;
    prev: void;
    seek: number;
    volume: number;
    shuffle: boolean;
    repeat: 'off' | 'one' | 'all';
  }>();

  // Local state for slider interaction
  let isSeeking = false;
  let seekValue = 0;

  function handleSeekStart() {
    isSeeking = true;
  }

  function handleSeekEnd() {
    isSeeking = false;
    seek(seekValue);
    dispatch('seek', seekValue);
  }

  function handleSeekInput(e: Event) {
    const target = e.target as HTMLInputElement;
    seekValue = parseFloat(target.value);
  }

  function handleVolumeChange(e: Event) {
    const target = e.target as HTMLInputElement;
    const vol = parseFloat(target.value);
    setVolume(vol);
    dispatch('volume', vol);
  }

  function togglePlayPause() {
    const state = $playbackState;
    if (state === 'playing') {
      pause();
      dispatch('pause');
    } else {
      play();
      dispatch('play');
    }
  }

  function handleNext() {
    nextTrack();
    dispatch('next');
  }

  function handlePrev() {
    prevTrack();
    dispatch('prev');
  }

  function handleShuffle() {
    toggleShuffle();
    dispatch('shuffle', $shuffle);
  }

  function handleRepeat() {
    const modes: ('off' | 'one' | 'all')[] = ['off', 'all', 'one'];
    const current = $repeatMode;
    const next = modes[(modes.indexOf(current) + 1) % modes.length];
    setRepeatMode(next);
    dispatch('repeat', next);
  }

  function getRepeatIcon(): string {
    switch ($repeatMode) {
      case 'off': return '🔁';
      case 'all': return '🔂';
      case 'one': return '🔂';
    }
  }

  function getRepeatLabel(): string {
    switch ($repeatMode) {
      case 'off': return 'Repeat off';
      case 'all': return 'Repeat all';
      case 'one': return 'Repeat one';
    }
  }
</script>

<style>
  .player-controls {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px 24px;
    background: var(--card, #16162e);
    border: 1px solid var(--border, #2a2a4a);
    border-radius: 16px;
    width: 100%;
    max-width: 800px;
  }

  .progress-bar {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
  }

  .time-display {
    font-variant-numeric: tabular-nums;
    font-size: 12px;
    color: var(--muted, #6b6b8a);
    min-width: 80px;
    text-align: right;
  }

  .time-display:last-child {
    text-align: left;
  }

  .seek-slider {
    flex: 1;
    -webkit-appearance: none;
    appearance: none;
    height: 4px;
    background: var(--border, #2a2a4a);
    border-radius: 2px;
    outline: none;
    cursor: pointer;
  }

  .seek-slider::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 14px;
    height: 14px;
    background: var(--accent, #00d9ff);
    border-radius: 50%;
    cursor: pointer;
    transition: transform 0.1s;
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.3);
  }

  .seek-slider::-webkit-slider-thumb:hover {
    transform: scale(1.2);
  }

  .seek-slider:focus::-webkit-slider-thumb {
    box-shadow: 0 0 0 3px rgba(0, 217, 255, 0.3);
  }

  .controls-row {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 16px;
    flex-wrap: wrap;
  }

  .control-group {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .icon-btn {
    background: transparent;
    border: none;
    color: var(--fg, #f0f0f5);
    padding: 8px;
    border-radius: 8px;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: all 0.15s ease;
    font-size: 20px;
    min-width: 40px;
    height: 40px;
  }

  .icon-btn:hover {
    background: var(--border, #2a2a4a);
    color: var(--accent, #00d9ff);
  }

  .icon-btn:active {
    transform: scale(0.95);
  }

  .icon-btn:focus-visible {
    outline: 2px solid var(--accent, #00d9ff);
    outline-offset: 2px;
  }

  .icon-btn.active {
    color: var(--accent, #00d9ff);
  }

  .play-btn {
    background: linear-gradient(135deg, var(--accent, #00d9ff), #0099cc);
    border: none;
    color: #000;
    width: 56px;
    height: 56px;
    border-radius: 50%;
    font-size: 24px;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: all 0.2s ease;
    box-shadow: 0 4px 20px rgba(0, 217, 255, 0.3);
  }

  .play-btn:hover {
    transform: scale(1.05);
    box-shadow: 0 6px 28px rgba(0, 217, 255, 0.4);
  }

  .play-btn:active {
    transform: scale(0.98);
  }

  .volume-control {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .volume-slider {
    width: 100px;
    -webkit-appearance: none;
    appearance: none;
    height: 4px;
    background: var(--border, #2a2a4a);
    border-radius: 2px;
    outline: none;
  }

  .volume-slider::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 12px;
    height: 12px;
    background: var(--accent, #00d9ff);
    border-radius: 50%;
    cursor: pointer;
  }

  .queue-info {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--muted, #6b6b8a);
  }

  @media (max-width: 600px) {
    .player-controls {
      padding: 12px 16px;
    }

    .controls-row {
      gap: 8px;
    }

    .icon-btn {
      min-width: 36px;
      height: 36px;
      font-size: 18px;
    }

    .play-btn {
      width: 48px;
      height: 48px;
      font-size: 20px;
    }

    .volume-slider {
      width: 80px;
    }
  }
</style>

<div class="player-controls">
  <!-- Progress Bar -->
  <div class="progress-bar">
    <span class="time-display">{formatTime($position)}</span>
    <input
      type="range"
      class="seek-slider"
      min="0"
      max={$duration || 100}
      value={isSeeking ? seekValue : $position}
      step="0.1"
      on:mousedown={handleSeekStart}
      on:mouseup={handleSeekEnd}
      on:touchstart={handleSeekStart}
      on:touchend={handleSeekEnd}
      on:input={handleSeekInput}
      aria-label="Seek"
    />
    <span class="time-display">{formatTime($duration - $position)}</span>
  </div>

  <!-- Controls -->
  <div class="controls-row">
    <!-- Left: Shuffle, Prev -->
    <div class="control-group">
      <button
        class="icon-btn"
        class:active={$shuffle}
        on:click={handleShuffle}
        aria-label={$shuffle ? 'Disable shuffle' : 'Enable shuffle'}
        title={$shuffle ? 'Shuffle on' : 'Shuffle off'}
      >
        🔀
      </button>
      <button
        class="icon-btn"
        on:click={handlePrev}
        aria-label="Previous track"
        title="Previous (⌘←)"
      >
        ⏮
      </button>
    </div>

    <!-- Center: Play/Pause, Stop -->
    <div class="control-group">
      <button
        class="icon-btn"
        on:click={() => { stop(); dispatch('stop'); }}
        aria-label="Stop"
        title="Stop"
      >
        ⏹
      </button>
      <button
        class="play-btn"
        on:click={togglePlayPause}
        aria-label={$playbackState === 'playing' ? 'Pause' : 'Play'}
      >
        {$playbackState === 'playing' ? '⏸' : '▶'}
      </button>
    </div>

    <!-- Right: Next, Repeat -->
    <div class="control-group">
      <button
        class="icon-btn"
        on:click={handleNext}
        aria-label="Next track"
        title="Next (⌘→)"
      >
        ⏭
      </button>
      <button
        class="icon-btn"
        class:active={$repeatMode !== 'off'}
        on:click={handleRepeat}
        aria-label={getRepeatLabel()}
        title={getRepeatLabel()}
      >
        {getRepeatIcon()}
      </button>
    </div>
  </div>

  <!-- Volume -->
  <div class="controls-row" style="justify-content: flex-end; padding-top: 8px;">
    <div class="volume-control">
      <button
        class="icon-btn"
        class:active={$volume === 0}
        on:click={toggleMute}
        aria-label={$volume === 0 ? 'Unmute' : 'Mute'}
      >
        {$volume === 0 ? '🔇' : '🔊'}
      </button>
      <input
        type="range"
        class="volume-slider"
        min="0"
        max="1"
        step="0.01"
        value={$volume}
        on:input={handleVolumeChange}
        aria-label="Volume"
      />
    </div>
    <div class="queue-info">
      {($queue).length > 0 ? `Queue: #{$queueIndex + 1} / #{$queue.length}` : 'No queue'}
    </div>
  </div>
</div>