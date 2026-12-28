<script lang="ts">
  import SpeechSettings from '../components/SpeechSettings.svelte';
  import DevicesSettings from '../components/DevicesSettings.svelte';
  import {
    api,
    isPhone,
    isTauri,
    pickFolder,
    pickProgram,
    type BackgroundOptions,
    type CacheInfo,
  } from '../api';
  import { LANGUAGES } from '../translation.svelte';
  import { net } from '../net.svelte';
  import YtdlpSetup from '../components/YtdlpSetup.svelte';
  import { ytdlp } from '../ytdlp.svelte';
  import { updates } from '../updates.svelte';
  import { library, nav, saveSettings, settings, toast } from '../state.svelte';
  import Icon from '../components/Icon.svelte';
  import SettingsGroup from '../components/SettingsGroup.svelte';
  import { downloads } from '../downloads.svelte';
  import { formatSize, plural } from '../format';
  import { settingsPage } from '../settingsPage.svelte';
  import { ui } from '../ui.svelte';
  import SettingsPart from '../components/SettingsPart.svelte';
  import { onMount, tick } from 'svelte';
  import { remote } from '../extras.svelte';

  let { page }: { page?: string } = $props();

  // Computers show everything below each other, with a list that jumps to each part; phones
  // list the groups.
  // `own`: its first group has the same name, so the part needs no title.
  const PAGES: { id: string; label: string; icon: string; own?: boolean }[] = [
    { id: 'look', label: 'Appearance', icon: 'sparkle', own: true },
    { id: 'music', label: 'Music library', icon: 'music' },
    { id: 'lyrics', label: 'Lyrics', icon: 'lyrics', own: true },
    { id: 'storage', label: 'Downloads & storage', icon: 'download' },
    { id: 'devices', label: 'Devices', icon: 'devices' },
    { id: 'accounts', label: 'Accounts & sharing', icon: 'link' },
    ...(isPhone
      ? []
      : [{ id: 'shortcuts', label: 'Keyboard shortcuts', icon: 'sliders', own: true }]),
    { id: 'about', label: 'Updates & playback', icon: 'refresh' },
  ];
  // svelte-ignore state_referenced_locally
  settingsPage.open = PAGES.some((p) => p.id === page) ? page! : 'look';
  settingsPage.find = '';

  let root: HTMLElement | undefined = $state();
  const parts = () => [...(root?.querySelectorAll<HTMLElement>('[data-part]') ?? [])];
  /** Until when scrolling is our own, so the list keeps showing the part that was picked. */
  let jumping = 0;
  function jump(id: string, smooth = ui.motion) {
    settingsPage.open = id;
    jumping = Date.now() + (smooth ? 900 : 200);
    const behavior = smooth ? 'smooth' : 'auto';
    // The first part starts at the top of the page, with the title above it.
    if (id === PAGES[0].id) root?.closest('main')?.scrollTo({ top: 0, behavior });
    else
      parts()
        .find((p) => p.dataset.part === id)
        ?.scrollIntoView({ behavior, block: 'start' });
  }
  async function pick(id: string) {
    settingsPage.find = '';
    await tick();
    jump(id);
  }
  onMount(() => {
    const box = root?.closest('main');
    if (!box || ui.compact) return;
    // Opened at a part: go there after the page has been put at its top.
    const first = settingsPage.open;
    if (first !== PAGES[0].id) {
      jumping = Date.now() + 500;
      requestAnimationFrame(() => requestAnimationFrame(() => jump(first, false)));
    }
    const follow = () => {
      if (Date.now() < jumping || settingsPage.find.trim()) return;
      const all = parts().filter((p) => p.offsetHeight);
      const top = box.getBoundingClientRect().top + 120;
      const ended = box.scrollTop + box.clientHeight >= box.scrollHeight - 4;
      const above = all.filter((p) => p.getBoundingClientRect().top <= top);
      const now = ended ? all[all.length - 1] : above[above.length - 1];
      settingsPage.open = now?.dataset.part ?? 'look';
    };
    box.addEventListener('scroll', follow, { passive: true });
    return () => box.removeEventListener('scroll', follow);
  });

  const ACCENTS = [
    '#f0b44c',
    '#00d9ff',
    '#ff00aa',
    '#ffd700',
    '#00ff88',
    '#ff3366',
    '#aa66ff',
    '#ff8800',
    '#3399ff',
  ];

  let discordId = $state('');
  if (isTauri) api.discordAppId().then((id) => (discordId = id));
  async function saveDiscordId() {
    await api.setDiscordAppId(discordId);
    toast('Discord status updated');
  }

  let cache = $state<CacheInfo | null>(null);
  const loadCache = () => api.cacheInfo().then((c) => (cache = c));
  loadCache();
  async function saveCache() {
    if (!cache) return;
    await api.setCache(cache.enabled, cache.limit_mb);
    loadCache();
  }
  async function clearCache() {
    await api.clearCache();
    toast('Song cache cleared');
    loadCache();
  }

  let background = $state<BackgroundOptions | null>(null);
  if (!isPhone) {
    api
      .backgroundOptions()
      .then((b) => (background = b))
      .catch(() => {});
  }
  async function saveBackground() {
    if (!background) return;
    try {
      await api.setBackgroundOptions($state.snapshot(background));
    } catch (e) {
      toast(String(e), 'error');
      background = await api.backgroundOptions();
    }
  }

  let carStart = $state(false);
  const checkCar = () => {
    if (isPhone && !document.hidden)
      api
        .phoneCarStart(false)
        .then((on) => (carStart = on))
        .catch(() => {});
  };
  checkCar();
  const allowCar = () => api.phoneCarStart(true).catch((e) => toast(String(e), 'error'));

  let downloadDir = $state('');
  api.downloadDir().then((d) => (downloadDir = d));
  async function pickDownloadDir() {
    const p = await pickFolder('Save downloaded songs in');
    if (!p) return;
    await api.setDownloadDir(p);
    downloadDir = p;
    toast('Downloaded songs will be saved there');
  }
  async function pickYtdlp() {
    const p = await pickProgram();
    if (p) await ytdlp.setPath(p);
  }

  async function add() {
    if (isPhone) {
      // Android has no folder picker for apps like Melody: ask for the phone's music.
      if (await api.phoneMusicAccess().catch(() => false)) {
        await library.refresh();
        library.rescan();
      } else toast('Melody needs permission to read the music on this phone');
      return;
    }
    const p = await pickFolder();
    if (p) await library.addFolder(p);
  }

  let lbUser = $state('');
  let lbToken = $state('');
  async function startRemote() {
    try {
      await remote.start();
    } catch (e) {
      toast(`Could not start the remote: ${e}`);
    }
  }
  async function copyRemote() {
    if (!remote.url) return;
    await navigator.clipboard.writeText(remote.url).catch(() => {});
    toast('Link copied');
  }

  api.listenbrainzUser().then((u) => (lbUser = u));
  async function connectLb(e: SubmitEvent) {
    e.preventDefault();
    try {
      lbUser = await api.setListenbrainzToken(lbToken);
      lbToken = '';
      toast(`Scrobbling to ListenBrainz as ${lbUser}`);
    } catch (err) {
      toast(String(err), 'error');
    }
  }
  async function disconnectLb() {
    await api.setListenbrainzToken('');
    lbUser = '';
  }

  $effect(() => {
    // Persist whenever any setting changes.
    JSON.stringify(settings);
    saveSettings();
  });
</script>

<svelte:document onvisibilitychange={checkCar} />

{#snippet groups(part?: string)}
  <SettingsGroup
    page="look"
    words="dark light theme accent color blur art animations motion vibrate"
    title="Appearance"
    icon="sparkle"
    hint="Theme, colors and animations"
  >
    <label class="field">
      <span>Theme</span>
      <select bind:value={settings.theme}>
        <option value="dark">Dark</option>
        <option value="light">Light</option>
        <option value="system">Match system</option>
      </select>
    </label>
    <div class="field">
      <span>Accent color</span>
      <div class="swatches">
        {#each ACCENTS as c}
          <button
            class="swatch"
            class:on={settings.accent === c}
            style:background={c}
            aria-label="Accent {c}"
            onclick={() => (settings.accent = c)}
          ></button>
        {/each}
        <input type="color" bind:value={settings.accent} aria-label="Custom accent color" />
      </div>
    </div>
    <label class="field check">
      <input type="checkbox" bind:checked={settings.blurBackground} />
      <span>Blurred album art behind Now Playing</span>
    </label>
    <label class="field check">
      <input type="checkbox" bind:checked={settings.artTheme} />
      <span>Take the accent color from the album art of the playing song</span>
    </label>
    <label class="field check">
      <input type="checkbox" bind:checked={settings.motion} />
      <span>Animations (pages, lists, buttons)</span>
    </label>
    {#if ui.reduced && settings.motion}
      <p class="muted small">
        Off right now, because animations are off in your system settings (on Windows:
        Accessibility, Visual effects).
      </p>
    {/if}
    {#if isPhone}
      <label class="field check">
        <input type="checkbox" bind:checked={settings.haptics} />
        <span>Vibrate lightly on swipes and likes</span>
      </label>
    {/if}
  </SettingsGroup>

  {#if background}
    <SettingsGroup
      page="look"
      words="tray close window background start windows autostart login minimize hide quit"
      title="In the background"
      icon="mini"
      hint="Closing the window and starting with the computer"
    >
      <label class="field">
        <span>When I close the window</span>
        <select bind:value={background.close} onchange={saveBackground}>
          <option value="playing">Stay in the tray while playing</option>
          <option value="always">Always stay in the tray</option>
          <option value="never">Quit Melody</option>
        </select>
      </label>
      <label class="field check">
        <input type="checkbox" bind:checked={background.autostart} onchange={saveBackground} />
        <span>Start Melody in the tray when this computer starts</span>
      </label>
      <p class="muted small">
        Click the tray icon to open Melody again. Right-click it to control the music or quit.
      </p>
    </SettingsGroup>
  {/if}

  <SettingsGroup
    page="music"
    words="add folder scan rescan files"
    title="Music folders"
    icon="folder"
    hint="Where Melody looks for songs"
  >
    <p class="muted">Melody scans these folders (and everything inside them) for music.</p>
    <ul class="folders">
      {#each library.folders as f (f)}
        <li>
          <Icon name="folder" size={18} />
          <span class="path">{f}</span>
          <button
            class="icon"
            aria-label="Remove folder"
            title="Remove folder"
            onclick={() => library.removeFolder(f)}
          >
            <Icon name="trash" size={16} />
          </button>
        </li>
      {:else}
        <li class="muted">No folders yet.</li>
      {/each}
    </ul>
    <div class="row">
      <button class="btn primary" onclick={add} disabled={!isTauri}>
        <Icon name="plus" size={16} />
        {isPhone ? 'Find music on this phone' : 'Add folder'}
      </button>
      <button
        class="btn"
        onclick={() => library.rescan()}
        disabled={!library.folders.length || (library.scan !== null && !library.scan.done)}
      >
        <Icon name="refresh" size={16} /> Rescan library
      </button>
    </div>
    {#if library.scan && !library.scan.done}
      <progress max={library.scan.total || 1} value={library.scan.scanned}></progress>
    {/if}
  </SettingsGroup>

  <SettingsGroup
    page="music"
    title="More music"
    icon="plus"
    hint="Spotify, playlists from other apps and your own servers"
    words="spotify import connect navidrome jellyfin plex subsonic webdav server"
  >
    <div class="ytdlp-row">
      <button class="btn" onclick={() => nav.go({ name: 'spotify' })}>Spotify</button>
      <button class="btn" onclick={() => nav.go({ name: 'import' })}>Import a playlist</button>
      <button class="btn" onclick={() => nav.go({ name: 'connect' })}>Connect a server</button>
    </div>
  </SettingsGroup>

  <SettingsGroup
    page="music"
    words="duplicates tags edit info"
    title="Library tools"
    icon="album"
    hint="Find duplicate songs"
  >
    <p class="muted small">
      Melody watches your music folders and picks up added or removed songs on its own. {isPhone
        ? 'Hold a song'
        : 'Right-click a song'}
      and choose <b>Edit info…</b> to change its tags.
    </p>
    <button class="btn" onclick={() => nav.go({ name: 'duplicates' })}>Find duplicates</button>
  </SettingsGroup>

  <SettingsGroup
    page="lyrics"
    words="lrclib size words animation translate translation language latin letters arabic"
    title="Lyrics"
    icon="lyrics"
    hint="Size, animations and where they come from"
  >
    <label class="field check">
      <input type="checkbox" bind:checked={settings.autoFetchLyrics} />
      <span>Find lyrics online automatically (LRCLIB)</span>
    </label>
    <label class="field check">
      <input type="checkbox" bind:checked={settings.lyricAnimations} />
      <span>Word animations (glow, bounce, wave…)</span>
    </label>
    {#if ui.reduced && settings.motion}
      <p class="muted small">
        Animations are off in your system settings. The words of the lyrics still move; turn this
        off to stop them.
      </p>
    {/if}
    <label class="field">
      <span>Make key words stand out</span>
      <select bind:value={settings.lyricHighlights}>
        <option value="full">Color, size and movement</option>
        <option value="subtle">Color only</option>
        <option value="off">Off</option>
      </select>
    </label>
    {#if isPhone}
      <label class="field check">
        <input type="checkbox" bind:checked={settings.lyricsAwake} />
        <span>Keep the screen on while lyrics are open</span>
      </label>
    {/if}
    <label class="field">
      <span>Translation under each line</span>
      <select bind:value={settings.lyricLanguage}>
        <option value="">Off</option>
        {#each Object.entries(LANGUAGES) as [code, name] (code)}
          <option value={code}>{name}</option>
        {/each}
      </select>
    </label>
    <label class="field check">
      <input type="checkbox" bind:checked={settings.lyricLatin} />
      <span>Also write Arabic and other scripts in Latin letters</span>
    </label>
    <p class="muted small">
      Google Translate does both. The words of a song are sent to it only while one of these is on.
    </p>
    <label class="field">
      <span>Lyric size</span>
      <input type="range" min="0.6" max="1.6" step="0.05" bind:value={settings.lyricSize} />
    </label>
    <p class="muted small">
      Melody also uses <code>.lrc</code> files next to your songs and lyrics embedded in the tags.
    </p>
  </SettingsGroup>

  <SettingsGroup
    page="lyrics"
    title="Lyrics by listening"
    icon="wave"
    hint="A model on your computer writes and times lyrics"
    words="speech whisper ollama timing graphics card gpu model language ai"
  >
    <SpeechSettings />
  </SettingsGroup>

  {#if isPhone}
    <SettingsGroup
      page="devices"
      title="Android Auto"
      icon="devices"
      hint={carStart ? 'Starts from the car' : 'Open Melody from the car'}
      words="car drive driving auto start"
    >
      <p class="muted small">
        {carStart
          ? 'Start from the car is on: pick a song on the car screen, and Melody opens on your phone by itself.'
          : 'Let the car open Melody, so you can leave the phone in your pocket. Choose Melody in the list Android shows and turn on "Allow display over other apps". Android only lets an app open by itself with that switch on; Melody never draws over other apps.'}
      </p>
      <button class="btn" onclick={allowCar}>
        {carStart ? 'Change in Android' : 'Start from the car'}
      </button>
      <p class="muted small">
        Is the switch grey? Open Melody's app info in Android, tap the three dots and choose "Allow
        restricted settings".
      </p>
      <p class="muted small">
        Melody missing on the car screen? In the Android Auto settings, tap the version ten times,
        open the developer settings and turn on "Unknown sources".
      </p>
    </SettingsGroup>
    <SettingsGroup
      page="devices"
      title="Watch"
      icon="devices"
      hint="Melody on a Wear OS watch"
      words="wear os smartwatch wrist galaxy pixel"
    >
      <p class="muted small">
        Melody's watch app plays, searches and downloads by itself, and can also control this phone.
        Keep Melody open here for a moment after you open it on the watch, so your playlists and
        favorites get there. The file is next to the phone's on Melody's GitHub page, which also
        explains how to install it.
      </p>
      <p class="muted small">
        {carStart
          ? 'The watch can also start Melody here while it is closed.'
          : 'To start Melody here from the watch while it is closed, turn on "Start from the car" above. It does the same for the watch.'}
      </p>
    </SettingsGroup>
    <SettingsGroup
      page="storage"
      title="Mobile data"
      icon="sliders"
      hint="Use less data away from Wi-Fi"
      words="data saver quality wifi metered"
    >
      <label class="field check">
        <input type="checkbox" bind:checked={settings.dataSaver} />
        <span>Data saver: smaller songs on mobile data (about half the size)</span>
      </label>
      <label class="field check">
        <input type="checkbox" bind:checked={settings.wifiDownloads} />
        <span>Download only on Wi-Fi</span>
      </label>
      <p class="muted small">
        {net.metered ? 'You are on mobile data now.' : 'You are on Wi-Fi now.'}
      </p>
    </SettingsGroup>
  {/if}

  <SettingsGroup
    page="storage"
    title="Downloads"
    icon="download"
    hint="Songs you can play without internet"
    words="offline save folder files remove space"
  >
    <div class="ytdlp-row">
      <span class="grow">
        {downloads.tracks.length
          ? `${plural(downloads.tracks.length, 'song')} · ${formatSize(downloads.bytes)}`
          : 'Nothing downloaded yet'}
      </span>
      <button class="btn" onclick={() => nav.go({ name: 'downloads' })}>Show downloads</button>
      <button
        class="btn"
        disabled={!downloads.tracks.length}
        onclick={() => {
          for (const p of downloads.kept) downloads.keep(p, false);
          downloads.remove(downloads.tracks);
        }}>Remove all</button
      >
    </div>
    <p class="muted small">
      Press the download button on a song or a playlist. Downloads stay until you remove them. A
      downloaded playlist also downloads the songs you add to it later.
    </p>
    {#if !isPhone}
      <div class="field">
        <span>“Save as a file” puts songs in</span>
        <div class="ytdlp-row">
          <code class="grow">{downloadDir || '…'}</code>
          <button class="btn" onclick={pickDownloadDir}>Change…</button>
        </div>
      </div>
    {/if}
  </SettingsGroup>

  <SettingsGroup
    page="storage"
    words="space disk offline limit clear"
    title="Song cache"
    icon="import"
    hint="Songs you played, kept to start at once"
  >
    {#if cache}
      <label class="field">
        <span
          >Keep songs on this {isPhone ? 'phone' : 'computer'} so they start instantly (and the next ones
          in the queue)</span
        >
        <input type="checkbox" bind:checked={cache.enabled} onchange={saveCache} />
      </label>
      <label class="field">
        <span>Use up to</span>
        <select bind:value={cache.limit_mb} onchange={saveCache} disabled={!cache.enabled}>
          <option value={512}>500 MB (about 100 songs)</option>
          <option value={1024}>1 GB (about 250 songs)</option>
          <option value={2048}>2 GB (about 500 songs)</option>
          <option value={5120}>5 GB (about 1,200 songs)</option>
          <option value={10240}>10 GB (about 2,500 songs)</option>
          <option value={20480}>20 GB (about 5,000 songs)</option>
        </select>
      </label>
      <div class="ytdlp-row">
        <span class="muted grow">
          {cache.songs}
          {cache.songs === 1 ? 'song' : 'songs'} · {formatSize(cache.used_bytes)} used. The songs played
          longest ago make room for new ones.
        </span>
        <button class="btn" onclick={clearCache} disabled={!cache.songs}>Clear</button>
      </div>
    {/if}
  </SettingsGroup>

  {#if !part || part === 'devices'}<DevicesSettings />{/if}

  {#if !isPhone}<SettingsGroup
      page="devices"
      words="web page wifi control link"
      title="Phone remote"
      icon="devices"
      hint="Control Melody from a phone"
    >
      {#if !isTauri}
        <p class="muted small">The phone remote works in the desktop app.</p>
      {:else if remote.url}
        <p>
          Open this address on a phone or tablet on the same Wi-Fi to control Melody:
          <br /><b class="url">{remote.url}</b>
        </p>
        <div class="row-btns">
          <button class="btn" onclick={copyRemote}>Copy link</button>
          <button class="btn" onclick={() => remote.stop()}>Turn off</button>
        </div>
      {:else}
        <p class="muted small">
          Control playback from any phone on your network with a web page. No app to install; the
          link has a secret key so only people you share it with can use it.
        </p>
        <button class="btn" onclick={startRemote}>Turn on</button>
      {/if}
    </SettingsGroup>{/if}

  <SettingsGroup
    page="accounts"
    words="listenbrainz token history"
    title="Scrobbling"
    icon="wave"
    hint="Send your plays to ListenBrainz"
  >
    {#if lbUser}
      <p>Sending what you play to ListenBrainz as <b>{lbUser}</b>.</p>
      <button class="btn" onclick={disconnectLb}>Disconnect</button>
    {:else}
      <form class="lb" onsubmit={connectLb}>
        <label class="field">
          <span
            >ListenBrainz user token (from <a
              href="https://listenbrainz.org/settings/"
              target="_blank"
              rel="noreferrer">listenbrainz.org/settings</a
            >)</span
          >
          <input bind:value={lbToken} placeholder="Token" />
        </label>
        <button class="btn" type="submit" disabled={!lbToken.trim()}>Connect</button>
      </form>
    {/if}
  </SettingsGroup>

  {#if !isPhone}<SettingsGroup
      page="accounts"
      words="status presence profile application id"
      title="Discord"
      icon="server"
      hint="Show what you play"
    >
      <label class="field">
        <span>Show what I'm listening to on my Discord profile</span>
        <input type="checkbox" bind:checked={settings.discordPresence} />
      </label>
      {#if isTauri}
        <label class="field">
          <span>Discord application ID (leave empty to use Melody's)</span>
          <input bind:value={discordId} onchange={saveDiscordId} placeholder="Application ID" />
        </label>
      {/if}
      <p class="muted small">
        Discord shows the song, artist, cover and time left while the Discord app is open on this
        computer.
      </p>
    </SettingsGroup>{/if}

  {#if !isPhone}<SettingsGroup
      page="shortcuts"
      words="keys hotkeys"
      title="Keyboard shortcuts"
      icon="sliders"
      hint="Every key"
    >
      <dl class="keys">
        <dt>Space</dt>
        <dd>Play / pause</dd>
        <dt>← / →</dt>
        <dd>Seek 5 seconds</dd>
        <dt>Ctrl + ← / →</dt>
        <dd>Previous / next song</dd>
        <dt>↑ / ↓</dt>
        <dd>Volume</dd>
        <dt>M</dt>
        <dd>Mute</dd>
        <dt>S</dt>
        <dd>Shuffle</dd>
        <dt>R</dt>
        <dd>Repeat mode</dd>
        <dt>L</dt>
        <dd>Now playing & lyrics</dd>
        <dt>Q</dt>
        <dd>Queue</dd>
        <dt>E</dt>
        <dd>Sound: equalizer, crossfade, speed, sleep timer</dd>
        <dt>[ / ]</dt>
        <dd>Slower / faster</dd>
        <dt>\</dt>
        <dd>A-B loop: set start, set end, clear</dd>
        <dt>P</dt>
        <dd>Mini player</dd>
        <dt>/ or Ctrl + F</dt>
        <dd>Search</dd>
        <dt>Backspace</dt>
        <dd>Back (also the back button of a mouse)</dd>
        <dt>?</dt>
        <dd>This list</dd>
      </dl>
    </SettingsGroup>{/if}

  <SettingsGroup
    page="about"
    words="version check install new"
    title="Updates"
    icon="refresh"
    hint="Melody version"
  >
    {#if isTauri}
      <div class="ytdlp-row">
        <div class="grow">
          {#if updates.info?.available}
            <b>Melody {updates.info.latest} is available.</b>
            <span class="muted">You have {updates.info.current}.</span>
          {:else if updates.info}
            <b>Melody {updates.info.current}</b>
            <span class="muted">is the newest version.</span>
          {:else if updates.error}
            <span class="muted">{updates.error}</span>
          {:else}
            <span class="muted">Checking for updates…</span>
          {/if}
        </div>
        {#if updates.info?.available}
          <button
            class="btn primary"
            onclick={() => updates.install()}
            disabled={updates.installing}
          >
            {updates.installing
              ? 'Installing…'
              : updates.info.can_install
                ? 'Install and restart'
                : 'Download'}
          </button>
        {/if}
        <button class="btn" onclick={() => updates.check()} disabled={updates.checking}>
          {updates.checking ? 'Checking…' : 'Check now'}
        </button>
      </div>
      <p class="muted small">
        Melody checks its GitHub releases when it starts and every 12 hours. Updates are checked
        against the release's checksums before they install, and your library and settings stay as
        they are.{isPhone ? '' : ' yt-dlp updates itself in the background.'}
      </p>
    {:else}
      <p class="muted small">Updates work in the desktop app.</p>
    {/if}
  </SettingsGroup>

  {#if !isPhone}<SettingsGroup
      page="about"
      words="deno youtube ffmpeg engine online songs"
      title="Online songs (yt-dlp)"
      icon="youtube"
      hint="What finds and plays songs from the internet"
    >
      <YtdlpSetup compact />
      {#if isTauri}
        <div class="ytdlp-row">
          <button class="btn" onclick={pickYtdlp}>Use my own yt-dlp…</button>
          {#if ytdlp.status?.path && !ytdlp.status.managed}
            <button class="btn" onclick={() => ytdlp.setPath('')}>Find it automatically</button>
          {/if}
        </div>
      {/if}
    </SettingsGroup>{/if}
{/snippet}

<div class="page settings" bind:this={root}>
  {#snippet search()}
    <label class="searchbox">
      <Icon name="search" size={16} />
      <input type="search" placeholder="Find a setting" bind:value={settingsPage.find} />
    </label>
  {/snippet}

  <header class="page-head">
    <h1>Settings</h1>
    {#if ui.compact}{@render search()}{/if}
  </header>

  {#if ui.compact}
    {@render groups()}
  {:else}
    <div class="split">
      <nav aria-label="Settings pages">
        {@render search()}
        {#each PAGES as p (p.id)}
          <button
            class:active={!settingsPage.find.trim() && settingsPage.open === p.id}
            onclick={() => pick(p.id)}
          >
            <Icon name={p.icon} size={18} />
            {p.label}
          </button>
        {/each}
      </nav>
      <div class="all">
        {#each PAGES as p (p.id)}
          <div class="part" data-part={p.id}>
            {#if !p.own}<h2>{p.label}</h2>{/if}
            <SettingsPart id={p.id}>
              {@render groups(p.id)}
            </SettingsPart>
          </div>
        {/each}
        <p class="none muted">No setting matches “{settingsPage.find}”.</p>
      </div>
    </div>
  {/if}
</div>

<style>
  @media (max-width: 700px) {
    .page-head .searchbox {
      width: 100%;
    }
  }
  .split {
    display: grid;
    grid-template-columns: 220px minmax(0, 1fr);
    gap: 32px;
    align-items: start;
  }
  nav {
    position: sticky;
    top: 16px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  nav button {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 9px 12px;
    border-radius: 8px;
    text-align: left;
    font-weight: 500;
    color: var(--muted);
  }
  nav button:hover {
    color: var(--fg);
    background: var(--hover);
  }
  nav button.active {
    color: var(--fg);
    background: var(--selected);
  }
  .none {
    display: none;
  }
  .all:not(:has(section)) .none {
    display: block;
  }
  .part {
    scroll-margin-top: 16px;
    margin-bottom: 14px;
  }
  .part:not(:has(section)) {
    display: none;
  }
  .part h2 {
    margin: 0 0 10px;
  }
  nav .searchbox {
    margin-bottom: 10px;
  }
  nav .searchbox input {
    width: 100%;
    min-width: 0;
  }
  .ytdlp-row {
    margin-top: 6px;
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
  }
  .ytdlp-row .grow {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .folders {
    list-style: none;
    padding: 0;
    margin: 12px 0;
  }
  .folders li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 8px;
    margin-bottom: 6px;
  }
  .path {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: ui-monospace, monospace;
    font-size: 0.88em;
  }
  .row {
    display: flex;
    gap: 8px;
  }
  progress {
    width: 100%;
    margin-top: 12px;
    accent-color: var(--accent);
  }
  .url {
    user-select: text;
    word-break: break-all;
  }
  .row-btns {
    display: flex;
    gap: 8px;
  }
  .field input[type='range'] {
    accent-color: var(--accent);
    width: 200px;
  }
  .swatches {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }
  .swatch {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    border: 2px solid transparent;
  }
  .swatch.on {
    border-color: var(--fg);
  }
  input[type='color'] {
    width: 30px;
    height: 30px;
    border: none;
    background: none;
    padding: 0;
  }
  .keys {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 6px 20px;
    margin: 0;
  }
  @media (min-width: 1100px) {
    .keys {
      grid-template-columns: max-content 1fr max-content 1fr;
    }
  }
  dt {
    font-family: ui-monospace, monospace;
    color: var(--accent);
  }
  dd {
    margin: 0;
  }
  .small {
    font-size: 0.85em;
  }
</style>
