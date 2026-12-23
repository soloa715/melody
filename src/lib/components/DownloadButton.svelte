<script lang="ts">
  // Downloads one song, shows how far it is, and that it's there.
  import type { Track } from '../api';
  import { downloads } from '../downloads.svelte';
  import { menu } from '../state.svelte';
  import Icon from './Icon.svelte';

  let { track, size = 16 }: { track: Track; size?: number } = $props();
  let percent = $derived(downloads.busy.get(track.uri));
  let done = $derived(downloads.has(track));
  let label = $derived(
    percent !== undefined ? 'Stop downloading' : done ? 'Downloaded' : 'Download',
  );

  function click(e: MouseEvent) {
    e.stopPropagation();
    if (percent !== undefined) downloads.stop([track]);
    else if (done) menu.show(e, downloads.menu([track]), track);
    else downloads.add([track], true);
  }
</script>

<button class="icon dl" class:done aria-label={label} title={label} onclick={click}>
  {#if percent !== undefined}
    <svg width={size} height={size} viewBox="0 0 24 24" class:waiting={percent === null}>
      <circle cx="12" cy="12" r="9" />
      <circle
        class="at"
        cx="12"
        cy="12"
        r="9"
        pathLength="100"
        stroke-dasharray="{Math.max(6, percent ?? 25)} 100"
      />
    </svg>
  {:else}
    <Icon name={done ? 'downloaded' : 'download'} {size} />
  {/if}
</button>

<style>
  .dl.done {
    color: var(--accent-text);
  }
  svg {
    display: block;
    transform: rotate(-90deg);
    fill: none;
    stroke: var(--border);
    stroke-width: 3;
  }
  .at {
    stroke: var(--accent);
    stroke-linecap: round;
    transition: stroke-dasharray 0.2s;
  }
  .waiting {
    animation: turn 1.6s linear infinite;
  }
  @keyframes turn {
    to {
      transform: rotate(270deg);
    }
  }
</style>
