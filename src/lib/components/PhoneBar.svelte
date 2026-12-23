<script lang="ts">
  // The small player above the tabs. Swipe it sideways to change songs, up to open it.
  import { deck } from '../deck.svelte';
  import { nav } from '../state.svelte';
  import { theme } from '../extras.svelte';
  import { drag, haptic, type DragInfo } from '../ui.svelte';
  import Cover from './Cover.svelte';
  import Heart from './Heart.svelte';
  import Icon from './Icon.svelte';
  import PlayingOn from './PlayingOn.svelte';
  import PlayIcon from './PlayIcon.svelte';

  let t = $derived(deck.current);
  let dx = $state(0);
  let dragging = $state(false);
  let pct = $derived(
    deck.duration > 0 ? Math.min(1, Math.max(0, deck.position / deck.duration)) : 0,
  );

  function move(d: DragInfo) {
    dragging = true;
    dx = d.axis === 'x' ? d.dx : 0;
  }
  function end(d: DragInfo, done: boolean) {
    dragging = false;
    dx = 0;
    if (!done) return;
    if (d.axis === 'y') {
      if (d.dy < -24) nav.nowPlaying = true;
    } else if (Math.abs(d.dx) > 70 || Math.abs(d.vx) > 0.5) {
      haptic();
      if (d.dx < 0) deck.next();
      else deck.prev();
    }
  }
</script>

<PlayingOn />
{#if t}
  <div
    class="bar"
    style:--tint={theme.tint ?? 'var(--accent)'}
    use:drag={{ axis: 'both', move, end }}
  >
    <button class="open" aria-label="Open now playing" onclick={() => (nav.nowPlaying = true)}>
      <div
        class="song"
        class:dragging
        style:transform="translateX({dx}px)"
        style:opacity={1 - Math.min(0.7, Math.abs(dx) / 220)}
      >
        {#key t.id}
          <div class="in">
            <Cover art={t.art} seed={t.album || t.title} size="44px" radius="9px" />
            <span class="text">
              <b dir="auto">{t.title}</b>
              <span class:err={deck.error} dir="auto">{deck.error ?? t.artist}</span>
            </span>
          </div>
        {/key}
      </div>
    </button>
    <Heart track={t} size={20} />
    <button
      class="icon play"
      class:busy={deck.buffering}
      aria-label={deck.playing ? 'Pause' : 'Play'}
      onclick={() => (haptic(), deck.toggle())}
    >
      <PlayIcon playing={deck.playing} size={24} />
    </button>
    <button class="icon" aria-label="Next" onclick={() => (haptic(), deck.next())}>
      <Icon name="next" size={22} />
    </button>
    <i class="progress" style:transform="scaleX({pct})"></i>
  </div>
{/if}

<style>
  .bar {
    position: relative;
    display: flex;
    align-items: center;
    gap: 2px;
    margin: 0 8px;
    padding: 7px 8px 8px 7px;
    border-radius: 15px;
    overflow: hidden;
    background: color-mix(in srgb, var(--tint) 24%, var(--card));
    border: 1px solid color-mix(in srgb, var(--tint) 26%, var(--border));
    transition:
      background 0.6s,
      border-color 0.6s;
    animation: up 0.35s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  @keyframes up {
    from {
      transform: translateY(40px);
      opacity: 0;
    }
  }
  .open {
    flex: 1;
    min-width: 0;
    text-align: left;
  }
  .song {
    transition:
      transform 0.25s cubic-bezier(0.2, 0.8, 0.2, 1),
      opacity 0.25s;
  }
  .song.dragging {
    transition: none;
  }
  .in {
    display: flex;
    align-items: center;
    gap: 11px;
    animation: fadein 0.3s ease-out;
  }
  @keyframes fadein {
    from {
      opacity: 0;
      transform: translateX(10px);
    }
  }
  .text {
    min-width: 0;
    flex: 1;
    display: flex;
    flex-direction: column;
    line-height: 1.35;
  }
  .text > * {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: left;
  }
  .text b {
    font-weight: 600;
    font-size: 14.5px;
  }
  .text span {
    color: color-mix(in srgb, var(--fg) 68%, transparent);
    font-size: 12.5px;
  }
  .text .err {
    color: var(--danger);
  }
  .bar :global(.icon) {
    color: var(--fg);
    padding: 9px;
  }
  .bar :global(.icon.liked) {
    color: var(--accent-text);
  }
  .busy {
    animation: pulse 1s infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.4;
    }
  }
  .progress {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    background: var(--tint);
    transform-origin: left;
    transition: transform 0.3s linear;
  }
</style>
