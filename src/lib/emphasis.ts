// Picks the words of a song worth showing off, so they stand out in the lyrics.
//
// A word earns points for being in the title, carrying a feeling or an image ("love",
// "fire", "قلب"), coming back in several lines, being shouted, or being held long by the
// singer. The best words of a line stand out if they score high enough (one in short
// lines, up to three in long ones); most words stay plain, or nothing would stand out.
// The words themselves, with their colours and effects, are in lyricWords.ts.

import type { Lyrics } from './lyrics';
import { GROUPS, type Effect, type WordGroup } from './lyricWords';

export interface Emphasis {
  /** The colour of what the word is about, or null when it stands out for another reason. */
  color: string | null;
  effect: Effect;
  strong: boolean;
}

const PLAIN = new Set(
  `the and you your yours for are was were with that this these those have has had not but what
  when where who why how all can could will would should just like got get gets going gonna wanna
  gotta know dont wont cant isnt aint its ive youre were theyre from they them their there here
  then than out off over into about again been being did does done one two too very some any
  yeah yea ooh ohh hey uh huh nah let lets say said see come came make made take now never ever
  only still more much way because cause cuz our ours his her him she well want need
  que los las una uno por para con como pero mas esta este eso esa todo toda muy sin ser son hay
  cuando donde porque tus mis ella ellos nos
  les des une est dans pour pas sur avec tout tous mais plus moi toi qui quoi mes tes ses nous vous
  elle ils sont suis cette comme
  من في علي الي عن ما لا يا انا انت انتي هو هي هم نحن هذا هذه ذلك كل كان مع بس لو ان اللي اللي شو
  ليش كيف وين متي حتي بعد قبل عند غير اذا ولا وما مثل`.split(/\s+/),
);

/** Lower case, without punctuation, accents, vowel marks or the Arabic article. */
export function normWord(word: string): string {
  const w = word
    .normalize('NFKD')
    .replace(/\p{M}+/gu, '')
    .replace(/ـ/g, '')
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, '')
    .replace(/ى/g, 'ي')
    .replace(/ة/g, 'ه')
    .replace(/[أإآٱ]/g, 'ا');
  return w.length > 4 && w.startsWith('ال') ? w.slice(2) : w;
}

const GROUP_OF = new Map<string, WordGroup>();
for (const g of GROUPS)
  for (const w of g.words.split(/\s+/)) {
    const n = normWord(w);
    if (!GROUP_OF.has(n)) GROUP_OF.set(n, g);
  }
const PLAIN_NORM = new Set([...PLAIN].map(normWord));

/** The spellings a word may be listed under, most exact first. */
function forms(n: string): string[] {
  const out = [n];
  if (/^[a-z]+$/.test(n)) {
    const add = (stem: string) => {
      if (stem.length < 3) return;
      out.push(stem, stem + 'e');
      // "running" → "run", "tried" → "try".
      if (/(.)\1$/.test(stem)) out.push(stem.slice(0, -1));
      if (stem.endsWith('i')) out.push(stem.slice(0, -1) + 'y');
    };
    if (n.endsWith('ing')) add(n.slice(0, -3));
    // "burnin'"
    else if (n.endsWith('in')) add(n.slice(0, -2));
    else if (n.endsWith('ed')) add(n.slice(0, -2));
    else if (n.endsWith('es')) add(n.slice(0, -2));
    if (n.endsWith('s') && n.length > 3) out.push(n.slice(0, -1));
  } else if (/^[\u0600-\u06ff]+$/.test(n)) {
    // "and", "in the", "for the"… are written onto the word, and so is whose it is.
    const bare = n.replace(/^[وف]?(?:[بكف]?ال|لل)/, '');
    const starts = [n, bare, n.replace(/^[وف]/, '')].filter((w) => [...w].length >= 3);
    out.push(...starts);
    for (const w of starts) {
      const stem = w.replace(/(?:ها|نا|كم|هم|ي|ك|ه)$/, '');
      if (stem.length >= 3) out.push(stem, stem.replace(/ت$/, 'ه'));
    }
  }
  return out;
}

function groupOf(n: string): WordGroup | null {
  for (const f of forms(n)) {
    const g = GROUP_OF.get(f);
    if (g) return g;
  }
  return null;
}

const CJK = /[\u3040-\u30ff\u3400-\u9fff\uac00-\ud7af]/;

/** For every line, one entry per word: how it stands out, or null for a plain word. */
export function findEmphasis(lyrics: Lyrics, title = ''): (Emphasis | null)[][] {
  // "Get Lucky (feat. Pharrell Williams)" → get, lucky.
  const titleWords = new Set(
    title
      .replace(/[([].*$/, '')
      .replace(/\b(feat|ft)\b.*$/i, '')
      .split(/\s+/)
      .map(normWord)
      .filter((w) => w.length > 1 && !PLAIN_NORM.has(w)),
  );
  const lineCount = new Map<string, number>();
  const pace: number[] = [];
  for (const line of lyrics.lines) {
    for (const w of new Set(line.words.map((x) => normWord(x.text))))
      lineCount.set(w, (lineCount.get(w) ?? 0) + 1);
    if (line.timed) for (const w of line.words) pace.push(w.end - w.start);
  }
  pace.sort((a, b) => a - b);
  const usual = pace[pace.length >> 1] ?? 0;

  return lyrics.lines.map((line) => {
    const out: (Emphasis | null)[] = line.words.map(() => null);
    // Lines someone styled by hand keep exactly that style.
    if (line.words.some((w) => w.color || w.anim)) return out;
    const lineShouts = line.text === line.text.toUpperCase();
    const scored = line.words
      .map((w, i) => {
        const n = normWord(w.text);
        const plain = PLAIN_NORM.has(n);
        const group = plain ? null : groupOf(n);
        const inTitle = titleWords.has(n);
        let score = 0;
        // Without a meaning to act out, the effect shows why the word stands out.
        let effect: Effect = group?.effect ?? 'land';
        const tooShort = [...n].length < 3 && !group && !inTitle;
        if (tooShort || plain || CJK.test(n)) return { i, score, group, effect };
        if (inTitle) score += 3;
        if (group) score += 2.5;
        if ((lineCount.get(n) ?? 0) >= 3) score += 1;
        if (/\p{Lu}{3}/u.test(w.text) && w.text === w.text.toUpperCase() && !lineShouts) {
          score += 2;
          if (!group) effect = 'rattle';
        }
        if (w.text.includes('!')) score += 1;
        if ([...n].length >= 8) score += 0.75;
        if (line.timed && usual > 0 && w.end - w.start > Math.max(0.7, usual * 2.2)) {
          score += 2;
          if (!group) effect = 'stretch';
        }
        if (i === line.words.length - 1) score += 0.5;
        return { i, score, group, effect };
      })
      .filter((s) => s.score >= 2.2)
      .sort((a, b) => b.score - a.score || b.i - a.i);
    const n = line.words.length;
    for (const s of scored.slice(0, n > 8 ? 3 : n > 4 ? 2 : 1))
      out[s.i] = { color: s.group?.color ?? null, effect: s.effect, strong: s.score >= 4 };
    return out;
  });
}
