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
  let src = $derived(failed ? null : artUrl(art));
  $effect(() => {
    void art;
    failed = false;
  });

  // A stable gradient per album/artist when there's no artwork.
  let hue = $derived([...seed].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7));
</script>

<div
  class="cover"
  style:width={size}
  style:border-radius={round ? '50%' : radius}
  style:background={src
    ? 'var(--card)'
    : `linear-gradient(135deg, hsl(${hue} 70% 45%), hsl(${(hue + 60) % 360} 70% 30%))`}
>
  {#if src}
    <img {src} alt="" loading="lazy" draggable="false" onerror={() => (failed = true)} />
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
    box-shadow: 0 4px 16px rgb(0 0 0 / 0.25);
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .initial {
    color: rgb(255 255 255 / 0.85);
    font-weight: 700;
    font-size: 2.2em;
    container-type: inline-size;
  }
</style>
