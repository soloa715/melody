<script lang="ts">
  import { api, artUrl, isLive, type LyricsChoice, type Track } from '../api';
  import { parseLyrics, type Lyrics } from '../lyrics';
  import { isVideo, player } from '../player.svelte';
  import { video } from '../outside.svelte';
  import { nav, settings, toast } from '../state.svelte';
  import { formatTime } from '../format';
  import Cover from './Cover.svelte';
  import Icon from './Icon.svelte';
  import LyricView from './LyricView.svelte';
  import Seek from './Seek.svelte';
  import Visualizer from './Visualizer.svelte';

  let t = $derived(player.current);
  let lyrics = $state<Lyrics | null>(null);
  let status = $state<'idle' | 'loading' | 'none' | 'instrumental' | 'error'>('idle');
  let editing = $state(false);
  let picking = $state(false);
  let pickQuery = $state('');
  let choices = $state<LyricsChoice[] | null>(null);
  let pickBusy = $state(false);
  let draft = $state('');
  let loadedFor = '';

  async function load(id: string, online: boolean) {
    const track = player.current;
    if (!track) return;
    lyrics = null;
    if (track.source === 'radio' || track.source === 'podcast') {
      status = 'none';
      return;
    }
    status = 'loading';
    try {
      const snap = $state.snapshot(track) as Track;
      // Online matching needs the song's length to tell same-named songs apart; songs
      // from search often only learn it once playback starts.
      if (online && !snap.duration) {
        for (let i = 0; i < 20 && !player.duration && player.current?.id === id; i++)
          await new Promise((r) => setTimeout(r, 250));
        if (player.current?.id !== id) return;
        if (isFinite(player.duration)) snap.duration = player.duration;
      }
      const found = await api.getLyrics(snap, online);
      if (player.current?.id !== id) return;
      if (!found) status = 'none';
      else if (!found.text.trim()) status = found.source === 'saved' ? 'none' : 'instrumental';
      else {
        lyrics = parseLyrics(found.text, found.source);
        status = 'idle';
      }
    } catch (e) {
      if (player.current?.id === id) status = 'error';
      console.warn(e);
    }
  }

  $effect(() => {
    const id = t?.id;
    if (id && id !== loadedFor) {
      loadedFor = id;
      editing = false;
      picking = false;
      load(id, settings.autoFetchLyrics);
    }
  });

  function startEdit() {
    draft = lyrics
      ? lyrics.synced
        ? lyrics.lines
            .map((l) => {
              const m = Math.floor(l.start / 60);
              const s = (l.start - m * 60).toFixed(2).padStart(5, '0');
              return `[${String(m).padStart(2, '0')}:${s}]${l.text}`;
            })
            .join('\n')
        : lyrics.lines.map((l) => l.text).join('\n')
      : '';
    editing = true;
  }

  async function saveEdit() {
    if (!t) return;
    await api.saveLyrics(t.id, draft);
    lyrics = draft.trim() ? parseLyrics(draft, 'saved') : null;
    status = lyrics ? 'idle' : 'none';
    editing = false;
    toast('Lyrics saved');
  }

  async function startPick() {
    if (!t) return;
    editing = false;
    picking = true;
    choices = null;
    pickQuery = await api
      .lyricsQuery(t.title, t.artist)
      .catch(() => `${t?.artist ?? ''} ${t?.title ?? ''}`.trim());
    searchChoices();
  }

  async function searchChoices() {
    if (!pickQuery.trim()) return;
    pickBusy = true;
    try {
      choices = await api.lyricsChoices(pickQuery, player.duration || t?.duration || 0);
    } catch (e) {
      choices = [];
      toast(`Couldn't search lyrics: ${e}`);
    } finally {
      pickBusy = false;
    }
  }

  async function choose(c: LyricsChoice) {
    if (!t) return;
    const id = t.id;
    pickBusy = true;
    try {
      const found = await api.chooseLyrics(id, c.id);
      if (player.current?.id !== id) return;
      picking = false;
      if (!found.text.trim()) {
        lyrics = null;
        status = 'instrumental';
      } else {
        lyrics = parseLyrics(found.text, found.source);
        status = 'idle';
      }
      toast('Lyrics saved for this song');
    } catch (e) {
      toast(`Couldn't load those lyrics: ${e}`);
    } finally {
      pickBusy = false;
    }
  }

  async function noLyrics() {
    if (!t) return;
    await api.saveLyrics(t.id, '');
    picking = false;
    lyrics = null;
    status = 'none';
    toast('Lyrics hidden for this song');
  }

  async function refetch() {
    if (!t) return;
    await api.deleteSavedLyrics(t.id);
    load(t.id, true);
  }

  let bg = $derived(t ? artUrl(t.art) : null);
</script>

<section class="np" class:blur={settings.blurBackground}>
  {#if bg && settings.blurBackground}
    <div class="bg" style:background-image="url({bg})"></div>
  {/if}
  {#if t && player.fx.visualizer !== 'off'}
    <Visualizer mode={player.fx.visualizer} />
  {/if}
  <header>
    <button class="icon" aria-label="Close" onclick={() => (nav.nowPlaying = false)}>
      <Icon name="down" size={24} />
    </button>
    <span class="label">Now playing</span>
    <div class="tools">
      {#if t}
        <button
          class="icon"
          title="Play on another device"
          aria-label="Your devices"
          onclick={() => (nav.devicesOpen = true)}
        >
          <Icon name="devices" size={18} />
        </button>
        <button
          class="icon"
          title="Wrong lyrics? Choose others"
          aria-label="Choose other lyrics"
          onclick={startPick}
        >
          <Icon name="search" size={18} />
        </button>
        <button class="icon" title="Edit lyrics" aria-label="Edit lyrics" onclick={startEdit}>
          <Icon name="edit" size={18} />
        </button>
        <button
          class="icon"
          title="Search lyrics online again"
          aria-label="Search lyrics online again"
          onclick={refetch}
        >
          <Icon name="refresh" size={18} />
        </button>
      {/if}
    </div>
  </header>

  {#if t}
    <div class="body">
      <aside class="side">
        {#if isVideo(t)}
          <div class="video-slot" bind:this={video.slot}></div>
        {:else}
          <Cover art={t.art} seed={t.album} size="min(100%, 420px)" radius="12px" />
        {/if}
        <div class="info">
          <h1>{t.title}</h1>
          <button class="link" onclick={() => nav.go({ name: 'artist', artist: t.artist })}>
            {t.artist}
          </button>
          <span class="sep">·</span>
          <button
            class="link"
            onclick={() =>
              nav.go({ name: 'album', album: t.album, artist: t.album_artist ?? t.artist })}
          >
            {t.album}
          </button>
        </div>
        <div class="mini">
          {#if isLive(t)}
            <div class="livebar"><span class="dot"></span> LIVE</div>
          {:else}
            <Seek
              label="Seek"
              value={player.position}
              max={player.duration || t.duration}
              onchange={(v) => player.seek(v)}
            />
            <div class="times">
              <span>{formatTime(player.position)}</span>
              <span>{formatTime(player.duration || t.duration)}</span>
            </div>
          {/if}
          <div class="ctl">
            <button
              class="icon"
              class:on={player.shuffle}
              aria-label="Shuffle"
              onclick={() => player.toggleShuffle()}
            >
              <Icon name="shuffle" size={20} />
            </button>
            <button class="icon" aria-label="Previous" onclick={() => player.prev()}>
              <Icon name="prev" size={26} />
            </button>
            <button
              class="big"
              aria-label={player.playing ? 'Pause' : 'Play'}
              onclick={() => player.toggle()}
            >
              <Icon name={player.playing ? 'pause' : 'play'} size={28} />
            </button>
            <button class="icon" aria-label="Next" onclick={() => player.next()}>
              <Icon name="next" size={26} />
            </button>
            <button
              class="icon"
              class:on={player.repeat !== 'off'}
              aria-label="Repeat"
              onclick={() => player.cycleRepeat()}
            >
              <Icon name={player.repeat === 'one' ? 'repeat-one' : 'repeat'} size={20} />
            </button>
          </div>
        </div>
      </aside>

      <div class="lyr">
        {#if picking}
          <div class="editor pick">
            <form
              class="row"
              onsubmit={(e) => {
                e.preventDefault();
                searchChoices();
              }}
            >
              <input bind:value={pickQuery} placeholder="Artist and song" spellcheck="false" />
              <button class="btn primary" disabled={pickBusy}>Search</button>
            </form>
            <div class="choices">
              {#if choices === null || (pickBusy && !choices.length)}
                <p class="hint">Searching…</p>
              {:else if !choices.length}
                <p class="hint">Nothing found. Try the artist and song name in another spelling.</p>
              {:else}
                {#each choices as c (c.id)}
                  <button class="choice" disabled={pickBusy} onclick={() => choose(c)}>
                    <b>{c.title}</b>
                    <span class="meta"
                      >{c.artist}{c.album ? ` · ${c.album}` : ''} · {formatTime(c.duration)}
                      {#if c.instrumental}· instrumental{:else if c.synced}· synced{/if}</span
                    >
                    {#if c.preview}<span class="preview" dir="auto">{c.preview}</span>{/if}
                  </button>
                {/each}
              {/if}
            </div>
            <div class="row">
              <button class="btn" onclick={noLyrics}>No lyrics for this song</button>
              <button class="btn" onclick={() => (picking = false)}>Cancel</button>
            </div>
          </div>
        {:else if editing}
          <div class="editor">
            <p class="hint">
              One line per lyric. Add timestamps like <code>[01:23.45]</code> to sync lines, or
              paste an .lrc file. Melody's word styles work too, e.g.
              <code>&lt;00:05.00,00:05.40&gt;[c:#ff00aa][a:glow]Shine</code>.
            </p>
            <textarea bind:value={draft} spellcheck="false"></textarea>
            <div class="row">
              <button class="btn" onclick={() => (editing = false)}>Cancel</button>
              <button class="btn primary" onclick={saveEdit}>Save</button>
            </div>
          </div>
        {:else if lyrics}
          <LyricView {lyrics} />
          {#if lyrics.source}<span class="src">Lyrics: {lyrics.source}</span>{/if}
        {:else}
          <div class="empty">
            {#if status === 'loading'}
              <p>Looking for lyrics…</p>
            {:else if status === 'instrumental'}
              <p>♪ Instrumental ♪</p>
            {:else if t && isLive(t)}
              <p class="live"><span class="dot"></span> Live radio</p>
              <p>{t.title}<br />{t.artist}</p>
            {:else if t?.source === 'podcast'}
              <p>{t.album}</p>
            {:else}
              <p>
                {status === 'error' ? "Couldn't reach the lyrics service." : 'No lyrics found.'}
              </p>
              <div class="row">
                {#if status === 'error' || !settings.autoFetchLyrics}
                  <button class="btn" onclick={() => t && load(t.id, true)}>Search online</button>
                {/if}
                <button class="btn" onclick={startEdit}>Add lyrics</button>
              </div>
            {/if}
          </div>
        {/if}
      </div>
    </div>
  {:else}
    <div class="empty"><p>Nothing playing. Pick a song from your library.</p></div>
  {/if}
</section>

<style>
  .np {
    position: absolute;
    inset: 0;
    z-index: 20;
    background: var(--bg);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    animation: rise 0.25s cubic-bezier(0.2, 0.8, 0.2, 1);
    --lyric-dim: color-mix(in srgb, var(--fg) 35%, transparent);
  }
  @keyframes rise {
    from {
      transform: translateY(30px);
      opacity: 0;
    }
  }
  .bg {
    position: absolute;
    inset: 0;
    transform: scale(1.4);
    background-size: cover;
    background-position: center;
    filter: blur(70px) saturate(1.5) brightness(0.45);
    z-index: -1;
    opacity: 0.9;
  }
  header {
    display: flex;
    align-items: center;
    padding: 12px 16px;
    gap: 12px;
  }
  .label {
    flex: 1;
    text-transform: uppercase;
    letter-spacing: 0.12em;
    font-size: 0.75em;
    color: var(--muted);
    text-align: center;
  }
  .tools {
    display: flex;
    gap: 4px;
  }
  .body {
    flex: 1;
    display: grid;
    grid-template-columns: minmax(260px, 0.8fr) 1.2fr;
    gap: 40px;
    padding: 0 48px 24px;
    min-height: 0;
  }
  header,
  .body {
    position: relative;
    z-index: 1;
  }
  .video-slot {
    width: min(100%, 560px);
    min-width: 200px;
    aspect-ratio: 16 / 9;
    min-height: 200px;
    border-radius: 12px;
    background: #000;
  }
  .side {
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 18px;
    min-width: 0;
  }
  .info h1 {
    margin: 0 0 4px;
    font-size: 1.7em;
    line-height: 1.2;
  }
  .link {
    color: var(--muted);
  }
  .link:hover {
    color: var(--fg);
    text-decoration: underline;
  }
  .sep {
    color: var(--muted);
    margin: 0 4px;
  }
  .times {
    display: flex;
    justify-content: space-between;
    font-size: 0.75em;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .ctl {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 22px;
    margin-top: 6px;
  }
  .big {
    width: 60px;
    height: 60px;
    border-radius: 50%;
    background: var(--fg);
    color: var(--bg);
    display: grid;
    place-items: center;
  }
  .livebar,
  .live {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--danger);
    font-weight: 700;
    letter-spacing: 0.1em;
    font-size: 0.8em;
    justify-content: center;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--danger);
    animation: blink 1.4s infinite;
  }
  @keyframes blink {
    50% {
      opacity: 0.3;
    }
  }
  .lyr {
    position: relative;
    min-height: 0;
    --lyric-sung: var(--fg);
  }
  .src {
    position: absolute;
    bottom: 0;
    right: 8px;
    font-size: 0.7em;
    color: var(--muted);
  }
  .empty {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    color: var(--muted);
    text-align: center;
    padding: 24px;
  }
  .row {
    display: flex;
    gap: 8px;
    justify-content: center;
  }
  .editor {
    display: flex;
    flex-direction: column;
    gap: 10px;
    height: 100%;
    padding: 8px 0;
  }
  .hint {
    color: var(--muted);
    font-size: 0.85em;
    margin: 0;
  }
  textarea {
    flex: 1;
    resize: none;
    background: color-mix(in srgb, var(--card) 70%, transparent);
    color: var(--fg);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 12px;
    font:
      14px/1.6 ui-monospace,
      monospace;
  }
  .editor .row {
    justify-content: flex-end;
  }
  .pick form {
    display: flex;
    gap: 8px;
  }
  .pick input {
    flex: 1;
    min-width: 0;
  }
  .choices {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .choice {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    text-align: start;
    padding: 10px 12px;
    border: 1px solid var(--border, rgba(255, 255, 255, 0.1));
    border-radius: 8px;
    background: transparent;
    color: inherit;
    cursor: pointer;
  }
  .choice:hover:not(:disabled) {
    border-color: var(--accent);
  }
  .choice .meta {
    color: var(--muted);
    font-size: 0.85em;
  }
  .choice .preview {
    color: var(--muted);
    font-size: 0.8em;
    width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  @media (max-width: 900px) {
    .body {
      grid-template-columns: 1fr;
      grid-template-rows: auto 1fr;
      padding: 0 20px 16px;
      gap: 12px;
    }
    .side {
      flex-direction: row;
      flex-wrap: wrap;
      align-items: center;
      gap: 12px;
    }
    .side > :global(.cover) {
      width: 72px !important;
    }
    .info {
      flex: 1;
      min-width: 0;
    }
    .info h1 {
      font-size: 1.2em;
    }
    .mini {
      width: 100%;
    }
  }
</style>
