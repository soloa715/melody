<script lang="ts">
  import { api, type Item } from '../api';
  import { library } from '../state.svelte';
  import { Loader } from '../loader.svelte';
  import ItemGrid from '../components/ItemGrid.svelte';
  import Status from '../components/Status.svelte';
  import Icon from '../components/Icon.svelte';

  let term = $state('');
  const results = new Loader<Item[]>();
  let timer: ReturnType<typeof setTimeout>;
  let searching = $derived(term.trim().length > 0);

  function load() {
    const q = term.trim();
    results.run(() => (q ? api.podcastSearch(q) : api.podcastTop()));
  }
  load();

  function typed() {
    clearTimeout(timer);
    timer = setTimeout(load, 400);
  }
</script>

<div class="page">
  <header class="page-head">
    <div>
      <h1>Podcasts</h1>
      <p class="muted">Search any podcast, subscribe, and pick up where you left off</p>
    </div>
    <div class="actions">
      <label class="searchbox">
        <Icon name="search" size={16} />
        <input placeholder="Search podcasts" bind:value={term} oninput={typed} />
      </label>
    </div>
  </header>

  {#if library.podcasts.length && !searching}
    <h2>Subscriptions</h2>
    <ItemGrid items={library.podcasts} small />
  {/if}

  <h2>{searching ? 'Results' : 'Top podcasts'}</h2>
  <Status
    loading={results.loading}
    error={results.error}
    empty={!!results.data && !results.data.length}
    retry={load}
  />
  {#if results.data && !results.loading}
    <ItemGrid items={results.data} small />
  {/if}
</div>
