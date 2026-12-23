<script lang="ts">
  // A panel that slides up from the bottom on phones. Drag the top down to close it.
  import type { Snippet } from 'svelte';
  import { fade, fly } from 'svelte/transition';
  import { cubicOut } from 'svelte/easing';
  import { drag, ms, type DragInfo } from '../ui.svelte';

  let {
    onclose,
    label,
    tall = false,
    children,
  }: { onclose: () => void; label: string; tall?: boolean; children: Snippet } = $props();

  let dy = $state(0);
  let dragging = $state(false);
  function move(d: DragInfo) {
    dragging = true;
    dy = Math.max(0, d.dy);
  }
  function end(d: DragInfo, done: boolean) {
    dragging = false;
    if (done && (d.dy > 110 || d.vy > 0.5)) onclose();
    else dy = 0;
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="scrim" transition:fade={{ duration: ms(200) }} onclick={onclose}></div>
<!-- svelte-ignore a11y_click_events_have_key_events -->
<div
  class="sheet"
  class:tall
  role="dialog"
  aria-label={label}
  tabindex="-1"
  onclick={(e) => e.stopPropagation()}
  transition:fly={{ y: 500, duration: ms(320), easing: cubicOut, opacity: 1 }}
>
  <div class="panel" class:dragging style:transform={dy ? `translateY(${dy}px)` : null}>
    <div class="grab" use:drag={{ axis: 'y', move, end }}><i></i></div>
    <div class="body">{@render children()}</div>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.55);
    z-index: 60;
  }
  .sheet {
    position: fixed;
    left: 0;
    right: 0;
    bottom: 0;
    z-index: 61;
    outline: none;
    display: flex;
    justify-content: center;
    pointer-events: none;
  }
  .panel {
    pointer-events: auto;
    width: 100%;
    max-width: 640px;
    max-height: 86dvh;
    display: flex;
    flex-direction: column;
    background: var(--card);
    border: 1px solid var(--border);
    border-bottom: 0;
    border-radius: 24px 24px 0 0;
    transition: transform 0.28s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .panel.dragging {
    transition: none;
  }
  .tall .panel {
    height: 86dvh;
  }
  .grab {
    display: grid;
    place-items: center;
    height: 28px;
    flex: none;
    cursor: grab;
  }
  .grab i {
    width: 40px;
    height: 4px;
    border-radius: 2px;
    background: var(--track);
  }
  .body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    display: flex;
    flex-direction: column;
    padding-bottom: calc(12px + env(safe-area-inset-bottom));
  }
</style>
