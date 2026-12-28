<script lang="ts">
  // The lyrics of the playing song, or what to do when there are none.
  import { untrack } from 'svelte';
  import { isLive } from '../api';
  import { formatTime } from '../format';
  import { deck } from '../deck.svelte';
  import { songLyrics as s } from '../songLyrics.svelte';
  import { nav, settings } from '../state.svelte';
  import { speech } from '../speech.svelte';
  import { translation } from '../translation.svelte';
  import LyricView from './LyricView.svelte';

  let t = $derived(deck.current);
  $effect(() => s.follow(t?.id));
  $effect(() => {
    void [settings.lyricLanguage, settings.lyricLatin];
    const lyrics = s.lyrics;
    untrack(() => translation.follow(lyrics));
  });

  function openSettings() {
    nav.go({ name: 'settings', page: 'lyrics' });
  }
</script>

<div class="panel">
  {#if s.picking}
    <div class="editor pick">
      <form
        class="row"
        onsubmit={(e) => {
          e.preventDefault();
          s.searchChoices();
        }}
      >
        <input bind:value={s.pickQuery} placeholder="Artist and song" spellcheck="false" />
        <button class="btn primary" disabled={s.pickBusy}>Search</button>
      </form>
      <div class="choices">
        {#if s.choices === null || (s.pickBusy && !s.choices.length)}
          <p class="hint">Searching…</p>
        {:else if !s.choices.length}
          <p class="hint">Nothing found. Try the artist and song name in another spelling.</p>
        {:else}
          {#each s.choices as c (c.id)}
            <button class="choice" disabled={s.pickBusy} onclick={() => s.choose(c)}>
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
        {#if speech.ready}
          <button
            class="btn"
            disabled={!!speech.job}
            onclick={() => {
              s.picking = false;
              s.make();
            }}>Write them by listening</button
          >
        {/if}
        <button class="btn" onclick={() => s.hide()}>No lyrics for this song</button>
        <button class="btn" onclick={() => (s.picking = false)}>Cancel</button>
      </div>
    </div>
  {:else if s.editing}
    <div class="editor">
      <p class="hint">
        One line per lyric. Add timestamps like <code>[01:23.45]</code> to sync lines, or paste an
        .lrc file. Melody's word styles work too, e.g.
        <code>&lt;00:05.00,00:05.40&gt;[c:#ff00aa][a:glow]Shine</code>.
      </p>
      <textarea bind:value={s.draft} spellcheck="false"></textarea>
      <div class="row">
        <button class="btn" onclick={() => (s.editing = false)}>Cancel</button>
        <button class="btn primary" onclick={() => s.saveEdit()}>Save</button>
      </div>
    </div>
  {:else if s.lyrics && !(speech.job?.id === t?.id && !speech.job?.timing)}
    <div class="with-bar">
      <div class="view"><LyricView lyrics={s.lyrics} title={t?.title} /></div>
      {#if speech.job?.timing && speech.job.id === t?.id}
        <div class="bar" role="status">
          <span class="bars small" aria-hidden="true"><i></i><i></i><i></i><i></i></span>
          <span
            >{speech.job.reading
              ? 'Reading the song…'
              : `Timing the lyrics… ${speech.job.percent}%`}</span
          >
          <button class="btn small" onclick={() => speech.stop()}>Stop</button>
        </div>
      {:else if s.timed}
        <div class="bar" role="status">
          <span
            >{s.timed.sure
              ? 'The lyrics now follow the singing.'
              : 'Timed, but some lines are a guess: many words were hard to hear.'}</span
          >
          <button class="btn small" onclick={() => s.timed?.undo()}>Undo</button>
          <button class="btn small" onclick={() => (s.timed = null)}>OK</button>
        </div>
      {:else if translation.error || (translation.busy && translation.on)}
        <div class="bar" role="status">
          <span>{translation.error || 'Translating…'}</span>
          {#if translation.error}
            <button class="btn small" onclick={() => translation.follow(s.lyrics, true)}
              >Try again</button
            >
          {/if}
        </div>
      {:else if !s.lyrics.synced}
        <div class="bar">
          <span>These lyrics have no timing.</span>
          <button class="btn small primary" disabled={!!speech.job} onclick={() => s.fixTiming()}
            >Time them by listening</button
          >
        </div>
      {/if}
    </div>
    {#if s.lyrics.source}<span class="src">Lyrics: {s.lyrics.source}</span>{/if}
  {:else if t && speech.job?.id === t.id}
    <div class="empty">
      <div class="listening" role="status">
        <span class="bars" aria-hidden="true"><i></i><i></i><i></i><i></i></span>
        <p>
          {speech.job.reading ? 'Reading the song…' : `Writing the lyrics… ${speech.job.percent}%`}
        </p>
        <progress max="100" value={speech.job.reading ? undefined : speech.job.percent}></progress>
        <button class="btn small" onclick={() => speech.stop()}>Stop</button>
      </div>
    </div>
  {:else}
    <div class="empty">
      {#if s.status === 'loading'}
        <div class="looking" role="status" aria-label="Looking for lyrics">
          {#each [72, 90, 54, 80, 62] as w, i}
            <i class="skeleton" style:width="{w}%" style:animation-delay="{i * 90}ms"></i>
          {/each}
        </div>
      {:else if s.status === 'instrumental'}
        <p>♪ Instrumental ♪</p>
      {:else if t && isLive(t)}
        <p class="live"><span class="dot"></span> Live radio</p>
        <p>{t.title}<br />{t.artist}</p>
      {:else if t?.source === 'podcast'}
        <p>{t.album}</p>
      {:else}
        <p>
          {s.status === 'error' ? "Couldn't reach the lyrics service." : 'No lyrics found.'}
        </p>
        <div class="row">
          {#if s.status === 'error' || !settings.autoFetchLyrics}
            <button class="btn" onclick={() => s.load(true)}>Search online</button>
          {/if}
          {#if speech.ready}
            <button class="btn primary" disabled={!!speech.job} onclick={() => s.make()}
              >Write them by listening</button
            >
          {/if}
          <button class="btn" onclick={() => s.startEdit()}>Add lyrics</button>
        </div>
        {#if speech.job}
          <p class="hint">Listening to "{speech.job.title}" right now ({speech.job.percent}%).</p>
        {:else if !speech.ready}
          <button class="link" onclick={openSettings}
            >Melody can write lyrics by listening. Set it up</button
          >
        {/if}
      {/if}
    </div>
  {/if}
</div>

<style>
  .panel {
    position: relative;
    height: 100%;
    min-height: 0;
  }
  .looking {
    width: min(100%, 460px);
    display: flex;
    flex-direction: column;
    gap: 22px;
  }
  .looking i {
    height: 24px;
  }
  .listening {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
    width: min(100%, 260px);
  }
  .with-bar {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .view {
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }
  .bar {
    display: flex;
    align-items: center;
    justify-content: center;
    flex-wrap: wrap;
    gap: 8px 12px;
    padding: 10px 12px 22px;
    font-size: 0.9em;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .bars.small {
    height: 16px;
    gap: 3px;
  }
  .bars.small i {
    width: 3px;
  }
  .listening p {
    margin: 0;
    font-variant-numeric: tabular-nums;
  }
  progress {
    width: 100%;
    height: 4px;
    accent-color: var(--accent);
  }
  .bars {
    display: flex;
    align-items: center;
    gap: 5px;
    height: 34px;
  }
  .bars i {
    width: 5px;
    height: 100%;
    border-radius: 3px;
    background: var(--accent);
    animation: listen 1s ease-in-out infinite alternate;
  }
  .bars i:nth-child(2) {
    animation-delay: -0.35s;
  }
  .bars i:nth-child(3) {
    animation-delay: -0.7s;
  }
  .bars i:nth-child(4) {
    animation-delay: -0.15s;
  }
  @keyframes listen {
    from {
      transform: scaleY(0.25);
    }
  }
  .link {
    margin-top: 14px;
    color: var(--accent);
    font-size: 0.9em;
  }
  .src {
    position: absolute;
    bottom: 0;
    right: 8px;
    font-size: 0.7em;
    color: var(--muted);
  }
  @media (max-width: 700px) {
    .src {
      display: none;
    }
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
</style>
