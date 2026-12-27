// The songs a watch can play by itself, as the watch app gets them.

import { fromYoutube, isLive, type Track, type WatchSong } from './api';

const MAX = 500;

const song = (t: Track): WatchSong => ({
  u: t.uri,
  t: t.title,
  a: t.artist,
  d: Math.round(t.duration),
  c: t.art?.startsWith('https://') ? t.art : null,
});

/** Songs from the phone's own files or a music server can't be fetched by the watch. */
export const forWatch = (tracks: Track[], max = MAX) =>
  tracks
    .filter((t) => fromYoutube(t) && !isLive(t))
    .slice(0, max)
    .map(song);
