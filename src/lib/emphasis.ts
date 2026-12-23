// Picks the words of a song worth showing off, so they stand out in the lyrics.
//
// A word earns points for being in the title, carrying a feeling or an image ("love",
// "fire", "قلب"), coming back in several lines, being shouted, or being held long by the
// singer. The best word of a line stands out if it scores high enough (two in long
// lines); most words stay plain, or nothing would stand out.

import type { Lyrics } from './lyrics';

export type Mood = 'love' | 'fire' | 'night' | 'light' | 'sad' | 'move' | 'water' | 'loud' | 'sky';

export interface Emphasis {
  /** What the word is about, or null when it stands out for another reason. */
  mood: Mood | null;
  strong: boolean;
}

// English, Spanish, French and Arabic. Words are compared without accents, vowel marks
// and the Arabic article.
const MOODS: Record<Mood, string> = {
  love: `love loves loved loving lover lovers heart hearts kiss kisses kissing baby darling honey
    forever together beautiful adore passion desire amor amore amar corazon beso besos carino
    querida amour coeur aimer baiser cheri cherie bebe حب احب بحبك احبك حبيبي حبيبتي حبيب حبيبه
    قلب قلبي عشق غرام هوي روحي عمري حياتي بوسه`,
  fire: `fire fires burn burns burning burned flame flames hot heat blaze blazing ignite smoke
    explode dynamite fuego quemar ardiente llama feu bruler flamme نار ناري لهيب حريق جمر`,
  night: `night nights midnight dark darkness shadow shadows moon moonlight dream dreams dreaming
    sleep noche noches luna sombra sueno suenos nuit lune ombre reve reves ليل ليله ليالي قمر ظلام
    حلم احلام`,
  light: `light lights shine shining sun sunshine sunlight gold golden star stars diamond diamonds
    bright glow glowing lightning lucky sol luz oro estrella estrellas brillar soleil lumiere
    etoile etoiles briller شمس نور ضوء نجم نجوم نجمه ذهب`,
  sad: `cry crying cries tears tear pain hurt hurts broken alone lonely sorry goodbye lost miss
    missing sad regret die dying dead llorar lagrimas dolor solo sola triste adios perdido
    pleurer larmes douleur seul seule perdu دموع دمعه دمع وجع الم حزن حزين فراق وداع وحيد جرح موت`,
  move: `dance dances dancing dancer jump jumping run running move moving party shake groove bounce
    spin rhythm beat bailar baila bailando bailamos fiesta saltar danser danse danser sauter bouger رقص ارقص
    نرقص يلا`,
  water: `water ocean sea waves wave river rain raining storm flood swim drown agua mar ola olas
    lluvia rio mer vague vagues pluie بحر موج امواج مطر ماء نهر`,
  loud: `scream screaming shout shouting loud thunder break breaking crash bang boom fight war
    crazy wild gritar grito guerra loco loca crier cri fou folle guerre صراخ حرب جنون مجنون رعد`,
  sky: `sky skies fly flying high higher heaven heavens angel angels wings rise rising free freedom
    paradise cielo volar alto angel alas libre libertad ciel voler ange ailes liberte سماء طير اطير
    ملاك جنه حريه`,
};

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

const MOOD_OF = new Map<string, Mood>();
for (const [mood, words] of Object.entries(MOODS))
  for (const w of words.split(/\s+/)) MOOD_OF.set(normWord(w), mood as Mood);
const PLAIN_NORM = new Set([...PLAIN].map(normWord));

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
        const mood = MOOD_OF.get(n) ?? null;
        const inTitle = titleWords.has(n);
        let score = 0;
        const tooShort = [...n].length < 3 && !mood && !inTitle;
        if (tooShort || PLAIN_NORM.has(n) || CJK.test(n)) return { i, score, mood };
        if (inTitle) score += 3;
        if (mood) score += 2.5;
        if ((lineCount.get(n) ?? 0) >= 3) score += 1;
        if (/\p{Lu}{3}/u.test(w.text) && w.text === w.text.toUpperCase() && !lineShouts) score += 2;
        if (w.text.includes('!')) score += 1;
        if ([...n].length >= 8) score += 0.75;
        if (line.timed && usual > 0 && w.end - w.start > Math.max(0.7, usual * 2.2)) score += 2;
        if (i === line.words.length - 1) score += 0.5;
        return { i, score, mood };
      })
      .filter((s) => s.score >= 2.2)
      .sort((a, b) => b.score - a.score || b.i - a.i);
    for (const s of scored.slice(0, line.words.length > 6 ? 2 : 1))
      out[s.i] = { mood: s.mood, strong: s.score >= 4 };
    return out;
  });
}
