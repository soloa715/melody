<script lang="ts">
  import type { Track } from '../api';
  import { player } from '../player.svelte';
  import { library, menu, trackMenu, type MenuItem } from '../state.svelte';
  import { formatTime } from '../format';
  import Cover from './Cover.svelte';
  import Icon from './Icon.svelte';
  import { prefetch } from '../ytdlp.svelte';

  let {
    tracks,
    showAlbum = true,
    showArt = true,
    numbered = false,
    extraMenu,
  }: {
    tracks: Track[];
    showAlbum?: boolean;
    showArt?: boolean;
    numbered?: boolean;
    extraMenu?: (t: Track[], index: number) => MenuItem[];
  } = $props();

  let selected = $state(new Set<number>());
  let anchor = -1;
  const touch = typeof matchMedia !== 'undefined' && matchMedia('(pointer: coarse)').matches;

  // Resting the pointer on an online song gets it ready, so a click plays at once.
  let hoverTimer: ReturnType<typeof setTimeout> | undefined;
  function hover(t: Track) {
    if (touch) return;
    clearTimeout(hoverTimer);
    hoverTimer = setTimeout(() => prefetch([t]), 350);
  }

  function play(i: number) {
    player.playTracks(tracks, i);
  }

  function click(e: MouseEvent, i: number) {
    if (touch) return play(i);
    if (e.shiftKey && anchor >= 0) {
      const [a, b] = [Math.min(anchor, i), Math.max(anchor, i)];
      selected = new Set(Array.from({ length: b - a + 1 }, (_, k) => a + k));
    } else if (e.ctrlKey || e.metaKey) {
      const s = new Set(selected);
      if (s.has(i)) s.delete(i);
      else s.add(i);
      selected = s;
      anchor = i;
    } else {
      selected = new Set([i]);
      anchor = i;
    }
  }

  function context(e: MouseEvent, i: number) {
    if (!selected.has(i)) selected = new Set([i]);
    const picked = [...selected].sort((a, b) => a - b).map((k) => tracks[k]);
    menu.show(e, [
      {
        label: picked.length > 1 ? `Play ${picked.length} songs` : 'Play',
        action: () => player.playTracks(picked),
      },
      ...trackMenu(picked, extraMenu?.(picked, i) ?? []),
    ]);
  }

  function key(e: KeyboardEvent, i: number) {
    if (e.key === 'Enter') play(i);
  }
</script>

<div class="list" role="listbox" aria-multiselectable="true">
  {#each tracks as t, i (t.id + ':' + i)}
    {@const active = player.current?.id === t.id}
    <div
      class="row"
      class:selected={selected.has(i)}
      class:active
      role="option"
      aria-selected={selected.has(i)}
      tabindex="0"
      onclick={(e) => click(e, i)}
      ondblclick={() => play(i)}
      oncontextmenu={(e) => context(e, i)}
      onkeydown={(e) => key(e, i)}
      onmouseenter={() => hover(t)}
      onmouseleave={() => clearTimeout(hoverTimer)}
    >
      <div class="num">
        {#if active && player.playing}
          <span class="bars"><i></i><i></i><i></i></span>
        {:else}
          <span class="n">{numbered ? (t.track_number ?? i + 1) : i + 1}</span>
        {/if}
        <button class="playbtn" aria-label="Play" onclick={(e) => (e.stopPropagation(), play(i))}>
          <Icon name="play" size={16} />
        </button>
      </div>
      {#if showArt}
        <Cover art={t.art} seed={t.album} size="40px" radius="4px" />
      {/if}
      <div class="main">
        <div class="title">{t.title}</div>
        <div class="sub">{t.artist}</div>
      </div>
      {#if showAlbum}
        <div class="album">{t.album}</div>
      {/if}
      <button
        class="fav"
        class:on={t.favorite}
        aria-label={t.favorite ? 'Remove from favorites' : 'Add to favorites'}
        onclick={(e) => (e.stopPropagation(), library.toggleFavorite(t))}
      >
        <Icon name={t.favorite ? 'heart-fill' : 'heart'} size={16} />
      </button>
      <div class="dur">
        {#if t.source === 'radio'}<span class="live">LIVE</span>{:else if t.duration}{formatTime(
            t.duration,
          )}{/if}
      </div>
      <button class="more" aria-label="More" onclick={(e) => context(e, i)}>
        <Icon name="more" size={18} />
      </button>
    </div>
  {/each}
</div>

<style>
  .list {
    display: flex;
    flex-direction: column;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 56px;
    padding: 0 12px;
    border-radius: 8px;
    cursor: default;
    user-select: none;
    content-visibility: auto;
    contain-intrinsic-size: auto 56px;
    outline: none;
  }
  .row:hover {
    background: var(--hover);
  }
  .row.selected,
  .row:focus-visible {
    background: var(--selected);
  }
  .row.active .title {
    color: var(--accent);
  }
  .num {
    width: 28px;
    text-align: center;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    position: relative;
    flex-shrink: 0;
  }
  .playbtn {
    display: none;
    position: absolute;
    inset: -6px 0;
    color: var(--fg);
    place-items: center;
  }
  .row:hover .playbtn {
    display: grid;
  }
  .row:hover .n,
  .row:hover .bars {
    visibility: hidden;
  }
  .main {
    flex: 2;
    min-width: 0;
  }
  .title,
  .sub,
  .album {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .title {
    font-weight: 500;
  }
  .sub,
  .album {
    color: var(--muted);
    font-size: 0.86em;
  }
  .album {
    flex: 1.3;
    min-width: 0;
  }
  .dur {
    width: 48px;
    text-align: right;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    font-size: 0.9em;
  }
  .live {
    font-size: 0.72em;
    font-weight: 700;
    color: var(--danger);
    letter-spacing: 0.1em;
  }
  .fav,
  .more {
    color: var(--muted);
    opacity: 0;
    padding: 6px;
  }
  .fav.on {
    color: var(--accent2);
    opacity: 1;
  }
  .row:hover .fav,
  .row:hover .more {
    opacity: 1;
  }
  .bars {
    display: inline-flex;
    gap: 2px;
    align-items: flex-end;
    height: 14px;
  }
  .bars i {
    width: 3px;
    background: var(--accent);
    animation: eq 0.9s ease-in-out infinite;
  }
  .bars i:nth-child(2) {
    animation-delay: -0.3s;
  }
  .bars i:nth-child(3) {
    animation-delay: -0.6s;
  }
  @keyframes eq {
    0%,
    100% {
      height: 4px;
    }
    50% {
      height: 14px;
    }
  }
  @media (max-width: 700px) {
    .album,
    .num {
      display: none;
    }
    .more {
      opacity: 1;
    }
    .row {
      padding: 0 4px;
    }
  }
</style>
