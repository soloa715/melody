<script lang="ts">
  // Letter-by-letter lyric renderer.
  //
  // Svelte renders the lines once; a requestAnimationFrame loop then writes each word's
  // progress (0–1) into a CSS variable. Letters reveal themselves with pure CSS from
  // that variable and their index, so 60 fps animation costs almost nothing.
  import { onDestroy } from 'svelte';
  import { currentLineIndex, type Lyrics } from '../lyrics';
  import { player } from '../player.svelte';
  import { settings } from '../state.svelte';

  let { lyrics }: { lyrics: Lyrics } = $props();

  let container: HTMLDivElement | undefined = $state();
  let lineIdx = $state(-1);
  let userScrolledAt = 0;
  let raf = 0;
  let wordEls: HTMLElement[][] = [];

  // Arabic, Hebrew, Persian, Urdu… Their letters join to their neighbours, so they
  // can't be split into separate letters; those lines are revealed word by word.
  const RTL = /[\u0590-\u08FF\uFB1D-\uFDFF\uFE70-\uFEFF]/;
  const isRtl = (text: string) => RTL.test(text);

  function wordsOf(lineEl: Element | undefined): HTMLElement[] {
    return lineEl ? Array.from(lineEl.querySelectorAll<HTMLElement>('.word')) : [];
  }

  function tick() {
    raf = requestAnimationFrame(tick);
    if (!lyrics.synced || !container) return;
    const t = player.now();
    const idx = currentLineIndex(lyrics, t);
    if (idx !== lineIdx) {
      // Reset the line we're leaving so it shows fully sung.
      if (lineIdx >= 0) for (const w of wordEls[lineIdx] ?? []) w.style.setProperty('--p', '1');
      lineIdx = idx;
    }
    // Animate the current line and the next (some words start before the line does).
    for (const li of [idx, idx + 1]) {
      const line = lyrics.lines[li];
      if (!line) continue;
      const els = (wordEls[li] ??= wordsOf(container.children[li]));
      line.words.forEach((w, wi) => {
        const el = els[wi];
        if (!el) return;
        const d = Math.max(0.05, w.end - w.start);
        const p = Math.max(0, Math.min(1, (t - w.start) / d));
        el.style.setProperty('--p', p.toFixed(3));
        el.classList.toggle('sung', p > 0);
      });
    }
  }

  $effect(() => {
    void lyrics;
    wordEls = [];
    lineIdx = -1;
    cancelAnimationFrame(raf);
    raf = requestAnimationFrame(tick);
  });

  onDestroy(() => cancelAnimationFrame(raf));

  $effect(() => {
    const i = lineIdx;
    if (!container || i < 0 || Date.now() - userScrolledAt < 3000) return;
    const el = container.children[i] as HTMLElement | undefined;
    if (!el) return;
    // Scroll only the lyrics box. scrollIntoView would also scroll every box around it,
    // even ones with hidden overflow, which pushed the whole Now Playing screen up on
    // phones and left the cover and header off screen.
    const box = container.getBoundingClientRect();
    const line = el.getBoundingClientRect();
    const top = container.scrollTop + line.top - box.top - (box.height - line.height) / 2;
    container.scrollTo({ top, behavior: 'smooth' });
  });

  function seekLine(i: number) {
    if (!lyrics.synced) return;
    player.seek(lyrics.lines[i].start);
    userScrolledAt = 0;
  }
</script>

<div
  class="lyrics"
  role="region"
  aria-label="Lyrics"
  class:synced={lyrics.synced}
  class:noanim={!settings.lyricAnimations}
  style:--size={settings.lyricSize}
  bind:this={container}
  onwheel={() => (userScrolledAt = Date.now())}
  ontouchmove={() => (userScrolledAt = Date.now())}
>
  {#each lyrics.lines as line, i}
    {@const rtl = isRtl(line.text || line.words.map((w) => w.text).join(' '))}
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="line"
      class:current={i === lineIdx}
      class:past={lyrics.synced && i < lineIdx}
      class:rtl
      dir={rtl ? 'rtl' : 'auto'}
      onclick={() => seekLine(i)}
    >
      {#if !lyrics.synced}
        {line.text}
      {:else if !line.words.length}
        <span class="gap">♪</span>
      {:else if rtl}
        {#each line.words as w}
          <span
            class="word joined {w.anim ? `anim-${w.anim}` : ''}"
            style:--c={w.color ?? null}
            style:--p={i < lineIdx ? 1 : 0}>{w.text}</span
          >{' '}
        {/each}
      {:else}
        {#each line.words as w}
          <span
            class="word {w.anim ? `anim-${w.anim}` : ''}"
            style:--n={[...w.text].length}
            style:--c={w.color ?? null}
            style:--p={i < lineIdx ? 1 : 0}
            >{#each [...w.text] as ch, ci}<span class="letter" style:--i={ci}>{ch}</span
              >{/each}</span
          >{' '}
        {/each}
      {/if}
    </div>
  {/each}
</div>

<style>
  .lyrics {
    height: 100%;
    overflow-y: auto;
    padding: 40vh 24px;
    scrollbar-width: none;
    mask-image: linear-gradient(transparent, #000 18%, #000 82%, transparent);
    font-size: calc(clamp(22px, 3.4vw, 40px) * var(--size, 1));
    font-weight: 700;
    line-height: 1.35;
  }
  .lyrics::-webkit-scrollbar {
    display: none;
  }
  .line {
    margin: 0 0 0.7em;
    color: var(--lyric-dim);
    transition:
      color 0.3s,
      transform 0.4s cubic-bezier(0.2, 0.8, 0.2, 1),
      opacity 0.3s,
      filter 0.3s;
    transform-origin: left center;
    cursor: pointer;
    overflow-wrap: anywhere;
  }
  .lyrics:not(.synced) .line {
    color: var(--fg);
    cursor: default;
    font-size: 0.75em;
    margin-bottom: 0.4em;
  }
  .synced .line:not(.current) {
    filter: blur(0.6px);
    opacity: 0.55;
  }
  .synced .line.past {
    opacity: 0.4;
  }
  .line.current {
    transform: scale(1.04);
    filter: none;
    opacity: 1;
  }
  .line:hover {
    opacity: 0.9 !important;
    filter: none !important;
  }
  .word {
    display: inline-block;
    white-space: nowrap;
  }
  /* Each letter is revealed as the word's progress passes its position. */
  .letter {
    --r: clamp(0, calc(var(--p, 0) * var(--n, 1) - var(--i, 0)), 1);
    display: inline-block;
    white-space: pre;
    color: color-mix(in srgb, var(--c, var(--lyric-sung)) calc(var(--r) * 100%), var(--lyric-dim));
    transform: translateY(calc((1 - var(--r)) * 0.12em));
    text-shadow: 0 0 calc(var(--r) * 18px)
      color-mix(in srgb, var(--c, var(--accent)) calc(var(--r) * 45%), transparent);
  }
  /* Right-to-left scripts: the whole word fills with colour from the right as it's sung. */
  .line.rtl {
    transform-origin: right center;
    text-align: right;
  }
  .joined {
    white-space: pre;
    /* Room for marks above and below the letters, which the fill would otherwise cut off
       (the margin takes the padding back out of the layout). */
    padding: 0.3em 0;
    margin: -0.3em 0;
    color: transparent;
    background: linear-gradient(
      to left,
      var(--c, var(--lyric-sung)) calc(var(--p, 0) * 100%),
      var(--lyric-dim) calc(var(--p, 0) * 100%)
    );
    -webkit-background-clip: text;
    background-clip: text;
  }
  .past .letter {
    text-shadow: none;
  }
  .gap {
    opacity: 0.6;
  }

  /* Per-word animations from Melody's styled lyrics ([a:name]). They play once a word is sung. */
  .noanim .letter {
    animation: none !important;
  }
  .current .sung.anim-glow .letter {
    animation: glowPulse 1.2s ease-in-out infinite;
  }
  .current .sung.anim-bounce .letter {
    animation: bounce 0.6s ease-in-out both;
    animation-delay: calc(var(--i) * 40ms);
  }
  .current .sung.anim-shake .letter {
    animation: shake 0.4s ease-in-out both;
  }
  .current .sung.anim-scale .letter {
    animation: scalePop 0.35s cubic-bezier(0.34, 1.56, 0.64, 1) both;
    animation-delay: calc(var(--i) * 30ms);
  }
  .current .sung.anim-rotate .letter {
    animation: rotateIn 0.5s cubic-bezier(0.34, 1.56, 0.64, 1) both;
    animation-delay: calc(var(--i) * 30ms);
  }
  .current .sung.anim-gradient .letter {
    background: linear-gradient(
      90deg,
      var(--accent),
      var(--accent2),
      var(--accent3),
      var(--accent)
    );
    background-size: 300% 100%;
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
    animation: gradientShift 2s ease-in-out infinite;
  }
  .current .sung.anim-slide .letter {
    animation: slideUp 0.4s ease-out both;
    animation-delay: calc(var(--i) * 30ms);
  }
  .current .sung.anim-wave .letter {
    animation: wave 1s ease-in-out infinite;
    animation-delay: calc(var(--i) * 60ms);
  }
  .current .sung.anim-pulse .letter {
    animation: pulseScale 1.5s ease-in-out infinite;
  }
  .current .sung.anim-flip .letter {
    animation: flipIn 0.5s cubic-bezier(0.34, 1.56, 0.64, 1) both;
    animation-delay: calc(var(--i) * 40ms);
  }
  @keyframes glowPulse {
    0%,
    100% {
      text-shadow:
        0 0 6px currentColor,
        0 0 16px currentColor;
    }
    50% {
      text-shadow:
        0 0 12px currentColor,
        0 0 32px currentColor;
    }
  }
  @keyframes bounce {
    0%,
    100% {
      transform: translateY(0);
    }
    35% {
      transform: translateY(-0.3em) scale(1.08);
    }
    65% {
      transform: translateY(0.04em) scale(0.97);
    }
  }
  @keyframes shake {
    0%,
    100% {
      transform: translateX(0);
    }
    25% {
      transform: translateX(-0.08em);
    }
    75% {
      transform: translateX(0.08em);
    }
  }
  @keyframes scalePop {
    0% {
      transform: scale(0.6);
    }
    60% {
      transform: scale(1.18);
    }
    100% {
      transform: scale(1);
    }
  }
  @keyframes rotateIn {
    0% {
      transform: rotate(-14deg) scale(0.8);
    }
    100% {
      transform: none;
    }
  }
  @keyframes gradientShift {
    0%,
    100% {
      background-position: 0% 50%;
    }
    50% {
      background-position: 100% 50%;
    }
  }
  @keyframes slideUp {
    0% {
      transform: translateY(0.5em);
      opacity: 0;
    }
    100% {
      transform: none;
      opacity: 1;
    }
  }
  @keyframes wave {
    0%,
    100% {
      transform: translateY(0);
    }
    50% {
      transform: translateY(-0.18em);
    }
  }
  @keyframes pulseScale {
    0%,
    100% {
      transform: scale(1);
    }
    50% {
      transform: scale(1.08);
    }
  }
  @keyframes flipIn {
    0% {
      transform: rotateX(90deg);
    }
    100% {
      transform: none;
    }
  }
</style>
