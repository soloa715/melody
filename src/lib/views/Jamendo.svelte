<script lang="ts">
  import { api, type SearchResults, type Track } from '../api';
  import { toast } from '../state.svelte';
  import { Loader } from '../loader.svelte';
  import TrackList from '../components/TrackList.svelte';
  import ItemGrid from '../components/ItemGrid.svelte';
  import Status from '../components/Status.svelte';
  import Icon from '../components/Icon.svelte';

  const TAGS = [
    '',
    'electronic',
    'rock',
    'pop',
    'hiphop',
    'jazz',
    'classical',
    'ambient',
    'lounge',
    'acoustic',
    'metal',
    'world',
    'soundtrack',
    'relaxation',
  ];
  let tag = $state('');
  let order = $state('popularity_week');
  let query = $state('');
  let key = $state<string | null>(null);
  let keyInput = $state('');
  const popular = new Loader<Track[]>();
  const found = new Loader<SearchResults>();
  let timer: ReturnType<typeof setTimeout>;

  const load = () => popular.run(() => api.jamendoPopular(tag, order));

  api.jamendoKey().then((k) => {
    key = k;
    if (k) load();
  });

  async function saveKey(e: SubmitEvent) {
    e.preventDefault();
    const k = keyInput.trim();
    if (!k) return;
    await api.setJamendoKey(k);
    key = k;
    toast('Jamendo is ready');
    load();
  }

  function typed() {
    clearTimeout(timer);
    timer = setTimeout(() => {
      const q = query.trim();
      if (q) found.run(() => api.jamendoSearch(q));
      else found.data = null;
    }, 400);
  }
</script>

<div class="page">
  <header class="page-head">
    <div>
      <h1>Jamendo</h1>
      <p class="muted">600,000+ Creative Commons songs from independent artists</p>
    </div>
    {#if key}
      <div class="actions">
        <label class="searchbox">
          <Icon name="search" size={16} />
          <input placeholder="Search Jamendo" bind:value={query} oninput={typed} />
        </label>
      </div>
    {/if}
  </header>

  {#if key === ''}
    <form class="setup" onsubmit={saveKey}>
      <p>
        Jamendo needs a free client id. Sign in at
        <a href="https://devportal.jamendo.com" target="_blank" rel="noreferrer"
          >devportal.jamendo.com</a
        >, create an app (any name works) and paste its <b>Client ID</b> here. You only do this once.
      </p>
      <div class="row">
        <input placeholder="Client ID" bind:value={keyInput} aria-label="Jamendo client id" />
        <button class="btn primary" type="submit">Save</button>
      </div>
    </form>
  {:else if key && query.trim()}
    <Status
      loading={found.loading}
      error={found.error}
      empty={!!found.data && !found.data.tracks.length && !found.data.items.length}
    />
    {#if found.data && !found.loading}
      {#if found.data.items.length}
        <h2>Albums</h2>
        <ItemGrid items={found.data.items} small />
      {/if}
      {#if found.data.tracks.length}
        <h2>Songs</h2>
        <TrackList tracks={found.data.tracks} />
      {/if}
    {/if}
  {:else if key}
    <div class="chips">
      {#each TAGS as t}
        <button class="chip cap" class:on={tag === t} onclick={() => ((tag = t), load())}
          >{t || 'All genres'}</button
        >
      {/each}
      <select bind:value={order} onchange={load} aria-label="Sort">
        <option value="popularity_week">Popular this week</option>
        <option value="popularity_month">Popular this month</option>
        <option value="popularity_total">Most popular ever</option>
        <option value="releasedate_desc">Newest</option>
      </select>
    </div>
    <Status
      loading={popular.loading}
      error={popular.error}
      empty={!!popular.data && !popular.data.length}
      retry={load}
    />
    {#if popular.data && !popular.loading}
      <TrackList tracks={popular.data} />
    {/if}
  {/if}
</div>

<style>
  .setup {
    max-width: 560px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .setup a {
    color: var(--accent);
  }
  .row {
    display: flex;
    gap: 8px;
  }
  .row input {
    flex: 1;
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 10px;
  }
</style>
