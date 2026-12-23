<script lang="ts">
  import { artUrl } from '../api';

  let {
    art,
    seed = '',
    size = '100%',
    radius = '8px',
    round = false,
  }: {
    art: string | null | undefined;
    seed?: string;
    size?: string;
    radius?: string;
    round?: boolean;
  } = $props();

  let failed = $state(false);
  let loaded = $state(false);
  let boxed = $state(false);
  function onLoad(e: Event) {
    const img = e.currentTarget as HTMLImageElement;
    // YouTube's 4:3 thumbnails put a square cover inside black bars: zoom past them.
    boxed = Math.abs(img.naturalWidth / img.naturalHeight - 4 / 3) < 0.01;
    loaded = true;
  }
  let src = $derived(failed ? null : artUrl(art));
  $effect(() => {
    void art;
    failed = false;
  });

  // A stable, quiet colour per album/artist when there's no artwork.
  let hue = $derived([...seed].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7));
</script>

<div
  class="cover"
  style:width={size}
  style:border-radius={round ? '50%' : radius}
  style:background={src ? 'var(--card)' : `hsl(${hue} 22% 26%)`}
>
  {#if src}
    <img
      {src}
      class:loaded
      class:boxed
      alt=""
      loading="lazy"
      draggable="false"
      onload={onLoad}
      onerror={() => (failed = true)}
    />
  {:else}
    <span class="initial">{seed.trim().charAt(0).toUpperCase() || '♪'}</span>
  {/if}
</div>

<style>
  .cover {
    aspect-ratio: 1;
    overflow: hidden;
    position: relative;
    flex-shrink: 0;
    display: grid;
    place-items: center;
    border: 1px solid var(--border);
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
    opacity: 0;
    transition: opacity 0.3s;
  }
  .loaded {
    opacity: 1;
  }
  .boxed {
    transform: scale(1.34);
  }
  .initial {
    color: rgb(255 255 255 / 0.85);
    font-weight: 700;
    font-size: 2.2em;
    container-type: inline-size;
  }
</style>
