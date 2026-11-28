// Lyrics Store - Manages lyric data and synchronization

import { writable, derived, get } from 'svelte/store';
import { invoke } from '$utils/tauri';
import type { Lyrics, LyricLine, LyricWord } from '$lib/types';
import { currentTrack, position, playbackState } from './player';

// Current lyrics data
export const currentLyrics = writable<Lyrics | null>(null);
export const lyricsLoading = writable(false);
export const lyricsError = writable<string | null>(null);

// Current line/word indices based on playback position
export const currentLineIndex = derived(
  [currentLyrics, position],
  ([$lyrics, $pos]) => {
    if (!$lyrics) return -1;
    return $lyrics.lines.findIndex(line => $pos >= line.start && $pos <= line.end);
  }
);

export const currentWordIndex = derived(
  [currentLyrics, currentLineIndex, position],
  ([$lyrics, $lineIdx, $pos]) => {
    if (!$lyrics || $lineIdx < 0) return -1;
    const line = $lyrics.lines[$lineIdx];
    return line.words.findIndex(word => $pos >= word.start && $pos <= word.end);
  }
);

// Letter progress within current word (0-1)
export const letterProgress = derived(
  [currentLyrics, currentLineIndex, currentWordIndex, position],
  ([$lyrics, $lineIdx, $wordIdx, $pos]) => {
    if (!$lyrics || $lineIdx < 0 || $wordIdx < 0) return 0;
    const word = $lyrics.lines[$lineIdx].words[$wordIdx];
    const wordDur = word.end - word.start;
    if (wordDur <= 0) return 1;
    return Math.max(0, Math.min(1, ($pos - word.start) / wordDur));
  }
);

// Visible lines (current + context)
export const visibleLines = derived(
  [currentLyrics, position],
  ([$lyrics, $pos], set) => {
    if (!$lyrics) {
      set([]);
      return;
    }
    const context = 2; // lines before/after
    const current = $lyrics.lines.findIndex(l => $pos >= l.start && $pos <= l.end);
    if (current === -1) {
      set([]);
      return;
    }
    const start = Math.max(0, current - context);
    const end = Math.min($lyrics.length, current + context + 1);
    const lines = $lyrics.lines.slice(start, end).map((line, i) => ({
      ...line,
      index: start + i,
      isCurrent: start + i === current,
      isPrev: start + i === current - 1,
      isNext: start + i === current + 1,
    }));
    set(lines);
  },
  []
);

// Auto-fetch lyrics when track changes
let lyricsFetchAbort: AbortController | null = null;

export async function loadLyricsForTrack(trackId: string) {
  if (lyricsFetchAbort) lyricsFetchAbort.abort();
  lyricsFetchAbort = new AbortController();

  lyricsLoading.set(true);
  lyricsError.set(null);

  try {
    const lyrics = await invoke<Lyrics | null>('get_lyrics', { track_id: trackId });
    if (!lyricsFetchAbort.signal.aborted) {
      currentLyrics.set(lyrics);
      lyricsLoading.set(false);
    }
  } catch (e) {
    if (!lyricsFetchAbort.signal.aborted) {
      lyricsError.set(e instanceof Error ? e.message : 'Failed to load lyrics');
      lyricsLoading.set(false);
    }
  }
}

export async function saveLyrics(trackId: string, lyrics: Lyrics) {
  try {
    await invoke('save_lyrics', { track_id: trackId, lyrics });
    currentLyrics.set(lyrics);
  } catch (e) {
    lyricsError.set(e instanceof Error ? e.message : 'Failed to save lyrics');
    throw e;
  }
}

export async function parseLrc(content: string): Promise<Lyrics> {
  return invoke('parse_lrc_command', { content });
}

export async function parseEnhancedLrc(content: string): Promise<Lyrics> {
  return invoke('parse_enhanced_lrc_command', { content });
}

export async function downloadLyrics(trackId: string, artist: string, title: string) {
  try {
    const lyrics = await invoke<Lyrics | null>('download_lyrics', { track_id: trackId, artist, title });
    if (lyrics) {
      currentLyrics.set(lyrics);
      await saveLyrics(trackId, lyrics);
    }
    return lyrics;
  } catch (e) {
    lyricsError.set(e instanceof Error ? e.message : 'Failed to download lyrics');
    return null;
  }
}

export function clearLyrics() {
  currentLyrics.set(null);
  lyricsError.set(null);
}

// Utility: Get word with progress info for rendering
export function getWordRenderData(lineIdx: number, wordIdx: number, currentTime: number) {
  const lyrics = get(currentLyrics);
  if (!lyrics || lineIdx < 0 || lineIdx >= lyrics.lines.length) return null;

  const line = lyrics.lines[lineIdx];
  if (wordIdx < 0 || wordIdx >= line.words.length) return null;

  const word = line.words[wordIdx];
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
  };
}

// Utility: Create empty lyrics structure
export function createEmptyLyrics(duration: number): Lyrics {
  return {
    duration,
    offset: 0,
    lines: [],
  };
}

// Utility: Add a line to lyrics
export function addLyricLine(lyrics: Lyrics, line: LyricLine): Lyrics {
  return {
    ...lyrics,
    lines: [...lyrics.lines, line].sort((a, b) => a.start - b.start),
  };
}

// Utility: Update a word in lyrics
export function updateLyricWord(
  lyrics: Lyrics,
  lineIdx: number,
  wordIdx: number,
  updates: Partial<LyricWord>
): Lyrics {
  const newLines = [...lyrics.lines];
  const line = { ...newLines[lineIdx] };
  line.words = [...line.words];
  line.words[wordIdx] = { ...line.words[wordIdx], ...updates };
  line.start = line.words[0]?.start ?? line.start;
  line.end = line.words[line.words.length - 1]?.end ?? line.end;
  newLines[lineIdx] = line;
  return { ...lyrics, lines: newLines };
}