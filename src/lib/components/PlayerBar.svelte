<script lang="ts">
  import { player } from '../player.svelte';
  import { library, nav } from '../state.svelte';
  import { formatTime } from '../format';
  import { isLive, isPhone } from '../api';
  import { devices } from '../sync.svelte';
  import Cover from './Cover.svelte';
  import Icon from './Icon.svelte';
  import Seek from './Seek.svelte';
  import { setMini } from '../extras.svelte';

  let t = $derived(player.current);
  let volIcon = $derived(
    player.muted || player.volume === 0 ? 'mute' : player.volume < 0.5 ? 'volume-low' : 'volume',
  );
</script>

<footer class="bar">
  <div class="now">
    {#if t}
      <button class="art" aria-label="Open now playing" onclick={() => (nav.nowPlaying = true)}>
        <Cover art={t.art} seed={t.album} size="56px" radius="6px" />
      </button>
      <div class="meta">
        <button class="title" onclick={() => (nav.nowPlaying = true)}>{t.title}</button>
        <button class="artist" onclick={() => nav.go({ name: 'artist', artist: t.artist })}>
          {t.artist}
        </button>
      </div>
      <button
        class="icon fav"
        class:on={t.favorite}
        aria-label="Favorite"
        onclick={() => t && library.toggleFavorite(t)}
      >
        <Icon name={t.favorite ? 'heart-fill' : 'heart'} size={18} />
      </button>
    {/if}
  </div>

  <div class="center">
    <div class="controls">
      <button
        class="icon small"
        class:on={player.shuffle}
        aria-label="Shuffle"
        title="Shuffle (S)"
        onclick={() => player.toggleShuffle()}
      >
        <Icon name="shuffle" size={18} />
      </button>
      <button class="icon" aria-label="Previous" onclick={() => player.prev()}>
        <Icon name="prev" size={20} />
      </button>
      <button
        class="playpause"
        class:busy={player.buffering}
        aria-label={player.playing ? 'Pause' : 'Play'}
        disabled={!t}
        onclick={() => player.toggle()}
      >
        <Icon name={player.playing ? 'pause' : 'play'} size={20} />
      </button>
      <button class="icon" aria-label="Next" onclick={() => player.next()}>
        <Icon name="next" size={20} />
      </button>
      <button
        class="icon small"
        class:on={player.repeat !== 'off'}
        aria-label="Repeat: {player.repeat}"
        title="Repeat (R)"
        onclick={() => player.cycleRepeat()}
      >
        <Icon name={player.repeat === 'one' ? 'repeat-one' : 'repeat'} size={18} />
      </button>
    </div>
    <div class="progress">
      <span class="time">{formatTime(player.position)}</span>
      {#if isLive(t)}
        <div class="live">LIVE</div>
      {:else}
        <Seek
          label="Seek"
          value={player.position}
          max={player.duration || t?.duration || 0}
          onchange={(v) => player.seek(v)}
        />
      {/if}
      <span class="time">{isLive(t) ? '' : formatTime(player.duration || t?.duration || 0)}</span>
    </div>
  </div>

  <div class="right">
    <button
      class="icon small"
      class:on={nav.devicesOpen || devices.online.length > 0}
      aria-label="Your devices"
      title="Play on another device"
      onclick={() => (nav.devicesOpen = !nav.devicesOpen)}
    >
      <Icon name="devices" size={18} />
    </button>
    <button
      class="icon small"
      class:on={nav.nowPlaying}
      aria-label="Lyrics"
      title="Now playing & lyrics (L)"
      onclick={() => (nav.nowPlaying = !nav.nowPlaying)}
    >
      <Icon name="lyrics" size={18} />
    </button>
    <button
      class="icon small"
      class:on={nav.queueOpen}
      aria-label="Queue"
      title="Queue (Q)"
      onclick={() => ((nav.queueOpen = !nav.queueOpen), (nav.soundOpen = false))}
    >
      <Icon name="queue" size={18} />
    </button>
    <button
      class="icon small"
      class:on={nav.soundOpen ||
        player.fx.eqOn ||
        player.sleepAt !== null ||
        player.sleepEndOfTrack}
      aria-label="Sound"
      title="Equalizer, crossfade, speed, sleep timer (E)"
      onclick={() => ((nav.soundOpen = !nav.soundOpen), (nav.queueOpen = false))}
    >
      <Icon
        name={player.sleepAt !== null || player.sleepEndOfTrack ? 'moon' : 'sliders'}
        size={18}
      />
    </button>
    {#if !isPhone}
      <button
        class="icon small"
        aria-label="Mini player"
        title="Mini player (P)"
        onclick={() => setMini(true)}
      >
        <Icon name="mini" size={18} />
      </button>
    {/if}
    <button class="icon small" aria-label="Mute" onclick={() => player.toggleMute()}>
      <Icon name={volIcon} size={18} />
    </button>
    <div class="vol">
      <Seek
        label="Volume"
        step={0.01}
        value={player.muted ? 0 : player.volume}
        max={1}
        onchange={(v) => player.setVolume(v)}
      />
    </div>
  </div>
  {#if player.error}
    <div class="err">{player.error}</div>
  {/if}
</footer>

<style>
  .bar {
    display: grid;
    grid-template-columns: minmax(180px, 1fr) minmax(320px, 1.6fr) minmax(180px, 1fr);
    align-items: center;
    gap: 16px;
    padding: 10px 16px calc(10px + env(safe-area-inset-bottom));
    background: var(--bar);
    border-top: 1px solid var(--border);
    position: relative;
    backdrop-filter: blur(20px);
  }
  .now {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }
  .meta {
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
  }
  .title,
  .artist {
    max-width: 100%;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    text-align: left;
  }
  .title {
    font-weight: 600;
  }
  .artist {
    color: var(--muted);
    font-size: 0.86em;
  }
  .title:hover,
  .artist:hover {
    text-decoration: underline;
  }
  .center {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
  }
  .controls {
    display: flex;
    align-items: center;
    gap: 14px;
  }
  .playpause {
    width: 38px;
    height: 38px;
    border-radius: 50%;
    background: var(--fg);
    color: var(--bg);
    display: grid;
    place-items: center;
    transition: transform 0.1s;
  }
  .playpause:hover {
    transform: scale(1.06);
  }
  .playpause.busy {
    animation: pulse 1s infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.6;
    }
  }
  .progress {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
  }
  .time {
    font-size: 0.75em;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    min-width: 38px;
    text-align: center;
  }
  .live {
    flex: 1;
    text-align: center;
    font-size: 0.72em;
    font-weight: 700;
    letter-spacing: 0.15em;
    color: var(--danger);
    border-top: 2px solid var(--danger);
    padding-top: 2px;
  }
  .right {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 8px;
  }
  .vol {
    width: 110px;
  }
  .fav.on {
    color: var(--accent2);
  }
  .err {
    position: absolute;
    top: -34px;
    left: 50%;
    transform: translateX(-50%);
    background: var(--danger);
    color: white;
    padding: 4px 12px;
    border-radius: 6px;
    font-size: 0.85em;
  }
  @media (max-width: 700px) {
    .bar {
      grid-template-columns: 1fr auto;
      gap: 8px;
      padding-top: 14px;
    }
    .center {
      display: contents;
    }
    .controls .small,
    .controls .icon:first-of-type,
    .right {
      display: none;
    }
    .progress {
      position: absolute;
      top: -8px;
      left: 0;
      right: 0;
    }
    .time {
      display: none;
    }
  }
</style>
