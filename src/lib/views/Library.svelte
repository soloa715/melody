<script lang="ts">
  // Everything of the user's own in one place, on phones and computers.
  import { plural } from '../format';
  import { downloads } from '../downloads.svelte';
  import { imports } from '../imports.svelte';
  import { folderMenu, lookMenu, newPlaylist, playlistMenu } from '../playlistActions';
  import { arrange, looks } from '../looks.svelte';
  import Cover from '../components/Cover.svelte';
  import { library, menu, nav, type Route } from '../state.svelte';
  import Icon from '../components/Icon.svelte';

  interface Entry {
    id: string;
    name: string;
    note: string;
    art: string | null;
    smart: boolean;
  }
  let lists = $derived(
    arrange<Entry>(
      [
        ...library.playlists.map((p) => ({
          id: p.id,
          name: p.name,
          note: plural(p.track_count, 'song'),
          art: p.art,
          smart: false,
        })),
        ...library.smart.map((p) => ({
          id: p.id,
          name: p.name,
          note: 'Smart playlist',
          art: null,
          smart: true,
        })),
      ],
      looks.of,
    ),
  );

  let liked = $derived(library.tracks.filter((t) => t.favorite).length);
  let tiles = $derived<{ route: Route; label: string; icon: string; n: number }[]>([
    { route: { name: 'favorites' }, label: 'Favorites', icon: 'heart-fill', n: liked },
    { route: { name: 'songs' }, label: 'Songs', icon: 'music', n: library.tracks.length },
    { route: { name: 'albums' }, label: 'Albums', icon: 'album', n: library.albums.length },
    { route: { name: 'artists' }, label: 'Artists', icon: 'artist', n: library.artists.length },
    {
      route: { name: 'downloads' },
      label: 'Downloads',
      icon: 'download',
      n: downloads.tracks.length,
    },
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
  ];

  function add(e: MouseEvent) {
    menu.show(e, [
      { label: 'New playlist…', action: newPlaylist },
      { label: 'New smart playlist…', action: () => nav.go({ name: 'smart', id: 'new' }) },
      { label: 'Import a playlist file…', action: () => imports.file() },
    ]);
  }
</script>

{#snippet entry(p: Entry, pinned = false)}
  {@const cover = looks.of(p.id).cover ?? p.art}
  <button
    onclick={() => nav.go({ name: p.smart ? 'smart' : 'playlist', id: p.id } as Route)}
    oncontextmenu={(e) => (p.smart ? menu.show(e, lookMenu(p.id)) : playlistMenu(e, p.id, p.name))}
  >
    {#if cover}
      <Cover art={cover} seed={p.name} size="46px" radius="12px" />
    {:else}
      <span class="ic"><Icon name={p.smart ? 'sparkle' : 'playlist'} size={20} /></span>
    {/if}
    <span class="text"><b dir="auto">{p.name}</b><span>{p.note}</span></span>
    {#if pinned}<span class="pin" title="Pinned"><Icon name="pin" size={16} /></span>{/if}
  </button>
{/snippet}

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
    {#each lists.pinned as p (p.id)}{@render entry(p, true)}{/each}
    {#each lists.folders as f (f.name)}
      {@const open = looks.open.includes(f.name)}
      <button
        aria-expanded={open}
        onclick={() => looks.toggle(f.name)}
        oncontextmenu={(e) => folderMenu(e, f.name)}
      >
        <span class="ic"><Icon name="folder" size={20} /></span>
        <span class="text">
          <b dir="auto">{f.name}</b><span>{plural(f.items.length, 'playlist')}</span>
        </span>
        <span class="chev" class:open><Icon name="down" size={18} /></span>
      </button>
      {#if open}
        <div class="rows inside">
          {#each f.items as p (p.id)}{@render entry(p)}{/each}
        </div>
      {/if}
    {/each}
    {#each lists.rest as p (p.id)}{@render entry(p)}{/each}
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
  <div class="rows more">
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
  @media (min-width: 701px) {
    .tiles {
      grid-template-columns: repeat(auto-fit, minmax(170px, 1fr));
    }
    .page .rows {
      display: grid;
      grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
      gap: 10px;
    }
    .page .rows.more {
      grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
    }
    .page .rows button {
      padding: 8px;
      background: var(--card);
    }
    .page .rows button:hover {
      background: var(--hover);
    }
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
  .pin,
  .chev {
    display: grid;
    padding-right: 6px;
    color: var(--muted);
  }
  .chev {
    transform: rotate(-90deg);
    transition: transform 0.15s;
  }
  .chev.open {
    transform: none;
    padding: 0;
  }
  .inside {
    margin-left: 22px;
    padding-left: 14px;
    border-left: 1px solid var(--border);
    grid-column: 1 / -1;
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
