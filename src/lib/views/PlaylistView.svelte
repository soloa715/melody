<script lang="ts">
  import { api, type Track } from '../api';
  import { ask, library, nav, toast } from '../state.svelte';
  import Collection from './Collection.svelte';

  let { id }: { id: string } = $props();
  let tracks = $state<Track[]>([]);
  let playlist = $derived(library.playlists.find((p) => p.id === id));

  async function reload() {
    tracks = await api.getPlaylistTracks(id);
  }

  $effect(() => {
    void library.version;
    void id;
    reload();
  });

  async function save(next: Track[]) {
    await api.setPlaylistTracks(
      id,
      next.map((t) => t.id),
    );
    await library.refreshPlaylists();
  }

  function extraMenu(_picked: Track[], index: number) {
    return [
      {
        label: 'Move up',
        action: () => {
          if (index === 0) return;
          const n = tracks.slice();
          [n[index - 1], n[index]] = [n[index], n[index - 1]];
          save(n);
        },
      },
      {
        label: 'Move down',
        action: () => {
          if (index >= tracks.length - 1) return;
          const n = tracks.slice();
          [n[index + 1], n[index]] = [n[index], n[index + 1]];
          save(n);
        },
      },
      {
        label: 'Remove from playlist',
        danger: true,
        action: () => save(tracks.filter((_, i) => i !== index)),
      },
    ];
  }

  async function rename() {
    if (!playlist) return;
    const n = await ask('Rename playlist', 'Playlist name', playlist.name);
    if (n) {
      await api.renamePlaylist(id, n);
      await library.refreshPlaylists();
    }
  }

  async function remove() {
    if (!playlist) return;
    await api.deletePlaylist(id);
    await library.refreshPlaylists();
    toast(`Deleted ${playlist.name}`);
    nav.go({ name: 'home' });
  }
</script>

{#if playlist}
  <Collection
    kind="Playlist"
    title={playlist.name}
    art={tracks.find((t) => t.art)?.art ?? null}
    seed={playlist.name}
    {tracks}
    {extraMenu}
    empty="Right-click any song and choose Add to playlist."
  >
    {#snippet actions()}
      <button class="btn" onclick={rename}>Rename</button>
      <button class="btn danger" onclick={remove}>Delete</button>
    {/snippet}
  </Collection>
{:else}
  <div class="page"><p class="muted">This playlist no longer exists.</p></div>
{/if}
