// Puts the right times on lyrics whose timing is missing or wrong. A speech model listens
// to the song; its words are often misheard but well timed. Here they are matched, in
// order, to the words of the lyrics, which keep their own spelling.

import { toStyledLrc, type LyricLine, type Lyrics, type LyricWord } from './lyrics';

/** A word (or, in languages without spaces, one letter) as it's compared. */
interface Token {
  key: string;
  line: number;
  word: number;
}

interface Heard {
  key: string;
  start: number;
  end: number;
}

// Written without spaces, so a "word" can be a whole sentence: compared by letter.
const UNSPACED =
  /[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Thai}\p{Script=Lao}\p{Script=Khmer}]/u;

/** What's left of a word when accents, vowel marks, case and punctuation don't count. */
function plain(word: string): string {
  return word
    .normalize('NFKD')
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]/gu, '')
    .replace(/[ىی]/g, 'ي')
    .replace(/ة/g, 'ه')
    .replace(/ک/g, 'ك');
}

const keysOf = (word: string): string[] => {
  const key = plain(word);
  return !key ? [] : UNSPACED.test(key) ? [...key] : [key];
};

/** How alike two words are, from 0 to 1, by the letters that have to change. */
function likeness(a: string, b: string): number {
  if (a === b) return 1;
  const long = Math.max(a.length, b.length);
  if (long < 3 || Math.min(a.length, b.length) * 2 < long) return 0;
  let row = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i++) {
    const next = [i];
    for (let j = 1; j <= b.length; j++)
      next[j] = Math.min(row[j] + 1, next[j - 1] + 1, row[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
    row = next;
  }
  return 1 - row[b.length] / long;
}

/** Below this, two words only look alike by chance. */
const ALIKE = 0.6;
const SKIP = -0.35;

/** The heard word for each word of the lyrics (or -1), in order, as good as possible. */
function match(words: Token[], heard: Heard[]): number[] {
  const n = words.length;
  const m = heard.length;
  const seen = new Map<string, number>();
  const alike = (i: number, j: number) => {
    const k = `${words[i].key} ${heard[j].key}`;
    let v = seen.get(k);
    if (v === undefined) seen.set(k, (v = likeness(words[i].key, heard[j].key)));
    return v;
  };
  const best = new Float32Array((n + 1) * (m + 1));
  const step = new Uint8Array((n + 1) * (m + 1));
  const w = m + 1;
  for (let i = 1; i <= n; i++) {
    best[i * w] = i * SKIP;
    step[i * w] = 1;
  }
  for (let j = 1; j <= m; j++) {
    best[j] = j * SKIP;
    step[j] = 2;
  }
  for (let i = 1; i <= n; i++) {
    for (let j = 1; j <= m; j++) {
      const a = alike(i - 1, j - 1);
      // Long words say more than "the" or "la", and words in a row more than strays.
      let both = a >= ALIKE ? a * (0.6 + Math.min(words[i - 1].key.length, 6) / 10) : -0.6;
      if (a >= ALIKE && step[(i - 1) * w + j - 1] === 3) both += 0.3;
      const pair = best[(i - 1) * w + j - 1] + both;
      const up = best[(i - 1) * w + j] + SKIP;
      const left = best[i * w + j - 1] + SKIP;
      const top = Math.max(pair, up, left);
      best[i * w + j] = top;
      step[i * w + j] = top === pair ? (a >= ALIKE ? 3 : 4) : top === up ? 1 : 2;
    }
  }
  const out = new Array<number>(n).fill(-1);
  for (let i = n, j = m; i > 0 || j > 0;) {
    const s = step[i * w + j];
    if (s === 3) out[i - 1] = j - 1;
    if (s !== 2) i--;
    if (s !== 1) j--;
  }
  return out;
}

/** Headings such as "[Chorus]" that lyric sites put between verses. */
const isHeading = (text: string) => /^\[[^\]]*\]$/.test(text.trim());

/** Seconds a word takes to sing when nobody heard it. */
const guess = (key: string) => 0.15 + 0.06 * Math.min(key.length, 10);

interface Placed {
  start: number;
  end: number;
}

/** Times for the words of one line, or null when too little of the line was heard. */
function placeLine(tokens: Token[], found: number[], heard: Heard[]): (Placed | null)[] | null {
  let run = found.map((j, k) => ({ j, k })).filter((x) => x.j >= 0);
  if (!run.length) return null;
  // Words far from the others belong to another part of the song: keep the biggest group.
  const groups: (typeof run)[] = [[run[0]]];
  for (const x of run.slice(1)) {
    const before = groups[groups.length - 1][groups[groups.length - 1].length - 1];
    const between = tokens.slice(before.k + 1, x.k).reduce((s, t) => s + guess(t.key), 0);
    if (heard[x.j].start - heard[before.j].end > 3.5 + 2 * between) groups.push([x]);
    else groups[groups.length - 1].push(x);
  }
  const size = (g: typeof run) => g.reduce((s, x) => s + tokens[x.k].key.length, 0);
  run = groups.reduce((a, b) => (size(b) > size(a) ? b : a));
  const all = tokens.reduce((s, t) => s + t.key.length, 0);
  if (size(run) < all * 0.34) return null;
  const out = new Array<Placed | null>(tokens.length).fill(null);
  for (const { j, k } of run) out[k] = { start: heard[j].start, end: heard[j].end };
  return out;
}

/** Gives the words that weren't heard a time between, before or after the ones that were. */
function fillWords(tokens: Token[], placed: (Placed | null)[], from: number, to: number): Placed[] {
  const out = placed.slice();
  const spread = (a: number, b: number, start: number, end: number) => {
    const total = tokens.slice(a, b).reduce((s, t) => s + guess(t.key), 0);
    let at = start;
    for (let k = a; k < b; k++) {
      const next = at + ((end - start) * guess(tokens[k].key)) / total;
      out[k] = { start: at, end: next };
      at = next;
    }
  };
  const long = (a: number, b: number) =>
    tokens.slice(a, b).reduce((s, t) => s + guess(t.key), 0) || 0;
  for (let k = 0; k < tokens.length; k++) {
    if (out[k]) continue;
    let next = k;
    while (next < tokens.length && !out[next]) next++;
    const prev = out[k - 1];
    const after = out[next];
    if (prev && after) spread(k, next, prev.end, Math.max(prev.end, after.start));
    else if (after) spread(k, next, Math.max(from, after.start - long(k, next)), after.start);
    else if (prev)
      spread(k, next, prev.end, Math.max(prev.end + 0.1, Math.min(to, prev.end + long(k, next))));
    k = next;
  }
  return out as Placed[];
}

export interface Aligned {
  /** Melody's lyric format, ready to be saved. */
  text: string;
  /** How much of the lyrics was heard, from 0 to 1. */
  heard: number;
}

/** Less than this and the lyrics are probably another song's, or the model heard noise. */
const ENOUGH = 0.3;

/**
 * Times `lyrics` by `heard`, the same song as a speech model wrote it down. Null when the
 * two have too little in common. `length` is the song's length in seconds, if known.
 */
export function align(lyrics: Lyrics, heard: Lyrics, length = 0): Aligned | null {
  const lines = lyrics.lines
    .map((l) => ({
      old: l,
      words: (l.words.length
        ? l.words
        : l.text
            .split(/\s+/)
            .filter(Boolean)
            .map((text): LyricWord => ({ text, start: 0, end: 0 }))
      ).map((w) => ({ ...w, text: w.text.replace(/[<>[\]]/g, '') })),
    }))
    .filter((l) => !isHeading(l.old.text) && l.words.some((w) => plain(w.text)));
  const tokens: Token[] = lines.flatMap((l, line) =>
    l.words.flatMap((w, word) => keysOf(w.text).map((key) => ({ key, line, word }))),
  );
  const sung: Heard[] = heard.lines.flatMap((l) =>
    l.words.flatMap((w) => {
      const keys = keysOf(w.text);
      const d = (w.end - w.start) / keys.length;
      return keys.map((key, i) => ({
        key,
        start: w.start + i * d,
        end: w.start + (i + 1) * d,
      }));
    }),
  );
  if (!tokens.length || !sung.length) return null;

  const found = match(tokens, sung);
  const parts: { tokens: Token[]; placed: (Placed | null)[] | null }[] = lines.map(() => ({
    tokens: [],
    placed: null,
  }));
  const matches: number[][] = lines.map(() => []);
  tokens.forEach((t, i) => {
    parts[t.line].tokens.push(t);
    matches[t.line].push(found[i]);
  });
  let sure = 0;
  let all = 0;
  parts.forEach((p, i) => {
    p.placed = placeLine(p.tokens, matches[i], sung);
    p.tokens.forEach((t, k) => {
      all += t.key.length;
      if (p.placed?.[k]) sure += t.key.length;
    });
  });
  if (sure / all < ENOUGH) return null;

  // Lines that weren't heard go between the ones that were: as far apart as in the old
  // timing if there was one, else by how long they are.
  const last = Math.max(length, sung[sung.length - 1].end);
  const need = (i: number) => parts[i].tokens.reduce((s, t) => s + guess(t.key), 0) + 0.3;
  const spans: (Placed | null)[] = parts.map((p) => {
    if (!p.placed) return null;
    const times = p.placed.filter((x) => x !== null);
    return { start: times[0].start, end: times[times.length - 1].end };
  });
  for (let i = 0; i < spans.length; i++) {
    if (spans[i]) continue;
    let next = i;
    while (next < spans.length && !spans[next]) next++;
    const total = Array.from({ length: next - i }, (_, k) => need(i + k)).reduce((a, b) => a + b);
    const prev = i ? spans[i - 1] : null;
    const after = spans[next] ?? null;
    let from = prev?.end ?? Math.max(0, after!.start - total);
    let to = after?.start ?? Math.min(last, from + total);
    // A long break is more likely than very slow singing.
    if (prev && after && to - from > total * 2.5) {
      const old = (k: number) => lines[k].old.start;
      const gap = old(next) - old(i - 1);
      if (lyrics.synced && gap > 0) {
        const at = (k: number) =>
          prev.start + ((old(k) - old(i - 1)) / gap) * (after.start - prev.start);
        from = Math.max(from, at(i));
        to = Math.max(from, Math.min(to, at(next - 1) + need(next - 1)));
      } else to = from + total * 1.5;
    }
    let at = from;
    for (let k = i; k < next; k++) {
      const d = (Math.max(0.2, to - from) * need(k)) / total;
      spans[k] = { start: at, end: at + d * 0.92 };
      at += d;
    }
    i = next;
  }

  // The model only times whole lines when it doesn't know its words' times.
  const wordTimes = heard.lines.some((l) => l.timed);
  const out: LyricLine[] = [];
  let floor = 0;
  lines.forEach((l, i) => {
    const { tokens: own, placed } = parts[i];
    const span = spans[i]!;
    const until = spans[i + 1]?.start ?? last;
    const times = fillWords(own, placed ?? own.map(() => null), floor, until);
    if (!placed) {
      const total = own.reduce((s, t) => s + guess(t.key), 0);
      let at = span.start;
      own.forEach((t, k) => {
        const end = at + ((span.end - span.start) * guess(t.key)) / total;
        times[k] = { start: at, end };
        at = end;
      });
    }
    const words = l.words.map((w, wi): LyricWord => {
      const mine = times.filter((_, k) => own[k].word === wi);
      return {
        ...w,
        start: mine[0]?.start ?? NaN,
        end: mine[mine.length - 1]?.end ?? NaN,
      };
    });
    // Punctuation on its own goes with the word before it.
    let at = Math.max(floor, words.find((w) => !isNaN(w.start))?.start ?? span.start);
    for (const w of words) {
      w.start = Math.max(at, isNaN(w.start) ? at : w.start);
      w.end = Math.max(w.start + 0.05, isNaN(w.end) ? w.start : w.end);
      at = w.start;
    }
    const start = words[0].start;
    const before = out[out.length - 1];
    // Three dots for a long break in the singing.
    if (start - (before?.end ?? 0) > 6)
      out.push({ start: (before?.end ?? 0) + (before ? 0.5 : 0), end: start, text: '', words: [] });
    out.push({
      start,
      end: words[words.length - 1].end,
      text: words.map((w) => w.text).join(' '),
      words,
    });
    floor = start + 0.05;
  });
  const styled = out.some((l) => l.words.some((w) => w.color || w.anim));
  const text =
    wordTimes || styled
      ? toStyledLrc({ synced: true, lines: out })
      : toStyledLrc({ synced: true, lines: out.map((l) => ({ ...l, words: [] })) })
          .split('\n')
          .map((stamp, i) => stamp + out[i].text)
          .join('\n');
  return { text: `${MARK}\n${text}`, heard: sure / all };
}

/** Starts lyrics whose times Melody found by listening. */
export const MARK = '[by:Melody timing]';

/** The language a text's letters give away, to tell the speech model; empty when unsure. */
export function languageOf(text: string): string {
  const count = (re: RegExp) => text.match(re)?.length ?? 0;
  const letters = count(/\p{L}/gu);
  const mostly = (re: RegExp) => count(re) > letters * 0.5;
  if (mostly(/\p{Script=Hebrew}/gu)) return 'he';
  // Persian and Urdu have letters that Arabic doesn't.
  if (mostly(/\p{Script=Arabic}/gu)) return /[پچژگکیےٹڈ]/.test(text) ? '' : 'ar';
  if (mostly(/\p{Script=Hangul}/gu)) return 'ko';
  if (count(/[\p{Script=Hiragana}\p{Script=Katakana}]/gu) > letters * 0.15) return 'ja';
  if (mostly(/\p{Script=Han}/gu)) return 'zh';
  return '';
}
