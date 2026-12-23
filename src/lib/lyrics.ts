// Lyric parsing. Supports:
//  * plain text (unsynced)
//  * standard LRC:            [01:02.50]Line text   (several timestamps per line allowed)
//  * word-timed LRC (A2):     [01:02.50]<01:02.50>Some <01:03.10>words
//  * Melody's styled format:  [62.50]<62.50,63.10>[c:#ff00aa][a:glow]Some<63.10,63.80>words
//
// Lines without word timings get estimated word timings spread across the line, so the
// letter-by-letter renderer always has something to animate.

export interface LyricWord {
  text: string;
  start: number;
  end: number;
  color?: string;
  anim?: string;
}

export interface LyricLine {
  start: number;
  end: number;
  text: string;
  words: LyricWord[];
  /** The word times come from the lyrics, not from an estimate. */
  timed?: boolean;
}

export interface Lyrics {
  synced: boolean;
  lines: LyricLine[];
  source?: string;
}

const TIME_TAG = /\[(\d+(?::\d+){0,2}(?:[.,]\d+)?)\]/g;
const META_TAG = /^\[([a-z]+):(.*)\]$/i;

export function parseTimestamp(ts: string): number | null {
  const parts = ts.replace(',', '.').split(':');
  if (parts.some((p) => p === '' || isNaN(Number(p)))) return null;
  return parts.reduce((acc, p) => acc * 60 + Number(p), 0);
}

function estimateWords(text: string, start: number, end: number): LyricWord[] {
  const tokens = text.split(/\s+/).filter(Boolean);
  if (!tokens.length) return [];
  // Spend at most ~85% of the gap singing so the line doesn't crawl during long pauses.
  const span = Math.max(0.3, Math.min(end - start, 0.35 * text.length + 0.6) * 0.85);
  const total = tokens.reduce((n, t) => n + t.length + 1, 0);
  let t = start;
  return tokens.map((tok) => {
    const d = (span * (tok.length + 1)) / total;
    const w = { text: tok, start: t, end: t + d };
    t += d;
    return w;
  });
}

/** Parses the word section of a line. Returns null when the line has no word timings. */
function parseWords(body: string, offset: number): LyricWord[] | null {
  if (!body.includes('<')) return null;
  const words: LyricWord[] = [];
  // Each chunk: <start> or <start,end>, optional [c:..] [a:..] style tags, then text.
  const re = /<([^>]+)>((?:\[[ca]:[^\]]*\])*)([^<]*)/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(body))) {
    const [a, b] = m[1].split(',');
    const start = parseTimestamp(a.trim());
    if (start === null) continue;
    const end = b !== undefined ? parseTimestamp(b.trim()) : null;
    const style = m[2];
    const color = /\[c:([^\]]*)\]/.exec(style)?.[1];
    const anim = /\[a:([^\]]*)\]/.exec(style)?.[1];
    const raw = m[3];
    for (const [i, piece] of raw.split(/\s+/).filter(Boolean).entries()) {
      words.push({
        text: piece,
        start: start + offset + i * 0.001,
        end: end !== null ? end + offset : NaN,
        ...(color ? { color } : {}),
        ...(anim ? { anim } : {}),
      });
    }
    if (!raw.trim() && words.length && isNaN(words[words.length - 1].end)) {
      // A bare closing timestamp ("<01:05.00>" at line end) ends the previous word.
      words[words.length - 1].end = start + offset;
    }
  }
  for (let i = 0; i < words.length; i++) {
    if (isNaN(words[i].end)) words[i].end = words[i + 1]?.start ?? words[i].start + 0.6;
  }
  return words.length ? words : null;
}

export function parseLyrics(text: string, source?: string): Lyrics {
  const raw = text.replace(/\r/g, '').split('\n');
  let offset = 0;
  const timed: { start: number; body: string }[] = [];
  const plain: string[] = [];

  for (const lineRaw of raw) {
    const line = lineRaw.trim();
    if (!line) continue;
    const meta = META_TAG.exec(line);
    if (meta && isNaN(Number(meta[1]))) {
      if (meta[1].toLowerCase() === 'offset') offset = -(Number(meta[2]) || 0) / 1000;
      continue;
    }
    TIME_TAG.lastIndex = 0;
    const stamps: number[] = [];
    let rest = line;
    let m: RegExpExecArray | null;
    while ((m = TIME_TAG.exec(line)) && m.index === line.length - rest.length) {
      const t = parseTimestamp(m[1]);
      if (t !== null) stamps.push(t);
      rest = line.slice(TIME_TAG.lastIndex);
    }
    if (stamps.length) {
      for (const s of stamps) timed.push({ start: s, body: rest });
    } else {
      plain.push(line);
    }
  }

  if (!timed.length) {
    return {
      synced: false,
      source,
      lines: plain.map((l) => ({ start: 0, end: 0, text: l, words: [] })),
    };
  }

  timed.sort((a, b) => a.start - b.start);
  const lines: LyricLine[] = [];
  for (let i = 0; i < timed.length; i++) {
    const start = timed[i].start + offset;
    const nextStart = timed[i + 1] ? timed[i + 1].start + offset : start + 6;
    const body = timed[i].body;
    const words = parseWords(body, offset);
    const text = words ? words.map((w) => w.text).join(' ') : body.trim();
    lines.push({
      start,
      end: Math.max(nextStart, words?.[words.length - 1]?.end ?? 0),
      text,
      words: words ?? estimateWords(text, start, nextStart),
      ...(words ? { timed: true } : {}),
    });
  }
  return { synced: true, source, lines };
}

/** Index of the line being sung at `time`, or -1 before the first line. */
export function currentLineIndex(lyrics: Lyrics, time: number): number {
  const lines = lyrics.lines;
  let lo = 0;
  let hi = lines.length - 1;
  let ans = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (lines[mid].start <= time) {
      ans = mid;
      lo = mid + 1;
    } else hi = mid - 1;
  }
  return ans;
}

/** Serialises lyrics back to Melody's styled LRC (used by the lyric editor later). */
export function toStyledLrc(lyrics: Lyrics): string {
  const ts = (t: number) => {
    const m = Math.floor(t / 60);
    return `${String(m).padStart(2, '0')}:${(t - m * 60).toFixed(2).padStart(5, '0')}`;
  };
  return lyrics.lines
    .map(
      (l) =>
        `[${ts(l.start)}]` +
        l.words
          .map(
            (w) =>
              `<${ts(w.start)},${ts(w.end)}>` +
              (w.color ? `[c:${w.color}]` : '') +
              (w.anim ? `[a:${w.anim}]` : '') +
              w.text +
              ' ',
          )
          .join('')
          .trimEnd(),
    )
    .join('\n');
}
