<script lang="ts">
  import { artUrl, isLive } from '../api';
  import { deck } from '../deck.svelte';
  import { isVideo, player } from '../player.svelte';
  import { video } from '../outside.svelte';
  import { songLyrics } from '../songLyrics.svelte';
  import { speech } from '../speech.svelte';
  import { goToAlbum, goToArtist, hasAlbum, menu, nav, settings } from '../state.svelte';
  import { translation } from '../translation.svelte';
  import { formatTime } from '../format';
  import Cover from './Cover.svelte';
  import Icon from './Icon.svelte';
  import PlayIcon from './PlayIcon.svelte';
  import LyricPanel from './LyricPanel.svelte';
  import Seek from './Seek.svelte';
  import Visualizer from './Visualizer.svelte';

  let t = $derived(deck.current);
  let bg = $derived(t ? artUrl(t.art) : null);
</script>

<section class="np" class:blur={settings.blurBackground}>
  {#if bg && settings.blurBackground}
    <div class="bg" style:background-image="url({bg})"></div>
  {/if}
  {#if t && !deck.peer && player.fx.visualizer !== 'off'}
    <Visualizer mode={player.fx.visualizer} />
  {/if}
  <header>
    <button class="icon" aria-label="Close" onclick={() => (nav.nowPlaying = false)}>
      <Icon name="down" size={24} />
    </button>
    <span class="label">{deck.peer ? `Playing on ${deck.peer.name}` : 'Now playing'}</span>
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
          onclick={() => songLyrics.startPick()}
        >
          <Icon name="search" size={18} />
        </button>
        <button
          class="icon"
          class:on={player.fx.karaoke > 0}
          title="Karaoke: turn the singer down"
          aria-label="Karaoke"
          aria-pressed={player.fx.karaoke > 0}
          onclick={() => player.setKaraoke(player.fx.karaoke > 0 ? 0 : 1)}
        >
          <Icon name="mic" size={18} />
        </button>
        {#if songLyrics.lyrics}
          <button
            class="icon"
            class:on={translation.on}
            title="Translation and Latin letters"
            aria-label="Translation and Latin letters"
            onclick={(e) => menu.show(e, translation.menu())}
          >
            <Icon name="translate" size={18} />
          </button>
          <button
            class="icon"
            title="Timing wrong? Fix it by listening"
            aria-label="Fix the lyrics timing by listening"
            disabled={!!speech.job}
            onclick={() => songLyrics.fixTiming()}
          >
            <Icon name="timing" size={18} />
          </button>
        {/if}
        <button
          class="icon"
          title="Edit lyrics"
          aria-label="Edit lyrics"
          onclick={() => songLyrics.startEdit()}
        >
          <Icon name="edit" size={18} />
        </button>
        <button
          class="icon"
          title="Search lyrics online again"
          aria-label="Search lyrics online again"
          onclick={() => songLyrics.refetch()}
        >
          <Icon name="refresh" size={18} />
        </button>
      {/if}
    </div>
  </header>

  {#if t}
    <div class="body">
      <aside class="side" class:clip={isVideo(t) && !deck.peer}>
        {#if isVideo(t) && !deck.peer}
          <div class="video-slot" bind:this={video.slot}></div>
        {:else}
          <Cover art={t.art} seed={t.album} size="100%" radius="12px" />
        {/if}
        <div class="info">
          <h1>{t.title}</h1>
          <button class="link" onclick={() => goToArtist(t)}>
            {t.artist}
          </button>
          {#if hasAlbum(t)}
            <span class="sep">·</span>
            <button class="link" onclick={() => goToAlbum(t)}>{t.album}</button>
          {/if}
        </div>
        <div class="mini">
          {#if isLive(t)}
            <div class="livebar"><span class="dot"></span> LIVE</div>
          {:else}
            <Seek
              label="Seek"
              value={deck.position}
              max={deck.duration || t.duration}
              onchange={(v) => deck.seek(v)}
            />
            <div class="times">
              <span>{formatTime(deck.position)}</span>
              <span>{formatTime(deck.duration || t.duration)}</span>
            </div>
          {/if}
          <div class="ctl">
            <button
              class="icon"
              class:on={deck.shuffle}
              aria-label="Shuffle"
              onclick={() => deck.toggleShuffle()}
            >
              <Icon name="shuffle" size={20} />
            </button>
            <button class="icon" aria-label="Previous" onclick={() => deck.prev()}>
              <Icon name="prev" size={26} />
            </button>
            <button
              class="big"
              aria-label={deck.playing ? 'Pause' : 'Play'}
              onclick={() => deck.toggle()}
            >
              <PlayIcon playing={deck.playing} size={28} />
            </button>
            <button class="icon" aria-label="Next" onclick={() => deck.next()}>
              <Icon name="next" size={26} />
            </button>
            <button
              class="icon"
              class:on={deck.repeat !== 'off'}
              aria-label="Repeat"
              onclick={() => deck.cycleRepeat()}
            >
              <Icon name={deck.repeat === 'one' ? 'repeat-one' : 'repeat'} size={20} />
            </button>
          </div>
        </div>
      </aside>

      <div class="lyr">
        <LyricPanel />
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
    /* As large as the window allows, with room for the title and the buttons below. */
    width: min(100%, 600px, max(290px, 100vh - 460px));
    margin: 0 auto;
  }
  .side.clip {
    width: min(100%, 600px);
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
    flex: none;
    width: 60px;
    height: 60px;
    border-radius: 50%;
    background: var(--fg);
    color: var(--bg);
    display: grid;
    place-items: center;
  }
  .livebar {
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
  @media (max-width: 900px) {
    .body {
      grid-template-columns: 1fr;
      grid-template-rows: auto 1fr;
      padding: 0 20px 16px;
      gap: 12px;
    }
    .side,
    .side.clip {
      width: 100%;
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
