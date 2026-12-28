// "Go to artist" and "Go to album" for songs from the internet: their pages are in the
// catalogue, which only knows them by name.

import type { Item, Track } from './api';

/** Spelling without case, accents and signs. */
export const plain = (s: string) =>
  s
    .normalize('NFKD')
    .replace(/\p{M}/gu, '')
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, ' ')
    .trim();

/** "A, B feat. C - Topic" → "A" */
export const mainArtist = (s: string) =>
  s
    .replace(/\s*-\s*topic$/i, '')
    .replace(/VEVO$/, '')
    .split(/\s*[,;&]\s*|\s+(?:feat\.?|ft\.?|featuring|x)\s+/i)[0]
    .trim() || s.trim();

/** "Night Roads (Deluxe Edition)" → "night roads" */
const base = (s: string) =>
  plain(
    s.replace(
      /[([](?:[^)\]]*\b(?:deluxe|edition|remaster(?:ed)?|expanded|version|bonus)\b[^)\]]*)[)\]]/gi,
      '',
    ),
  );

export function pickArtist(items: Item[], artist: string): Item | null {
  const names = [plain(artist), plain(mainArtist(artist))];
  const all = items.filter((i) => i.kind === 'artist');
  for (const n of names) {
    const hit = n && all.find((i) => plain(i.title) === n);
    if (hit) return hit;
  }
  return null;
}

export function pickAlbum(items: Item[], album: string, artist: string): Item | null {
  const who = plain(mainArtist(artist));
  const all = items.filter((i) => i.kind === 'album' && plain(i.subtitle).includes(who));
  return (
    all.find((i) => plain(i.title) === plain(album)) ??
    all.find((i) => base(i.title) === base(album)) ??
    null
  );
}

/** The songs of `adding` that `there` already has, as the same or another upload. */
export function alreadyIn(there: Track[], adding: Track[]): Track[] {
  const key = (t: Track) => `${plain(mainArtist(t.artist))}|${plain(t.title)}`;
  const uris = new Set(there.map((t) => t.uri));
  const names = new Set(there.map(key));
  return adding.filter((t) => uris.has(t.uri) || (plain(t.title) && names.has(key(t))));
}
