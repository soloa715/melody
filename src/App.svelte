<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { cubicOut } from 'svelte/easing';
  import { fly } from 'svelte/transition';
  import { api, initServer, isPhone, isTauri, onEvent } from './lib/api';
  import { updates } from './lib/updates.svelte';
  import UpdateBanner from './lib/components/UpdateBanner.svelte';
  import { prefetch, ytdlp } from './lib/ytdlp.svelte';
  import { deck } from './lib/deck.svelte';
  import { player } from './lib/player.svelte';
  import { followBackButton, library, nav, settings, toast } from './lib/state.svelte';
  import Sidebar from './lib/components/Sidebar.svelte';
  import PlayerBar from './lib/components/PlayerBar.svelte';
  import NowPlaying from './lib/components/NowPlaying.svelte';
  import QueuePanel from './lib/components/QueuePanel.svelte';
  import SoundPanel from './lib/components/SoundPanel.svelte';
  import Overlays from './lib/components/Overlays.svelte';
  import Icon from './lib/components/Icon.svelte';
  import Home from './lib/views/Home.svelte';
  import Songs from './lib/views/Songs.svelte';
  import Albums from './lib/views/Albums.svelte';
  import AlbumView from './lib/views/AlbumView.svelte';
  import Artists from './lib/views/Artists.svelte';
  import ArtistView from './lib/views/ArtistView.svelte';
  import Downloads from './lib/views/Downloads.svelte';
  import Favorites from './lib/views/Favorites.svelte';
  import PlaylistView from './lib/views/PlaylistView.svelte';
  import Search from './lib/views/Search.svelte';
  import Settings from './lib/views/Settings.svelte';
  import ServerView from './lib/views/ServerView.svelte';
  import ItemPage from './lib/views/ItemPage.svelte';
  import Connect from './lib/views/Connect.svelte';
  import Spotify from './lib/views/Spotify.svelte';
  import VideoDock from './lib/components/VideoDock.svelte';
  import './lib/outside.svelte';
  import Import from './lib/views/Import.svelte';
  import SmartView from './lib/views/SmartView.svelte';
  import Duplicates from './lib/views/Duplicates.svelte';
  import TagEditor from './lib/components/TagEditor.svelte';
  import Recap from './lib/views/Recap.svelte';
  import MiniPlayer from './lib/components/MiniPlayer.svelte';
  import { remote, setMini, theme, updateArtAccent } from './lib/extras.svelte';
  import { downloads } from './lib/downloads.svelte';
  import { sendToCar } from './lib/car.svelte';
  import { libraryChanged as tellWatch } from './lib/watch.svelte';
  import { net } from './lib/net.svelte';
  import { imports } from './lib/imports.svelte';
  import { devices } from './lib/sync.svelte';
  import { ms, ui } from './lib/ui.svelte';
  import PhoneBar from './lib/components/PhoneBar.svelte';
  import PhoneNowPlaying from './lib/components/PhoneNowPlaying.svelte';
  import PhoneTabs from './lib/components/PhoneTabs.svelte';
  import Sheet from './lib/components/Sheet.svelte';
  import Library from './lib/views/Library.svelte';
  import DevicesSheet from './lib/components/DevicesSheet.svelte';

  // Pages reached from the tabs or the sidebar don't need a back button.
  const TABS = ['home', 'search', 'library', 'settings'];
  const SIDEBAR = ['home', 'library', 'favorites', 'downloads', 'settings', 'playlist', 'search'];

  let main: HTMLElement | undefined = $state();
  let ready = $state(false);

  onMount(async () => {
    try {
      if (!isTauri) {
        (await import('./lib/demo')).installDemo();
        // Handy for poking at the player from the browser console in demo mode.
        if (import.meta.env.DEV) (window as unknown as { player: unknown }).player = player;
      }
      await initServer();
      // Before the player restores its queue: YouTube plays as audio only with yt-dlp.
      await ytdlp.refresh();
      onEvent('ytdlp-changed', () => ytdlp.refresh());
      updates.start();
      player.onSkipped = (t, why) =>
        toast(`Skipped "${t.title}": ${why || "it couldn't be played"}`);
      player.hasCopy = downloads.has;
      player.init();
      net.start();
      remote.init();
      devices.refresh();
      imports.loadLinks();
      await library.refresh();
      await downloads.refresh();
      downloads.restore();
      // Android, first start: ask to read the phone's music and add its Music folder.
      if (isPhone && !library.folders.length && !localStorage.getItem('phone-music-asked')) {
        localStorage.setItem('phone-music-asked', '1');
        if (await api.phoneMusicAccess().catch(() => false)) await library.refresh();
      }
      // Pick up songs added or removed while Melody was closed.
      if (isTauri && library.folders.length) library.rescan(true);
    } catch (e) {
      toast(`Startup problem: ${e}`, 'error');
    }
    ready = true;
    if (isTauri) api.playerReady();
  });

  // The data saver and downloads follow the kind of connection.
  $effect(() => {
    void settings.dataSaver;
    untrack(() => net.check());
  });
  $effect(() => {
    if (ready && !net.waits) untrack(() => downloads.resume());
  });
  $effect(() => {
    void library.version;
    void downloads.tracks;
    if (ready)
      untrack(() => {
        sendToCar();
        tellWatch();
      });
  });

  // Get the next online songs ready while this one plays, so skipping is instant.
  $effect(() => {
    const i = player.index;
    const q = player.queue;
    if (i >= 0) prefetch(q.slice(i + 1, i + 3));
  });

  // Playlists that stay downloaded may have new songs.
  $effect(() => {
    void library.version;
    if (ready) untrack(() => downloads.checkKept());
  });

  // Theme + accent colour.
  $effect(() => {
    const root = document.documentElement;
    const dark =
      settings.theme === 'dark' ||
      (settings.theme === 'system' && matchMedia('(prefers-color-scheme: dark)').matches);
    root.dataset.theme = dark ? 'dark' : 'light';
    root.style.setProperty('--accent', (settings.artTheme && theme.tint) || settings.accent);
  });

  // Album-art colours follow the playing song.
  $effect(() => {
    void deck.current?.art;
    updateArtAccent();
  });

  followBackButton();
  $effect(() => {
    document.documentElement.dataset.motion = ui.motion ? 'on' : 'off';
  });

  // A page starts at its top; going back returns to where you were on it.
  const pageKey = $derived(
    nav.route.name === 'search' ? 'search' : JSON.stringify($state.snapshot(nav.route)),
  );
  const scrolls = new Map<string, number>();
  let scrollKey = '';
  $effect(() => {
    scrollKey = pageKey;
    const to = nav.move === 'back' ? (scrolls.get(pageKey) ?? 0) : 0;
    const until = performance.now() + 600;
    const go = async () => {
      await tick();
      if (!main || scrollKey !== key) return;
      main.scrollTo(0, to);
      // Lists that are still loading aren't tall enough yet.
      if (main.scrollTop < to - 1 && performance.now() < until) requestAnimationFrame(go);
    };
    const key = pageKey;
    go();
  });
  const slideIn = () => {
    const d = ui.compact ? 28 : 10;
    return nav.move === 'tab'
      ? { y: 12, duration: ms(240), easing: cubicOut }
      : { x: nav.move === 'back' ? -d : d, duration: ms(260), easing: cubicOut };
  };

  // Web links open in the system browser, not inside Melody.
  async function onClick(e: MouseEvent) {
    const a = (e.target as HTMLElement).closest?.('a[href^="http"]') as HTMLAnchorElement | null;
    if (!a || !isTauri) return;
    e.preventDefault();
    const { openUrl } = await import('@tauri-apps/plugin-opener');
    await openUrl(a.href);
  }

  function onKey(e: KeyboardEvent) {
    const el = e.target as HTMLElement;
    if (el.closest('input, textarea, select, [contenteditable]')) return;
    const ctrl = e.ctrlKey || e.metaKey;
    const k = e.key;
    if (k === ' ' && !el.closest('button')) {
      e.preventDefault();
      deck.toggle();
    } else if (k === 'ArrowRight') {
      e.preventDefault();
      if (ctrl) deck.next();
      else deck.skip(5);
    } else if (k === 'ArrowLeft') {
      e.preventDefault();
      if (ctrl) deck.prev();
      else deck.skip(-5);
    } else if (k === 'ArrowUp' && !el.closest('[role=option]')) {
      e.preventDefault();
      deck.setVolume(deck.volume + 0.05);
    } else if (k === 'ArrowDown' && !el.closest('[role=option]')) {
      e.preventDefault();
      deck.setVolume(deck.volume - 0.05);
    } else if ((ctrl && /^[fk]$/i.test(k)) || k === '/') {
      e.preventDefault();
      nav.nowPlaying = false;
      document.querySelector<HTMLInputElement>('.side input[type=search]')?.focus();
    } else if (ctrl || e.altKey) {
      return;
    } else if (k === 'm') deck.toggleMute();
    else if (k === 's') deck.toggleShuffle();
    else if (k === 'r') deck.cycleRepeat();
    else if (k === 'l') nav.nowPlaying = !nav.nowPlaying;
    else if (k === 'q') ((nav.queueOpen = !nav.queueOpen), (nav.soundOpen = false));
    else if (k === 'e') ((nav.soundOpen = !nav.soundOpen), (nav.queueOpen = false));
    else if (k === '[') player.setSpeed(player.fx.speed - 0.05);
    else if (k === ']') player.setSpeed(player.fx.speed + 0.05);
    else if (k === '\\') player.cycleLoop();
    else if (k === 'p') setMini(!nav.mini);
    else if (k === '?') nav.go({ name: 'settings', page: 'shortcuts' });
    else if (k === 'Escape') nav.nowPlaying = false;
    else if (k === 'Backspace') nav.back();
  }

  // The back button on the side of a mouse.
  function onMouse(e: MouseEvent) {
    if (e.button !== 3 || isPhone) return;
    e.preventDefault();
    nav.back();
  }
</script>

<svelte:window onkeydown={onKey} onclick={onClick} onmouseup={onMouse} />

{#if nav.mini}
  <MiniPlayer />
{:else}
  <div class="app" class:compact={ui.compact}>
    {#if !ui.compact}<Sidebar />{/if}
    <div class="content">
      <main bind:this={main} onscroll={() => main && scrolls.set(scrollKey, main.scrollTop)}>
        <div class="update-slot"><UpdateBanner /></div>
        {#if nav.history.length && !(ui.compact ? TABS : SIDEBAR).includes(nav.route.name)}
          <button class="back icon" aria-label="Back" onclick={() => nav.back()}>
            <Icon name="back" size={22} />
          </button>
        {/if}
        {#if !ready}
          <div class="page loading" role="status" aria-label="Loading your library">
            {#each [40, 100, 100, 70, 100] as w}
              <i class="skeleton" style:width="{w}%" style:height="{w === 100 ? 120 : 30}px"></i>
            {/each}
          </div>
        {:else}
          {#key pageKey}
            <div in:fly={slideIn()}>
              {#if nav.route.name === 'home'}
                <Home />
              {:else if nav.route.name === 'songs'}
                <Songs />
              {:else if nav.route.name === 'albums'}
                <Albums />
              {:else if nav.route.name === 'album'}
                {#key nav.route.album + nav.route.artist}
                  <AlbumView album={nav.route.album} artist={nav.route.artist} />
                {/key}
              {:else if nav.route.name === 'artists'}
                <Artists />
              {:else if nav.route.name === 'artist'}
                {#key nav.route.artist}
                  <ArtistView artist={nav.route.artist} />
                {/key}
              {:else if nav.route.name === 'favorites'}
                <Favorites />
              {:else if nav.route.name === 'downloads'}
                <Downloads />
              {:else if nav.route.name === 'playlist'}
                <PlaylistView id={nav.route.id} />
              {:else if nav.route.name === 'search'}
                <Search query={nav.route.query} />
              {:else if nav.route.name === 'settings'}
                <Settings page={nav.route.page} />
              {:else if nav.route.name === 'server'}
                {#key nav.route.id}
                  <ServerView id={nav.route.id} />
                {/key}
              {:else if nav.route.name === 'item'}
                {#key nav.route.source + nav.route.kind + nav.route.id}
                  <ItemPage
                    source={nav.route.source}
                    kind={nav.route.kind}
                    id={nav.route.id}
                    title={nav.route.title}
                  />
                {/key}
              {:else if nav.route.name === 'spotify'}
                <Spotify />
              {:else if nav.route.name === 'import'}
                <Import />
              {:else if nav.route.name === 'smart'}
                {#key nav.route.id}
                  <SmartView id={nav.route.id} />
                {/key}
              {:else if nav.route.name === 'duplicates'}
                <Duplicates />
              {:else if nav.route.name === 'recap'}
                <Recap />
              {:else if nav.route.name === 'connect'}
                <Connect />
              {:else if nav.route.name === 'library'}
                <Library />
              {/if}
            </div>
          {/key}
        {/if}
      </main>
      {#if nav.nowPlaying && !ui.compact}
        <NowPlaying />
      {/if}
    </div>
    {#if ui.compact}
      <div class="dock"><PhoneBar /><PhoneTabs /></div>
    {:else if nav.queueOpen}
      <QueuePanel />
    {:else if nav.soundOpen}
      <SoundPanel />
    {/if}
    {#if !ui.compact}<div class="player"><PlayerBar /></div>{/if}
  </div>
  {#if ui.compact}
    {#if nav.nowPlaying && deck.current}<PhoneNowPlaying />{/if}
    {#if nav.queueOpen}
      <Sheet label="Queue" tall onclose={() => (nav.queueOpen = false)}><QueuePanel /></Sheet>
    {/if}
    {#if nav.soundOpen}
      <Sheet label="Sound" tall onclose={() => (nav.soundOpen = false)}><SoundPanel /></Sheet>
    {/if}
  {/if}
{/if}
<VideoDock />
<Overlays />
{#if nav.devicesOpen}<DevicesSheet />{/if}
<TagEditor />

<style>
  .app {
    height: 100vh;
    height: 100dvh;
    display: grid;
    grid-template-columns: auto 1fr auto;
    grid-template-rows: 1fr auto;
    grid-template-areas:
      'side content queue'
      'player player player';
    position: relative;
    overflow: hidden;
  }
  .app > :global(.side) {
    grid-area: side;
  }
  .app > :global(.queue) {
    grid-area: queue;
  }
  /* Small windows: the panel lies over the page. Its own column is empty then, and it would
     have no width there. */
  @media (max-width: 1000px) {
    .app > :global(.queue) {
      grid-area: content;
    }
  }
  .content {
    grid-area: content;
    position: relative;
    min-width: 0;
    min-height: 0;
  }
  main {
    height: 100%;
    overflow-y: auto;
    position: relative;
  }
  .update-slot:not(:empty) {
    padding: 20px 32px 0;
  }
  @media (max-width: 700px) {
    .update-slot:not(:empty) {
      padding: 14px 16px 0;
    }
  }
  .player {
    grid-area: player;
  }
  .back {
    position: sticky;
    top: 12px;
    left: 12px;
    margin: 12px 0 -48px 12px;
    z-index: 5;
    background: var(--card);
    border-radius: 50%;
    width: 36px;
    height: 36px;
  }
  .loading {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .app.compact {
    display: block;
  }
  .compact .content {
    height: 100%;
  }
  .compact main {
    padding-bottom: 150px;
    scrollbar-width: none;
  }
  .compact main::-webkit-scrollbar {
    display: none;
  }
  /* The page fades out under the small player and the tabs. */
  .dock {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    padding-top: 26px;
    background: linear-gradient(transparent, var(--bg) 34px);
    pointer-events: none;
    z-index: 10;
  }
  .dock > :global(*) {
    pointer-events: auto;
  }
</style>
