<script lang="ts">
  // Letter-by-letter lyric renderer.
  //
  // Svelte renders the lines once; a requestAnimationFrame loop then writes each word's
  // progress (0–1) into a CSS variable. Letters reveal themselves with pure CSS from
  // that variable and their index, so 60 fps animation costs almost nothing.
  import { onDestroy } from 'svelte';
  import { findEmphasis } from '../emphasis';
  import { currentLineIndex, type Lyrics } from '../lyrics';
  import { deck } from '../deck.svelte';
  import { settings } from '../state.svelte';
  import { translation } from '../translation.svelte';

  let { lyrics, title = '' }: { lyrics: Lyrics; title?: string } = $props();

  // Words that stand out: bigger, coloured by what they're about, with an effect that
  // acts out their meaning (see lyricWords.ts).
  let marks = $derived(
    lyrics.synced && settings.lyricHighlights !== 'off' ? findEmphasis(lyrics, title) : [],
  );
  function look(li: number, wi: number, anim?: string) {
    const m = marks[li]?.[wi];
    if (anim) return `anim-${anim}`;
    return m ? `key ${m.strong ? 'strong' : ''} fx-${m.effect}` : '';
  }
  const tint = (li: number, wi: number) => marks[li]?.[wi]?.color ?? null;

  // The words move whenever Melody's own switches say so, even if the system's animations are
  // off: many people turn those off for speed, and then only the colours were left.
  let moves = $derived(settings.lyricAnimations && settings.motion);

  let under = $derived(translation.under(lyrics));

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
    const t = deck.at();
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
      if (!line.words.length) {
        // A break in the singing: three dots fill up until the next line.
        const g = Math.max(0, Math.min(1, (t - line.start) / Math.max(0.1, line.end - line.start)));
        (container.children[li] as HTMLElement).style.setProperty('--g', g.toFixed(3));
        continue;
      }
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
    deck.seek(lyrics.lines[i].start);
    userScrolledAt = 0;
  }
</script>

<div
  class="lyrics"
  role="region"
  aria-label="Lyrics"
  class:synced={lyrics.synced}
  class:moves
  class:noanim={!moves}
  class:subtle={settings.lyricHighlights === 'subtle'}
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
        <span class="gap" aria-label="Instrumental break"><i></i><i></i><i></i></span>
      {:else if rtl}
        {#each line.words as w, wi}
          <span
            class="word joined {look(i, wi, w.anim)}"
            style:--c={w.color ?? null}
            style:--k1={tint(i, wi)}
            style:--p={i < lineIdx ? 1 : 0}>{w.text}</span
          >{' '}
        {/each}
      {:else}
        {#each line.words as w, wi}
          <span
            class="word {look(i, wi, w.anim)}"
            style:--n={[...w.text].length}
            style:--c={w.color ?? null}
            style:--k1={tint(i, wi)}
            style:--p={i < lineIdx ? 1 : 0}
            >{#each [...w.text] as ch, ci}<span class="letter" style:--i={ci}>{ch}</span
              >{/each}</span
          >{' '}
        {/each}
      {/if}
      {#if under[i]?.latin}<div class="under" dir="ltr">{under[i].latin}</div>{/if}
      {#if under[i]?.meaning}<div class="under meaning" dir="auto">{under[i].meaning}</div>{/if}
    </div>
  {/each}
</div>

<style>
  .lyrics {
    height: 100%;
    overflow-y: auto;
    padding: 0 24px;
    scrollbar-width: none;
    mask-image: linear-gradient(transparent, #000 18%, #000 82%, transparent);
    font-size: calc(clamp(22px, 3.4vw, 40px) * var(--size, 1));
    font-weight: 700;
    line-height: 1.35;
  }
  /* Room to centre the first and last line. As padding it would make the box taller than
     its place. */
  .lyrics::before,
  .lyrics::after {
    content: '';
    display: block;
    height: 40vh;
  }
  /* Nothing to centre: start near the top. */
  .lyrics:not(.synced)::before {
    height: 10vh;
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
  .under {
    margin-top: 0.15em;
    font-size: 0.56em;
    font-weight: 500;
    line-height: 1.35;
    letter-spacing: 0;
    color: var(--lyric-dim);
  }
  .line.current .under {
    color: var(--fg);
  }
  .line .under.meaning {
    opacity: 0.8;
  }
  .rtl .under {
    text-align: right;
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
    display: inline-flex;
    gap: 0.28em;
    padding: 0.4em 0;
  }
  .gap i {
    --r: clamp(0, calc(var(--g, 0) * 3 - var(--k, 0)), 1);
    width: 0.32em;
    height: 0.32em;
    border-radius: 50%;
    background: var(--fg);
    opacity: calc(0.25 + var(--r) * 0.75);
    transform: scale(calc(0.8 + var(--r) * 0.4));
  }
  .gap i:nth-child(2) {
    --k: 1;
  }
  .gap i:nth-child(3) {
    --k: 2;
  }
  .past .gap i {
    --r: 0;
  }

  /* Words that stand out. Their size is fixed from the start, so lines never reflow while
     they're sung; colour and movement arrive with the voice. */
  .key {
    font-size: 1.16em;
    font-weight: 800;
    --c: color-mix(in srgb, var(--k1, var(--accent)) 78%, var(--fg));
    --lyric-dim: color-mix(in srgb, var(--k1, var(--accent)) 42%, transparent);
  }
  .key.strong {
    font-size: 1.32em;
  }
  .subtle .key {
    font-size: 1em;
    font-weight: inherit;
  }
  :global([data-theme='light']) .key {
    --c: color-mix(in srgb, var(--k1, var(--accent)) 62%, #000);
  }
  .key .letter {
    text-shadow: 0 0 calc(var(--r) * 0.7em)
      color-mix(in srgb, var(--c) calc(var(--r) * 70%), transparent);
  }
  .past .key .letter {
    text-shadow: none;
  }
  /* The whole word moves, so this works for joined scripts like Arabic too. Every effect in
     lyricWords.ts has its rule here. Only transforms, filters and opacity, so nothing around
     the word reflows. */
  .current .sung.fx-land {
    animation: fx-land 0.55s cubic-bezier(0.34, 1.56, 0.64, 1) both;
  }
  .current .sung.fx-heartbeat {
    animation: fx-heartbeat 1.1s ease-in-out infinite;
  }
  .current .sung.fx-pop {
    animation: fx-pop 0.6s cubic-bezier(0.34, 1.56, 0.64, 1) both;
  }
  .current .sung.fx-flicker {
    animation: fx-flicker 0.45s ease-in-out infinite alternate;
  }
  .current .sung.fx-burst {
    animation: fx-burst 0.7s cubic-bezier(0.1, 0.9, 0.3, 1) both;
  }
  .current .sung.fx-shimmer {
    animation: fx-shimmer 1.6s ease-in-out infinite alternate;
  }
  .current .sung.fx-twinkle {
    animation: fx-twinkle 1.3s ease-in-out infinite;
  }
  .current .sung.fx-gleam {
    animation: fx-gleam 1.8s ease-in-out infinite;
  }
  .current .sung.fx-glow {
    animation: fx-glow 1.6s ease-in-out infinite;
  }
  .current .sung.fx-drift {
    animation: fx-drift 3s ease-in-out infinite;
  }
  .current .sung.fx-fade {
    animation: fx-fade 2.4s ease-in-out infinite;
  }
  .current .sung.fx-sink {
    animation: fx-sink 1.4s ease-out both;
  }
  .current .sung.fx-drip {
    animation: fx-drip 1.5s ease-in infinite;
  }
  .current .sung.fx-crack {
    animation: fx-crack 0.6s ease-out both;
  }
  .current .sung.fx-hop {
    animation: fx-hop 0.55s ease-in-out infinite;
  }
  .current .sung.fx-spin {
    animation: fx-spin 0.9s cubic-bezier(0.3, 0, 0.2, 1) both;
  }
  .current .sung.fx-dash {
    animation: fx-dash 0.7s cubic-bezier(0.2, 0.8, 0.2, 1) both;
  }
  .current .sung.fx-swing {
    animation: fx-swing 1s ease-in-out infinite;
  }
  .current .sung.fx-wave {
    animation: fx-wave 1.8s ease-in-out infinite;
  }
  .current .sung.fx-ripple {
    animation: fx-ripple 1.4s ease-in-out infinite;
  }
  .current .sung.fx-rattle {
    animation: fx-rattle 0.45s linear 2 both;
  }
  .current .sung.fx-quake {
    animation: fx-quake 0.3s linear 4 both;
  }
  .current .sung.fx-lift {
    animation: fx-lift 1.4s cubic-bezier(0.2, 0.8, 0.2, 1) both;
  }
  .current .sung.fx-soar {
    animation: fx-soar 2.2s ease-in-out infinite;
  }
  .current .sung.fx-drop {
    animation: fx-drop 0.8s cubic-bezier(0.5, 0, 0.9, 0.6) both;
  }
  .current .sung.fx-shiver {
    animation: fx-shiver 0.16s linear infinite;
  }
  .current .sung.fx-grow {
    animation: fx-grow 0.9s cubic-bezier(0.2, 0.9, 0.3, 1.2) both;
  }
  .current .sung.fx-shrink {
    animation: fx-shrink 1s ease-out both;
  }
  .current .sung.fx-tick {
    animation: fx-tick 2s steps(1) infinite;
  }
  .current .sung.fx-giggle {
    animation: fx-giggle 0.7s ease-in-out infinite;
  }
  .current .sung.fx-blink {
    animation: fx-blink 2.2s ease-in-out infinite;
  }
  .current .sung.fx-sway {
    animation: fx-sway 2.4s ease-in-out infinite;
  }
  .current .sung.fx-stretch {
    animation: fx-stretch 1.6s cubic-bezier(0.2, 0.7, 0.2, 1) both;
  }
  .current .sung.fx-zap {
    animation: fx-zap 0.9s linear infinite;
  }
  .current .sung.fx-dizzy {
    animation: fx-dizzy 1.6s ease-in-out infinite;
  }
  .current .sung.fx-leave {
    animation: fx-leave 1.8s ease-in both;
  }
  .current .sung.fx-arrive {
    animation: fx-arrive 0.8s cubic-bezier(0.2, 0.9, 0.3, 1.1) both;
  }
  .current .sung.fx-march {
    animation: fx-march 0.8s ease-in-out infinite;
  }
  .subtle .key,
  .noanim .key {
    animation: none !important;
  }
  @keyframes fx-land {
    0% {
      transform: scale(0.9);
    }
    45% {
      transform: scale(1.12);
    }
  }
  @keyframes fx-heartbeat {
    0%,
    45%,
    100% {
      transform: scale(1);
    }
    15% {
      transform: scale(1.1);
    }
    30% {
      transform: scale(1.02);
    }
    38% {
      transform: scale(1.07);
    }
  }
  @keyframes fx-pop {
    0% {
      transform: scale(1);
    }
    35% {
      transform: scale(0.8);
    }
    65% {
      transform: scale(1.22);
    }
  }
  @keyframes fx-flicker {
    from {
      transform: skewX(-2deg);
      filter: brightness(1);
    }
    60% {
      transform: skewX(1deg) scaleY(1.05);
      filter: brightness(1.15);
    }
    to {
      transform: skewX(2.5deg) scale(1.03);
      filter: brightness(1.4);
    }
  }
  @keyframes fx-burst {
    0% {
      transform: scale(0.7);
    }
    18% {
      transform: scale(1.38);
      filter: brightness(1.9);
    }
    40% {
      transform: scale(0.96);
    }
  }
  @keyframes fx-shimmer {
    from {
      filter: brightness(0.95);
    }
    to {
      filter: brightness(1.4);
    }
  }
  @keyframes fx-twinkle {
    0%,
    100% {
      filter: brightness(1);
      transform: none;
    }
    25% {
      filter: brightness(1.7);
      transform: scale(1.04) rotate(1deg);
    }
    45% {
      filter: brightness(0.85);
    }
    70% {
      filter: brightness(1.45);
      transform: scale(1.02) rotate(-1deg);
    }
  }
  @keyframes fx-gleam {
    0%,
    55%,
    100% {
      filter: brightness(1);
      transform: skewX(0);
    }
    25% {
      filter: brightness(1.75) saturate(0.8);
      transform: skewX(-5deg);
    }
  }
  @keyframes fx-glow {
    0%,
    100% {
      filter: drop-shadow(0 0 0 transparent);
    }
    50% {
      filter: drop-shadow(0 0 0.28em var(--k1, var(--accent)));
    }
  }
  @keyframes fx-drift {
    0%,
    100% {
      transform: translate(0, 0);
    }
    30% {
      transform: translate(0.08em, -0.12em) rotate(1deg);
    }
    70% {
      transform: translate(-0.06em, -0.06em) rotate(-1deg);
    }
  }
  @keyframes fx-fade {
    0%,
    100% {
      opacity: 1;
    }
    50% {
      opacity: 0.45;
    }
  }
  @keyframes fx-sink {
    from {
      transform: translateY(-0.12em);
    }
    to {
      transform: translateY(0.07em) rotate(-1deg);
    }
  }
  @keyframes fx-drip {
    0%,
    20% {
      transform: none;
    }
    60% {
      transform: translateY(0.14em) scaleY(1.12);
    }
    75%,
    100% {
      transform: none;
    }
  }
  @keyframes fx-crack {
    0% {
      transform: none;
    }
    15% {
      transform: translateX(-0.08em) rotate(-3deg);
    }
    30% {
      transform: translateX(0.08em) rotate(3deg);
    }
    100% {
      transform: rotate(-2.5deg) translateY(0.04em);
    }
  }
  @keyframes fx-hop {
    50% {
      transform: translateY(-0.2em) rotate(-2deg);
    }
  }
  @keyframes fx-spin {
    from {
      transform: perspective(6em) rotateY(0);
    }
    to {
      transform: perspective(6em) rotateY(360deg);
    }
  }
  @keyframes fx-dash {
    0% {
      transform: translateX(-0.5em) skewX(-16deg);
    }
    55% {
      transform: translateX(0.12em) skewX(-9deg);
    }
    100% {
      transform: skewX(-5deg);
    }
  }
  @keyframes fx-swing {
    0%,
    100% {
      transform: rotate(-3deg);
    }
    50% {
      transform: rotate(3deg) translateY(-0.08em);
    }
  }
  @keyframes fx-wave {
    0%,
    100% {
      transform: rotate(-1.5deg);
    }
    50% {
      transform: rotate(1.5deg) translateY(-0.08em);
    }
  }
  @keyframes fx-ripple {
    0%,
    100% {
      transform: scale(1, 1);
    }
    30% {
      transform: scale(1.04, 0.93);
    }
    65% {
      transform: scale(0.97, 1.06);
    }
  }
  @keyframes fx-rattle {
    0%,
    100% {
      transform: none;
    }
    20%,
    60% {
      transform: translateX(-0.06em) scale(1.08);
    }
    40%,
    80% {
      transform: translateX(0.06em) scale(1.08);
    }
  }
  @keyframes fx-quake {
    0%,
    100% {
      transform: none;
    }
    20% {
      transform: translate(-0.05em, 0.05em) rotate(-1.5deg);
    }
    45% {
      transform: translate(0.06em, -0.04em) rotate(1.5deg);
    }
    70% {
      transform: translate(-0.04em, -0.05em) rotate(-1deg);
    }
  }
  @keyframes fx-lift {
    from {
      transform: translateY(0.14em);
    }
    to {
      transform: translateY(-0.13em);
    }
  }
  @keyframes fx-soar {
    0%,
    100% {
      transform: translateY(0) rotate(0);
    }
    35% {
      transform: translate(0.1em, -0.22em) rotate(-3deg);
    }
    65% {
      transform: translate(0.05em, -0.14em) rotate(2deg);
    }
  }
  @keyframes fx-drop {
    0% {
      transform: translateY(-0.4em);
    }
    60% {
      transform: translateY(0.12em);
    }
    78% {
      transform: translateY(0);
    }
    100% {
      transform: translateY(0.1em);
    }
  }
  @keyframes fx-shiver {
    0%,
    100% {
      transform: translateX(-0.018em);
    }
    50% {
      transform: translateX(0.018em) rotate(0.4deg);
    }
  }
  @keyframes fx-grow {
    from {
      transform: scale(0.92);
    }
    to {
      transform: scale(1.14);
    }
  }
  @keyframes fx-shrink {
    from {
      transform: scale(1);
    }
    to {
      transform: scale(0.84);
      opacity: 0.8;
    }
  }
  @keyframes fx-tick {
    0%,
    100% {
      transform: rotate(-2deg);
    }
    50% {
      transform: rotate(2deg);
    }
  }
  @keyframes fx-giggle {
    0%,
    100% {
      transform: none;
    }
    25% {
      transform: translateY(-0.1em) rotate(-2.5deg);
    }
    50% {
      transform: translateY(0) rotate(0) scale(1.04, 0.97);
    }
    75% {
      transform: translateY(-0.1em) rotate(2.5deg);
    }
  }
  @keyframes fx-blink {
    0%,
    40%,
    52%,
    100% {
      transform: scaleY(1);
    }
    46% {
      transform: scaleY(0.12);
    }
  }
  @keyframes fx-sway {
    0%,
    100% {
      transform: rotate(-2deg);
    }
    50% {
      transform: rotate(2deg);
    }
  }
  @keyframes fx-stretch {
    from {
      transform: scaleX(0.94);
    }
    to {
      transform: scaleX(1.08);
    }
  }
  @keyframes fx-zap {
    0%,
    12%,
    24%,
    100% {
      filter: brightness(1);
      transform: none;
    }
    6% {
      filter: brightness(2.2);
      transform: skewX(-7deg);
    }
    18% {
      filter: brightness(1.8);
      transform: skewX(6deg);
    }
  }
  @keyframes fx-dizzy {
    0%,
    100% {
      transform: rotate(-3deg) skewX(4deg);
    }
    50% {
      transform: rotate(3deg) skewX(-4deg) scale(1.04);
    }
  }
  @keyframes fx-leave {
    from {
      transform: none;
    }
    to {
      transform: translateX(0.28em) scale(0.92);
      opacity: 0.5;
    }
  }
  @keyframes fx-arrive {
    from {
      transform: translateX(-0.4em) scale(0.9);
      opacity: 0.6;
    }
    to {
      transform: none;
      opacity: 1;
    }
  }
  @keyframes fx-march {
    0%,
    100% {
      transform: translateY(0) rotate(-1.2deg);
    }
    25%,
    75% {
      transform: translateY(-0.08em);
    }
    50% {
      transform: translateY(0) rotate(1.2deg);
    }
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
  @media (max-width: 700px), (max-height: 500px) {
    .lyrics {
      font-size: calc(28px * var(--size, 1));
      padding: 0 22px;
    }
    /* Blurring every line is too much work for a phone. */
    .synced .line:not(.current) {
      filter: none;
    }
  }
</style>
