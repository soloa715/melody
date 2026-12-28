<script lang="ts">
  // Full-screen player for phones: cover or lyrics, with everything in thumb's reach.
  // Drag down to close, swipe the cover to change songs, double-tap its sides to jump.
  import { fade, fly, scale } from 'svelte/transition';
  import { cubicOut } from 'svelte/easing';
  import { api, artUrl, isLive } from '../api';
  import { sleepLabel } from '../audio';
  import { theme } from '../extras.svelte';
  import { formatTime } from '../format';
  import { currentLineIndex } from '../lyrics';
  import { deck } from '../deck.svelte';
  import { player } from '../player.svelte';
  import { songLyrics } from '../songLyrics.svelte';
  import { speech } from '../speech.svelte';
  import { goToArtist, menu, nav, settings, trackMenu } from '../state.svelte';
  import { translation } from '../translation.svelte';
  import { drag, haptic, ms, type DragInfo } from '../ui.svelte';
  import Cover from './Cover.svelte';
  import Heart from './Heart.svelte';
  import Icon from './Icon.svelte';
  import LyricPanel from './LyricPanel.svelte';
  import PlayIcon from './PlayIcon.svelte';
  import Seek from './Seek.svelte';
  import Visualizer from './Visualizer.svelte';

  let t = $derived(deck.current);
  let bg = $derived(settings.blurBackground ? artUrl(t?.art) : null);
  let view = $state<'cover' | 'lyrics'>('cover');
  $effect(() => songLyrics.follow(t?.id));

  // The line being sung, under the cover.
  let line = $derived.by(() => {
    const l = songLyrics.lyrics;
    if (!l?.synced) return '';
    return l.lines[currentLineIndex(l, deck.position)]?.text ?? '';
  });

  // Reading along: don't let the screen go dark.
  let awake = $derived(
    settings.lyricsAwake && view === 'lyrics' && !!songLyrics.lyrics && deck.playing,
  );
  $effect(() => {
    if (!awake) return;
    api.keepAwake(true).catch(() => {});
    return () => void api.keepAwake(false).catch(() => {});
  });

  let y = $state(0);
  let x = $state(0);
  let dragging = $state(false);
  /** Which way the next cover comes in from. */
  let way = $state(1);

  function move(d: DragInfo) {
    dragging = true;
    if (d.axis === 'y') y = Math.max(0, d.dy);
    else if (view === 'cover') x = d.dx;
  }
  function end(d: DragInfo, done: boolean) {
    dragging = false;
    x = 0;
    if (d.axis === 'y' && done && (d.dy > 130 || d.vy > 0.6)) {
      nav.nowPlaying = false;
      return;
    }
    y = 0;
    if (d.axis === 'x' && done && view === 'cover' && (Math.abs(d.dx) > 80 || Math.abs(d.vx) > 0.5))
      step(d.dx < 0 ? 1 : -1);
  }

  function step(to: 1 | -1) {
    way = to;
    haptic();
    if (to > 0) deck.next();
    else deck.prev();
  }

  // Double-tap on the left or right half: 10 seconds back or on.
  let lastTap = { at: 0, side: 0 };
  let jump = $state<{ side: number; n: number } | null>(null);
  let jumpTimer: ReturnType<typeof setTimeout>;
  function tap(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const side = e.clientX < r.left + r.width / 2 ? -1 : 1;
    if (Date.now() - lastTap.at < 320 && lastTap.side === side && !isLive(t)) {
      haptic();
      deck.skip(10 * side);
      jump = { side, n: (jump?.side === side ? jump.n : 0) + 10 };
      clearTimeout(jumpTimer);
      jumpTimer = setTimeout(() => (jump = null), 700);
    }
    lastTap = { at: Date.now(), side };
  }

  function more(e: MouseEvent) {
    if (!t) return;
    const lyricItems = [
      ...(songLyrics.lyrics
        ? [
            {
              label: 'Translate lyrics',
              submenu: translation.menu().map((i) => ({
                ...i,
                action: () => ((view = 'lyrics'), i.action?.()),
              })),
            },
          ]
        : []),
      ...(deck.peer
        ? []
        : [
            {
              label: player.fx.karaoke > 0 ? 'Turn karaoke off' : 'Karaoke: turn the singer down',
              action: () => {
                player.setKaraoke(player.fx.karaoke > 0 ? 0 : 1);
                if (player.fx.karaoke > 0) view = 'lyrics';
              },
            },
          ]),
      { label: 'Choose other lyrics', action: () => ((view = 'lyrics'), songLyrics.startPick()) },
      { label: 'Edit lyrics', action: () => ((view = 'lyrics'), songLyrics.startEdit()) },
      { label: 'Find lyrics again', action: () => songLyrics.refetch() },
      ...(songLyrics.lyrics && !speech.job
        ? [
            {
              label: 'Fix lyrics timing',
              action: () => ((view = 'lyrics'), songLyrics.fixTiming()),
            },
          ]
        : []),
      ...(speech.ready && !speech.job
        ? [
            {
              label: 'Write lyrics by listening',
              action: () => ((view = 'lyrics'), songLyrics.make()),
            },
          ]
        : []),
    ];
    menu.show(e, trackMenu([t], isLive(t) ? [] : lyricItems), t);
  }

  let now = $state(Date.now());
  $effect(() => {
    if (player.sleepAt === null) return;
    now = Date.now();
    const id = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(id);
  });
  let sleeping = $derived(player.sleepAt !== null || player.sleepEndOfTrack);
  function sleepMenu(e: MouseEvent) {
    menu.show(e, [
      ...[15, 30, 45, 60, 90].map((m) => ({
        label: `Stop in ${m} minutes`,
        action: () => player.setSleep(m),
      })),
      { label: 'Stop at the end of this song', action: () => player.setSleep('track') },
      ...(sleeping
        ? [{ label: 'Turn the timer off', danger: true, action: () => player.setSleep(null) }]
        : []),
    ]);
  }

  /** Long titles scroll back and forth. */
  function marquee(node: HTMLElement) {
    const measure = () => {
      const over = node.scrollWidth - node.parentElement!.clientWidth;
      node.style.setProperty('--over', `${Math.max(0, over)}px`);
      node.classList.toggle('long', over > 4);
    };
    const ro = new ResizeObserver(measure);
    ro.observe(node.parentElement!);
    measure();
    return { destroy: () => ro.disconnect() };
  }
</script>

<section
  class="np"
  class:dragging
  style:--tint={theme.tint ?? 'var(--accent)'}
  style:transform={y ? `translateY(${y}px)` : null}
  aria-label="Now playing"
  transition:fly={{ y: 700, duration: ms(380), easing: cubicOut, opacity: 1 }}
>
  <div class="backdrop" aria-hidden="true">
    {#key bg}
      {#if bg}
        <div
          class="bg"
          style:background-image={`url("${bg}")`}
          in:fade={{ duration: ms(700) }}
          out:fade={{ duration: ms(700) }}
        ></div>
      {/if}
    {/key}
  </div>
  {#if t && !deck.peer && player.fx.visualizer !== 'off' && view === 'cover'}
    <div class="viz"><Visualizer mode={player.fx.visualizer} /></div>
  {/if}

  {#if t}
    <header use:drag={{ axis: 'y', move, end }}>
      <button class="icon" aria-label="Close" onclick={() => (nav.nowPlaying = false)}>
        <Icon name="down" size={26} />
      </button>
      <div class="from">
        {#if deck.peer}
          <span>Playing on</span>
          <b dir="auto">{deck.peer.name}</b>
        {:else}
          <span>Playing from</span>
          <b dir="auto">{t.album || t.artist || 'Melody'}</b>
        {/if}
      </div>
      <button class="icon" aria-label="More" onclick={more}><Icon name="more" size={24} /></button>
    </header>

    <div class="stage">
      {#if view === 'cover'}
        <div
          class="cover-view"
          in:scale={{ start: 0.86, duration: ms(320), easing: cubicOut }}
          use:drag={{ axis: 'both', move, end }}
        >
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <div
            class="art"
            class:paused={!deck.playing}
            style:translate="{x}px 0"
            style:rotate="{x / 40}deg"
            onclick={tap}
          >
            {#key t.id}
              <div class="art-in" in:fly={{ x: way * 90, duration: ms(340), easing: cubicOut }}>
                <Cover art={t.art} seed={t.album || t.title} radius="20px" />
              </div>
            {/key}
            {#if jump}
              <span
                class="jump"
                class:right={jump.side > 0}
                transition:fade={{ duration: ms(150) }}
              >
                {jump.side > 0 ? '+' : '−'}{jump.n} s
              </span>
            {/if}
          </div>
        </div>
      {:else}
        <div class="lyrics-view" in:fly={{ y: 40, duration: ms(320), easing: cubicOut }}>
          <LyricPanel />
        </div>
      {/if}
    </div>

    <div class="deck">
      <div class="head">
        {#if view === 'lyrics'}
          <button
            class="thumb"
            aria-label="Show the cover"
            onclick={() => (view = 'cover')}
            in:scale={{ start: 0.4, duration: ms(260) }}
          >
            <Cover art={t.art} seed={t.album || t.title} size="48px" radius="10px" />
          </button>
        {/if}
        <div class="names">
          {#key t.id}
            <h1 in:fly={{ y: 12, duration: ms(260) }}>
              <span use:marquee dir="auto">{t.title}</span>
            </h1>
          {/key}
          <button class="artist" onclick={() => goToArtist(t)}>
            <span dir="auto">{t.artist}</span>
          </button>
        </div>
        <Heart track={t} size={26} />
      </div>

      {#if view === 'cover' && line}
        <button class="peek" onclick={() => (view = 'lyrics')}>
          {#key line}
            <span dir="auto" in:fly={{ y: 14, duration: ms(260) }}>{line}</span>
          {/key}
        </button>
      {/if}

      {#if isLive(t)}
        <div class="livebar"><span class="dot"></span> LIVE</div>
      {:else}
        <div class="seek">
          <Seek
            label="Seek"
            value={deck.position}
            max={deck.duration || t.duration}
            onchange={(v) => deck.seek(v)}
          />
          <div class="times">
            <time>{formatTime(deck.position)}</time>
            <time>{formatTime(deck.duration || t.duration)}</time>
          </div>
        </div>
      {/if}
      {#if deck.error}<p class="err" transition:fade={{ duration: ms(150) }}>
          {deck.error}
        </p>{/if}

      <div class="ctl">
        <button
          class="icon"
          class:on={deck.shuffle}
          aria-label="Shuffle"
          aria-pressed={deck.shuffle}
          onclick={() => (haptic(), deck.toggleShuffle())}
        >
          <Icon name="shuffle" size={22} />
        </button>
        <button class="icon side" aria-label="Previous" onclick={() => step(-1)}>
          <Icon name="prev" size={32} />
        </button>
        <button
          class="big"
          class:busy={deck.buffering}
          aria-label={deck.playing ? 'Pause' : 'Play'}
          onclick={() => (haptic(), deck.toggle())}
        >
          <PlayIcon playing={deck.playing} size={32} />
        </button>
        <button class="icon side" aria-label="Next" onclick={() => step(1)}>
          <Icon name="next" size={32} />
        </button>
        <button
          class="icon"
          class:on={deck.repeat !== 'off'}
          aria-label="Repeat: {deck.repeat}"
          onclick={() => (haptic(), deck.cycleRepeat())}
        >
          <Icon name={deck.repeat === 'one' ? 'repeat-one' : 'repeat'} size={22} />
        </button>
      </div>

      {#if deck.peer && deck.peer.now.volume != null}
        <div class="vol" transition:fade={{ duration: ms(200) }}>
          <button
            class="icon"
            aria-label={deck.muted ? 'Unmute' : 'Mute'}
            onclick={() => (haptic(), deck.toggleMute())}
          >
            <Icon name={deck.muted ? 'mute' : 'volume'} size={20} />
          </button>
          <Seek
            label="Volume on {deck.peer.name}"
            live
            step={0.01}
            value={deck.muted ? 0 : deck.volume}
            max={1}
            onchange={(v) => deck.setVolume(v)}
          />
        </div>
      {/if}

      <div class="tools">
        <button
          class:on={view === 'lyrics'}
          onclick={() => (haptic(5), (view = view === 'lyrics' ? 'cover' : 'lyrics'))}
        >
          <Icon name="lyrics" size={20} /><span>Lyrics</span>
        </button>
        <button onclick={() => (nav.queueOpen = true)}>
          <Icon name="queue" size={20} /><span>Queue</span>
        </button>
        {#if !deck.peer}
          <button class:on={player.fx.eqOn} onclick={() => (nav.soundOpen = true)}>
            <Icon name="sliders" size={20} /><span>Sound</span>
          </button>
          <button class:on={sleeping} onclick={sleepMenu}>
            <Icon name="moon" size={20} />
            <span>
              {player.sleepAt !== null
                ? sleepLabel(Math.max(0, player.sleepAt - now))
                : player.sleepEndOfTrack
                  ? 'This song'
                  : 'Sleep'}
            </span>
          </button>
        {/if}
        <button class:on={!!deck.peer} onclick={() => (nav.devicesOpen = true)}>
          <Icon name="devices" size={20} /><span>Devices</span>
        </button>
      </div>
    </div>
  {/if}
</section>

<style>
  .np {
    position: fixed;
    inset: 0;
    z-index: 40;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: color-mix(in srgb, var(--tint) 20%, var(--bg));
    padding: env(safe-area-inset-top) 0 env(safe-area-inset-bottom);
    transition:
      transform 0.3s cubic-bezier(0.2, 0.8, 0.2, 1),
      background 0.6s;
    --lyric-dim: color-mix(in srgb, var(--fg) 35%, transparent);
    --muted: color-mix(in srgb, var(--fg) 66%, transparent);
  }
  .np.dragging {
    transition: none;
  }
  /* The blur is done on a quarter-size box and scaled up: the same look for a fraction
     of the work, which keeps the animations smooth on phones. */
  .backdrop {
    position: absolute;
    inset: 0;
    overflow: hidden;
  }
  .bg {
    position: absolute;
    left: 37.5%;
    top: 37.5%;
    width: 25%;
    height: 25%;
    transform: scale(6);
    background-size: cover;
    background-position: center;
    filter: blur(14px) saturate(1.6) brightness(0.42);
  }
  :global([data-theme='light']) .bg {
    filter: blur(14px) saturate(1.4) brightness(1.15) opacity(0.35);
  }
  /* Faint, so the buttons over it stay readable. */
  .viz {
    position: absolute;
    inset: 0;
    opacity: 0.35;
    pointer-events: none;
  }
  header,
  .stage,
  .deck {
    position: relative;
    z-index: 1;
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px 4px;
  }
  header .icon {
    color: var(--fg);
    padding: 9px;
  }
  .from {
    flex: 1;
    min-width: 0;
    text-align: center;
    display: flex;
    flex-direction: column;
    font-size: 13px;
    line-height: 1.4;
  }
  .from span {
    color: var(--muted);
    font-size: 11.5px;
  }
  .from b {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 600;
  }
  .stage {
    flex: 1;
    min-height: 0;
    display: grid;
    container-type: size;
  }
  .cover-view {
    display: grid;
    place-items: center;
    min-height: 0;
  }
  .art {
    position: relative;
    width: min(86cqw, 94cqh);
    transition:
      scale 0.45s cubic-bezier(0.34, 1.4, 0.64, 1),
      translate 0.3s cubic-bezier(0.2, 0.8, 0.2, 1),
      rotate 0.3s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .dragging .art {
    transition: none;
  }
  .art.paused {
    scale: 0.86;
  }
  .art-in {
    border-radius: 20px;
    box-shadow: 0 24px 60px rgb(0 0 0 / 0.45);
  }
  .jump {
    position: absolute;
    top: 50%;
    left: 12%;
    transform: translateY(-50%);
    background: rgb(0 0 0 / 0.65);
    color: #fff;
    border-radius: 999px;
    padding: 9px 15px;
    font-weight: 600;
    pointer-events: none;
  }
  .jump.right {
    left: auto;
    right: 12%;
  }
  .lyrics-view {
    min-height: 0;
    height: 100%;
    padding: 0 4px;
  }
  .deck {
    padding: 12px 24px 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .names {
    flex: 1;
    min-width: 0;
  }
  h1 {
    margin: 0;
    font-size: 23px;
    line-height: 1.3;
    white-space: nowrap;
    overflow: hidden;
    text-align: left;
  }
  h1 span {
    display: inline-block;
  }
  h1 :global(.long) {
    animation: slide 12s ease-in-out 1.5s infinite;
  }
  @keyframes slide {
    0%,
    12% {
      transform: none;
    }
    45%,
    57% {
      transform: translateX(calc(-1 * var(--over)));
    }
    90%,
    100% {
      transform: none;
    }
  }
  .artist {
    display: block;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--muted);
    font-size: 15.5px;
  }
  .peek {
    text-align: left;
    padding: 9px 14px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--tint) 24%, transparent);
    font-weight: 600;
    overflow: hidden;
  }
  .peek span {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .times {
    display: flex;
    justify-content: space-between;
    font-size: 13px;
    color: var(--muted);
    margin-top: 2px;
  }
  .err {
    margin: 0;
    color: var(--danger);
    font-size: 13.5px;
    text-align: center;
  }
  .ctl {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .ctl .icon {
    padding: 10px;
    margin: 0 -6px;
  }
  .ctl .side {
    color: var(--fg);
  }
  .big {
    width: 70px;
    height: 70px;
    border-radius: 50%;
    background: var(--fg);
    color: var(--bg);
    display: grid;
    place-items: center;
  }
  .busy {
    animation: pulse 1s infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.55;
    }
  }
  .vol {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .vol .icon {
    padding: 8px;
    margin-left: -8px;
  }
  .tools {
    display: flex;
    justify-content: space-between;
    margin: 4px -8px 0;
  }
  .tools button {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 6px 0;
    color: var(--muted);
    font-size: 11.5px;
    font-variant-numeric: tabular-nums;
    transition: color 0.2s;
  }
  .tools button.on {
    color: var(--accent-text);
  }
  .livebar {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    color: var(--danger);
    font-weight: 700;
    font-size: 13px;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--danger);
  }
  /* Phone on its side: cover or lyrics left, controls right. */
  @media (orientation: landscape) and (max-height: 500px) {
    .np {
      display: grid;
      grid-template: auto 1fr / 1fr 1fr;
    }
    header {
      grid-column: 1 / -1;
    }
    .deck {
      justify-content: center;
      padding-top: 0;
    }
    .big {
      width: 58px;
      height: 58px;
    }
    .peek {
      display: none;
    }
  }
</style>
