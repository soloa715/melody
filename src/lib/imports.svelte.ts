// Playlist import and pasted links, shared by the Import page, Radio and the sidebar.

import { plural } from './format';
import { api, onEvent, pickPlaylistFile, type ImportProgress, type ImportResult } from './api';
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

  /** A public Spotify playlist or album, from its share link. */
  async spotify(link: string) {
    await this.finish(() => api.importSpotifyLink(link));
  }
}

export const imports = new Imports();

onEvent<ImportProgress>('import-progress', (p) => {
  imports.progress = p;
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
