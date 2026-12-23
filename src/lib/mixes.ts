// Ready-made mixes for the home screen, built from what's in the library and how often
// it was played. They change once a day and stay the same within a day.

import type { Track } from './api';

export interface Mix {
  id: string;
  title: string;
  subtitle: string;
  tracks: Track[];
}

const DAY = 86400;
const MIN = 4;
const MAX = 40;

/** Shuffles the same way for the same seed (mulberry32). */
export function seededShuffle<T>(list: T[], seed: number): T[] {
  const a = list.slice();
  let s = seed >>> 0;
  const rnd = () => {
    s = (s + 0x6d2b79f5) >>> 0;
    let t = s;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  for (let i = a.length - 1; i > 0; i--) {
    const j = Math.floor(rnd() * (i + 1));
    [a[i], a[j]] = [a[j], a[i]];
  }
  return a;
}

/** `now` is in seconds, like the times stored with the songs. */
export function buildMixes(tracks: Track[], now: number): Mix[] {
  const day = Math.floor(now / DAY);
  const songs = tracks.filter((t) => t.source !== 'radio' && t.source !== 'podcast');
  const mixes: Mix[] = [];
  const add = (id: string, title: string, subtitle: string, list: Track[]) => {
    if (list.length < MIN) return;
    mixes.push({
      id,
      title,
      subtitle,
      tracks: seededShuffle(list, day + mixes.length).slice(0, MAX),
    });
  };

  const played = songs.filter((t) => t.play_count > 1);
  add(
    'repeat',
    'On repeat',
    'What you play most',
    played.sort((a, b) => b.play_count - a.play_count).slice(0, 25),
  );
  add(
    'liked',
    'Liked mix',
    'Your favorites, shuffled',
    songs.filter((t) => t.favorite),
  );
  add(
    'fresh',
    'Unheard',
    'Songs you have not played yet',
    songs.filter((t) => !t.play_count),
  );
  add(
    'rediscover',
    'Rediscover',
    'Not played in a month',
    songs.filter((t) => t.play_count > 0 && (t.last_played ?? 0) < now - 30 * DAY),
  );

  const byArtist = new Map<string, Track[]>();
  for (const t of songs) byArtist.set(t.artist, [...(byArtist.get(t.artist) ?? []), t]);
  const plays = (l: Track[]) => l.reduce((n, t) => n + t.play_count, 0);
  [...byArtist]
    .filter(([name, l]) => name && l.length >= MIN)
    .sort((a, b) => plays(b[1]) - plays(a[1]) || b[1].length - a[1].length)
    .slice(0, 3)
    .forEach(([name, l]) => add(`artist:${name}`, `${name} mix`, 'All in one place', l));
  add('all', 'Shuffle everything', 'Your whole library', songs);
  return mixes;
}
