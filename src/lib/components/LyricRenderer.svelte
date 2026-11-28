<!-- LyricRenderer - Core letter-by-letter lyric display component -->
<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { position, playbackState } from '$stores/player';
  import { currentLyrics, currentLineIndex, currentWordIndex, letterProgress, visibleLines, loadLyricsForTrack, lyricsLoading } from '$stores/lyrics';
  import { settings } from '$stores/settings';
  import { formatTime } from '$utils/format';
  import type { LyricLine, LyricWord, AnimationType } from '$lib/types';
  import { ANIMATIONS, COLOR_PRESETS, BASE_LETTER_STYLES, FULL_ANIMATION_CSS } from '$utils/animations';

  // Props
  export let trackId: string | null = null;
  export let autoLoad = true;
  export let showControls = false;
  export let fontSize = 1;
  export let animationSpeed = 1;
  export let backgroundBlur = 0.5;

  // Local state
  let container: HTMLDivElement;
  let isHovering = false;
  let style: HTMLStyleElement | null = null;

  // Load lyrics when track changes
  $: if (trackId && autoLoad) {
    loadLyricsForTrack(trackId);
  }

  // Inject animation styles
  onMount(() => {
    style = document.createElement('style');
    style.textContent = FULL_ANIMATION_CSS;
    document.head.appendChild(style);
  });

  onDestroy(() => {
<<<<<<< Updated upstream
    if (style && style.parentNode) {
      style.parentNode.removeChild(style);
    }
=======
    if (style) document.head.removeChild(style);
>>>>>>> Stashed changes
  });

  // Get animation class for word
  function getAnimClass(anim?: string): string {
    if (!anim) return '';
    const found = ANIMATIONS.find(a => a.name === anim);
    return found ? `anim-${found.name}` : '';
  }

  // Render a single letter with progress
  function renderLetter(letter: string, progress: number, index: number, wordDuration: number, letterCount: number) {
    const letterDuration = wordDuration / Math.max(1, letterCount);
    const letterStart = index * letterDuration;
    const letterProgressVal = Math.max(0, Math.min(1, (progress - letterStart) / letterDuration));

    return {
      revealed: letterProgressVal > 0,
      style: {
        opacity: letterProgressVal,
        transform: `translateY(${8 * (1 - letterProgressVal)}px)`,
      },
    };
  }

  // Get visible lines with context
  function getDisplayLines(): (LyricLine & { index: number; isCurrent: boolean; isPrev: boolean; isNext: boolean })[] {
    const lyrics = $currentLyrics;
    const pos = $position;
    if (!lyrics) return [];

    const current = lyrics.lines.findIndex(l => pos >= l.start && pos <= l.end);
    if (current === -1) return [];

    const context = 3;
    const start = Math.max(0, current - context);
    const end = Math.min(lyrics.lines.length, current + context + 1);

    return lyrics.lines.slice(start, end).map((line, i) => ({
      ...line,
      index: start + i,
      isCurrent: start + i === current,
      isPrev: start + i === current - 1,
      isNext: start + i === current + 1,
    }));
  }

  // Word render data
  function getWordData(word: LyricWord, lineIdx: number, wordIdx: number, currentTime: number) {
    const wordDur = word.end - word.start;
    const elapsed = currentTime - word.start;
    const progress = wordDur > 0 ? Math.max(0, Math.min(1, elapsed / wordDur)) : 1;
    const isActive = currentTime >= word.start && currentTime <= word.end;
    const isPast = currentTime > word.end;
    const isFuture = currentTime < word.start;

    return {
      ...word,
      progress,
      isActive,
      isPast,
      isFuture,
      letterCount: word.text.length,
      letterDuration: wordDur / Math.max(1, word.text.length),
      animClass: getAnimClass(word.anim),
    };
  }

  // Handle keyboard
  function handleKeydown(e: KeyboardEvent) {
    if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;
    switch (e.code) {
      case 'Space':
        e.preventDefault();
        // Toggle play handled by parent
        break;
      case 'ArrowRight':
        e.preventDefault();
        break;
      case 'ArrowLeft':
        e.preventDefault();
        break;
    }
  }

  onMount(() => {
    window.addEventListener('keydown', handleKeydown);
    return () => window.removeEventListener('keydown', handleKeydown);
  });
</script>

<!-- Global styles -->
<style>
  :global(.lyric-renderer) {
    font-family: 'Segoe UI', system-ui, -apple-system, sans-serif;
    background: var(--lyric-bg, #0d0d1a);
    color: var(--lyric-fg, #f0f0f5);
    border-radius: 24px;
    padding: 60px 40px;
    min-height: 300px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    text-align: center;
    position: relative;
    overflow: hidden;
    isolation: isolate;
  }

  :global(.lyric-renderer)::before {
    content: '';
    position: absolute;
    inset: 0;
    background: radial-gradient(ellipse at center, rgba(0, 217, 255, 0.08) 0%, transparent 70%);
    pointer-events: none;
    z-index: -1;
  }

  :global(.lyric-stage) {
    width: 100%;
    max-width: 900px;
  }

  :global(.lyric-line) {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 0.15em;
    line-height: 1.6;
    font-size: clamp(24px, 4vw, 44px);
    font-weight: 500;
    letter-spacing: 0.01em;
    min-height: 1.6em;
    transition: opacity 0.3s ease, transform 0.3s ease;
  }

  :global(.lyric-line.prev) {
    opacity: 0.35;
    color: var(--muted, #6b6b8a);
    transform: translateY(8px);
  }

  :global(.lyric-line.next) {
    opacity: 0.25;
    color: var(--muted, #6b6b8a);
    transform: translateY(-8px);
  }

  :global(.lyric-line.current) {
    opacity: 1;
    transform: translateY(0);
  }

  :global(.word) {
    display: inline-flex;
    white-space: nowrap;
    will-change: transform, opacity, color;
  }

  :global(.letter) {
    display: inline-block;
    opacity: 0;
    transform: translateY(8px);
    transition: opacity 0.08s ease-out, transform 0.08s ease-out, color 0.15s ease-out;
    will-change: opacity, transform, color;
  }

  :global(.letter.revealed) {
    opacity: 1;
    transform: translateY(0);
  }

  /* Animation classes */
  :global(.word.anim-glow .letter.revealed) {
    animation: glowPulse 1.2s ease-in-out infinite;
  }
  :global(.word.anim-bounce .letter.revealed) {
    animation: bounce 0.6s ease-in-out;
  }
  :global(.word.anim-shake .letter.revealed) {
    animation: shake 0.4s ease-in-out;
  }
  :global(.word.anim-scale .letter.revealed) {
    animation: scalePop 0.3s cubic-bezier(0.34, 1.56, 0.64, 1);
  }
  :global(.word.anim-rotate .letter.revealed) {
    display: inline-block;
    animation: rotateIn 0.5s cubic-bezier(0.34, 1.56, 0.64, 1);
  }
  :global(.word.anim-gradient .letter.revealed) {
    background: linear-gradient(90deg, var(--accent, #00d9ff), var(--accent2, #ff00aa), var(--accent3, #ffd700));
    background-size: 200% 100%;
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
    animation: gradientShift 2s ease-in-out infinite;
  }
  :global(.word.anim-slide .letter.revealed) {
    animation: slideUp 0.4s cubic-bezier(0.25, 0.46, 0.45, 0.94);
  }
  :global(.word.anim-wave .letter.revealed) {
    animation: wave 1s ease-in-out infinite;
  }
  :global(.word.anim-wave .letter:nth-child(1)) { animation-delay: 0ms; }
  :global(.word.anim-wave .letter:nth-child(2)) { animation-delay: 50ms; }
  :global(.word.anim-wave .letter:nth-child(3)) { animation-delay: 100ms; }
  :global(.word.anim-wave .letter:nth-child(4)) { animation-delay: 150ms; }
  :global(.word.anim-wave .letter:nth-child(5)) { animation-delay: 200ms; }
  :global(.word.anim-wave .letter:nth-child(6)) { animation-delay: 250ms; }
  :global(.word.anim-wave .letter:nth-child(7)) { animation-delay: 300ms; }
  :global(.word.anim-wave .letter:nth-child(8)) { animation-delay: 350ms; }
  :global(.word.anim-wave .letter:nth-child(9)) { animation-delay: 400ms; }
  :global(.word.anim-wave .letter:nth-child(10)) { animation-delay: 450ms; }
  :global(.word.anim-pulse .letter.revealed) {
    animation: pulseScale 1.5s ease-in-out infinite;
  }
  :global(.word.anim-flip .letter.revealed) {
    display: inline-block;
    animation: flipIn 0.5s cubic-bezier(0.34, 1.56, 0.64, 1);
  }

  @keyframes glowPulse {
    0%, 100% { text-shadow: 0 0 4px currentColor, 0 0 12px currentColor, 0 0 24px currentColor; }
    50% { text-shadow: 0 0 8px currentColor, 0 0 24px currentColor, 0 0 40px currentColor; }
  }
  @keyframes bounce {
    0% { transform: translateY(0) scale(1); }
    30% { transform: translateY(-14px) scale(1.1); }
    50% { transform: translateY(0) scale(0.95); }
    70% { transform: translateY(-6px) scale(1.03); }
    100% { transform: translateY(0) scale(1); }
  }
  @keyframes shake {
    0%, 100% { transform: translateX(0); }
    20% { transform: translateX(-6px); }
    40% { transform: translateX(6px); }
    60% { transform: translateX(-4px); }
    80% { transform: translateX(4px); }
  }
  @keyframes scalePop {
    0% { transform: scale(0.6); opacity: 0; }
    50% { transform: scale(1.15); }
    100% { transform: scale(1); opacity: 1; }
  }
  @keyframes rotateIn {
    0% { transform: rotate(-12deg) scale(0.8); opacity: 0; }
    60% { transform: rotate(3deg) scale(1.05); }
    100% { transform: rotate(0) scale(1); opacity: 1; }
  }
  @keyframes gradientShift {
    0%, 100% { background-position: 0% 50%; }
    50% { background-position: 100% 50%; }
  }
  @keyframes slideUp {
    0% { transform: translateY(20px); opacity: 0; }
    100% { transform: translateY(0); opacity: 1; }
  }
  @keyframes wave {
    0%, 100% { transform: translateY(0); }
    50% { transform: translateY(-8px); }
  }
  @keyframes pulseScale {
    0%, 100% { transform: scale(1); }
    50% { transform: scale(1.05); }
  }
  @keyframes flipIn {
    0% { transform: rotateX(90deg); opacity: 0; }
    100% { transform: rotateX(0); opacity: 1; }
  }

  :global(.empty-state) {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 16px;
    color: var(--muted, #6b6b8a);
  }

  :global(.empty-icon) {
    font-size: 48px;
    opacity: 0.5;
  }

  :global(.loading) {
    display: flex;
    align-items: center;
    gap: 12px;
    color: var(--muted, #6b6b8a);
  }

  :global(.spinner) {
    width: 24px;
    height: 24px;
    border: 2px solid var(--border, #2a2a4a);
    border-top-color: var(--accent, #00d9ff);
    border-radius: 50%;
    animation: spin 1s linear infinite;
  }

  @keyframes spin {
    to { transform: rotate(360deg); }
  }
</style>

<div class="lyric-renderer" bind:this={container} on:mouseenter={() => isHovering = true} on:mouseleave={() => isHovering = false}>
  <div class="lyric-stage">
    {#if $currentLyrics === null && $lyricsLoading}
      <div class="loading">
        <div class="spinner"></div>
        <span>Loading lyrics...</span>
      </div>
    {:else if $currentLyrics === null}
      <div class="empty-state">
        <span class="empty-icon">🎵</span>
        <span>No lyrics available</span>
        {#if trackId}
          <span style="font-size: 12px;">Track: {trackId}</span>
        {/if}
      </div>
    {:else if $currentLyrics.lines.length === 0}
      <div class="empty-state">
        <span class="empty-icon">📝</span>
        <span>No lyrics in this track</span>
      </div>
    {:else}
      {#each getDisplayLines() as line (line.index)}
        <div class="lyric-line" class:prev={line.isPrev} class:next={line.isNext} class:current={line.isCurrent}>
<<<<<<< Updated upstream
          {#each line.words as word, wordIdx}
            <span class={['word', getAnimClass(word.anim)]} style:color={word.color}>
=======
          {#each line.words as word, wordIndex}
            <span class={`word ${getAnimClass(word.anim)}`} style:color={word.color}>
>>>>>>> Stashed changes
              {#each word.text.split('') as letter, letterIdx}
                <span
                  class="letter"
                  class:revealed={getWordData(word, line.index, wordIndex, $position).progress > (letterIdx / word.text.length)}
                  style:opacity={getWordData(word, line.index, wordIndex, $position).progress > (letterIdx / word.text.length) ? 1 : 0}
                  style:transform={getWordData(word, line.index, wordIndex, $position).progress > (letterIdx / word.text.length) ? 'translateY(0)' : 'translateY(8px)'}
                >
                  {letter === ' ' ? ' ' : letter}
                </span>
              {/each}
            </span>
          {/each}
        </div>
      {/each}
    {/if}
  </div>
</div>