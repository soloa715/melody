<script lang="ts">
  // The phone's Library tab: everything the sidebar holds on a computer.
  import { isPhone } from '../api';
  import { plural } from '../format';
  import { imports } from '../imports.svelte';
  import { newPlaylist, playlistMenu } from '../playlistActions';
  import { library, menu, nav, type Route } from '../state.svelte';
  import Icon from '../components/Icon.svelte';

  let liked = $derived(library.tracks.filter((t) => t.favorite).length);
  let tiles = $derived<{ route: Route; label: string; icon: string; n: number }[]>([
    { route: { name: 'favorites' }, label: 'Favorites', icon: 'heart-fill', n: liked },
    { route: { name: 'songs' }, label: 'Songs', icon: 'music', n: library.tracks.length },
    { route: { name: 'albums' }, label: 'Albums', icon: 'album', n: library.albums.length },
    { route: { name: 'artists' }, label: 'Artists', icon: 'artist', n: library.artists.length },
  ]);

  const more: { route: Route; label: string; note: string; icon: string }[] = [
    {
      route: { name: 'recap' },
      label: 'Recap',
      note: 'What you listened to most',
      icon: 'sparkle',
    },
    { route: { name: 'spotify' }, label: 'Spotify', note: 'Your Spotify library', icon: 'spotify' },
    {
      route: { name: 'import' },
      label: 'Import & links',
      note: 'Bring playlists from other apps',
      icon: 'link',
    },
    {
      route: { name: 'connect' },
      label: 'Connect your music',
      note: 'Navidrome, Jellyfin, Plex or a shared folder',
      icon: 'plus',
    },
    // The Android app finds these songs through Search, so it has no pages for them.
    ...(isPhone
      ? []
      : [
          {
            route: { name: 'radio' } as Route,
            label: 'Radio',
            note: 'Live stations',
            icon: 'radio',
          },
          {
            route: { name: 'podcasts' } as Route,
            label: 'Podcasts',
            note: 'Shows and episodes',
            icon: 'podcast',
          },
          {
            route: { name: 'youtube' } as Route,
            label: 'YouTube & more',
            note: 'Search one site',
            icon: 'youtube',
          },
          {
            route: { name: 'soundcloud' } as Route,
            label: 'SoundCloud',
            note: 'Search SoundCloud',
            icon: 'cloud',
          },
        ]),
  ];

  function add(e: MouseEvent) {
    menu.show(e, [
      { label: 'New playlist…', action: newPlaylist },
      { label: 'New smart playlist…', action: () => nav.go({ name: 'smart', id: 'new' }) },
      { label: 'Import a playlist file…', action: () => imports.file() },
    ]);
  }
</script>

<div class="page">
  <header class="page-head">
    <h1>Library</h1>
    <button class="icon add" aria-label="Add a playlist" onclick={add}>
      <Icon name="plus" size={22} />
    </button>
  </header>

  <div class="tiles stagger">
    {#each tiles as t}
      <button onclick={() => nav.go(t.route)}>
        <span class="ic"><Icon name={t.icon} size={22} /></span>
        <b>{t.label}</b>
        <span class="muted">{t.n.toLocaleString()}</span>
      </button>
    {/each}
  </div>

  <h2>Playlists</h2>
  <div class="rows stagger">
    {#each library.playlists as p (p.id)}
      <button
        onclick={() => nav.go({ name: 'playlist', id: p.id })}
        oncontextmenu={(e) => playlistMenu(e, p.id, p.name)}
      >
        <span class="ic"><Icon name="playlist" size={20} /></span>
        <span class="text">
          <b dir="auto">{p.name}</b>
          <span>{plural(p.track_count, 'song')}</span>
        </span>
      </button>
    {/each}
    {#each library.smart as p (p.id)}
      <button onclick={() => nav.go({ name: 'smart', id: p.id })}>
        <span class="ic"><Icon name="sparkle" size={20} /></span>
        <span class="text"><b dir="auto">{p.name}</b><span>Smart playlist</span></span>
      </button>
    {/each}
    {#if !library.playlists.length && !library.smart.length}
      <button onclick={newPlaylist}>
        <span class="ic"><Icon name="plus" size={20} /></span>
        <span class="text"><b>Make your first playlist</b><span>Give it a name to start</span></span
        >
      </button>
    {/if}
  </div>

  {#if library.servers.length}
    <h2>Your servers</h2>
    <div class="rows">
      {#each library.servers as s (s.id)}
        <button onclick={() => nav.go({ name: 'server', id: s.id })}>
          <span class="ic"><Icon name="server" size={20} /></span>
          <span class="text"><b>{s.name}</b><span>{s.url}</span></span>
        </button>
      {/each}
    </div>
  {/if}

  <h2>More</h2>
  <div class="rows">
    {#each more as m}
      <button onclick={() => nav.go(m.route)}>
        <span class="ic"><Icon name={m.icon} size={20} /></span>
        <span class="text"><b>{m.label}</b><span>{m.note}</span></span>
      </button>
    {/each}
  </div>
</div>

<style>
  .page-head {
    align-items: center;
  }
  .add {
    color: var(--fg);
    background: var(--raised);
    padding: 9px;
  }
  .tiles {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .tiles button {
    display: grid;
    grid-template-columns: auto 1fr;
    align-items: center;
    column-gap: 12px;
    text-align: left;
    padding: 14px;
    border-radius: 16px;
    background: var(--card);
    border: 1px solid var(--border);
  }
  .tiles .ic {
    grid-row: span 2;
    color: var(--accent-text);
    display: grid;
  }
  .tiles .muted {
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }
  .rows {
    display: flex;
    flex-direction: column;
  }
  .rows button {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 8px 0;
    text-align: left;
    border-radius: 12px;
  }
  .rows .ic {
    flex: none;
    width: 46px;
    height: 46px;
    border-radius: 12px;
    display: grid;
    place-items: center;
    background: var(--raised);
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .text > * {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: left;
  }
  .text b {
    font-weight: 600;
  }
  .text span {
    color: var(--muted);
    font-size: 13px;
  }
</style>
