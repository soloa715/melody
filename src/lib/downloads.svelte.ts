// Songs kept on this device to play without internet, and the ones on their way.

import { SvelteMap, SvelteSet } from 'svelte/reactivity';
import { api, fromYoutube, isLive, isPhone, onEvent, type Track } from './api';
import { DownloadQueue, type Failed, type Trouble } from './downloadQueue';
import { net } from './net.svelte';
import { isVideo } from './player.svelte';
import { library, toast, type MenuItem } from './state.svelte';

/** Songs downloaded at the same time. More makes YouTube ask for a sign-in. */
const AT_ONCE = 2;
const KEEP_KEY = 'melody.keepDownloaded';
const LEFT_KEY = 'melody.downloadsLeft';

function loadKept(): string[] {
  try {
    return JSON.parse(localStorage.getItem(KEEP_KEY) ?? '[]');
  } catch {
    return [];
  }
}

/** YouTube songs that end can be kept. */
export const canDownload = (t: Track) => fromYoutube(t) && !isLive(t) && !isVideo(t);

class Downloads {
  /** Downloaded songs, the newest first. */
  tracks = $state.raw<Track[]>([]);
  bytes = $state(0);
  /** Percent of each song on its way; null while it waits its turn. */
  busy = new SvelteMap<string, number | null>();
  /** Playlists whose songs, also later ones, are kept downloaded. */
  kept = $state<string[]>(loadKept());
  /** Songs that couldn't be downloaded, and why. */
  failed = $state.raw<Failed[]>([]);
  /** Why nothing is downloaded for a while; empty while it goes on. */
  paused = $state('');
  private done = new SvelteSet<string>();
  private queue = new DownloadQueue();
  private running = new Map<string, Track>();
  /** Stopped while running, so an answer that comes later doesn't count. */
  private stopped = new Set<string>();
  /** Removed songs, which kept playlists shouldn't bring straight back. */
  private removed = new Set<string>();
  private timer: ReturnType<typeof setTimeout> | undefined;
  private told = new WeakSet<Failed>();
  private count = 0;
  private left = 0;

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
    /** The user's own files play without internet anyway. */
    const files = tracks.filter((t) => t.source === 'local').length;
    return { all: all.length, done, busy, files };
  }

  add(tracks: Track[], quiet = false) {
    const todo = tracks.filter(
      (t) => canDownload(t) && !this.done.has(t.uri) && !this.busy.has(t.uri),
    );
    for (const t of todo) {
      // A playlist can have a song twice.
      if (this.busy.has(t.uri)) continue;
      this.removed.delete(t.uri);
      this.busy.set(t.uri, null);
      this.queue.add($state.snapshot(t) as Track);
    }
    if (todo.length) this.save();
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

  /** Goes on with the ones that waited for Wi-Fi, or for a pause to end. */
  resume() {
    this.queue.wake();
    this.next();
  }

  /** Goes on with the ones that were left when Melody was closed. */
  restore() {
    try {
      this.add(JSON.parse(localStorage.getItem(LEFT_KEY) ?? '[]'), true);
    } catch {
      localStorage.removeItem(LEFT_KEY);
    }
  }

  /** Songs that got done since don't matter: they aren't downloaded again. */
  private save() {
    const left = [...this.running.values(), ...this.queue.waiting.map((e) => e.track)];
    try {
      if (left.length) localStorage.setItem(LEFT_KEY, JSON.stringify(left));
      else localStorage.removeItem(LEFT_KEY);
    } catch {
      // Too many for the storage: they only go on while Melody is open.
    }
  }

  private next() {
    clearTimeout(this.timer);
    if (!net.waits) {
      while (this.running.size < AT_ONCE) {
        const e = this.queue.take(Date.now());
        if (!e) break;
        this.one(e);
      }
    }
    this.failed = this.queue.failed;
    const wait = this.queue.pausedUntil - Date.now();
    const waits = wait > 0 && this.queue.waiting.length > 0;
    this.paused = waits ? this.queue.pausedWhy : '';
    if (waits) this.timer = setTimeout(() => this.next(), wait + 50);
    this.stayAwake();
  }

  /** The phone stays awake for downloads, but not all night for ones that never work. */
  private stayAwake() {
    const left = net.waits || this.queue.pauses > 6 ? 0 : this.busy.size;
    if (!isPhone || left === this.left) return;
    this.left = left;
    api.downloadsLeft(left).catch(() => {});
  }

  private async one(e: NonNullable<ReturnType<DownloadQueue['take']>>) {
    const t = e.track;
    this.running.set(t.uri, t);
    this.busy.set(t.uri, 0);
    let trouble: Trouble | null = null;
    try {
      await api.downloadSong(t);
    } catch (e) {
      const o = e as Partial<Trouble> | null;
      trouble = { why: o?.why ?? String(e), everything: !!o?.everything, sure: !!o?.sure };
    }
    this.running.delete(t.uri);
    const stopped = this.stopped.delete(t.uri);
    if (!trouble) {
      this.done.add(t.uri);
      this.count++;
      this.queue.worked();
      // The lists of downloads grow along, but not for each song: that would be slow.
      if (this.count % 10 === 0) this.refresh();
    } else if (!stopped && trouble.why !== 'Stopped') {
      this.queue.didnt(e, trouble, Date.now());
    }
    if (this.queue.waiting.includes(e)) this.busy.set(t.uri, null);
    else this.busy.delete(t.uri);
    // Songs that were given up can get another chance with the rest.
    for (const w of this.queue.waiting)
      if (!this.busy.has(w.track.uri)) this.busy.set(w.track.uri, null);
    this.next();
    if (!this.busy.size) this.finish();
  }

  private finish() {
    const n = this.count;
    const bad = this.failed.filter((f) => !this.told.has(f));
    for (const f of bad) this.told.add(f);
    this.count = 0;
    this.save();
    if (bad.length === 1)
      toast(`Couldn't download "${bad[0].track.title}": ${bad[0].why}`, 'error');
    else if (bad.length)
      toast(`${bad.length} songs couldn't be downloaded. Downloads shows which ones.`, 'error');
    if (n) toast(n > 1 ? `${n} songs downloaded` : 'Downloaded');
    this.refresh();
  }

  stop(tracks: Track[]) {
    const uris = new Set(tracks.map((t) => t.uri));
    this.queue.drop(uris);
    for (const u of uris) {
      if (this.running.has(u)) {
        this.stopped.add(u);
        api.stopDownload(u);
      } else this.busy.delete(u);
    }
    this.save();
    this.next();
    if (!this.busy.size) this.finish();
  }

  /** Every song on its way. */
  coming = () => [...this.running.values(), ...this.queue.waiting.map((e) => e.track)];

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
    for (const u of uris) this.removed.add(u);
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
    const bad = new Set(this.queue.failed.map((f) => f.track.uri));
    for (const p of this.kept) {
      if (!library.playlists.some((x) => x.id === p)) continue;
      const tracks = await api.getPlaylistTracks(p).catch(() => []);
      this.add(
        tracks.filter((t) => !this.removed.has(t.uri) && !bad.has(t.uri)),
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
