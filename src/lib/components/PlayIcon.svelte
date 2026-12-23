<script lang="ts">
  // Play/pause icon that swaps with a small turn.
  import Icon from './Icon.svelte';
  let { playing, size = 20 }: { playing: boolean; size?: number } = $props();
</script>

{#key playing}
  <span><Icon name={playing ? 'pause' : 'play'} {size} /></span>
{/key}

<style>
  span {
    display: grid;
    animation: swap 0.22s cubic-bezier(0.34, 1.56, 0.64, 1);
  }
  @keyframes swap {
    from {
      transform: scale(0.5) rotate(-30deg);
      opacity: 0;
    }
  }
</style>
