// Playlist import and pasted links, shared by the Import page, Radio and the sidebar.

import { plural } from './format';
import {
  api,
  onEvent,
  pickPlaylistFile,
  type ImportProgress,
  type ImportResult,
  type SpotifyAuto,
  type SpotifyLink,
  type SpotifyProgress,
} from './api';
import { player } from './player.svelte';
import { playOutsideLink } from './outside.svelte';
import { ask, library, nav, toast } from './state.svelte';

class Imports {
  /** Matching progress while an import runs. */
  progress = $state<ImportProgress | null>(null);
  busy = $state(false);
  /** Songs the last import couldn't find, keyed by playlist id. */
  missing = $state<Record<string, string[]>>({});

  private async finish(run: () => Promise<ImportResult>) {
    if (this.busy) return;
    this.busy = true;
    this.progress = null;
    try {
      const r = await run();
      await library.refresh();
      if (r.missing.length) this.missing[r.playlist.id] = r.missing;
      const total = r.matched + r.missing.length;
      toast(
        r.missing.length
          ? `Found ${r.matched} of ${plural(total, 'song')} for "${r.playlist.name}"`
          : `Imported ${plural(total, 'song')} into "${r.playlist.name}"`,
      );
      nav.go({ name: 'playlist', id: r.playlist.id });
    } catch (e) {
      toast(String(e), 'error');
    } finally {
      this.busy = false;
      this.progress = null;
    }
  }

  async file() {
    const path = await pickPlaylistFile();
    if (path) await this.finish(() => api.importPlaylistFile(path));
  }

  async text(name: string, text: string) {
    await this.finish(() => api.importPlaylistText(name, text));
  }

  /** A Spotify playlist, album or "spotify:liked". Playlists follow Spotify from then
   *  on; `into` makes an existing playlist follow it. */
  async spotify(link: string, into: string | null = null) {
    await this.finish(() => api.importSpotifyLink(link, into));
    await this.loadLinks();
  }

  // ---------- playlists that follow Spotify ----------

  links = $state<SpotifyLink[]>([]);
  /** The playlist being synced, or "all". */
  syncing = $state<string | null>(null);

  /** Bringing in all playlists of the signed-in Spotify account. */
  auto = $state<SpotifyAuto>({ on: true, error: null });
  /** The playlist Melody is reading from Spotify, also when it does so by itself. */
  reading = $state<SpotifyProgress | null>(null);

  async setAuto(on: boolean) {
    this.auto.on = on;
    await api.setSpotifyAuto(on);
    if (on) await this.sync();
  }

  linkOf(playlist: string) {
    return this.links.find((l) => l.playlist === playlist);
  }

  async loadLinks() {
    this.links = await api.spotifyLinks().catch(() => this.links);
    this.auto = await api.spotifyAuto().catch(() => this.auto);
  }

  async sync(playlist: string | null = null) {
    if (this.syncing) return;
    this.syncing = playlist ?? 'all';
    try {
      const n = await api.spotifySync(playlist);
      if (n) await library.refresh();
      const all = n === 1 ? '1 playlist updated' : `${n} playlists updated`;
      toast(!n ? 'Already up to date with Spotify' : playlist ? 'Updated from Spotify' : all);
    } catch (e) {
      toast(String(e), 'error');
    } finally {
      this.syncing = null;
      this.progress = null;
      await this.loadLinks();
    }
  }

  async unlink(playlist: string) {
    await api.spotifyUnlink(playlist);
    await this.loadLinks();
    toast('This playlist no longer follows Spotify');
  }

  /** Imports several Spotify playlists, one after the other. */
  async spotifyAll(lists: { id: string; title: string }[]) {
    if (this.busy) return;
    this.busy = true;
    let failed = 0;
    try {
      for (const [i, p] of lists.entries()) {
        this.batch = `${i + 1} of ${lists.length}: ${p.title}`;
        await api.importSpotifyLink(`spotify:playlist:${p.id}`).catch(() => failed++);
        await this.loadLinks();
      }
      await library.refresh();
      const ok = plural(lists.length - failed, 'playlist');
      toast(`${ok} in sync with Spotify${failed ? `, ${failed} couldn't be read` : ''}`);
    } finally {
      this.busy = false;
      this.batch = '';
      this.progress = null;
    }
  }
  /** What `spotifyAll` is working on. */
  batch = $state('');
}

export const imports = new Imports();

onEvent<ImportProgress>('import-progress', (p) => {
  imports.progress = p;
});
onEvent('spotify-synced', () => imports.loadLinks());
onEvent<SpotifyProgress | null>('spotify-progress', (p) => {
  imports.reading = p;
});

/** Asks for a web address and plays it: a stream, a file or an M3U/PLS playlist. */
export async function playLink(url?: string) {
  const link = url ?? (await ask('Play a link', 'https://… stream, MP3 or .m3u/.pls playlist'));
  if (!link) return;
  if (await playOutsideLink(link)) return;
  try {
    const tracks = await api.openLink(link.trim());
    player.playTracks(tracks);
    toast(tracks.length > 1 ? `Playing ${tracks.length} tracks` : `Playing ${tracks[0].title}`);
  } catch (e) {
    toast(String(e), 'error');
  }
}
