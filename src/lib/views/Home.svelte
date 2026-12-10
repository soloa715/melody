<script lang="ts">
  import { api, type Home } from '../api';
  import { player } from '../player.svelte';
  import { library } from '../state.svelte';
  import { formatTotal } from '../format';
  import Cover from '../components/Cover.svelte';
  import Empty from './Empty.svelte';

  let home = $state<Home | null>(null);
  $effect(() => {
    void library.version;
    api.getHome().then((h) => (home = h));
  });

  const hour = new Date().getHours();
  const greeting =
    hour < 5
      ? 'Up late'
      : hour < 12
        ? 'Good morning'
        : hour < 18
          ? 'Good afternoon'
          : 'Good evening';
</script>

<div class="page">
  <header class="page-head"><h1>{greeting}</h1></header>
  {#if !library.tracks.length}
    <Empty />
  {:else if home}
    <div class="stats">
      <div><b>{home.stats.tracks.toLocaleString()}</b><span>songs</span></div>
      <div><b>{home.stats.albums.toLocaleString()}</b><span>albums</span></div>
      <div><b>{home.stats.artists.toLocaleString()}</b><span>artists</span></div>
      <div><b>{formatTotal(home.stats.total_duration)}</b><span>of music</span></div>
      <div><b>{home.stats.total_plays.toLocaleString()}</b><span>plays</span></div>
    </div>
    {#each [['Jump back in', home.recently_played], ['Recently added', home.recently_added], ['Your most played', home.most_played]] as [label, list]}
      {@const tracks = list as typeof home.recently_added}
      {#if tracks.length}
        <h2>{label}</h2>
        <div class="shelf">
          {#each tracks as t, i (t.id)}
            <button class="card" onclick={() => player.playTracks(tracks, i)}>
              <Cover art={t.art} seed={t.album} />
              <span class="card-title">{t.title}</span>
              <span class="card-sub">{t.artist}</span>
            </button>
          {/each}
        </div>
      {/if}
    {/each}
  {/if}
</div>

<style>
  .stats {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    margin-bottom: 8px;
  }
  .stats div {
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 12px 18px;
    display: flex;
    flex-direction: column;
  }
  .stats b {
    font-size: 1.3em;
    color: var(--accent);
  }
  .stats span {
    color: var(--muted);
    font-size: 0.8em;
  }
  .shelf {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: 160px;
    gap: 16px;
    overflow-x: auto;
    padding-bottom: 8px;
    scrollbar-width: thin;
  }
</style>
