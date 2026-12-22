<script lang="ts">
  import { api } from '../api';
  import { ask, library, menu, nav, toast, type Route } from '../state.svelte';
  import Icon from './Icon.svelte';
  import { pickSavePath } from '../api';
  import { imports } from '../imports.svelte';

  let query = $state('');
  let timer: ReturnType<typeof setTimeout>;

  function onSearch() {
    clearTimeout(timer);
    timer = setTimeout(() => {
      const q = query.trim();
      if (q) nav.go({ name: 'search', query: q });
    }, 200);
  }

  const items: { route: Route; label: string; icon: string }[] = [
    { route: { name: 'home' }, label: 'Home', icon: 'home' },
    { route: { name: 'songs' }, label: 'Songs', icon: 'music' },
    { route: { name: 'albums' }, label: 'Albums', icon: 'album' },
    { route: { name: 'artists' }, label: 'Artists', icon: 'artist' },
    { route: { name: 'favorites' }, label: 'Favorites', icon: 'heart' },
    { route: { name: 'recap' }, label: 'Recap', icon: 'sparkle' },
  ];

  const online: { route: Route; label: string; icon: string }[] = [
    { route: { name: 'radio' }, label: 'Radio', icon: 'radio' },
    { route: { name: 'podcasts' }, label: 'Podcasts', icon: 'podcast' },
    { route: { name: 'youtube' }, label: 'YouTube & more', icon: 'youtube' },
    { route: { name: 'spotify' }, label: 'Spotify', icon: 'spotify' },
    { route: { name: 'soundcloud' }, label: 'SoundCloud', icon: 'cloud' },
    { route: { name: 'import' }, label: 'Import & links', icon: 'link' },
  ];

  function isActive(r: Route) {
    const cur = nav.route;
    if (r.name === 'albums') return cur.name === 'albums' || cur.name === 'album';
    if (r.name === 'artists') return cur.name === 'artists' || cur.name === 'artist';
    return cur.name === r.name;
  }

  async function newPlaylist() {
    const name = await ask('New playlist', 'Playlist name');
    if (!name) return;
    const p = await api.createPlaylist(name);
    await library.refreshPlaylists();
    nav.go({ name: 'playlist', id: p.id });
  }

  function playlistMenu(e: MouseEvent, id: string, name: string) {
    menu.show(e, [
      {
        label: 'Rename…',
        action: async () => {
          const n = await ask('Rename playlist', 'Playlist name', name);
          if (n) {
            await api.renamePlaylist(id, n);
            await library.refreshPlaylists();
          }
        },
      },
      {
        label: 'Export as M3U…',
        action: async () => {
          const path = await pickSavePath(`${name}.m3u8`);
          if (!path) return;
          try {
            await api.exportPlaylist(id, path);
            toast(`Saved ${name}`);
          } catch (e) {
            toast(String(e), 'error');
          }
        },
      },
      {
        label: 'Delete',
        danger: true,
        action: async () => {
          await api.deletePlaylist(id);
          await library.refreshPlaylists();
          if (nav.route.name === 'playlist' && nav.route.id === id) nav.go({ name: 'home' });
          toast(`Deleted ${name}`);
        },
      },
    ]);
  }
</script>

<nav class="side" class:sheet={nav.sheet}>
  <!-- Phones: four tabs; "Library" opens everything else as a sheet. -->
  <div class="tabs">
    <button
      class:active={!nav.sheet && nav.route.name === 'home'}
      onclick={() => nav.go({ name: 'home' })}
    >
      <Icon name="home" size={20} /><span>Home</span>
    </button>
    <button
      class:active={!nav.sheet && nav.route.name === 'search'}
      onclick={() => nav.go({ name: 'search', query: '' })}
    >
      <Icon name="search" size={20} /><span>Search</span>
    </button>
    <button class:active={nav.sheet} onclick={() => (nav.sheet = !nav.sheet)}>
      <Icon name="playlist" size={20} /><span>Library</span>
    </button>
    <button
      class:active={!nav.sheet && nav.route.name === 'settings'}
      onclick={() => nav.go({ name: 'settings' })}
    >
      <Icon name="settings" size={20} /><span>Settings</span>
    </button>
  </div>
  <div class="brand">
    <svg class="mark" viewBox="200 290 680 460" aria-hidden="true">
      <rect x="202" y="412" width="96" height="320" rx="48" />
      <rect x="340" y="292" width="96" height="440" rx="48" />
      <rect x="478" y="452" width="96" height="280" rx="48" />
      <rect x="616" y="292" width="96" height="440" rx="48" />
      <circle cx="770" cy="680" r="52" />
    </svg>
    Melody
  </div>
  <label class="search">
    <Icon name="search" size={16} />
    <input
      type="search"
      placeholder="Search songs, artists, albums"
      bind:value={query}
      oninput={onSearch}
      onfocus={onSearch}
    />
  </label>

  <ul class="main">
    {#each items as it}
      <li>
        <button class:active={isActive(it.route)} onclick={() => nav.go(it.route)}>
          <Icon name={it.icon} size={18} />
          <span>{it.label}</span>
        </button>
      </li>
    {/each}
  </ul>

  <div class="scroll">
    <div class="section"><span>Online</span></div>
    <ul class="online">
      {#each online as it}
        <li>
          <button class:active={isActive(it.route)} onclick={() => nav.go(it.route)}>
            <Icon name={it.icon} size={18} />
            <span>{it.label}</span>
          </button>
        </li>
      {/each}
      {#each library.servers as s (s.id)}
        <li>
          <button
            class:active={nav.route.name === 'server' && nav.route.id === s.id}
            onclick={() => nav.go({ name: 'server', id: s.id })}
          >
            <Icon name="server" size={18} />
            <span>{s.name}</span>
          </button>
        </li>
      {/each}
      <li>
        <button
          class:active={nav.route.name === 'connect'}
          onclick={() => nav.go({ name: 'connect' })}
        >
          <Icon name="plus" size={18} />
          <span>Connect your music</span>
        </button>
      </li>
    </ul>

    <div class="section">
      <span>Playlists</span>
      <span class="tools">
        <button
          class="icon"
          aria-label="Import a playlist"
          title="Import a playlist file"
          disabled={imports.busy}
          onclick={() => imports.file()}
        >
          <Icon name="import" size={16} />
        </button>
        <button
          class="icon"
          aria-label="New smart playlist"
          title="New smart playlist"
          onclick={() => nav.go({ name: 'smart', id: 'new' })}
        >
          <Icon name="sparkle" size={16} />
        </button>
        <button class="icon" aria-label="New playlist" title="New playlist" onclick={newPlaylist}>
          <Icon name="plus" size={16} />
        </button>
      </span>
    </div>
    <ul class="playlists">
      {#each library.playlists as p (p.id)}
        <li>
          <button
            class:active={nav.route.name === 'playlist' && nav.route.id === p.id}
            onclick={() => nav.go({ name: 'playlist', id: p.id })}
            oncontextmenu={(e) => playlistMenu(e, p.id, p.name)}
          >
            <Icon name="playlist" size={16} />
            <span>{p.name}</span>
          </button>
        </li>
      {/each}
      {#each library.smart as p (p.id)}
        <li>
          <button
            class:active={nav.route.name === 'smart' && nav.route.id === p.id}
            onclick={() => nav.go({ name: 'smart', id: p.id })}
          >
            <Icon name="sparkle" size={16} />
            <span>{p.name}</span>
          </button>
        </li>
      {/each}
      {#if !library.playlists.length && !library.smart.length}
        <li class="none">No playlists yet</li>
      {/if}
    </ul>
  </div>

  <div class="bottom">
    {#if library.scan && !library.scan.done}
      <div class="scan">
        Scanning… {library.scan.scanned.toLocaleString()} / {library.scan.total.toLocaleString()}
      </div>
    {/if}
    <button
      class:active={nav.route.name === 'settings'}
      onclick={() => nav.go({ name: 'settings' })}
    >
      <Icon name="settings" size={18} />
      <span>Settings</span>
    </button>
  </div>
</nav>

<style>
  .side {
    width: 240px;
    background: var(--side);
    border-right: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    padding: 16px 10px 10px;
    gap: 6px;
    min-height: 0;
  }
  .brand {
    font-family: var(--font-display);
    font-size: 26px;
    font-weight: 700;
    padding: 2px 10px 10px;
    color: var(--fg);
    letter-spacing: -0.02em;
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .brand .mark {
    width: 30px;
    height: 22px;
    fill: var(--accent);
    flex: none;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    background: var(--raised);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 0 10px;
    color: var(--muted);
    margin-bottom: 8px;
  }
  .search input {
    flex: 1;
    min-width: 0;
    background: none;
    border: none;
    color: var(--fg);
    padding: 8px 0;
    outline: none;
    font: inherit;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li button,
  .bottom > button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 8px 10px;
    border-radius: 6px;
    color: var(--muted);
    text-align: left;
    font-weight: 500;
  }
  li button span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  li button:hover,
  .bottom > button:hover {
    color: var(--fg);
    background: var(--hover);
  }
  li button.active,
  .bottom > button.active {
    color: var(--accent-text);
    background: var(--hover);
    font-weight: 600;
  }
  .section {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 6px 4px 10px;
    font-size: 0.75em;
    text-transform: uppercase;
    letter-spacing: 0.1em;
    color: var(--muted);
  }
  .scroll {
    flex: 1;
    overflow-y: auto;
    min-height: 0;
  }
  .none {
    color: var(--muted);
    font-size: 0.85em;
    padding: 4px 10px;
  }
  .scan {
    font-size: 0.8em;
    color: var(--accent);
    padding: 4px 10px;
  }
  .tabs {
    display: none;
  }
  @media (max-width: 700px) {
    .side {
      width: 100%;
      padding: 4px 4px calc(4px + env(safe-area-inset-bottom));
      border-right: none;
      border-top: 1px solid var(--border);
      gap: 0;
      position: relative;
    }
    .brand,
    .search,
    .scan,
    .bottom {
      display: none;
    }
    .main,
    .scroll {
      display: none;
    }
    .tabs {
      display: flex;
    }
    .tabs button.active {
      color: var(--accent);
    }
    .tabs button {
      display: flex;
      flex: 1;
      flex-direction: column;
      gap: 2px;
      font-size: 0.7em;
      padding: 6px 2px;
      align-items: center;
    }
    /* The library sheet: the whole sidebar, full screen, tabs still at the bottom. */
    .side.sheet {
      position: fixed;
      inset: 0;
      z-index: 30;
      overflow-y: auto;
      padding-top: calc(16px + env(safe-area-inset-top));
    }
    .sheet .main,
    .sheet .scroll {
      display: block;
      padding: 0 8px;
    }
    .sheet .tabs {
      order: 99;
      position: sticky;
      bottom: 0;
      margin-top: auto;
      background: var(--side);
      border-top: 1px solid var(--border);
      padding-bottom: env(safe-area-inset-bottom);
    }
  }
</style>
