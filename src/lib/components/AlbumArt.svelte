<!-- AlbumArt - Reusable album art component with fallback -->
<script lang="ts">
  import { getAlbumArt } from '$utils/tauri';

  export let trackId: string | null = null;
  export let size = 100; // pixels
  export let borderRadius = '12px';
  export let showPlaceholder = true;
  export let fallbackChar = '🎵';

  let artUrl = '';

  $: if (trackId) {
    loadArt();
  }

  async function loadArt() {
    try {
      const art = await getAlbumArt(trackId!);
      artUrl = art || '';
    } catch {
      artUrl = '';
    }
  }
</script>

<style>
  .album-art {
    width: 100%;
    aspect-ratio: 1;
    border-radius: var(--border-radius, 12px);
    overflow: hidden;
    background: var(--bg, #0d0d1a);
    position: relative;
    box-shadow: 0 4px 20px rgba(0, 0, 0, 0.3);
  }

  .album-art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .placeholder {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: calc(var(--size, 100px) * 0.4);
    color: var(--muted, #6b6b8a);
    opacity: 0.5;
    background: linear-gradient(135deg, #1a1a2e 0%, #16213e 100%);
  }

  .album-art.small {
    --size: 48px;
  }

  .album-art.medium {
    --size: 100px;
  }

  .album-art.large {
    --size: 200px;
  }

  .album-art.xlarge {
    --size: 320px;
  }
</script>

<div
  class="album-art"
  style="width: {size}px; border-radius: {borderRadius}; --size: {size}px;"
  role="img"
  aria-label="Album art"
>
  {#if artUrl}
    <img src={artUrl} alt="" loading="lazy" />
  {:else if showPlaceholder}
    <div class="placeholder">{fallbackChar}</div>
  {/if}
</div>