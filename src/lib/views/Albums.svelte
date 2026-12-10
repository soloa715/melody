<script lang="ts">
  import { library, nav } from '../state.svelte';
  import { plural } from '../format';
  import Cover from '../components/Cover.svelte';
  import Empty from './Empty.svelte';

  let filter = $state('');
  let albums = $derived(
    filter.trim()
      ? library.albums.filter((a) =>
          `${a.name} ${a.artist}`.toLowerCase().includes(filter.trim().toLowerCase()),
        )
      : library.albums,
  );
</script>

<div class="page">
  <header class="page-head">
    <div>
      <h1>Albums</h1>
      <p class="muted">{plural(albums.length, 'album')}</p>
    </div>
    <div class="actions"><input class="filter" placeholder="Filter" bind:value={filter} /></div>
  </header>
  {#if !library.albums.length}
    <Empty />
  {:else}
    <div class="grid">
      {#each albums as a (a.name + '\u0000' + a.artist)}
        <button
          class="card"
          onclick={() => nav.go({ name: 'album', album: a.name, artist: a.artist })}
        >
          <Cover art={a.art} seed={a.name} />
          <span class="card-title">{a.name}</span>
          <span class="card-sub">{a.artist}{a.year ? ` · ${a.year}` : ''}</span>
        </button>
      {/each}
    </div>
  {/if}
</div>
