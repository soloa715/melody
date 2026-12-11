<script lang="ts">
  import { api, type Item } from '../api';
  import { Loader } from '../loader.svelte';
  import ItemGrid from '../components/ItemGrid.svelte';
  import Status from '../components/Status.svelte';
  import Icon from '../components/Icon.svelte';

  const COLLECTIONS: [string, string][] = [
    ['etree', 'Live concerts'],
    ['audio_music', 'Music'],
    ['netlabels', 'Netlabels'],
    ['78rpm', '78 rpm records'],
    ['oldtimeradio', 'Old-time radio'],
    ['audio_bookspoetry', 'Audiobooks & poetry'],
    ['', 'Everything'],
  ];
  let collection = $state('etree');
  let query = $state('');
  let page = $state(1);
  const items = new Loader<Item[]>();
  let all = $state<Item[]>([]);
  let timer: ReturnType<typeof setTimeout>;

  async function load(more = false) {
    page = more ? page + 1 : 1;
    const p = page;
    await items.run(() => api.archiveSearch(query.trim(), collection, p));
    if (items.data) all = more ? [...all, ...items.data] : items.data;
  }
  load();

  function typed() {
    clearTimeout(timer);
    timer = setTimeout(() => load(), 450);
  }
</script>

<div class="page">
  <header class="page-head">
    <div>
      <h1>Internet Archive</h1>
      <p class="muted">Live concerts, public-domain recordings, netlabels and more</p>
    </div>
    <div class="actions">
      <label class="searchbox">
        <Icon name="search" size={16} />
        <input placeholder="Search the archive" bind:value={query} oninput={typed} />
      </label>
    </div>
  </header>
  <div class="chips">
    {#each COLLECTIONS as [id, label]}
      <button class="chip" class:on={collection === id} onclick={() => ((collection = id), load())}
        >{label}</button
      >
    {/each}
  </div>

  {#if all.length}
    <ItemGrid items={all} small />
  {/if}
  <Status
    loading={items.loading}
    error={items.error}
    empty={!items.loading && !all.length && !items.error}
    retry={() => load()}
  />
  {#if all.length && !items.loading && items.data?.length === 50}
    <div class="more"><button class="btn" onclick={() => load(true)}>Load more</button></div>
  {/if}
</div>

<style>
  .more {
    display: flex;
    justify-content: center;
    padding: 24px;
  }
</style>
