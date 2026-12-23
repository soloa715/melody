<script lang="ts">
  import { api, type Item, type SpotifyStatus, type Track } from '../api';
  import { nav, toast } from '../state.svelte';
  import { Loader } from '../loader.svelte';
  import { spotify } from '../outside.svelte';
  import { imports } from '../imports.svelte';
  import { formatTime } from '../format';
  import TrackList from '../components/TrackList.svelte';
  import Status from '../components/Status.svelte';
  import Cover from '../components/Cover.svelte';
  import Icon from '../components/Icon.svelte';

  let status = $state<SpotifyStatus | null>(null);
  let clientId = $state('');
  let signingIn = $state(false);
  type Tab = 'playlists' | 'liked' | 'search';
  let tab = $state<Tab>('playlists');
  let query = $state('');
  let open = $state<Item | null>(null);
  const playlists = new Loader<Item[]>();
  const tracks = new Loader<Track[]>();

  async function loadStatus() {
    status = await api.spotifyStatus();
    clientId = status.client_id;
    if (status.user) {
      playlists.run(() => api.spotifyPlaylists());
      spotify.loadDevices();
    }
  }
  loadStatus();

  $effect(() => {
    if (status?.user) return spotify.watch();
  });

  async function connect(e: SubmitEvent) {
    e.preventDefault();
    signingIn = true;
    try {
      const name = await api.spotifyLogin(clientId.trim());
      toast(`Connected to Spotify as ${name}`);
      await loadStatus();
      if (imports.auto.on) imports.sync();
    } catch (err) {
      toast(String(err), 'error');
    } finally {
      signingIn = false;
    }
  }

  async function disconnect() {
    await api.spotifyLogout();
    await loadStatus();
  }

  function showTab(t: Tab) {
    tab = t;
    open = null;
    if (t === 'liked') tracks.run(() => api.spotifyLiked());
    if (t === 'search') tracks.data = null;
  }

  function openPlaylist(p: Item) {
    open = p;
    tracks.run(() => api.spotifyPlaylistTracks(p.id));
  }

  function search(e: SubmitEvent) {
    e.preventDefault();
    const q = query.trim();
    if (q) tracks.run(() => api.spotifySearch(q));
  }

  /** The open list as a link: imported playlists follow Spotify. */
  const openLink = $derived(open ? `spotify:playlist:${open.id}` : 'spotify:liked');
  const followed = $derived(imports.links.find((l) => l.spotify === (open?.id ?? 'liked')));
  const notYet = $derived(
    (playlists.data ?? []).filter((p) => !imports.links.some((l) => l.spotify === p.id)),
  );

  let st = $derived(spotify.state);

  let importLink = $state('');
  function importPlaylist(e: SubmitEvent) {
    e.preventDefault();
    if (importLink.trim()) imports.spotify(importLink.trim()).then(() => (importLink = ''));
  }
</script>

<div class="page">
  <header class="page-head">
    <div>
      <h1>Spotify</h1>
      <p class="muted">
        Browse your Spotify music and play it on a Spotify app: this computer, your phone or a
        speaker. Melody works as the remote.
      </p>
    </div>
    {#if status?.user}
      <div class="actions">
        <span class="muted">Signed in as <b>{status.user}</b></span>
        <button class="btn small" onclick={disconnect}>Sign out</button>
      </div>
    {/if}
  </header>

  <form class="import" onsubmit={importPlaylist}>
    <div>
      <b>Bring a playlist into Melody</b>
      <span class="muted">
        Paste a public playlist or album link. No sign-in needed; songs play in Melody, and
        playlists keep following Spotify.
      </span>
    </div>
    <div class="import-row">
      <input
        placeholder="https://open.spotify.com/playlist/…"
        bind:value={importLink}
        aria-label="Spotify playlist link"
      />
      <button class="btn primary" type="submit" disabled={imports.busy || !importLink.trim()}>
        {imports.busy
          ? `Importing${imports.progress ? ` ${imports.progress.done}/${imports.progress.total}` : '…'}`
          : 'Import'}
      </button>
    </div>
  </form>

  {#if status && !status.user}
    <form class="setup" onsubmit={connect}>
      <p>
        Sign in and all your Spotify playlists come into Melody and stay up to date. Spotify only
        lets apps in with a free developer key made by someone with <b>Spotify Premium</b>. One-time
        setup:
      </p>
      <ol>
        <li>
          Open the <a
            href="https://developer.spotify.com/dashboard"
            target="_blank"
            rel="noreferrer">Spotify developer dashboard</a
          >
          and click <b>Create app</b>. Any name and description work.
        </li>
        <li>
          Under <b>Redirect URIs</b> add exactly <code>{status.redirect}</code> and tick
          <b>Web API</b>. Save.
        </li>
        <li>Copy the <b>Client ID</b> from the app's page and paste it here.</li>
      </ol>
      <div class="row">
        <input placeholder="Client ID" bind:value={clientId} aria-label="Spotify client id" />
        <button class="btn primary" type="submit" disabled={!clientId.trim() || signingIn}>
          {signingIn ? 'Waiting for the browser…' : 'Connect'}
        </button>
      </div>
      <p class="muted small">
        Your browser opens Spotify's sign-in page. Melody keeps only the sign-in token, never your
        password. Spotify allows up to 5 people per developer key.
      </p>
    </form>
  {:else if status?.user}
    <section class="remote">
      {#if st?.track}
        <Cover art={st.track.art} seed={st.track.album} size="64px" radius="6px" />
        <div class="now">
          <b>{st.track.title}</b>
          <small>{st.track.artist}</small>
          <small class="muted"
            >{formatTime(st.position)} / {formatTime(st.track.duration)}
            {#if st.device}· on {st.device.name}{/if}</small
          >
        </div>
      {:else}
        <div class="now">
          <b>Nothing playing on Spotify</b>
          <small class="muted">Open Spotify on this computer or your phone, then pick a song.</small
          >
        </div>
      {/if}
      <div class="ctl">
        <button class="icon" aria-label="Previous" onclick={() => spotify.cmd('previous')}>
          <Icon name="prev" size={18} />
        </button>
        <button
          class="play"
          aria-label={st?.playing ? 'Pause' : 'Play'}
          onclick={() => spotify.cmd(st?.playing ? 'pause' : 'resume')}
        >
          <Icon name={st?.playing ? 'pause' : 'play'} size={18} />
        </button>
        <button class="icon" aria-label="Next" onclick={() => spotify.cmd('next')}>
          <Icon name="next" size={18} />
        </button>
      </div>
      <label class="dev">
        <span class="muted small">Play on</span>
        <select
          value={spotify.device}
          onfocus={() => spotify.loadDevices()}
          onchange={(e) => spotify.transfer(e.currentTarget.value)}
        >
          <option value="">Active device</option>
          {#each spotify.devices as d}
            <option value={d.id}>{d.name} ({d.kind})</option>
          {/each}
        </select>
      </label>
    </section>

    <div class="chips">
      <button class="chip" class:on={tab === 'playlists'} onclick={() => showTab('playlists')}
        >Playlists</button
      >
      <button class="chip" class:on={tab === 'liked'} onclick={() => showTab('liked')}
        >Liked songs</button
      >
      <button class="chip" class:on={tab === 'search'} onclick={() => showTab('search')}
        >Search</button
      >
    </div>

    {#if tab === 'search'}
      <form onsubmit={search}>
        <label class="searchbox wide">
          <Icon name="search" size={16} />
          <input placeholder="Search Spotify" bind:value={query} />
        </label>
      </form>
    {/if}

    {#if tab === 'playlists' && !open}
      <Status
        loading={playlists.loading}
        error={playlists.error}
        empty={!!playlists.data && !playlists.data.length}
        emptyText="No playlists on this Spotify account."
      />
      {#if playlists.data && !playlists.loading}
        <label class="auto">
          <input
            type="checkbox"
            checked={imports.auto.on}
            onchange={(e) => imports.setAuto(e.currentTarget.checked)}
          />
          <span>
            <b>Keep all my Spotify playlists in Melody</b>
            <small class="muted">
              New, changed, renamed and deleted playlists follow by themselves within about 5
              minutes. Playlists you delete in Melody stay away, and nothing changes on Spotify.
            </small>
          </span>
        </label>
        {#if imports.auto.error}
          <p class="trouble" role="alert">Spotify sync isn't working: {imports.auto.error}</p>
        {/if}
        <div class="bar">
          {#if notYet.length && !imports.auto.on}
            <button
              class="btn small primary"
              disabled={imports.busy}
              onclick={() => imports.spotifyAll(notYet)}
            >
              <Icon name="import" size={14} />
              {notYet.length === playlists.data.length
                ? 'Sync all to Melody'
                : `Sync the other ${notYet.length}`}
            </button>
          {/if}
          {#if imports.links.length || imports.auto.on}
            <button class="btn small" disabled={!!imports.syncing} onclick={() => imports.sync()}>
              <Icon name="refresh" size={14} />
              {imports.syncing ? 'Checking Spotify…' : 'Check for changes now'}
            </button>
          {/if}
          {#if imports.batch}
            <span class="muted" role="status">{imports.batch}</span>
          {:else if imports.reading}
            <span class="muted" role="status">
              {imports.reading.done + 1} of {imports.reading.total}: {imports.reading.name}
            </span>
          {/if}
        </div>
        <div class="grid">
          {#each playlists.data as p (p.id)}
            <button class="card" onclick={() => openPlaylist(p)}>
              <Cover art={p.art} seed={p.title} />
              <span class="card-title">{p.title}</span>
              <span class="card-sub">
                {imports.links.some((l) => l.spotify === p.id) ? 'In sync · ' : ''}{p.subtitle}
              </span>
            </button>
          {/each}
        </div>
      {/if}
    {:else}
      {#if open}
        <div class="bar">
          <button class="btn small" onclick={() => (open = null)}>
            <Icon name="back" size={14} /> Playlists
          </button>
          <h2>{open.title}</h2>
        </div>
      {/if}
      <Status
        loading={tracks.loading}
        error={tracks.error}
        empty={!!tracks.data && !tracks.data.length}
      />
      {#if tracks.data && tracks.data.length && !tracks.loading}
        {#if tab !== 'search'}
          <div class="bar">
            <button class="btn small" onclick={() => spotify.play(tracks.data!, 0)}>
              <Icon name="play" size={14} /> Play on Spotify
            </button>
            {#if followed}
              <button
                class="btn small"
                onclick={() => nav.go({ name: 'playlist', id: followed.playlist })}
              >
                <Icon name="refresh" size={14} /> In sync · open in Melody
              </button>
            {:else}
              <button
                class="btn small"
                disabled={imports.busy}
                title="Makes a Melody playlist that follows this one"
                onclick={() => imports.spotify(openLink)}
              >
                <Icon name="import" size={14} /> Sync to Melody
              </button>
            {/if}
          </div>
        {/if}
        <TrackList tracks={tracks.data} />
      {/if}
    {/if}
  {/if}
</div>

<style>
  .import {
    display: flex;
    flex-direction: column;
    gap: 10px;
    max-width: 720px;
    padding: 16px;
    margin-bottom: 24px;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--card);
  }
  .import > div:first-child {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .import-row {
    display: flex;
    gap: 8px;
  }
  .import-row input {
    flex: 1;
  }
  .auto {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    max-width: 720px;
    margin: 12px 0;
  }
  .auto span {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .auto input {
    margin-top: 3px;
    accent-color: var(--accent);
  }
  .trouble {
    max-width: 720px;
    color: var(--danger);
  }
  .setup {
    max-width: 620px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .setup a {
    color: var(--accent);
  }
  ol {
    margin: 0;
    padding-left: 20px;
    line-height: 1.8;
  }
  code {
    background: var(--card);
    padding: 1px 6px;
    border-radius: 4px;
    user-select: all;
  }
  .row {
    display: flex;
    gap: 8px;
  }
  .row input {
    flex: 1;
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 10px;
  }
  .small {
    font-size: 0.85em;
  }
  .remote {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px;
    margin-bottom: 16px;
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 12px;
    flex-wrap: wrap;
  }
  .now {
    flex: 1;
    min-width: 180px;
    display: flex;
    flex-direction: column;
  }
  .ctl {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .play {
    width: 38px;
    height: 38px;
    border-radius: 50%;
    background: var(--fg);
    color: var(--bg);
    display: grid;
    place-items: center;
  }
  .dev {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
    gap: 18px;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 8px 0 12px;
  }
  .bar h2 {
    margin: 0;
  }
  .wide {
    max-width: 480px;
    margin-bottom: 12px;
  }
</style>
