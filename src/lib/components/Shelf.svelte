<script lang="ts">
  // A row of cards that scrolls sideways. On computers the cards grow so that whole ones
  // fill the width, and arrows scroll the row for a mouse without a sideways wheel.
  import type { Snippet } from 'svelte';
  import { fitCards } from '../fit';
  import { ui } from '../ui.svelte';
  import Icon from './Icon.svelte';

  let { label, count, children }: { label: string; count: number; children: Snippet } = $props();

  const GAP = 16;
  const EDGE = 10;
  let box: HTMLDivElement | undefined = $state();
  let width = $state(0);
  let at = $state(0);

  let card = $derived(ui.compact || !width ? 0 : fitCards(width - 2 * EDGE, count, GAP));
  let end = $derived(count * (card + GAP) - GAP + 2 * EDGE - width);
  let arrows = $derived(card > 0 && end > EDGE + 4);

  function turn(by: 1 | -1) {
    const step = Math.max(1, Math.floor((width - 2 * EDGE + GAP) / (card + GAP))) * (card + GAP);
    box?.scrollBy({ left: by * step, behavior: ui.motion ? 'smooth' : 'auto' });
  }
</script>

<div class="top">
  <h2>{label}</h2>
  {#if arrows}
    <span class="arrows">
      <button
        class="icon"
        aria-label="{label}: back"
        title="Back"
        disabled={at < 4}
        onclick={() => turn(-1)}
      >
        <span class="left"><Icon name="down" size={18} /></span>
      </button>
      <button
        class="icon"
        aria-label="{label}: more"
        title="More"
        disabled={at > end - EDGE - 4}
        onclick={() => turn(1)}
      >
        <span class="right"><Icon name="down" size={18} /></span>
      </button>
    </span>
  {/if}
</div>
<div
  class="shelf stagger"
  bind:this={box}
  bind:clientWidth={width}
  onscroll={() => (at = box?.scrollLeft ?? 0)}
  style:grid-auto-columns={card ? `${card}px` : null}
>
  {@render children()}
</div>

<style>
  .top {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
  }
  .arrows {
    display: flex;
    gap: 6px;
    margin-bottom: 9px;
  }
  .arrows .icon {
    background: var(--raised);
    color: var(--fg);
  }
  .arrows .icon:disabled {
    opacity: 0.35;
  }
  .arrows span {
    display: grid;
  }
  .left {
    transform: rotate(90deg);
  }
  .right {
    transform: rotate(-90deg);
  }
  .shelf {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: 170px;
    justify-content: start;
    gap: 16px;
    /* Room for the cards' hover background, which the scroll box would cut off. */
    padding: 10px;
    margin: -10px;
    overflow: auto hidden;
    scroll-snap-type: x proximity;
    scroll-padding: 10px;
    scrollbar-width: none;
  }
  .shelf::-webkit-scrollbar {
    display: none;
  }
  .shelf :global(.card) {
    scroll-snap-align: start;
    content-visibility: visible;
  }
  @media (max-width: 700px) {
    .shelf {
      grid-auto-columns: 144px;
      gap: 14px;
      padding: 10px 16px;
      margin: -10px -16px;
      scroll-padding: 16px;
    }
  }
</style>
