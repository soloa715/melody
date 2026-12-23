<script lang="ts">
  // Says which other device the controls act on, with a way to bring the music here.
  import { deck } from '../deck.svelte';
  import { nav } from '../state.svelte';
  import { devices } from '../sync.svelte';
  import { ms, ui } from '../ui.svelte';
  import { slide } from 'svelte/transition';
  import Icon from './Icon.svelte';

  let p = $derived(deck.peer);
</script>

{#if p}
  <div class="on" class:compact={ui.compact} transition:slide={{ duration: ms(220) }}>
    <button class="where" onclick={() => (nav.devicesOpen = true)}>
      <Icon name="devices" size={14} />
      <span>{deck.playing || deck.buffering ? 'Playing' : 'Paused'} on <b>{p.name}</b></span>
    </button>
    <button class="here" onclick={() => devices.takeFrom(p.id, p.name)}>Play here</button>
  </div>
{/if}

<style>
  .on {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 14px;
    padding: 3px 16px;
    font-size: 12.5px;
    background: var(--accent);
    color: #14110a;
  }
  .where {
    display: flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
  }
  .where span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .here {
    flex: none;
    font-weight: 600;
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  .compact {
    justify-content: space-between;
    margin: 0 8px 5px;
    padding: 0 6px 0 12px;
    border-radius: 11px;
  }
  .compact button {
    padding: 7px 6px;
  }
</style>
