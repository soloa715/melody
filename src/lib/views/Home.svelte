<script lang="ts">
  import { api, type Home, type Item } from '../api';
  import { looks } from '../looks.svelte';
  import { recents, type Recent } from '../recents.svelte';
  import { deck } from '../deck.svelte';
  import { player } from '../player.svelte';
  import { library, menu, nav, trackMenu } from '../state.svelte';
  import { formatTotal, plural } from '../format';
  import { buildMixes, type Mix } from '../mixes';
  import Cover from '../components/Cover.svelte';
  import Icon from '../components/Icon.svelte';
  import { onMount } from 'svelte';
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

  // Playlists and albums to go on with; songs fill the places that are left.
  const gone = (r: Recent) =>
    (r.route.name === 'playlist' && !library.playlists.some((p) => p.id === idOf(r))) ||
    (r.route.name === 'smart' && !library.smart.some((p) => p.id === idOf(r)));
  const idOf = (r: Recent) => ('id' in r.route ? r.route.id : '');
  const nameOf = (r: Recent) =>
    library.playlists.find((p) => r.route.name === 'playlist' && p.id === idOf(r))?.name ?? r.title;
  let goOn = $derived(recents.list.filter((r) => !gone(r)).slice(0, 6));
  let played = $derived(home?.recently_played ?? []);
  let quick = $derived(played.slice(0, 6 - goOn.length));

  let fresh = $state<Item[]>([]);
  onMount(async () => (fresh = await api.newReleases().catch(() => [])));
  let shelves = $derived(
    home
      ? [
          { label: 'Recently played', tracks: goOn.length ? played : [] },
          { label: 'Recently added', tracks: home.recently_added },
          { label: 'Your most played', tracks: home.most_played.filter((t) => t.play_count) },
        ].filter((s) => s.tracks.length)
      : [],
  );
  let mixes = $derived(buildMixes(library.tracks, Date.now() / 1000));

  /** Up to four different covers for a mix. */
  const covers = (m: Mix) =>
    [...new Map(m.tracks.filter((t) => t.art).map((t) => [t.art, t])).values()].slice(0, 4);
</script>

<div class="page">
  <header class="page-head">
    <div>
      <h1>{greeting}</h1>
      {#if home && library.tracks.length}
        <p class="muted">
          {plural(home.stats.tracks, 'song')}, {formatTotal(home.stats.total_duration)} of music
        </p>
      {/if}
    </div>
  </header>
  {#if !library.tracks.length}
    <Empty />
  {:else if !home}
    <div class="quick">
      {#each { length: 6 } as _}<i class="skeleton" style:height="56px"></i>{/each}
    </div>
  {:else}
    {#if quick.length || goOn.length}
      <h2 class="first">Continue listening</h2>
      <div class="quick stagger">
        {#each goOn as r (JSON.stringify(r.route))}
          <button onclick={() => nav.go(r.route)}>
            <Cover
              art={looks.of(idOf(r)).cover ?? r.art}
              seed={r.title}
              size="56px"
              radius="0"
              round={r.round}
            />
            <span class="what">
              <b dir="auto">{nameOf(r)}</b>
              <span class="muted">{r.kind}</span>
            </span>
          </button>
        {/each}
        {#each quick as t, i (t.id)}
          <button
            class:now={deck.current?.id === t.id}
            onclick={() => player.playSong(quick, i)}
            oncontextmenu={(e) => menu.show(e, trackMenu([t]), t)}
          >
            <Cover art={t.art} seed={t.album || t.title} size="56px" radius="0" />
            <b dir="auto">{t.title}</b>
          </button>
        {/each}
      </div>
    {/if}

    {#if mixes.length}
      <h2>Made for you</h2>
      <div class="shelf stagger">
        {#each mixes as m (m.id)}
          {@const four = covers(m)}
          <button class="card" onclick={() => player.playTracks(m.tracks)}>
            <span class="collage" class:one={four.length < 4}>
              {#each four.length < 4 ? m.tracks.slice(0, 1) : four as t (t.id)}
                <Cover art={t.art} seed={t.album || t.title} radius="0" />
              {/each}
              <span class="go"><Icon name="play" size={18} /></span>
            </span>
            <span class="card-title" dir="auto">{m.title}</span>
            <span class="card-sub">{m.subtitle}</span>
          </button>
        {/each}
      </div>
    {/if}

    {#if fresh.length}
      <h2>New releases</h2>
      <div class="shelf stagger">
        {#each fresh as i (i.id)}
          <button
            class="card"
            onclick={() =>
              nav.go({ name: 'item', source: i.source, kind: i.kind, id: i.id, title: i.title })}
          >
            <Cover art={i.art} seed={i.title} radius="12px" />
            <span class="card-title" dir="auto">{i.title}</span>
            <span class="card-sub" dir="auto">{i.subtitle}</span>
          </button>
        {/each}
      </div>
    {/if}

    {#each shelves as s (s.label)}
      <h2>{s.label}</h2>
      <div class="shelf stagger">
        {#each s.tracks as t, i (t.id)}
          <button
            class="card"
            onclick={() => player.playSong(s.tracks, i)}
            oncontextmenu={(e) => menu.show(e, trackMenu([t]), t)}
          >
            <Cover art={t.art} seed={t.album || t.title} radius="12px" />
            <span class="card-title" dir="auto">{t.title}</span>
            <span class="card-sub" dir="auto">{t.artist}</span>
          </button>
        {/each}
      </div>
    {/each}

    {#if home.stats.total_plays}
      <button class="recap" onclick={() => nav.go({ name: 'recap' })}>
        <Icon name="sparkle" size={22} />
        <span>
          <b>Your recap</b>
          <span class="muted">
            {plural(home.stats.total_plays, 'play')} so far. See your top songs and artists.
          </span>
        </span>
      </button>
    {/if}
  {/if}
</div>

<style>
  .quick {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
    gap: 10px;
  }
  .quick button {
    display: flex;
    align-items: center;
    gap: 11px;
    min-width: 0;
    height: 56px;
    padding-right: 10px;
    overflow: hidden;
    text-align: left;
    background: var(--raised);
    border-radius: 12px;
  }
  .quick button :global(.cover) {
    border: 0;
  }
  .quick b {
    font-size: 13.5px;
    line-height: 1.3;
    font-weight: 600;
    display: -webkit-box;
    line-clamp: 2;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .first {
    margin-top: 0;
  }
  .what {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .what b {
    line-clamp: 1;
    -webkit-line-clamp: 1;
  }
  .what .muted {
    font-size: 12px;
  }
  .quick .now b {
    color: var(--accent-text);
  }
  .shelf {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: 160px;
    justify-content: start;
    gap: 16px;
    /* Room for the cards' hover background, which the scroll box would cut off. */
    padding: 10px;
    margin: -10px;
    overflow: auto hidden;
    scroll-snap-type: x proximity;
    scroll-padding: 10px;
    scrollbar-width: none;
  }
  .shelf::-webkit-scrollbar {
    display: none;
  }
  .shelf .card {
    scroll-snap-align: start;
    content-visibility: visible;
  }
  .collage {
    position: relative;
    display: grid;
    grid-template-columns: 1fr 1fr;
    aspect-ratio: 1;
    border-radius: 12px;
    overflow: hidden;
    margin-bottom: 6px;
  }
  .collage.one {
    grid-template-columns: 1fr;
  }
  .collage :global(.cover) {
    margin: 0;
    border: 0;
  }
  .go {
    position: absolute;
    right: 8px;
    bottom: 8px;
    width: 38px;
    height: 38px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--accent);
    color: var(--on-accent);
  }
  .recap {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    max-width: 560px;
    margin-top: 30px;
    padding: 16px;
    text-align: left;
    border-radius: 16px;
    background: color-mix(in srgb, var(--accent) 13%, var(--card));
  }
  .recap > span {
    display: flex;
    flex-direction: column;
  }
  .recap .muted {
    font-size: 13.5px;
  }
  @media (max-width: 700px) {
    .quick {
      grid-template-columns: 1fr 1fr;
    }
    .shelf {
      grid-auto-columns: 144px;
      gap: 14px;
      padding: 10px 16px;
      margin: -10px -16px;
      scroll-padding: 16px;
    }
  }
</style>
