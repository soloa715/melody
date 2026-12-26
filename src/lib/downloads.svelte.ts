// Songs kept on this device to play without internet, and the ones on their way.

import { SvelteMap, SvelteSet } from 'svelte/reactivity';
import { api, isLive, onEvent, type Track } from './api';
import { net } from './net.svelte';
import { isVideo } from './player.svelte';
import { library, toast, type MenuItem } from './state.svelte';

/** Songs downloaded at the same time. More makes YouTube ask for a sign-in. */
const AT_ONCE = 2;
const KEEP_KEY = 'melody.keepDownloaded';

function loadKept(): string[] {
  try {
    return JSON.parse(localStorage.getItem(KEEP_KEY) ?? '[]');
  } catch {
    return [];
  }
}

/** Songs that come from the internet and end, so they can be kept. */
export const canDownload = (t: Track) =>
  t.source !== 'local' && t.source !== 'main' && !isLive(t) && !isVideo(t);

class Downloads {
  /** Downloaded songs, the newest first. */
  tracks = $state.raw<Track[]>([]);
  bytes = $state(0);
  /** Percent of each song on its way; null while it waits its turn. */
  busy = new SvelteMap<string, number | null>();
  /** Playlists whose songs, also later ones, are kept downloaded. */
  kept = $state<string[]>(loadKept());
  private done = new SvelteSet<string>();
  private waiting: Track[] = [];
  private running = 0;
  /** Songs that didn't work, so kept playlists don't try them over and over. */
  private failed = new Map<string, string>();
  private troubles: string[] = [];
  private inARow = 0;
  private count = 0;

  has = (t: Track) => this.done.has(t.uri);

  async refresh() {
    const d = await api.downloads().catch(() => null);
    if (!d) return;
    this.tracks = d.tracks;
    this.bytes = d.bytes;
    for (const u of this.done) if (!d.tracks.some((t) => t.uri === u)) this.done.delete(u);
    for (const t of d.tracks) this.done.add(t.uri);
  }

  /** How far a list of songs is. */
  of(tracks: Track[]) {
    const all = tracks.filter(canDownload);
    const done = all.filter((t) => this.done.has(t.uri)).length;
    const busy = all.filter((t) => this.busy.has(t.uri)).length;
    return { all: all.length, done, busy };
  }

  add(tracks: Track[], quiet = false) {
    const todo = tracks.filter(
      (t) => canDownload(t) && !this.done.has(t.uri) && !this.busy.has(t.uri),
    );
    for (const t of todo) {
      if (this.busy.has(t.uri)) continue;
      this.failed.delete(t.uri);
      this.busy.set(t.uri, null);
      this.waiting.push($state.snapshot(t) as Track);
    }
    if (todo.length && !quiet)
      toast(
        net.waits
          ? 'Downloads start once you are on Wi-Fi'
          : todo.length > 1
            ? `Downloading ${todo.length} songs…`
            : `Downloading "${todo[0].title}"…`,
      );
    this.next();
  }

  /** Goes on with the ones that waited for Wi-Fi. */
  resume() {
    this.next();
  }

  private next() {
    if (net.waits) return;
    while (this.running < AT_ONCE && this.waiting.length) this.one(this.waiting.shift()!);
  }

  private async one(t: Track) {
    this.running++;
    this.busy.set(t.uri, 0);
    try {
      await api.downloadSong(t);
      this.done.add(t.uri);
      this.count++;
      this.inARow = 0;
    } catch (e) {
      if (String(e) !== 'Stopped') {
        this.failed.set(t.uri, String(e));
        this.troubles.push(`"${t.title}": ${e}`);
        this.inARow++;
      }
    }
    this.busy.delete(t.uri);
    this.running--;
    // No internet, or YouTube wants a pause: the rest wouldn't work either.
    if (this.inARow >= 4 && this.waiting.length) {
      for (const w of this.waiting) {
        this.busy.delete(w.uri);
        this.failed.set(w.uri, '');
      }
      this.troubles.push(`${this.waiting.length} more songs weren't tried`);
      this.waiting = [];
    }
    if (this.waiting.length) this.next();
    if (!this.running) this.finish();
  }

  private finish() {
    const [n, bad] = [this.count, this.troubles];
    this.count = this.inARow = 0;
    this.troubles = [];
    if (bad.length === 1) toast(`Couldn't download ${bad[0]}`, 'error');
    else if (bad.length) toast(`${bad.length} downloads didn't work. ${bad[0]}`, 'error');
    if (n) toast(n > 1 ? `${n} songs downloaded` : 'Downloaded');
    this.refresh();
  }

  stop(tracks: Track[]) {
    const uris = new Set(tracks.map((t) => t.uri));
    this.waiting = this.waiting.filter((t) => {
      if (!uris.has(t.uri)) return true;
      this.busy.delete(t.uri);
      return false;
    });
    for (const u of uris) if (this.busy.has(u)) api.stopDownload(u);
  }

  async remove(tracks: Track[]) {
    const uris = tracks.filter((t) => this.done.has(t.uri)).map((t) => t.uri);
    if (!uris.length) return;
    try {
      await api.removeDownloads(uris);
      toast(uris.length > 1 ? `Removed ${uris.length} downloads` : 'Download removed');
    } catch (e) {
      toast(String(e), 'error');
    }
    // A kept playlist shouldn't bring a removed song straight back.
    for (const u of uris) this.failed.set(u, '');
    await this.refresh();
  }

  // ---------- playlists that stay downloaded ----------

  keep(playlist: string, on: boolean) {
    this.kept = this.kept.filter((p) => p !== playlist);
    if (on) this.kept.push(playlist);
    localStorage.setItem(KEEP_KEY, JSON.stringify(this.kept));
  }

  /** Downloads the songs that kept playlists got since the last time. */
  async checkKept() {
    for (const p of this.kept) {
      if (!library.playlists.some((x) => x.id === p)) continue;
      const tracks = await api.getPlaylistTracks(p).catch(() => []);
      this.add(
        tracks.filter((t) => !this.failed.has(t.uri)),
        true,
      );
    }
  }

  menu(tracks: Track[]): MenuItem[] {
    const { all, done, busy } = this.of(tracks);
    if (!all) return [];
    const songs = (n: number) => (tracks.length > 1 ? ` ${n} songs` : '');
    const items: MenuItem[] = [];
    if (busy) items.push({ label: 'Stop downloading', action: () => this.stop(tracks) });
    else if (done < all)
      items.push({ label: `Download${songs(all - done)}`, action: () => this.add(tracks) });
    if (done)
      items.push({
        label: tracks.length > 1 ? `Remove ${done} downloads` : 'Remove download',
        action: () => this.remove(tracks),
      });
    return items;
  }
}

export const downloads = new Downloads();

onEvent<[string, number]>('song-download', ([uri, percent]) => {
  if (downloads.busy.has(uri)) downloads.busy.set(uri, percent);
});
