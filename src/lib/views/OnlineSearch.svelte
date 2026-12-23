<script lang="ts">
  // Search YouTube, YouTube Music or SoundCloud, or open any link, through yt-dlp.
  // Songs play in Melody's own player and join the normal queue.
  import { api, type Track, type YtdlpSite } from '../api';
  import { Loader } from '../loader.svelte';
  import { player } from '../player.svelte';
  import { saveToLibrary, ytdlp } from '../ytdlp.svelte';
  import TrackList from '../components/TrackList.svelte';
  import Status from '../components/Status.svelte';
  import Icon from '../components/Icon.svelte';

  let { site: initial = 'youtube' }: { site?: YtdlpSite } = $props();

  const SITES: { id: YtdlpSite; label: string }[] = [
    { id: 'youtube', label: 'YouTube' },
    { id: 'music', label: 'YouTube Music' },
    { id: 'soundcloud', label: 'SoundCloud' },
  ];
  const RECENT_KEY = 'melody.onlineSearches';

  // svelte-ignore state_referenced_locally
  let site = $state<YtdlpSite>(initial);
  let query = $state('');
  let title = $state('');
  const list = new Loader<Track[]>();
  let recent = $state<string[]>(
    (() => {
      try {
        return JSON.parse(localStorage.getItem(RECENT_KEY) ?? '[]') as string[];
      } catch {
        return [];
      }
    })(),
  );

  const isLink = (q: string) => /^https?:\/\//i.test(q);

  /** A link opens a playlist or album, which keeps its order. */
  let fromLink = $state(false);

  function remember(q: string) {
    recent = [q, ...recent.filter((r) => r !== q)].slice(0, 12);
    localStorage.setItem(RECENT_KEY, JSON.stringify(recent));
  }

  function run(q = query.trim()) {
    if (!q) return;
    query = q;
    if (isLink(q)) {
      fromLink = true;
      title = 'From your link';
      list.run(() => api.ytdlpOpen(q));
      return;
    }
    remember(q);
    fromLink = false;
    const name = SITES.find((s) => s.id === site)?.label ?? '';
    title = `${name} results for "${q}"`;
    list.run(() => api.ytdlpSearch(site, q));
  }

  function pick(s: YtdlpSite) {
    site = s;
    if (query.trim() && !isLink(query.trim())) run();
  }

  function submit(e: SubmitEvent) {
    e.preventDefault();
    run();
  }

  const saving = $derived(
    !!list.data?.length && list.data.every((t) => ytdlp.saving.includes(t.uri)),
  );
</script>

<div class="page">
  <header class="page-head">
    <div>
      <h1>{site === 'soundcloud' ? 'SoundCloud' : 'YouTube & more'}</h1>
      <p class="muted">
        Search, or paste a link from YouTube, SoundCloud, Bandcamp, Mixcloud and hundreds of other
        sites. Songs play in Melody's own player.
      </p>
    </div>
  </header>

  <form class="bar" onsubmit={submit}>
    <label class="searchbox grow">
      <Icon name={isLink(query) ? 'link' : 'search'} size={16} />
      <input
        placeholder={site === 'soundcloud'
          ? 'Search SoundCloud or paste a link'
          : 'Search songs or paste any link'}
        bind:value={query}
        aria-label="Search or link"
      />
    </label>
    <button class="btn primary" type="submit" disabled={!query.trim()}>
      {isLink(query) ? 'Open' : 'Search'}
    </button>
  </form>

  <div class="chips">
    {#each SITES as s (s.id)}
      <button class="chip" class:on={site === s.id} onclick={() => pick(s.id)}>{s.label}</button>
    {/each}
  </div>

  {#if !list.data && !list.loading && !list.error}
    {#if recent.length}
      <h2>Recent searches</h2>
      <div class="chips">
        {#each recent as r (r)}
          <button class="chip" onclick={() => run(r)}>{r}</button>
        {/each}
      </div>
    {:else}
      <p class="muted">Try an artist, a song, or a playlist link.</p>
    {/if}
  {/if}

  <Status
    loading={list.loading}
    error={list.error}
    empty={!!list.data && !list.data.length}
    retry={() => run()}
  />
  {#if list.data?.length && !list.loading}
    <div class="results-head">
      <h2>{title}</h2>
      <button class="btn" onclick={() => player.playTracks(list.data ?? [], 0)}>
        <Icon name="play" size={14} /> Play all
      </button>
      <button class="btn" onclick={() => player.addToQueue(list.data ?? [])}>Add to queue</button>
      <button
        class="btn"
        disabled={saving}
        onclick={() => saveToLibrary(list.data ?? [])}
        title="Save these songs as audio files in your library"
      >
        <Icon name="import" size={14} />
        {saving ? 'Saving…' : 'Save all'}
      </button>
    </div>
    <TrackList tracks={list.data} showAlbum={site !== 'youtube'} alone={!fromLink} />
  {/if}
</div>

<style>
  .bar {
    display: flex;
    gap: 8px;
    max-width: 680px;
    margin-bottom: 12px;
  }
  .grow {
    flex: 1;
  }
  .grow input {
    flex: 1;
    padding: 10px 0;
    background: none;
    border: none;
    color: var(--fg);
  }
  .results-head {
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
    margin: 18px 0 8px;
  }
  .results-head h2 {
    margin: 0 auto 0 0;
  }
  .results-head .btn {
    display: inline-flex;
    gap: 6px;
    align-items: center;
  }
</style>
