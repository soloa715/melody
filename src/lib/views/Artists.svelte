<script lang="ts">
  import { library, nav } from '../state.svelte';
  import { plural } from '../format';
  import Cover from '../components/Cover.svelte';
  import Empty from './Empty.svelte';

  let filter = $state('');
  let artists = $derived(
    filter.trim()
      ? library.artists.filter((a) => a.name.toLowerCase().includes(filter.trim().toLowerCase()))
      : library.artists,
  );
</script>

<div class="page">
  <header class="page-head">
    <div>
      <h1>Artists</h1>
      <p class="muted">{plural(artists.length, 'artist')}</p>
    </div>
    <div class="actions"><input class="filter" placeholder="Filter" bind:value={filter} /></div>
  </header>
  {#if !library.artists.length}
    <Empty />
  {:else}
    <div class="grid">
      {#each artists as a (a.name)}
        <button class="card center" onclick={() => nav.go({ name: 'artist', artist: a.name })}>
          <Cover art={a.art} seed={a.name} round />
          <span class="card-title">{a.name}</span>
          <span class="card-sub"
            >{plural(a.album_count, 'album')} · {plural(a.track_count, 'song')}</span
          >
        </button>
      {/each}
    </div>
  {/if}
</div>
