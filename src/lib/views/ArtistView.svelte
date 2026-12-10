<script lang="ts">
  import { api, type Track } from '../api';
  import { library, nav } from '../state.svelte';
  import Cover from '../components/Cover.svelte';
  import Collection from './Collection.svelte';

  let { artist }: { artist: string } = $props();
  let tracks = $state<Track[]>([]);

  $effect(() => {
    void library.version;
    api.getArtistTracks(artist).then((t) => (tracks = t));
  });
  let albums = $derived(
    library.albums.filter((a) => a.artist.toLowerCase() === artist.toLowerCase()),
  );
  let art = $derived(albums.find((a) => a.art)?.art ?? null);
</script>

<Collection kind="Artist" title={artist} {art} seed={artist} round {tracks} />
{#if albums.length}
  <div class="page albums">
    <h2>Albums</h2>
    <div class="grid">
      {#each albums as a (a.name)}
        <button
          class="card"
          onclick={() => nav.go({ name: 'album', album: a.name, artist: a.artist })}
        >
          <Cover art={a.art} seed={a.name} />
          <span class="card-title">{a.name}</span>
          <span class="card-sub">{a.year ?? ''}</span>
        </button>
      {/each}
    </div>
  </div>
{/if}

<style>
  .albums {
    padding-top: 0;
  }
</style>
