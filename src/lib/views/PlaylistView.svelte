<script lang="ts">
  import { api, isPhone, type Track } from '../api';
  import { ask, library, nav, toast } from '../state.svelte';
  import Collection from './Collection.svelte';
  import { imports } from '../imports.svelte';
  import { looks } from '../looks.svelte';
  import { deletePlaylist, ownCover } from '../playlistActions';
  import { ago, plural } from '../format';
  import Icon from '../components/Icon.svelte';

  let { id }: { id: string } = $props();
  let tracks = $state<Track[]>([]);
  let playlist = $derived(library.playlists.find((p) => p.id === id));
  let link = $derived(imports.linkOf(id));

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
        action: async () => {
          const before = tracks;
          await save(tracks.filter((_, i) => i !== index));
          toast(`Removed "${before[index].title}"`, 'info', () => save(before));
        },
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
</script>

{#if playlist}
  <Collection
    kind="Playlist"
    title={playlist.name}
    art={looks.of(id).cover ?? tracks.find((t) => t.art)?.art ?? null}
    onCover={() => ownCover(id)}
    seed={playlist.name}
    {tracks}
    {extraMenu}
    keepId={id}
    empty={isPhone
      ? 'Hold any song and choose Add to playlist.'
      : 'Right-click any song and choose Add to playlist.'}
  >
    {#snippet actions()}
      {#if link}
        <button
          class="btn"
          disabled={!!imports.syncing}
          title="Last looked {ago(
            link.checked,
          )}. Songs added, removed or moved on Spotify change here too."
          onclick={() => imports.sync(id)}
        >
          <Icon name="refresh" size={14} />
          {imports.syncing ? 'Syncing…' : 'Sync with Spotify'}
        </button>
        <button class="btn" onclick={() => imports.unlink(id)}>Stop syncing</button>
      {/if}
      <button class="btn" onclick={rename}>Rename</button>
      <button class="btn danger" onclick={() => deletePlaylist(id, playlist.name)}>Delete</button>
    {/snippet}
  </Collection>
  {#if link && (link.error || link.partial)}
    <p class="note">
      {#if link.error}
        The last Spotify sync didn't work: {link.error}
      {:else}
        Spotify shows only the first 100 songs without a sign-in.
        <button class="linkish" onclick={() => nav.go({ name: 'spotify' })}
          >Sign in to Spotify</button
        >
        to sync the whole list.
      {/if}
    </p>
  {/if}
  {#if imports.missing[id]?.length}
    <details class="missing">
      <summary>Not found: {plural(imports.missing[id].length, 'song')} from the import</summary>
      <p class="muted">
        Add them to your library or connect a server that has them, then import the playlist again.
      </p>
      <ul>
        {#each imports.missing[id] as m}<li>{m}</li>{/each}
      </ul>
    </details>
  {/if}
{:else}
  <div class="page"><p class="muted">This playlist no longer exists.</p></div>
{/if}

<style>
  .note {
    margin: 0 32px 24px;
    color: var(--muted);
  }
  .linkish {
    color: var(--accent-text);
    text-decoration: underline;
  }
  .missing {
    margin: 0 32px 32px;
    color: var(--muted);
  }
  .missing ul {
    columns: 2;
    font-size: 0.9em;
  }
</style>
