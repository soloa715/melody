<script lang="ts">
  import { api, type Track } from '../api';
  import { library } from '../state.svelte';
  import { Loader } from '../loader.svelte';
  import TrackList from '../components/TrackList.svelte';
  import Status from '../components/Status.svelte';
  import Icon from '../components/Icon.svelte';
  import { playLink } from '../imports.svelte';

  const GENRES = [
    'pop',
    'rock',
    'jazz',
    'classical',
    'electronic',
    'hip hop',
    'news',
    'talk',
    'chillout',
    'ambient',
    'country',
    'metal',
    'lofi',
    'reggae',
    'latin',
    'arabic',
  ];
  const COUNTRIES: [string, string][] = [
    ['', 'Any country'],
    ['US', 'United States'],
    ['GB', 'United Kingdom'],
    ['DE', 'Germany'],
    ['FR', 'France'],
    ['IL', 'Israel'],
    ['ES', 'Spain'],
    ['IT', 'Italy'],
    ['NL', 'Netherlands'],
    ['BR', 'Brazil'],
    ['CA', 'Canada'],
    ['AU', 'Australia'],
    ['IN', 'India'],
    ['JP', 'Japan'],
    ['MX', 'Mexico'],
    ['EG', 'Egypt'],
    ['TR', 'Turkey'],
  ];

  let name = $state('');
  let tag = $state('');
  let country = $state('');
  const stations = new Loader<Track[]>();
  let timer: ReturnType<typeof setTimeout>;

  function load() {
    if (tag === 'somafm') stations.run(() => api.somafm());
    else if (!name.trim() && !tag && !country) stations.run(() => api.radioTop());
    else stations.run(() => api.radioSearch(name.trim(), tag, country));
  }
  load();

  function typed() {
    clearTimeout(timer);
    timer = setTimeout(load, 350);
  }

  let saved = $state<Track[]>([]);
  $effect(() => {
    void library.version;
    api.getFavorites().then((f) => (saved = f.filter((t) => t.source === 'radio')));
  });
</script>

<div class="page">
  <header class="page-head">
    <div>
      <h1>Radio</h1>
      <p class="muted">Tens of thousands of stations from Radio Browser, plus SomaFM</p>
    </div>
    <div class="actions">
      <label class="searchbox">
        <Icon name="search" size={16} />
        <input placeholder="Search stations" bind:value={name} oninput={typed} />
      </label>
      <button class="btn" onclick={() => playLink()}
        ><Icon name="link" size={16} /> Play a link</button
      >
      <select bind:value={country} onchange={load} aria-label="Country">
        {#each COUNTRIES as [code, label]}<option value={code}>{label}</option>{/each}
      </select>
    </div>
  </header>
  <div class="chips">
    <button class="chip" class:on={!tag} onclick={() => ((tag = ''), load())}>Popular</button>
    <button class="chip" class:on={tag === 'somafm'} onclick={() => ((tag = 'somafm'), load())}
      >SomaFM</button
    >
    {#each GENRES as g}
      <button class="chip cap" class:on={tag === g} onclick={() => ((tag = g), load())}>{g}</button>
    {/each}
  </div>

  {#if saved.length}
    <h2>Your stations</h2>
    <TrackList tracks={saved} showAlbum={false} />
  {/if}

  <h2>
    {tag === 'somafm'
      ? 'SomaFM channels'
      : tag
        ? `${tag[0].toUpperCase()}${tag.slice(1)} stations`
        : name
          ? 'Results'
          : 'Popular stations'}
  </h2>
  <Status
    loading={stations.loading}
    error={stations.error}
    empty={!!stations.data && !stations.data.length}
    emptyText="No stations match."
    retry={load}
  />
  {#if stations.data && !stations.loading}
    <TrackList tracks={stations.data} />
  {/if}
</div>
