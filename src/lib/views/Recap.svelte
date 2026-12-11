<script lang="ts">
  import { api, type Recap } from '../api';
  import { player } from '../player.svelte';
  import { nav } from '../state.svelte';
  import { plural } from '../format';
  import { Loader } from '../loader.svelte';
  import Cover from '../components/Cover.svelte';
  import Status from '../components/Status.svelte';

  type Period = 'week' | 'month' | 'year' | 'all';
  const periods: { id: Period; label: string }[] = [
    { id: 'week', label: 'Last 7 days' },
    { id: 'month', label: 'Last 30 days' },
    { id: 'year', label: 'This year' },
    { id: 'all', label: 'All time' },
  ];
  let period = $state<Period>('month');
  const recap = new Loader<Recap>();

  function range(p: Period): [number, number] {
    const now = Math.floor(Date.now() / 1000);
    const day = 86400;
    if (p === 'week') return [now - 7 * day, now + 60];
    if (p === 'month') return [now - 30 * day, now + 60];
    if (p === 'year')
      return [Math.floor(new Date(new Date().getFullYear(), 0, 1).getTime() / 1000), now + 60];
    return [0, now + 60];
  }

  function load() {
    const [since, until] = range(period);
    recap.run(() => api.getRecap(since, until, -new Date().getTimezoneOffset() * 60));
  }
  load();

  const hours = (s: number) => {
    const h = s / 3600;
    return h >= 10
      ? `${Math.round(h)} hours`
      : h >= 1
        ? `${h.toFixed(1)} hours`
        : `${Math.round(s / 60)} minutes`;
  };
  let maxHour = $derived(Math.max(1, ...(recap.data?.by_hour ?? [0])));
  let peak = $derived.by(() => {
    const b = recap.data?.by_hour ?? [];
    if (!b.some((n) => n)) return null;
    const h = b.indexOf(Math.max(...b));
    return new Date(2000, 0, 1, h).toLocaleTimeString([], { hour: 'numeric' });
  });
</script>

<div class="page">
  <header class="page-head">
    <div>
      <h1>Your recap</h1>
      <p class="muted">
        What you listened to most. A song counts once you have heard half of it (or four minutes).
      </p>
    </div>
  </header>
  <div class="chips">
    {#each periods as p}
      <button class="chip" class:on={period === p.id} onclick={() => ((period = p.id), load())}>
        {p.label}
      </button>
    {/each}
  </div>
  <Status
    loading={recap.loading}
    error={recap.error}
    empty={!!recap.data && !recap.data.plays}
    emptyText="Nothing played in this period yet. Play some music and come back."
    retry={load}
  />
  {#if recap.data && recap.data.plays && !recap.loading}
    {@const r = recap.data}
    <div class="stats">
      <div class="stat"><b>{hours(r.seconds)}</b><span>listened</span></div>
      <div class="stat"><b>{r.plays}</b><span>{r.plays === 1 ? 'play' : 'plays'}</span></div>
      <div class="stat"><b>{r.tracks}</b><span>different songs</span></div>
      <div class="stat"><b>{r.artists}</b><span>artists</span></div>
    </div>

    <div class="grid">
      <section>
        <h2>Top songs</h2>
        <ol class="list">
          {#each r.top_tracks as [t, n], i}
            <li>
              <button
                class="row"
                onclick={() =>
                  player.playTracks(
                    r.top_tracks.map(([x]) => x),
                    i,
                  )}
              >
                <span class="rank">{i + 1}</span>
                <Cover art={t.art} seed={t.album} size="40px" radius="4px" />
                <span class="text"><b>{t.title}</b><small>{t.artist}</small></span>
                <span class="muted">{plural(n, 'play')}</span>
              </button>
            </li>
          {/each}
        </ol>
      </section>
      <section>
        <h2>Top artists</h2>
        <ol class="list">
          {#each r.top_artists as a, i}
            <li>
              <button class="row" onclick={() => nav.go({ name: 'artist', artist: a.name })}>
                <span class="rank">{i + 1}</span>
                <Cover art={a.art} seed={a.name} size="40px" radius="50%" />
                <span class="text"><b>{a.name}</b></span>
                <span class="muted">{plural(a.plays, 'play')}</span>
              </button>
            </li>
          {/each}
        </ol>
      </section>
      <section>
        <h2>Top albums</h2>
        <ol class="list">
          {#each r.top_albums as a, i}
            <li>
              <button
                class="row"
                onclick={() => nav.go({ name: 'album', album: a.name, artist: a.detail })}
              >
                <span class="rank">{i + 1}</span>
                <Cover art={a.art} seed={a.name} size="40px" radius="4px" />
                <span class="text"><b>{a.name}</b><small>{a.detail}</small></span>
                <span class="muted">{plural(a.plays, 'play')}</span>
              </button>
            </li>
          {/each}
        </ol>
      </section>
      <section>
        <h2>When you listen</h2>
        <div class="hours" role="img" aria-label="Plays by hour of the day">
          {#each r.by_hour as n, h}
            <div class="col" title="{h}:00 · {plural(n, 'play')}">
              <div class="bar" style:height="{(n / maxHour) * 100}%"></div>
            </div>
          {/each}
        </div>
        <div class="axis muted">
          <span>0:00</span><span>6:00</span><span>12:00</span><span>18:00</span><span>23:00</span>
        </div>
        {#if peak}<p class="muted">You listen most around {peak}.</p>{/if}
        {#if r.top_genres.length}
          <h2>Top genres</h2>
          <div class="genres">
            {#each r.top_genres as g}
              <span class="chip static">{g.name} <small>{g.plays}</small></span>
            {/each}
          </div>
        {/if}
      </section>
    </div>
  {/if}
</div>

<style>
  .stats {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
    gap: 12px;
    margin: 18px 0 24px;
  }
  .stat {
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 16px;
    display: flex;
    flex-direction: column;
  }
  .stat b {
    font-size: 1.8em;
    color: var(--accent);
  }
  .stat span {
    color: var(--muted);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(320px, 1fr));
    gap: 24px;
  }
  h2 {
    font-size: 1.1em;
    margin: 0 0 10px;
  }
  .list {
    list-style: none;
    padding: 0;
    margin: 0;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 6px 8px;
    border-radius: 8px;
    text-align: left;
  }
  .row:hover {
    background: var(--hover);
  }
  .rank {
    width: 1.5em;
    color: var(--muted);
    text-align: right;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .text b,
  .text small {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .text small {
    color: var(--muted);
  }
  .hours {
    display: flex;
    align-items: flex-end;
    gap: 3px;
    height: 120px;
    padding: 8px;
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 10px;
  }
  .col {
    flex: 1;
    height: 100%;
    display: flex;
    align-items: flex-end;
  }
  .bar {
    width: 100%;
    min-height: 2px;
    background: var(--accent);
    border-radius: 3px 3px 0 0;
  }
  .axis {
    display: flex;
    justify-content: space-between;
    font-size: 0.8em;
    margin: 4px 2px 8px;
  }
  .genres {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chip.static {
    cursor: default;
    text-transform: capitalize;
  }
</style>
