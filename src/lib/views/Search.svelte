<script lang="ts">
  // One search for everything, like a streaming app: songs, artists and albums from the
  // music catalogue, then matches in your own library. Pressing play on a catalogue song
  // makes Melody find the best recording of it.
  import { untrack } from 'svelte';
  import { api, type Item, type SearchResults, type Track } from '../api';
  import { library, menu, nav, trackMenu } from '../state.svelte';
  import { deck } from '../deck.svelte';
  import { player } from '../player.svelte';
  import { downloads } from '../downloads.svelte';
  import { imports, playLink } from '../imports.svelte';
  import { saveAsPlaylist } from '../playlistActions';
  import { prefetch, ytdlp } from '../ytdlp.svelte';
  import { formatTime } from '../format';
  import { searches } from '../searches.svelte';
  import { ui } from '../ui.svelte';
  import Cover from '../components/Cover.svelte';
  import ItemGrid from '../components/ItemGrid.svelte';
  import Icon from '../components/Icon.svelte';
  import TrackList from '../components/TrackList.svelte';

  let { query }: { query: string } = $props();

  // A search is remembered once its results have been looked at for a moment.
  $effect(() => {
    if (!query.trim() || !(songs.length || local.length)) return;
    const q = query;
    const id = setTimeout(() => searches.add(q), 2000);
    return () => clearTimeout(id);
  });
  function again(q: string) {
    typed = q;
    nav.replace({ name: 'search', query: q });
  }

  let local = $state<Track[]>([]);
  let found = $state<SearchResults | null>(null);
  let loading = $state(false);
  let failed = $state(false);

  // A pasted link shows what's behind it: a song, an album or a whole playlist.
  let isLink = $derived(/^https?:\/\/\S+$/i.test(query.trim()));
  let linked = $state<Track[] | null>(null);
  let linkError = $state('');

  // Phones have no sidebar, so the page has its own search box.
  let typed = $state(untrack(() => query));
  let timer: ReturnType<typeof setTimeout>;
  function onType() {
    clearTimeout(timer);
    timer = setTimeout(() => nav.replace({ name: 'search', query: typed.trim() }), 300);
  }

  $effect(() => {
    const q = query;
    found = null;
    failed = false;
    linkError = '';
    local = [];
    linked = null;
    if (!q.trim()) {
      loading = false;
      return;
    }
    loading = true;
    if (isLink) {
      if (/open\.spotify\.com\//i.test(q) || !ytdlp.ready) {
        loading = false;
        return;
      }
      api
        .ytdlpOpen(q.trim())
        .then((r) => q === query && (linked = r))
        .catch((e) => q === query && (linkError = String(e)))
        .finally(() => q === query && (loading = false));
      return;
    }
    api.search(q).then((r) => {
      if (q === query) local = r;
    });
    api
      .catalogSearch(q)
      .then((r) => {
        if (q !== query) return;
        found = r;
        prefetch(r.tracks.slice(0, 2));
      })
      .catch(() => q === query && (failed = true))
      .finally(() => q === query && (loading = false));
  });

  const norm = (s: string) => s.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '');
  let songs = $derived(found?.tracks ?? []);
  let artists = $derived(found?.items.filter((i) => i.kind === 'artist') ?? []);
  let albums = $derived(found?.items.filter((i) => i.kind === 'album') ?? []);
  // The artist when the search is their name, otherwise the best song.
  let topArtist = $derived<Item | null>(artists.find((a) => norm(a.title) === norm(query)) ?? null);
  let top = $derived<Track | null>(topArtist ? null : (songs[0] ?? null));

  let q = $derived(query.toLowerCase());
  let localAlbums = $derived(
    !q.trim()
      ? []
      : library.albums
          .filter((a) => a.name.toLowerCase().includes(q) || a.artist.toLowerCase().includes(q))
          .slice(0, 8),
  );

  function openItem(i: Item) {
    nav.go({ name: 'item', source: i.source, kind: i.kind, id: i.id, title: i.title });
  }
</script>

<div class="page">
  {#if ui.compact}
    <header class="page-head"><h1>Search</h1></header>
  {/if}
  <label class="phone-search">
    <Icon name="search" size={18} />
    <input
      type="search"
      placeholder="What do you want to listen to?"
      bind:value={typed}
      oninput={onType}
    />
    {#if typed}
      <button class="icon small" aria-label="Clear" onclick={() => again('')}>
        <Icon name="close" size={18} />
      </button>
    {/if}
  </label>
  {#if !query.trim()}
    {#if searches.recent.length}
      <div class="recent-head">
        <h2>Recent searches</h2>
        <button class="btn small" onclick={() => searches.clear()}>Clear</button>
      </div>
      <div class="recent stagger">
        {#each searches.recent as r (r)}
          <div>
            <button class="again" onclick={() => again(r)}>
              <Icon name="search" size={18} /><span dir="auto">{r}</span>
            </button>
            <button class="icon" aria-label="Remove {r}" onclick={() => searches.remove(r)}>
              <Icon name="close" size={16} />
            </button>
          </div>
        {/each}
      </div>
    {:else}
      <p class="muted">Search for any song, artist or album.</p>
    {/if}
    {#if library.artists.length}
      <h2>Artists in your library</h2>
      <div class="grid small stagger">
        {#each [...library.artists]
          .sort((a, b) => b.track_count - a.track_count)
          .slice(0, 9) as a (a.name)}
          <button class="card center" onclick={() => nav.go({ name: 'artist', artist: a.name })}>
            <Cover art={a.art} seed={a.name} round />
            <span class="card-title" dir="auto">{a.name}</span>
          </button>
        {/each}
      </div>
    {/if}
  {/if}
  {#if loading && !found}
    <div class="wait" role="status" aria-label="Searching for {query}">
      {#each { length: 6 } as _, i}
        <div>
          <i class="skeleton" style:width="48px" style:height="48px"></i>
          <i class="skeleton" style:width="{64 - ((i * 17) % 30)}%" style:height="16px"></i>
        </div>
      {/each}
    </div>
  {/if}

  {#if isLink && !loading}
    {#if linked?.length}
      <h2>From this link</h2>
      <div class="link-actions">
        <button class="btn primary" onclick={() => player.playTracks(linked!)}>
          <Icon name="play" size={16} /> Play
        </button>
        <button class="btn" onclick={() => downloads.add(linked!)}>
          <Icon name="download" size={16} /> Download
        </button>
        {#if linked.length > 1}
          <button class="btn" onclick={() => saveAsPlaylist(linked!)}>
            <Icon name="playlist" size={16} /> Save as a playlist
          </button>
        {/if}
      </div>
      <TrackList tracks={linked} />
    {:else if /open\.spotify\.com\//i.test(query)}
      <p class="muted">This is a Spotify link. Import it to get its songs in Melody.</p>
      <button
        class="btn primary"
        disabled={imports.busy}
        onclick={() => imports.spotify(query.trim())}
      >
        <Icon name="import" size={16} />
        {imports.busy ? 'Importing…' : 'Import from Spotify'}
      </button>
    {:else}
      {#if linkError}<p class="muted">{linkError}</p>{/if}
      <button class="btn primary" onclick={() => playLink(query.trim())}>
        <Icon name="play" size={16} /> Try to play this link
      </button>
    {/if}
  {/if}

  {#if songs.length}
    <div class="top-row">
      <section class="top">
        <h2>Top result</h2>
        {#if topArtist}
          <button class="top-card" onclick={() => openItem(topArtist!)}>
            <div class="top-art round">
              <Cover art={topArtist.art} seed={topArtist.title} round />
            </div>
            <span class="top-title">{topArtist.title}</span>
            <span class="muted">Artist</span>
          </button>
        {:else if top}
          <div class="top-card">
            <div class="top-art"><Cover art={top.art} seed={top.album || top.title} /></div>
            <span class="top-title">{top.title}</span>
            <span class="muted">Song · {top.artist}</span>
            <button
              class="play-fab"
              aria-label="Play {top.title}"
              onclick={() => player.playSong(songs, 0)}
            >
              <Icon name="play" size={22} />
            </button>
          </div>
        {/if}
      </section>
      <section class="songs">
        <h2>Songs</h2>
        {#each songs.slice(0, 5) as t, i (t.id)}
          <button
            class="song"
            class:now={deck.current?.id === t.id}
            onclick={() => player.playSong(songs, i)}
            onmouseenter={() => prefetch([t])}
            oncontextmenu={(e) => menu.show(e, trackMenu([t]), t)}
          >
            <div class="song-art"><Cover art={t.art} seed={t.album || t.title} radius="4px" /></div>
            <span class="song-text">
              <span class="song-title">{t.title}</span>
              <span class="muted">{t.artist}</span>
            </span>
            <span class="muted time">{formatTime(t.duration)}</span>
          </button>
        {/each}
      </section>
    </div>
  {/if}

  {#if artists.length}
    <h2>Artists</h2>
    <ItemGrid items={artists} small />
  {/if}

  {#if albums.length}
    <h2>Albums</h2>
    <ItemGrid items={albums} small />
  {/if}

  {#if songs.length > 5}
    <h2>More songs</h2>
    <TrackList tracks={songs.slice(5)} alone />
  {/if}

  {#if local.length || localAlbums.length}
    <h2>In your library</h2>
    {#if localAlbums.length}
      <div class="grid small">
        {#each localAlbums as a (a.name + a.artist)}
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
    {#if local.length}<TrackList tracks={local} alone />{/if}
  {/if}

  {#if query.trim() && !isLink && !loading && !songs.length && !local.length}
    <p class="muted">
      {failed
        ? "Couldn't reach the music catalogue. Check your internet connection."
        : `Nothing found for “${query}”.`}
    </p>
  {/if}
</div>

<style>
  .link-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-bottom: 14px;
  }
  .phone-search {
    display: none;
  }
  @media (max-width: 700px) {
    .phone-search {
      display: flex;
      align-items: center;
      gap: 10px;
      background: var(--card);
      border: 1px solid var(--border);
      border-radius: 14px;
      padding: 12px 14px;
      margin-bottom: 18px;
    }
    .phone-search input {
      flex: 1;
      background: none;
      border: none;
      outline: none;
      font-size: 1rem;
      color: inherit;
      padding: 0;
    }
  }
  .phone-search {
    transition: border-color 0.2s;
  }
  .phone-search:focus-within {
    border-color: var(--accent);
  }
  .recent-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .recent > div {
    display: flex;
    align-items: center;
  }
  .again {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 11px 0;
    text-align: left;
    color: var(--muted);
  }
  .again span {
    color: var(--fg);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .wait {
    display: flex;
    flex-direction: column;
    gap: 14px;
    margin-top: 18px;
  }
  .wait div {
    display: flex;
    align-items: center;
    gap: 13px;
  }
  .top-row {
    display: grid;
    grid-template-columns: minmax(240px, 2fr) 3fr;
    gap: 24px;
    margin-bottom: 8px;
  }
  @media (max-width: 860px) {
    .top-row {
      grid-template-columns: 1fr;
    }
  }
  .top-card {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    width: 100%;
    padding: 20px;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--card);
    text-align: left;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }
  .top-card:hover {
    background: var(--raised);
  }
  .top-art {
    width: 104px;
    margin-bottom: 10px;
  }
  .top-title {
    font-family: var(--font-display);
    font-size: 28px;
    font-weight: 700;
    line-height: 1.15;
    overflow-wrap: anywhere;
  }
  .play-fab {
    position: absolute;
    right: 18px;
    bottom: 18px;
    width: 52px;
    height: 52px;
    border-radius: 50%;
    border: 0;
    display: grid;
    place-items: center;
    background: var(--accent);
    color: var(--on-accent);
    cursor: pointer;
  }
  .play-fab:hover {
    filter: brightness(1.08);
  }
  .songs {
    min-width: 0;
  }
  .song {
    display: grid;
    grid-template-columns: 44px 1fr auto;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 6px 8px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .song:hover {
    background: var(--raised);
  }
  .song.now .song-title {
    color: var(--accent);
  }
  .song-art {
    width: 44px;
  }
  .song-text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .song-text > span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .song-title {
    font-weight: 600;
  }
  .time {
    font-variant-numeric: tabular-nums;
  }
</style>
