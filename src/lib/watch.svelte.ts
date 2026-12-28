// The watch app: which songs it can play by itself, and hearts tapped on it.

import { api, isPhone, onEvent, type WatchSong } from './api';
import { forWatch } from './forWatch';
import { buildMixes } from './mixes';
import { library, toast } from './state.svelte';

/** Set once a watch asked, so phones without one don't do this for nothing. */
const SEEN_KEY = 'melody-watch';
let sent = '';
async function send() {
  const playlists = [];
  for (const p of library.playlists) {
    const songs = forWatch(await api.getPlaylistTracks(p.id));
    if (songs.length) playlists.push({ id: `playlist:${p.id}`, title: p.name, songs });
  }
  const mixes = buildMixes(library.tracks, Date.now() / 1000)
    .map((m) => ({ id: `mix:${m.id}`, title: m.title, songs: forWatch(m.tracks) }))
    .filter((m) => m.songs.length);
  // All favorites: the watch sends a heart again until it finds it in here.
  const favorites = forWatch(
    library.tracks.filter((t) => t.favorite),
    Infinity,
  );
  const all = { mixes, playlists, favorites };
  const json = JSON.stringify(all);
  if (json === sent) return;
  await api.phoneWatchLibrary(all);
  sent = json;
}

let timer: ReturnType<typeof setTimeout> | undefined;
/** Call when the library changed. Waits for more changes, such as an import. */
export function libraryChanged(wait = 5000) {
  if (!isPhone || !localStorage.getItem(SEEN_KEY)) return;
  clearTimeout(timer);
  timer = setTimeout(() => send().catch((e) => console.warn('watch', e)), wait);
}

/** A song as the watch sends it back, with whether it is a favorite now. */
export type Like = WatchSong & { on: boolean };

async function like(likes: Like[]) {
  for (const l of likes) {
    const known = library.tracks.find((t) => t.uri === l.u);
    if (known ? known.favorite === l.on : !l.on) continue;
    await library.toggleFavorite(known ?? (await api.trackFromWatch(l)));
    // Found on the watch, so new here.
    if (!known) await library.refresh();
  }
  sent = '';
  libraryChanged(500);
}

onEvent<string>('media-key', (key) => {
  if (key === 'watch') {
    localStorage.setItem(SEEN_KEY, '1');
    libraryChanged(200);
  } else if (key.startsWith('likes:')) {
    like(JSON.parse(key.slice(6))).catch((e) => toast(String(e), 'error'));
  }
});
