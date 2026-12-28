<script lang="ts">
  import { folderMenu, lookMenu, newPlaylist, playlistMenu } from '../playlistActions';
  import { arrange, looks } from '../looks.svelte';
  import { library, menu, nav, type Route } from '../state.svelte';
  import Icon from './Icon.svelte';
  import { imports } from '../imports.svelte';
  import Cover from './Cover.svelte';
  import { plural } from '../format';
  import { untrack } from 'svelte';

  interface Entry {
    id: string;
    name: string;
    art: string | null;
    note: string;
    smart: boolean;
  }
  let lists = $derived(
    arrange<Entry>(
      [
        ...library.playlists.map((p) => ({
          id: p.id,
          name: p.name,
          art: p.art,
          note: plural(p.track_count, 'song'),
          smart: false,
        })),
        ...library.smart.map((p) => ({
          id: p.id,
          name: p.name,
          art: null,
          note: 'Smart playlist',
          smart: true,
        })),
      ],
      looks.of,
    ),
  );

  let query = $state('');
  let timer: ReturnType<typeof setTimeout>;

  function onSearch() {
    clearTimeout(timer);
    timer = setTimeout(() => {
      const q = query.trim();
      if (!q) return;
      if (nav.route.name !== 'search') nav.go({ name: 'search', query: q });
      else if (nav.route.query !== q) nav.replace({ name: 'search', query: q });
    }, 200);
  }
  function clear() {
    clearTimeout(timer);
    query = '';
    input?.focus();
  }

  // The box shows what the search page shows, and is empty on every other page.
  let input: HTMLInputElement | undefined = $state();
  $effect(() => {
    const r = nav.route;
    untrack(() => {
      if (r.name !== 'search') query = '';
      else if (document.activeElement !== input) query = r.query;
    });
  });

  // The same places as the phone's tabs; everything else is on the Library page.
  const items: { route: Route; label: string; icon: string }[] = [
    { route: { name: 'home' }, label: 'Home', icon: 'home' },
    { route: { name: 'library' }, label: 'Library', icon: 'album' },
    { route: { name: 'favorites' }, label: 'Favorites', icon: 'heart' },
    { route: { name: 'downloads' }, label: 'Downloads', icon: 'download' },
  ];
  const IN_LIBRARY = [
    ...['library', 'songs', 'albums', 'album', 'artists', 'artist', 'recap', 'spotify', 'import'],
    ...['connect', 'duplicates'],
  ];

  function isActive(r: Route) {
    const cur = nav.route;
    if (r.name === 'library') return IN_LIBRARY.includes(cur.name);
    return cur.name === r.name;
  }
</script>

{#snippet entry(p: Entry, pinned = false)}
  {@const cover = looks.of(p.id).cover ?? p.art}
  {@const to = p.smart ? 'smart' : 'playlist'}
  <li>
    <button
      class="list"
      title={p.name}
      class:active={nav.route.name === to && nav.route.id === p.id}
      onclick={() => nav.go({ name: to, id: p.id } as Route)}
      oncontextmenu={(e) =>
        p.smart ? menu.show(e, lookMenu(p.id)) : playlistMenu(e, p.id, p.name)}
    >
      {#if cover}
        <Cover art={cover} seed={p.name} size="40px" radius="7px" />
      {:else}
        <span class="ic"><Icon name={p.smart ? 'sparkle' : 'playlist'} size={18} /></span>
      {/if}
      <span class="name"><b dir="auto">{p.name}</b><small>{p.note}</small></span>
      {#if pinned}<span class="pin" title="Pinned"><Icon name="pin" size={12} /></span>{/if}
    </button>
  </li>
{/snippet}

<nav class="side">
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
      bind:this={input}
      placeholder="Search or paste a link"
      bind:value={query}
      oninput={onSearch}
      onfocus={onSearch}
    />
    {#if query}
      <button class="icon small" aria-label="Clear the search" onclick={clear}>
        <Icon name="close" size={14} />
      </button>
    {/if}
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
      {#each lists.pinned as p (p.id)}{@render entry(p, true)}{/each}
      {#each lists.folders as f (f.name)}
        {@const open = looks.open.includes(f.name)}
        <li>
          <button
            aria-expanded={open}
            onclick={() => looks.toggle(f.name)}
            oncontextmenu={(e) => folderMenu(e, f.name)}
          >
            <Icon name="folder" size={16} />
            <span class="name">{f.name}</span>
            <span class="chev" class:open><Icon name="down" size={14} /></span>
          </button>
          {#if open}
            <ul class="inside">
              {#each f.items as p (p.id)}{@render entry(p)}{/each}
            </ul>
          {/if}
        </li>
      {/each}
      {#each lists.rest as p (p.id)}{@render entry(p)}{/each}
      {#if !library.playlists.length && !library.smart.length}
        <li class="none">No playlists yet</li>
      {/if}
    </ul>

    {#if library.servers.length}
      <div class="section"><span>Your servers</span></div>
      <ul>
        {#each library.servers as s (s.id)}
          <li>
            <button
              class:active={nav.route.name === 'server' && nav.route.id === s.id}
              onclick={() => nav.go({ name: 'server', id: s.id })}
            >
              <Icon name="server" size={16} />
              <span>{s.name}</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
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
  .name {
    flex: 1;
    min-width: 0;
  }
  .list {
    padding: 5px 8px;
  }
  .list b,
  .list small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: left;
  }
  .list b {
    font-weight: 500;
    color: var(--fg);
  }
  .list.active b {
    font-weight: 600;
    color: var(--accent-text);
  }
  .list small {
    font-size: 12px;
    font-weight: 400;
    color: var(--muted);
  }
  .list .ic {
    flex: none;
    width: 40px;
    height: 40px;
    display: grid;
    place-items: center;
    border-radius: 7px;
    background: var(--raised);
  }
  .pin,
  .chev {
    display: grid;
    opacity: 0.6;
  }
  .chev {
    transform: rotate(-90deg);
    transition: transform 0.15s;
  }
  .chev.open {
    transform: none;
  }
  .inside {
    margin-left: 17px;
    padding-left: 4px;
    border-left: 1px solid var(--border);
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
</style>
