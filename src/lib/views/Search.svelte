<script lang="ts">
  import { api, type Track } from '../api';
  import { library, nav } from '../state.svelte';
  import Cover from '../components/Cover.svelte';
  import TrackList from '../components/TrackList.svelte';

  let { query }: { query: string } = $props();
  let tracks = $state<Track[]>([]);

  $effect(() => {
    const q = query;
    api.search(q).then((r) => {
      if (q === query) tracks = r;
    });
  });

  let q = $derived(query.toLowerCase());
  let albums = $derived(
    library.albums
      .filter((a) => a.name.toLowerCase().includes(q) || a.artist.toLowerCase().includes(q))
      .slice(0, 12),
  );
  let artists = $derived(
    library.artists.filter((a) => a.name.toLowerCase().includes(q)).slice(0, 12),
  );
</script>

<div class="page">
  <header class="page-head"><h1>Results for “{query}”</h1></header>
  {#if artists.length}
    <h2>Artists</h2>
    <div class="grid small">
      {#each artists as a (a.name)}
        <button class="card center" onclick={() => nav.go({ name: 'artist', artist: a.name })}>
          <Cover art={a.art} seed={a.name} round />
          <span class="card-title">{a.name}</span>
        </button>
      {/each}
    </div>
  {/if}
  {#if albums.length}
    <h2>Albums</h2>
    <div class="grid small">
      {#each albums as a (a.name + a.artist)}
        <button
          class="card"
          onclick={() => nav.go({ name: 'album', album: a.name, artist: a.artist })}
        >
          <Cover art={a.art} seed={a.name} />
          <span class="card-title">{a.name}</span>
          <span class="card-sub">{a.artist}</span>
        </button>
      {/each}
    </div>
  {/if}
  <h2>Songs</h2>
  {#if tracks.length}
    <TrackList {tracks} />
  {:else}
    <p class="muted">No songs match.</p>
  {/if}
</div>
