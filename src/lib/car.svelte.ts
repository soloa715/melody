// Android Auto: the lists it can browse, and playing what was picked or asked for there.

import { api, isPhone, onEvent, type Track } from './api';
import { downloads } from './downloads.svelte';
import { buildMixes } from './mixes';
import { player } from './player.svelte';
import { library, toast } from './state.svelte';

interface Entry {
  id: string;
  title: string;
  subtitle: string;
}

const MAX = 100;
const recent = (tracks: Track[]) =>
  tracks
    .filter((t) => t.last_played)
    .sort((a, b) => b.last_played! - a.last_played!)
    .slice(0, MAX);
const favorites = () => library.tracks.filter((t) => t.favorite).slice(0, MAX);
const downloaded = () => downloads.tracks.slice(0, MAX);
const mixes = () => buildMixes(library.tracks, Date.now() / 1000);

function lists(): { id: string; title: string; items: Entry[] }[] {
  const songs = (kind: string, tracks: Track[]) =>
    tracks.map((t) => ({ id: `${kind}:${t.id}`, title: t.title, subtitle: t.artist }));
  return [
    {
      id: 'mixes',
      title: 'Mixes',
      items: mixes().map((m) => ({ id: `mix:${m.id}`, title: m.title, subtitle: m.subtitle })),
    },
    {
      id: 'playlists',
      title: 'Playlists',
      items: library.playlists.map((p) => ({
        id: `playlist:${p.id}`,
        title: p.name,
        subtitle: `${p.track_count} songs`,
      })),
    },
    { id: 'favorites', title: 'Favorites', items: songs('favorite', favorites()) },
    { id: 'downloads', title: 'Downloads', items: songs('download', downloaded()) },
    { id: 'recent', title: 'Recent', items: songs('recent', recent(library.tracks)) },
  ].filter((l) => l.items.length);
}

async function play(id: string) {
  const [kind, what] = [id.slice(0, id.indexOf(':')), id.slice(id.indexOf(':') + 1)];
  if (kind === 'playlist') return player.playTracks(await api.getPlaylistTracks(what));
  if (kind === 'mix') {
    const mix = mixes().find((m) => m.id === what);
    return mix && player.playTracks(mix.tracks);
  }
  const list =
    kind === 'favorite' ? favorites() : kind === 'download' ? downloaded() : recent(library.tracks);
  player.playTracks(
    list,
    Math.max(
      0,
      list.findIndex((t) => t.id === what),
    ),
  );
}

/** "Play … on Melody" */
async function search(query: string) {
  const { tracks } = await api.catalogSearch(query);
  if (tracks.length) player.playSong(tracks, 0);
}

let sent = '';
/** Call when the library changed. */
export function sendToCar() {
  if (!isPhone) return;
  const json = JSON.stringify(lists());
  if (json === sent) return;
  sent = json;
  api.phoneCarLibrary(json).catch(() => (sent = ''));
}

onEvent<string>('media-key', (key) => {
  const at = key.indexOf(':');
  if (key === 'shuffle') player.toggleShuffle();
  else if (key === 'karaoke') player.setKaraoke(player.fx.karaoke > 0 ? 0 : 1);
  else if (key === 'favorite' && player.current)
    library.toggleFavorite(player.current).catch((e) => toast(String(e), 'error'));
  if (at < 0) return;
  const [ask, rest] = [key.slice(0, at), key.slice(at + 1)];
  if (ask === 'seek') player.seek(Number(rest) / 1000);
  else if (ask === 'play') play(rest).catch((e) => toast(String(e), 'error'));
  else if (ask === 'search') search(rest).catch((e) => toast(String(e), 'error'));
});
