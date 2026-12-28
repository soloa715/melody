// yt-dlp: the engine behind YouTube, YouTube Music and pasted links from
// other sites. The backend runs yt-dlp; this keeps its status for the UI and holds the
// song actions that use it (song radio, saving to the library).

import { api, fromYoutube, isYtdlp, type Track, type YtdlpStatus } from './api';
import { player } from './player.svelte';
import { library, toast, type MenuItem } from './state.svelte';

class Ytdlp {
  /** null until the first check has answered. */
  status = $state<YtdlpStatus | null>(null);
  busy = $state(false);
  /** URIs of songs being saved to the library right now. */
  saving = $state<string[]>([]);
  ready = $derived(!!this.status?.path);

  private poll: ReturnType<typeof setTimeout> | null = null;

  async refresh() {
    try {
      this.status = await api.ytdlpStatus();
      // Melody is fetching yt-dlp in the background: look again shortly.
      if (this.status.installing && !this.poll)
        this.poll = setTimeout(() => {
          this.poll = null;
          this.refresh();
        }, 3000);
    } catch {
      this.status = {
        path: null,
        version: null,
        js_runtime: null,
        ffmpeg: false,
        managed: false,
        can_install: false,
        installing: false,
      };
    }
  }

  /** Downloads yt-dlp and Deno into Melody's data folder (or updates them). */
  async install() {
    if (this.busy) return;
    this.busy = true;
    try {
      this.status = await api.ytdlpInstall();
      toast(`yt-dlp ${this.status.version ?? ''} is ready`);
    } catch (e) {
      toast(String(e), 'error');
    } finally {
      this.busy = false;
    }
  }

  async update() {
    if (this.busy) return;
    this.busy = true;
    try {
      toast(await api.ytdlpUpdate());
      await this.refresh();
    } catch (e) {
      toast(String(e), 'error');
    } finally {
      this.busy = false;
    }
  }

  async setPath(path: string) {
    try {
      this.status = await api.ytdlpSetPath(path);
      toast(path ? 'Using your yt-dlp' : 'Finding yt-dlp automatically');
    } catch (e) {
      toast(String(e), 'error');
      await this.refresh();
    }
  }
}

export const ytdlp = new Ytdlp();

// Songs already being got ready, with when (addresses stay good for a while).
const warmed = new Map<string, number>();
const WARM_FOR = 30 * 60 * 1000;

/** Asks yt-dlp to look up songs before they're played, so they start right away. */
export function prefetch(tracks: (Track | null | undefined)[]) {
  if (!ytdlp.ready) return;
  const now = Date.now();
  const uris = tracks
    .filter((t): t is Track => isYtdlp(t) && t?.extra !== 'live')
    .map((t) => t.uri)
    .filter((u) => now - (warmed.get(u) ?? 0) > WARM_FOR);
  if (!uris.length) return;
  for (const u of uris) warmed.set(u, now);
  api.ytdlpPrefetch(uris).catch(() => {});
}

/** Plays a link through yt-dlp: a song, album, playlist or channel from any site it knows. */
export async function playLink(url: string): Promise<boolean> {
  if (!ytdlp.ready) return false;
  try {
    toast('Opening link…');
    const tracks = await api.ytdlpOpen(url.trim());
    player.playTracks(tracks, 0);
    if (tracks.length > 1) toast(`Playing ${tracks.length} songs`);
  } catch (e) {
    toast(String(e), 'error');
  }
  return true;
}

/** Plays a YouTube song followed by YouTube's mix of similar songs. */
export async function startRadio(t: Track) {
  try {
    toast(`Starting radio from "${t.title}"…`);
    const list = await api.ytdlpRadio(t.uri);
    const rest = list.filter((x) => x.uri !== t.uri);
    player.playTracks([t, ...rest], 0);
  } catch (e) {
    toast(String(e), 'error');
  }
}

/** Saves songs as audio files in the download folder and adds them to the library. */
export async function saveToLibrary(tracks: Track[]) {
  const todo = tracks.filter((t) => fromYoutube(t) && !ytdlp.saving.includes(t.uri));
  if (!todo.length) return;
  ytdlp.saving = [...ytdlp.saving, ...todo.map((t) => t.uri)];
  toast(todo.length > 1 ? `Saving ${todo.length} songs…` : `Saving "${todo[0].title}"…`);
  let saved = 0;
  for (const t of todo) {
    try {
      await api.ytdlpDownload(t);
      saved++;
    } catch (e) {
      toast(`"${t.title}": ${e}`, 'error');
    } finally {
      ytdlp.saving = ytdlp.saving.filter((u) => u !== t.uri);
    }
  }
  if (saved) {
    toast(saved > 1 ? `Saved ${saved} songs to your library` : 'Saved to your library');
    library.refresh();
  }
}

/** Extra menu entries for yt-dlp songs. */
export function ytdlpMenu(tracks: Track[]): MenuItem[] {
  const online = tracks.filter(isYtdlp);
  if (!online.length || !ytdlp.ready) return [];
  const items: MenuItem[] = [];
  const one = tracks.length === 1 ? tracks[0] : null;
  if (one && one.uri.startsWith('youtube:')) {
    items.push({ label: 'Start song radio', action: () => startRadio(one) });
  }
  const files = online.filter(fromYoutube);
  if (files.length)
    items.push({
      label: files.length > 1 ? `Save ${files.length} songs as files` : 'Save as a file',
      action: () => saveToLibrary(files),
    });
  return items;
}
