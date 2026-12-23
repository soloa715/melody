<script lang="ts">
  // The like button, with a small burst when a song is liked.
  import type { Track } from '../api';
  import { library } from '../state.svelte';
  import { haptic } from '../ui.svelte';
  import Icon from './Icon.svelte';

  let { track, size = 18 }: { track: Track; size?: number } = $props();
  let pop = $state(0);

  function toggle(e: MouseEvent) {
    e.stopPropagation();
    if (!track.favorite) {
      pop++;
      haptic(12);
    }
    library.toggleFavorite(track);
  }
</script>

<button
  class="icon heart"
  class:liked={track.favorite}
  aria-label={track.favorite ? 'Remove from favorites' : 'Add to favorites'}
  aria-pressed={track.favorite}
  onclick={toggle}
>
  {#key pop}
    <span class:pop={pop > 0 && track.favorite}>
      <Icon name={track.favorite ? 'heart-fill' : 'heart'} {size} />
    </span>
  {/key}
</button>

<style>
  .heart {
    position: relative;
  }
  .liked,
  .liked:hover {
    color: var(--accent-text);
  }
  span {
    display: grid;
  }
  .pop {
    animation: pop 0.45s cubic-bezier(0.34, 1.56, 0.64, 1);
  }
  .pop::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: 50%;
    border: 2px solid var(--accent);
    animation: ring 0.5s ease-out both;
    pointer-events: none;
  }
  @keyframes pop {
    0% {
      transform: scale(0.5);
    }
    55% {
      transform: scale(1.25);
    }
  }
  @keyframes ring {
    from {
      transform: scale(0.4);
      opacity: 1;
    }
    to {
      transform: scale(1.5);
      opacity: 0;
    }
  }
</style>
