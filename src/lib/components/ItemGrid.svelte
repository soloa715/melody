<script lang="ts">
  import type { Item } from '../api';
  import { nav } from '../state.svelte';
  import Cover from './Cover.svelte';

  let { items, small = false }: { items: Item[]; small?: boolean } = $props();

  function open(i: Item) {
    nav.go({ name: 'item', source: i.source, kind: i.kind, id: i.id, title: i.title });
  }
</script>

<div class="grid" class:small>
  {#each items as i (i.source + i.kind + i.id)}
    <button class="card" class:center={i.kind === 'artist'} onclick={() => open(i)}>
      <Cover art={i.art} seed={i.title} round={i.kind === 'artist'} />
      <span class="card-title">{i.title}</span>
      {#if i.subtitle}<span class="card-sub">{i.subtitle}</span>{/if}
    </button>
  {/each}
</div>
