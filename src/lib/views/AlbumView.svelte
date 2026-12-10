<script lang="ts">
  import { api, type Track } from '../api';
  import { library, nav } from '../state.svelte';
  import Collection from './Collection.svelte';

  let { album, artist }: { album: string; artist: string } = $props();
  let tracks = $state<Track[]>([]);

  $effect(() => {
    void library.version;
    api.getAlbumTracks(album, artist).then((t) => (tracks = t));
  });
  let year = $derived(tracks.find((t) => t.year)?.year);
  let art = $derived(tracks.find((t) => t.art)?.art ?? null);
</script>

<Collection
  kind="Album"
  title={album}
  subtitle={[artist, year].filter(Boolean).join(' · ')}
  {art}
  seed={album}
  {tracks}
  numbered
  showAlbum={false}
>
  {#snippet actions()}
    <button class="btn" onclick={() => nav.go({ name: 'artist', artist })}>View artist</button>
  {/snippet}
</Collection>
