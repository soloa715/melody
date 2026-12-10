<script lang="ts">
  import { api, type SearchResults, type Track } from '../api';
  import { Loader } from '../loader.svelte';
  import TrackList from '../components/TrackList.svelte';
  import ItemGrid from '../components/ItemGrid.svelte';
  import Status from '../components/Status.svelte';
  import Icon from '../components/Icon.svelte';

  const GENRES = [
    '',
    'Electronic',
    'Hip-Hop/Rap',
    'Pop',
    'Alternative',
    'Rock',
    'R&B/Soul',
    'Lo-Fi',
    'House',
    'Techno',
    'Ambient',
    'Jazz',
    'Classical',
    'World',
  ];
  let genre = $state('');
  let time = $state('week');
  let query = $state('');
  const trending = new Loader<Track[]>();
  const found = new Loader<SearchResults>();
  let timer: ReturnType<typeof setTimeout>;

  const loadTrending = () => trending.run(() => api.audiusTrending(genre, time));
  loadTrending();

  function typed() {
    clearTimeout(timer);
    timer = setTimeout(() => {
      const q = query.trim();
      if (q) found.run(() => api.audiusSearch(q));
      else found.data = null;
    }, 400);
  }
</script>

<div class="page">
  <header class="page-head">
    <div>
      <h1>Audius</h1>
      <p class="muted">Free music straight from independent artists</p>
    </div>
    <div class="actions">
      <label class="searchbox">
        <Icon name="search" size={16} />
        <input placeholder="Search Audius" bind:value={query} oninput={typed} />
      </label>
    </div>
  </header>

  {#if query.trim()}
    <Status
      loading={found.loading}
      error={found.error}
      empty={!!found.data && !found.data.tracks.length && !found.data.items.length}
    />
    {#if found.data && !found.loading}
      {#if found.data.items.length}
        <h2>Playlists & albums</h2>
        <ItemGrid items={found.data.items} small />
      {/if}
      {#if found.data.tracks.length}
        <h2>Tracks</h2>
        <TrackList tracks={found.data.tracks} />
      {/if}
    {/if}
  {:else}
    <div class="chips">
      {#each GENRES as g}
        <button class="chip" class:on={genre === g} onclick={() => ((genre = g), loadTrending())}
          >{g || 'All genres'}</button
        >
      {/each}
      <select bind:value={time} onchange={loadTrending} aria-label="Time range">
        <option value="week">This week</option>
        <option value="month">This month</option>
        <option value="allTime">All time</option>
      </select>
    </div>
    <h2>Trending</h2>
    <Status
      loading={trending.loading}
      error={trending.error}
      empty={!!trending.data && !trending.data.length}
      retry={loadTrending}
    />
    {#if trending.data && !trending.loading}
      <TrackList tracks={trending.data} />
    {/if}
  {/if}
</div>
