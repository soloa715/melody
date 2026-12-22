// Your devices: keeps this device's "now playing" up to date for the others, shows what
// they play, and hands playback back and forth.

import { api, isTauri, onEvent, type SyncNow, type SyncStatus } from './api';
import { player } from './player.svelte';
import { library, toast } from './state.svelte';

/** How many songs of the queue travel with a handoff. */
const QUEUE_LIMIT = 150;

class Devices {
  status = $state<SyncStatus | null>(null);
  private timer: ReturnType<typeof setInterval> | null = null;
  private watchers = 0;

  /** Online paired devices on this Wi-Fi. */
  get online() {
    return this.status?.lan.peers.filter((p) => p.online) ?? [];
  }

  async refresh() {
    this.status = await api.syncStatus().catch(() => this.status);
  }

  /** Polls often while a devices screen is open. Returns a function that stops it. */
  watch(): () => void {
    this.watchers++;
    this.refresh();
    api.syncNow().catch(() => {});
    if (!this.timer) this.timer = setInterval(() => this.refresh(), 2000);
    return () => {
      this.watchers--;
      if (this.watchers <= 0 && this.timer) {
        clearInterval(this.timer);
        this.timer = null;
      }
    };
  }

  /** What's playing here, in the shape other devices take over. */
  snapshot(): SyncNow | null {
    if (!player.current) return null;
    const start = Math.max(0, player.index - 20);
    const queue = player.queue.slice(start, start + QUEUE_LIMIT);
    return {
      queue: $state.snapshot(queue),
      index: player.index - start,
      position: player.position,
      playing: player.playing,
    };
  }

  /** Moves what's playing here to another device. */
  async sendTo(peerId: string, name: string) {
    const now = this.snapshot();
    if (!now) return toast('Play something first');
    try {
      await api.syncPlayOn(peerId, { ...now, playing: true });
      player.pause();
      toast(`Playing on ${name}`);
    } catch (e) {
      toast(`Couldn't reach ${name}: ${e}`);
    }
  }

  /** Brings what another device is playing over here. */
  async takeFrom(peerId: string, name: string) {
    try {
      const now = await api.syncTake(peerId);
      if (!now?.queue.length) return toast(`Nothing is playing on ${name}`);
      play(now);
      toast(`Moved from ${name}`);
    } catch (e) {
      toast(`Couldn't reach ${name}: ${e}`);
    }
  }

  /** Continues a song another device was playing (from Google Drive). */
  resume(now: SyncNow) {
    play({ ...now, playing: true });
  }

  async control(peerId: string, c: 'toggle' | 'next' | 'prev') {
    try {
      await api.syncControl(peerId, c);
      setTimeout(() => this.refresh(), 1500);
    } catch (e) {
      toast(String(e));
    }
  }
}

export const devices = new Devices();

/** Starts a queue at a song and position. */
function play(now: SyncNow) {
  const t = now.queue[now.index];
  if (!t) return;
  player.playTracks(now.queue, now.index);
  if (!now.playing) player.pause();
  const at = now.position;
  if (at > 2) {
    // Jump once the song has loaded.
    let tries = 0;
    const wait = setInterval(() => {
      tries++;
      if (player.current?.id !== t.id || tries > 40) return clearInterval(wait);
      if (player.duration > 0) {
        clearInterval(wait);
        player.seek(Math.min(at, player.duration - 1));
      }
    }, 250);
  }
}

// ---------- keeping the other devices informed ----------

let sentKey = '';
let sentAt = 0;

function nowTick() {
  const t = player.current;
  const key = t ? `${t.id}|${player.playing}|${player.index}|${player.queue.length}` : 'off';
  // Send when the song or state changes, and the position every few seconds.
  if (key === sentKey && Date.now() - sentAt < 5000) return;
  sentKey = key;
  sentAt = Date.now();
  api.syncSetNow(devices.snapshot()).catch(() => {});
}

devices.refresh();
if (isTauri) {
  setInterval(nowTick, 1000);
  setInterval(() => devices.refresh(), 15000);

  onEvent<{ from: string; now: SyncNow }>('sync-play', ({ from, now }) => {
    play(now);
    toast(`Playing from ${from}`);
  });
  onEvent('library-synced', () => library.refresh());
  onEvent<string>('sync-paired', (name) => {
    toast(`Paired with ${name}`);
    devices.refresh();
  });
}
