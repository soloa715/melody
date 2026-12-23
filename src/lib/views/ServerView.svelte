<script lang="ts">
  import { api, type Item, type SearchResults } from '../api';
  import { library, nav, toast } from '../state.svelte';
  import { Loader } from '../loader.svelte';
  import ItemGrid from '../components/ItemGrid.svelte';
  import TrackList from '../components/TrackList.svelte';
  import Status from '../components/Status.svelte';
  import Icon from '../components/Icon.svelte';
  import ItemPage from './ItemPage.svelte';

  let { id }: { id: string } = $props();
  let server = $derived(library.servers.find((s) => s.id === id));

  type Tab = 'newest' | 'recent' | 'frequent' | 'random' | 'artists' | 'playlists';
  const TABS: [Tab, string][] = [
    ['newest', 'Recently added'],
    ['recent', 'Recently played'],
    ['frequent', 'Most played'],
    ['random', 'Random'],
    ['artists', 'Artists'],
    ['playlists', 'Playlists'],
  ];
  const KIND: Record<string, string> = {
    subsonic: 'Subsonic / Navidrome',
    jellyfin: 'Jellyfin',
    plex: 'Plex',
    webdav: 'Shared folder',
  };
  let tab = $state<Tab>('newest');
  let query = $state('');
  const list = new Loader<Item[]>();
  const found = new Loader<SearchResults>();
  let timer: ReturnType<typeof setTimeout>;

  function load() {
    const t = tab;
    list.run(() =>
      t === 'artists'
        ? api.serverArtists(id)
        : t === 'playlists'
          ? api.serverPlaylists(id)
          : api.serverAlbums(id, t),
    );
  }
  if (library.servers.find((s) => s.id === id)?.kind !== 'webdav') load();

  function typed() {
    clearTimeout(timer);
    timer = setTimeout(() => {
      const q = query.trim();
      if (q) found.run(() => api.serverSearch(id, q));
    }, 350);
  }

  async function remove() {
    if (!server) return;
    await api.removeServer(id);
    await library.refresh();
    toast(`Disconnected ${server.name}`);
    nav.go({ name: 'home' });
  }
</script>

{#if server?.kind === 'webdav'}
  <ItemPage source={id} kind="folder" id="" title={server.name} />
  <div class="page">
    <p class="muted">{server.username} · {server.url}</p>
    <button class="btn danger" onclick={remove}>Disconnect</button>
  </div>
{:else if server}
  <div class="page">
    <header class="page-head">
      <div>
        <h1>{server.name}</h1>
        <p class="muted">
          {KIND[server.kind] ?? server.kind} · {server.username} · {server.url}
        </p>
      </div>
      <div class="actions">
        <label class="searchbox">
          <Icon name="search" size={16} />
          <input placeholder="Search this server" bind:value={query} oninput={typed} />
        </label>
        <button
          class="btn"
          onclick={() =>
            nav.go({ name: 'item', source: id, kind: 'random', id: 'random', title: 'Random mix' })}
        >
          <Icon name="shuffle" size={16} /> Random mix
        </button>
        <button
          class="btn"
          onclick={() =>
            nav.go({
              name: 'item',
              source: id,
              kind: 'starred',
              id: 'starred',
              title: 'Favorites',
            })}
        >
          <Icon name="heart" size={16} /> Server favorites
        </button>
        <button class="btn danger" onclick={remove}>Disconnect</button>
      </div>
    </header>

    {#if query.trim()}
      <Status
        loading={found.loading}
        error={found.error}
        empty={!!found.data && !found.data.tracks.length && !found.data.items.length}
      />
      {#if found.data && !found.loading}
        {#if found.data.items.length}<ItemGrid items={found.data.items} small />{/if}
        {#if found.data.tracks.length}
          <h2>Songs</h2>
          <TrackList tracks={found.data.tracks} alone />
        {/if}
      {/if}
    {:else}
      <div class="chips">
        {#each TABS as [t, label]}
          <button class="chip" class:on={tab === t} onclick={() => ((tab = t), load())}
            >{label}</button
          >
        {/each}
      </div>
      <Status
        loading={list.loading}
        error={list.error}
        empty={!!list.data && !list.data.length}
        retry={load}
      />
      {#if list.data && !list.loading}
        <ItemGrid items={list.data} />
      {/if}
    {/if}
  </div>
{:else}
  <div class="page"><p class="muted">This server is no longer connected.</p></div>
{/if}
