<script lang="ts">
  import type { Track } from '../api';
  import { deck } from '../deck.svelte';
  import { player } from '../player.svelte';
  import { library, menu, toast, trackMenu, type MenuItem } from '../state.svelte';
  import { drag, haptic, ui, type DragInfo } from '../ui.svelte';
  import Heart from './Heart.svelte';
  import { formatTime } from '../format';
  import Cover from './Cover.svelte';
  import DownloadButton from './DownloadButton.svelte';
  import Icon from './Icon.svelte';
  import { canDownload, downloads } from '../downloads.svelte';
  import { prefetch } from '../ytdlp.svelte';
  import { RowWindow } from '../rows.svelte';

  let {
    tracks,
    showAlbum = true,
    showArt = true,
    numbered = false,
    alone = false,
    extraMenu,
    onplay,
  }: {
    tracks: Track[];
    showAlbum?: boolean;
    showArt?: boolean;
    numbered?: boolean;
    /** The list is no playlist (search results): a song is followed by songs like it. */
    alone?: boolean;
    extraMenu?: (t: Track[], index: number) => MenuItem[];
    /** The list was started. */
    onplay?: () => void;
  } = $props();

  // Row heights as in the styles below.
  const rows = new RowWindow(
    () => tracks.length,
    () => (ui.compact ? 64 : 56),
  );

  let dated = $derived(!ui.compact && tracks.some((t) => t.date_added > 0));
  const dates = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium' });

  let online = $derived(tracks.some((t) => canDownload(t) || downloads.has(t)));

  let selected = $state(new Set<number>());
  let anchor = -1;
  const touch = typeof matchMedia !== 'undefined' && matchMedia('(pointer: coarse)').matches;

  // Resting the pointer on an online song gets it ready, so a click plays at once.
  let hoverTimer: ReturnType<typeof setTimeout> | undefined;
  function hover(t: Track) {
    if (touch) return;
    clearTimeout(hoverTimer);
    hoverTimer = setTimeout(() => prefetch([t]), 350);
  }

  function play(i: number) {
    onplay?.();
    if (alone) player.playSong(tracks, i);
    else player.playTracks(tracks, i);
  }

  function click(e: MouseEvent, i: number) {
    if (touch) return play(i);
    if (e.shiftKey && anchor >= 0) {
      const [a, b] = [Math.min(anchor, i), Math.max(anchor, i)];
      selected = new Set(Array.from({ length: b - a + 1 }, (_, k) => a + k));
    } else if (e.ctrlKey || e.metaKey) {
      const s = new Set(selected);
      if (s.has(i)) s.delete(i);
      else s.add(i);
      selected = s;
      anchor = i;
    } else {
      selected = new Set([i]);
      anchor = i;
    }
  }

  function context(e: MouseEvent, i: number) {
    if (!selected.has(i)) selected = new Set([i]);
    const picked = [...selected].sort((a, b) => a - b).map((k) => tracks[k]);
    menu.show(
      e,
      [
        {
          label: picked.length > 1 ? `Play ${picked.length} songs` : 'Play',
          action: () => player.playTracks(picked),
        },
        ...trackMenu(picked, extraMenu?.(picked, i) ?? []),
      ],
      picked.length === 1 ? picked[0] : null,
    );
  }

  // Phones: swipe a song right to queue it, left to like it.
  const SWIPE = 72;
  let swipe = $state<{ i: number; dx: number; held: boolean } | null>(null);
  function swipeMove(d: DragInfo, i: number) {
    const past = Math.abs(d.dx) > SWIPE;
    if (past && !(swipe && Math.abs(swipe.dx) > SWIPE)) haptic();
    // Resists after the point where letting go does something.
    const dx = past ? Math.sign(d.dx) * (SWIPE + (Math.abs(d.dx) - SWIPE) * 0.3) : d.dx;
    swipe = { i, dx, held: true };
  }
  function swipeEnd(d: DragInfo, done: boolean, i: number) {
    swipe = { i, dx: 0, held: false };
    if (!done || Math.abs(d.dx) <= SWIPE) return;
    const t = tracks[i];
    if (d.dx > 0) {
      player.addToQueue([t]);
      toast(`Added to the queue: ${t.title}`);
    } else library.toggleFavorite(t);
  }

  function key(e: KeyboardEvent, i: number) {
    if (e.key === 'Enter') play(i);
  }
</script>

<div class="tracks">
  {#if !ui.compact && tracks.length}
    <div class="row head" aria-hidden="true">
      <div class="num">#</div>
      {#if showArt}<div class="pic"></div>{/if}
      <div class="main">Title</div>
      {#if showAlbum}<div class="album">Album</div>{/if}
      {#if dated}<div class="added">Added</div>{/if}
      {#if online}<div class="dl"></div>{/if}
      <div class="fav"></div>
      <div class="dur">Time</div>
      <div class="more"></div>
    </div>
  {/if}
  <div
    class="list"
    class:stagger={rows.start === 0}
    role="listbox"
    aria-multiselectable="true"
    use:rows.attach
    style:padding-top="{rows.before}px"
    style:padding-bottom="{rows.after}px"
  >
    {#each tracks.slice(rows.start, rows.end) as t, n (t.id + ':' + (rows.start + n))}
      {@const i = rows.start + n}
      {@const active = deck.current?.id === t.id}
      {@const dx = swipe?.i === i ? swipe.dx : 0}
      <div class="slot">
        {#if dx}
          <div class="under" class:left={dx < 0} class:ready={Math.abs(dx) > SWIPE}>
            <Icon name={dx > 0 ? 'queue' : t.favorite ? 'heart' : 'heart-fill'} size={20} />
          </div>
        {/if}
        <div
          class="row"
          class:held={dx !== 0}
          style:transform={dx ? `translateX(${dx}px)` : null}
          use:drag={{
            axis: 'x',
            disabled: !ui.compact,
            move: (d) => swipeMove(d, i),
            end: (d, done) => swipeEnd(d, done, i),
          }}
          class:selected={selected.has(i)}
          class:active
          role="option"
          aria-selected={selected.has(i)}
          tabindex="0"
          onclick={(e) => click(e, i)}
          ondblclick={() => play(i)}
          oncontextmenu={(e) => context(e, i)}
          onkeydown={(e) => key(e, i)}
          onmouseenter={() => hover(t)}
          onmouseleave={() => clearTimeout(hoverTimer)}
        >
          <div class="num">
            {#if active && deck.playing}
              <span class="bars"><i></i><i></i><i></i></span>
            {:else}
              <span class="n">{numbered ? (t.track_number ?? i + 1) : i + 1}</span>
            {/if}
            <button
              class="playbtn"
              aria-label="Play"
              onclick={(e) => (e.stopPropagation(), play(i))}
            >
              <Icon name="play" size={16} />
            </button>
          </div>
          {#if showArt}
            <div class="pic">
              <Cover
                art={t.art}
                seed={t.album || t.title}
                size={ui.compact ? '48px' : '40px'}
                radius={ui.compact ? '9px' : '4px'}
              />
              {#if ui.compact && active}
                <span class="over"
                  ><span class="bars" class:still={!deck.playing}><i></i><i></i><i></i></span></span
                >
              {/if}
            </div>
          {/if}
          <div class="main">
            <div class="title" dir="auto">{t.title}</div>
            <div class="sub" dir="auto">{t.artist}</div>
          </div>
          {#if showAlbum}
            <div class="album">{t.album}</div>
          {/if}
          {#if dated}
            <div class="added">
              {t.date_added > 0 ? dates.format(t.date_added * 1000) : ''}
            </div>
          {/if}
          {#if online}
            <div class="dl" class:on={downloads.has(t) || downloads.busy.has(t.uri)}>
              {#if canDownload(t) || downloads.has(t)}<DownloadButton
                  track={t}
                  size={ui.compact ? 18 : 16}
                />{/if}
            </div>
          {/if}
          <div class="fav" class:on={t.favorite}>
            <Heart track={t} size={ui.compact ? 19 : 16} />
          </div>
          <div class="dur">
            {#if t.source === 'radio'}<span class="live">LIVE</span
              >{:else if t.duration}{formatTime(t.duration)}{/if}
          </div>
          <button class="more" aria-label="More" onclick={(e) => context(e, i)}>
            <Icon name="more" size={18} />
          </button>
        </div>
      </div>
    {/each}
  </div>
</div>

<style>
  .tracks {
    container-type: inline-size;
  }
  .row.head {
    height: 32px;
    margin-bottom: 4px;
    font-size: 0.82em;
    color: var(--muted);
    border-bottom: 1px solid var(--border);
    border-radius: 0;
  }
  .head.row:hover {
    background: none;
  }
  .head .pic {
    width: 40px;
  }
  .head .album,
  .head .added,
  .head .dur {
    font-size: inherit;
  }
  .list {
    display: flex;
    flex-direction: column;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 56px;
    padding: 0 12px;
    border-radius: 8px;
    cursor: default;
    user-select: none;
    outline: none;
  }
  .slot {
    position: relative;
  }
  .slot .row {
    transition:
      transform 0.25s cubic-bezier(0.2, 0.8, 0.2, 1),
      background 0.15s;
  }
  .slot .held {
    transition: none;
  }
  .under {
    position: absolute;
    inset: 4px 0;
    display: flex;
    align-items: center;
    padding: 0 22px;
    border-radius: 12px;
    color: var(--muted);
    background: var(--raised);
  }
  .under.left {
    justify-content: flex-end;
  }
  .under.ready {
    color: var(--on-accent);
    background: var(--accent);
  }
  .pic {
    position: relative;
    flex: none;
  }
  .over {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    border-radius: 9px;
    background: rgb(0 0 0 / 0.5);
  }
  .still i {
    animation-play-state: paused;
  }
  .row:hover {
    background: var(--hover);
  }
  .row.selected,
  .row:focus-visible {
    background: var(--selected);
  }
  .row.active .title {
    color: var(--accent);
  }
  .num {
    width: 28px;
    text-align: center;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    position: relative;
    flex-shrink: 0;
  }
  .playbtn {
    display: none;
    position: absolute;
    inset: -6px 0;
    color: var(--fg);
    place-items: center;
  }
  .row:hover .playbtn {
    display: grid;
  }
  .row:hover .n,
  .row:hover .bars {
    visibility: hidden;
  }
  .main {
    flex: 2;
    min-width: 0;
  }
  .title,
  .sub,
  .album {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* Arabic and Hebrew titles stay next to their cover. */
  .title,
  .sub {
    text-align: left;
  }
  .title {
    font-weight: 500;
  }
  .sub,
  .album {
    color: var(--muted);
    font-size: 0.86em;
  }
  .added {
    width: 110px;
    flex: none;
    color: var(--muted);
    font-size: 0.86em;
    white-space: nowrap;
  }
  @container (max-width: 860px) {
    .added {
      display: none;
    }
  }
  .album {
    flex: 1.3;
    min-width: 0;
  }
  .dur {
    width: 48px;
    text-align: right;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    font-size: 0.9em;
  }
  .live {
    font-size: 0.72em;
    font-weight: 700;
    color: var(--danger);
    letter-spacing: 0.1em;
  }
  .dl {
    width: 28px;
    flex: none;
    display: grid;
    place-items: center;
  }
  .dl,
  .fav,
  .more {
    color: var(--muted);
    opacity: 0.45;
  }
  .more {
    padding: 6px;
  }
  @media (min-width: 701px) {
    /* The same widths as in the row of titles above the list. */
    .fav,
    .more {
      width: 30px;
      flex: none;
      display: grid;
      place-items: center;
    }
  }
  .dl.on,
  .fav.on {
    opacity: 1;
  }
  .row:hover .dl,
  .row:focus-within .dl,
  .row:hover .fav,
  .row:hover .more {
    opacity: 1;
  }
  .bars {
    display: inline-flex;
    gap: 2px;
    align-items: flex-end;
    height: 14px;
  }
  .bars i {
    width: 3px;
    background: var(--accent);
    animation: eq 0.9s ease-in-out infinite;
  }
  .bars i:nth-child(2) {
    animation-delay: -0.3s;
  }
  .bars i:nth-child(3) {
    animation-delay: -0.6s;
  }
  @keyframes eq {
    0%,
    100% {
      height: 4px;
    }
    50% {
      height: 14px;
    }
  }
  @media (max-width: 700px) {
    .album,
    .dl:not(.on),
    .fav:not(.on),
    .num {
      display: none;
    }
    .more {
      opacity: 1;
    }
    .row {
      height: 64px;
      padding: 0;
      gap: 13px;
      background: var(--bg);
    }
    .row:hover,
    .row.selected {
      background: var(--bg);
    }
    .title {
      font-weight: 600;
    }
    .dur {
      display: none;
    }
    .more {
      padding: 12px 0 12px 8px;
    }
  }
</style>
