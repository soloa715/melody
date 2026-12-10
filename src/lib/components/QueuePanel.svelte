<script lang="ts">
  import { player } from '../player.svelte';
  import { menu, nav, trackMenu } from '../state.svelte';
  import { formatTime } from '../format';
  import Cover from './Cover.svelte';
  import Icon from './Icon.svelte';

  let dragFrom = $state<number | null>(null);
  let dragOver = $state<number | null>(null);

  function drop(i: number) {
    if (dragFrom !== null) player.move(dragFrom, i);
    dragFrom = dragOver = null;
  }
</script>

<aside class="queue">
  <header>
    <h2>Queue</h2>
    <button class="btn small" onclick={() => player.clearUpcoming()}>Clear upcoming</button>
    <button class="icon" aria-label="Close queue" onclick={() => (nav.queueOpen = false)}>
      <Icon name="close" size={18} />
    </button>
  </header>
  {#if !player.queue.length}
    <p class="empty">The queue is empty.</p>
  {/if}
  <ol>
    {#each player.queue as t, i (t.id + ':' + i)}
      <li
        class:current={i === player.index}
        class:played={i < player.index}
        class:over={dragOver === i}
        draggable="true"
        ondragstart={() => (dragFrom = i)}
        ondragover={(e) => (e.preventDefault(), (dragOver = i))}
        ondragleave={() => dragOver === i && (dragOver = null)}
        ondrop={() => drop(i)}
        ondragend={() => (dragFrom = dragOver = null)}
        ondblclick={() => player.jumpTo(i)}
        oncontextmenu={(e) =>
          menu.show(e, [
            { label: 'Play', action: () => player.jumpTo(i) },
            { label: 'Remove from queue', action: () => player.removeAt(i) },
            { separator: true, label: '' },
            ...trackMenu([t]).slice(2),
          ])}
      >
        <Cover art={t.art} seed={t.album} size="36px" radius="4px" />
        <button class="meta" onclick={() => player.jumpTo(i)}>
          <span class="title">{t.title}</span>
          <span class="artist">{t.artist}</span>
        </button>
        <span class="dur">{formatTime(t.duration)}</span>
        <button class="icon rm" aria-label="Remove" onclick={() => player.removeAt(i)}>
          <Icon name="close" size={14} />
        </button>
      </li>
    {/each}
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
  li {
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
  @media (max-width: 1000px) {
    .queue {
      position: absolute;
      right: 0;
      top: 0;
      bottom: 0;
      z-index: 15;
      box-shadow: -8px 0 32px rgb(0 0 0 / 0.4);
      max-width: 100%;
    }
  }
</style>
