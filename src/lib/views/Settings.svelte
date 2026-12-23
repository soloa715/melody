<script lang="ts">
  import SpeechSettings from '../components/SpeechSettings.svelte';
  import DevicesSettings from '../components/DevicesSettings.svelte';
  import { api, isPhone, isTauri, pickFolder, pickProgram, type CacheInfo } from '../api';
  import YtdlpSetup from '../components/YtdlpSetup.svelte';
  import { ytdlp } from '../ytdlp.svelte';
  import { updates } from '../updates.svelte';
  import { library, nav, saveSettings, settings, toast } from '../state.svelte';
  import Icon from '../components/Icon.svelte';
  import SettingsGroup from '../components/SettingsGroup.svelte';
  import { remote } from '../extras.svelte';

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
  const sizeOf = (b: number) =>
    b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : `${Math.round(b / 1e6)} MB`;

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

  let youtube = $state('');
  api.youtubeKey().then((k) => (youtube = k));
  async function saveYoutube() {
    await api.setYoutubeKey(youtube);
    toast(youtube.trim() ? 'YouTube API key saved' : 'YouTube API key removed');
  }

  $effect(() => {
    // Persist whenever any setting changes.
    JSON.stringify(settings);
    saveSettings();
  });
</script>

<div class="page settings">
  <header class="page-head"><h1>Settings</h1></header>

  <SettingsGroup title="Music folders" icon="folder" hint="Where Melody looks for songs">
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

  <DevicesSettings />

  <SettingsGroup title="Appearance" icon="sparkle" hint="Theme, colors and animations">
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
    {#if isPhone}
      <label class="field check">
        <input type="checkbox" bind:checked={settings.haptics} />
        <span>Vibrate lightly on swipes and likes</span>
      </label>
    {/if}
  </SettingsGroup>

  <SettingsGroup title="Library tools" icon="album" hint="Find duplicate songs">
    <p class="muted small">
      Melody watches your music folders and picks up added or removed songs on its own. {isPhone
        ? 'Hold a song'
        : 'Right-click a song'}
      and choose <b>Edit info…</b> to change its tags.
    </p>
    <button class="btn" onclick={() => nav.go({ name: 'duplicates' })}>Find duplicates</button>
  </SettingsGroup>

  <SettingsGroup title="Scrobbling" icon="wave" hint="Send your plays to ListenBrainz">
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

  {#if !isPhone}<SettingsGroup title="Discord" icon="server" hint="Show what you play">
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

  <SettingsGroup title="Updates" icon="refresh" hint="Melody version">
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

  <SettingsGroup title="Song cache" icon="import" hint="Songs kept for instant play">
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
          {cache.songs === 1 ? 'song' : 'songs'} · {sizeOf(cache.used_bytes)} used. The songs played longest
          ago make room for new ones.
        </span>
        <button class="btn" onclick={clearCache} disabled={!cache.songs}>Clear</button>
      </div>
    {/if}
  </SettingsGroup>

  {#if !isPhone}<SettingsGroup
      title="yt-dlp (YouTube, SoundCloud and more)"
      icon="youtube"
      hint="Playback engine"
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
      <div class="field">
        <span>Songs you save from YouTube and other sites go to</span>
        <div class="ytdlp-row">
          <code class="grow">{downloadDir || '…'}</code>
          <button class="btn" onclick={pickDownloadDir}>Change…</button>
        </div>
      </div>
      {#if ytdlp.status?.path}
        <p class="muted small">
          {ytdlp.status.ffmpeg
            ? 'ffmpeg found: saved songs get tags and cover art from yt-dlp.'
            : 'Saved songs are tagged by Melody. Install ffmpeg for the best results.'}
          With yt-dlp, YouTube plays as audio in Melody's player, so the YouTube API key below is optional.
        </p>
      {/if}
    </SettingsGroup>{/if}

  {#if !isPhone}<SettingsGroup title="Online services" icon="cloud" hint="API keys">
      <label class="field">
        <span
          >YouTube API key (free from <a
            href="https://console.cloud.google.com/apis/credentials"
            target="_blank"
            rel="noreferrer">Google Cloud</a
          >, with the YouTube Data API enabled)</span
        >
        <input bind:value={youtube} onchange={saveYoutube} placeholder="API key" />
      </label>
      <p class="muted small">
        Spotify is set up on the <button class="linkish" onclick={() => nav.go({ name: 'spotify' })}
          >Spotify page</button
        >.
      </p>
    </SettingsGroup>{/if}

  <SettingsGroup
    title="Lyrics"
    icon="lyrics"
    hint="Size, animations and lyrics written by listening"
  >
    <label class="field check">
      <input type="checkbox" bind:checked={settings.autoFetchLyrics} />
      <span>Find lyrics online automatically (LRCLIB)</span>
    </label>
    <label class="field check">
      <input type="checkbox" bind:checked={settings.lyricAnimations} />
      <span>Word animations (glow, bounce, wave…)</span>
    </label>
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
      <span>Lyric size</span>
      <input type="range" min="0.6" max="1.6" step="0.05" bind:value={settings.lyricSize} />
    </label>
    <SpeechSettings />
    <p class="muted small">
      Melody also uses <code>.lrc</code> files next to your songs and lyrics embedded in the tags.
    </p>
  </SettingsGroup>

  {#if !isPhone}<SettingsGroup title="Keyboard shortcuts" icon="sliders" hint="Every key">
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
        <dt>Ctrl + F</dt>
        <dd>Search</dd>
      </dl>
    </SettingsGroup>{/if}
</div>

<style>
  .ytdlp-row {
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
  .field {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 10px 0;
    border-bottom: 1px solid var(--border);
  }
  .field.check {
    justify-content: flex-start;
  }
  .linkish {
    color: var(--accent);
    text-decoration: underline;
  }
  .url {
    user-select: text;
    word-break: break-all;
  }
  .row-btns {
    display: flex;
    gap: 8px;
  }
  .field input[type='checkbox'] {
    width: 18px;
    height: 18px;
    accent-color: var(--accent);
  }
  .field input[type='range'] {
    accent-color: var(--accent);
    width: 200px;
  }
  .swatches {
    display: flex;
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
