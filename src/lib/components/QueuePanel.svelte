<script lang="ts">
  import { untrack } from 'svelte';
  import { deck } from '../deck.svelte';
  import { player } from '../player.svelte';
  import { menu, nav, toast, trackMenu } from '../state.svelte';
  import { formatTime, plural } from '../format';
  import { saveAsPlaylist } from '../playlistActions';
  import Cover from './Cover.svelte';
  import Icon from './Icon.svelte';
  import { RowWindow } from '../rows.svelte';

  import { drag, haptic, ui, type DragInfo } from '../ui.svelte';

  // Phones: hold the handle and move the song up or down.
  let lift = $state<{ i: number; dy: number } | null>(null);
  const rowH = 56;
  const rows = new RowWindow(
    () => deck.queue.length,
    () => rowH,
    untrack(() => deck.index),
  );
  let liftTo = $derived(
    lift ? Math.max(0, Math.min(deck.queue.length - 1, lift.i + Math.round(lift.dy / rowH))) : -1,
  );
  function liftMove(d: DragInfo, i: number) {
    if (!lift) haptic();
    lift = { i, dy: d.dy };
  }
  function liftEnd(done: boolean) {
    if (lift && done && liftTo !== lift.i) deck.move(lift.i, liftTo);
    lift = null;
  }
  /** How far a row makes way for the one being moved. */
  function shift(i: number): number {
    if (!lift) return 0;
    if (i === lift.i) return lift.dy;
    if (i > lift.i && i <= liftTo) return -rowH;
    if (i < lift.i && i >= liftTo) return rowH;
    return 0;
  }

  // Open on the song that's playing.
  let list: HTMLOListElement | undefined = $state();
  $effect(() => {
    if (list) list.scrollTop = Math.max(0, untrack(() => deck.index) * rowH - rowH);
  });

  function clear() {
    const gone = deck.clearUpcoming();
    if (!gone.length) return;
    const now = player.current;
    toast(`Cleared ${plural(gone.length, 'song')} from the queue`, 'info', () => {
      // Nothing to go back to when other music was started since.
      if (player.current && player.queue.includes(now!)) player.restoreUpcoming(gone);
    });
  }

  let dragFrom = $state<number | null>(null);
  let dragOver = $state<number | null>(null);

  function drop(i: number) {
    if (dragFrom !== null) deck.move(dragFrom, i);
    dragFrom = dragOver = null;
  }
</script>

<aside class="queue" class:compact={ui.compact}>
  <header>
    <h2>Queue</h2>
    {#if deck.queue.length}
      <button
        class="icon"
        title="Save the queue as a playlist"
        aria-label="Save the queue as a playlist"
        onclick={() => saveAsPlaylist(deck.queue)}
      >
        <Icon name="playlist" size={18} />
      </button>
    {/if}
    <button class="btn small" onclick={clear}>Clear upcoming</button>
    <button class="icon" aria-label="Close queue" onclick={() => (nav.queueOpen = false)}>
      <Icon name="close" size={18} />
    </button>
  </header>
  {#if !deck.queue.length}
    <p class="empty">The queue is empty.</p>
  {/if}
  <ol bind:this={list} class:lifting={lift !== null} use:rows.attach>
    <li class="space" aria-hidden="true" style:height="{rows.before}px"></li>
    {#each deck.queue.slice(rows.start, rows.end) as t, n (t.id + ':' + (rows.start + n))}
      {@const i = rows.start + n}
      <li
        class:current={i === deck.index}
        class:played={i < deck.index}
        class:over={dragOver === i}
        class:lifted={lift?.i === i}
        style:transform={lift ? `translateY(${shift(i)}px)` : null}
        draggable={!ui.compact}
        ondragstart={() => (dragFrom = i)}
        ondragover={(e) => (e.preventDefault(), (dragOver = i))}
        ondragleave={() => dragOver === i && (dragOver = null)}
        ondrop={() => drop(i)}
        ondragend={() => (dragFrom = dragOver = null)}
        ondblclick={() => deck.jumpTo(i)}
        oncontextmenu={(e) =>
          menu.show(
            e,
            [
              { label: 'Play', action: () => deck.jumpTo(i) },
              { label: 'Remove from queue', action: () => deck.removeAt(i) },
              { separator: true, label: '' },
              ...trackMenu([t]).slice(2),
            ],
            t,
          )}
      >
        <Cover art={t.art} seed={t.album} size="36px" radius="4px" />
        <button class="meta" onclick={() => deck.jumpTo(i)}>
          <span class="title">{t.title}</span>
          <span class="artist">{t.artist}</span>
        </button>
        <span class="dur">{formatTime(t.duration)}</span>
        <button class="icon rm" aria-label="Remove" onclick={() => deck.removeAt(i)}>
          <Icon name="close" size={ui.compact ? 18 : 14} />
        </button>
        {#if ui.compact}
          <span
            class="handle"
            aria-hidden="true"
            use:drag={{ axis: 'y', move: (d) => liftMove(d, i), end: (_, done) => liftEnd(done) }}
          >
            <Icon name="grip" size={20} />
          </span>
        {/if}
      </li>
    {/each}
    <li class="space" aria-hidden="true" style:height="{rows.after}px"></li>
  </ol>
</aside>

<style>
  .queue {
    width: 340px;
    border-left: 1px solid var(--border);
    background: var(--side);
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 14px 12px 8px 16px;
  }
  h2 {
    flex: 1;
    margin: 0;
    font-size: 1.1em;
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0 8px 16px;
    overflow-y: auto;
    flex: 1;
  }
  li.space {
    display: block;
    padding: 0;
    border: 0;
  }
  li {
    box-sizing: border-box;
    height: 56px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 8px;
    border-radius: 6px;
    border-top: 2px solid transparent;
  }
  li:hover {
    background: var(--hover);
  }
  li.over {
    border-top-color: var(--accent);
  }
  li.played {
    opacity: 0.5;
  }
  li.current .title {
    color: var(--accent);
  }
  .meta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    text-align: left;
  }
  .title,
  .artist {
    max-width: 100%;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .artist,
  .dur {
    color: var(--muted);
    font-size: 0.82em;
  }
  .rm {
    opacity: 0;
  }
  li:hover .rm {
    opacity: 1;
  }
  .empty {
    color: var(--muted);
    padding: 0 16px;
  }
  .compact {
    width: 100%;
    flex: 1;
    border: 0;
    background: none;
  }
  .compact h2 {
    font-size: 21px;
  }
  .compact header {
    padding: 0 12px 8px 20px;
  }
  .compact li {
    padding: 0 4px 0 12px;
  }
  .compact .dur {
    display: none;
  }
  .compact .rm {
    opacity: 1;
  }
  .lifting li {
    transition: transform 0.2s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .lifting .lifted {
    transition: none;
    position: relative;
    z-index: 1;
    opacity: 1;
    background: var(--selected);
  }
  .handle {
    padding: 10px;
    color: var(--muted);
  }
  @media (max-width: 1000px) {
    .queue:not(.compact) {
      position: absolute;
      right: 0;
      top: 0;
      bottom: 0;
      z-index: 15;
      border: 1px solid var(--border);
      max-width: 100%;
    }
  }
</style>
