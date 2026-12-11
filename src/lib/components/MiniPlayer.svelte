<script lang="ts">
  import { player } from '../player.svelte';
  import { isLive } from '../api';
  import { setMini } from '../extras.svelte';
  import Cover from './Cover.svelte';
  import Icon from './Icon.svelte';
  import Seek from './Seek.svelte';

  let t = $derived(player.current);
</script>

<div class="mini" data-tauri-drag-region>
  <Cover art={t?.art ?? null} seed={t?.album ?? 'melody'} size="72px" radius="8px" />
  <div class="body" data-tauri-drag-region>
    <div class="meta" data-tauri-drag-region>
      <b>{t?.title ?? 'Nothing playing'}</b>
      <small>{t?.artist ?? ''}</small>
    </div>
    <div class="controls">
      <button class="icon" aria-label="Previous" onclick={() => player.prev()}>
        <Icon name="prev" size={16} />
      </button>
      <button
        class="play"
        aria-label={player.playing ? 'Pause' : 'Play'}
        disabled={!t}
        onclick={() => player.toggle()}
      >
        <Icon name={player.playing ? 'pause' : 'play'} size={16} />
      </button>
      <button class="icon" aria-label="Next" onclick={() => player.next()}>
        <Icon name="next" size={16} />
      </button>
      <div class="seek">
        {#if !isLive(t)}
          <Seek
            label="Seek"
            value={player.position}
            max={player.duration || t?.duration || 0}
            onchange={(v) => player.seek(v)}
          />
        {/if}
      </div>
    </div>
  </div>
  <button
    class="icon exit"
    aria-label="Back to full window"
    title="Back to full window"
    onclick={() => setMini(false)}
  >
    <Icon name="back" size={16} />
  </button>
</div>

<style>
  .mini {
    height: 100vh;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    background: var(--bg);
    color: var(--fg);
    overflow: hidden;
    user-select: none;
  }
  .body {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .meta {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .meta b,
  .meta small {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .meta small {
    color: var(--muted);
  }
  .controls {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .play {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    background: var(--fg);
    color: var(--bg);
    display: grid;
    place-items: center;
  }
  .seek {
    flex: 1;
    min-width: 0;
  }
  .exit {
    align-self: flex-start;
  }
</style>
