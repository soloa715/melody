<script lang="ts">
  // Shared layout for album, artist, playlist and favorites pages.
  import type { Snippet } from 'svelte';
  import type { Track } from '../api';
  import type { MenuItem } from '../state.svelte';
  import { deck } from '../deck.svelte';
  import { player } from '../player.svelte';
  import { formatTotal, plural } from '../format';
  import Cover from '../components/Cover.svelte';
  import Icon from '../components/Icon.svelte';
  import TrackList from '../components/TrackList.svelte';

  let {
    kind,
    title,
    subtitle = '',
    art = null,
    seed = title,
    round = false,
    tracks,
    numbered = false,
    showAlbum = true,
    extraMenu,
    actions,
    empty = 'Nothing here yet.',
    unit = 'song',
  }: {
    kind: string;
    title: string;
    subtitle?: string;
    art?: string | null;
    seed?: string;
    round?: boolean;
    tracks: Track[];
    numbered?: boolean;
    showAlbum?: boolean;
    extraMenu?: (t: Track[], index: number) => MenuItem[];
    actions?: Snippet;
    empty?: string;
    unit?: string;
  } = $props();

  let total = $derived(tracks.reduce((s, t) => s + t.duration, 0));
</script>

<div class="page">
  <header class="hero">
    <div class="hero-art"><Cover {art} {seed} {round} radius="10px" /></div>
    <div class="hero-info">
      <span class="kind">{kind}</span>
      <h1>{title}</h1>
      <p class="muted">
        {[subtitle, plural(tracks.length, unit), formatTotal(total)].filter(Boolean).join(' · ')}
      </p>
      <div class="actions">
        <button
          class="btn primary"
          disabled={!tracks.length}
          onclick={() => player.playTracks(tracks)}
        >
          <Icon name="play" size={16} /> Play
        </button>
        <button
          class="btn"
          disabled={!tracks.length}
          onclick={() => {
            if (!deck.shuffle) deck.toggleShuffle();
            player.playTracks(tracks, Math.floor(Math.random() * tracks.length));
          }}
        >
          <Icon name="shuffle" size={16} /> Shuffle
        </button>
        <button class="btn" disabled={!tracks.length} onclick={() => player.addToQueue(tracks)}>
          <Icon name="queue" size={16} /> Add to queue
        </button>
        {@render actions?.()}
      </div>
    </div>
  </header>
  {#if tracks.length}
    <TrackList {tracks} {numbered} {showAlbum} showArt={!numbered} {extraMenu} />
  {:else}
    <p class="muted pad">{empty}</p>
  {/if}
</div>

<style>
  .hero {
    display: flex;
    gap: 28px;
    align-items: flex-end;
    margin-bottom: 24px;
  }
  .hero-art {
    width: 200px;
    flex-shrink: 0;
  }
  .hero-info {
    min-width: 0;
  }
  .kind {
    text-transform: uppercase;
    font-size: 0.72em;
    letter-spacing: 0.12em;
    color: var(--muted);
  }
  h1 {
    margin: 4px 0;
    font-size: clamp(1.6em, 4vw, 3em);
    line-height: 1.1;
    overflow-wrap: anywhere;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 12px;
  }
  .pad {
    padding: 20px 12px;
  }
  @media (max-width: 700px) {
    .hero {
      flex-direction: column;
      align-items: center;
      text-align: center;
      gap: 16px;
      padding-top: 6px;
    }
    .hero-art {
      width: min(56vw, 230px);
    }
    .hero-info {
      width: 100%;
    }
    .actions {
      justify-content: center;
    }
  }
</style>
