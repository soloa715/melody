// Your devices: tells the others what plays here, shows what they play, controls them,
// and hands playback back and forth.

import { untrack } from 'svelte';
import {
  api,
  isPhone,
  isTauri,
  onEvent,
  type SyncControl,
  type SyncNow,
  type SyncPeer,
  type SyncStatus,
  type Track,
} from './api';
import { cut, pickTarget, placeOf, QUEUE_LIMIT } from './handoff';
import { player } from './player.svelte';
import { library, toast } from './state.svelte';

/** After a button press, news from before it is ignored this long. */
const HOLD = 1200;

class Devices {
  status = $state<SyncStatus | null>(null);
  private timer: ReturnType<typeof setInterval> | null = null;
  private watchers = 0;
  private targetId = $state<string | null>(null);
  private dismissed: string[] = [];
  private pausedAt = 0;
  /** When `status` was right, for moving positions along. */
  private asOf = 0;
  private clock = $state(0);
  private holdUntil = 0;
  private late: ReturnType<typeof setTimeout> | null = null;

  /** Online paired devices on this Wi-Fi. */
  get online() {
    return this.status?.lan.peers.filter((p) => p.online) ?? [];
  }

  /** The other device that the player controls act on right now. */
  get target(): (SyncPeer & { now: SyncNow }) | null {
    if (!this.targetId) return null;
    const p = this.status?.lan.peers.find((p) => p.id === this.targetId);
    return p?.now ? (p as SyncPeer & { now: SyncNow }) : null;
  }

  /** Where the controlled device's song is at this moment. */
  livePosition(): number {
    const n = this.target?.now;
    if (!n) return 0;
    const moved = n.playing && !n.buffering ? (Date.now() - this.asOf) / 1000 : 0;
    const d = n.duration || n.queue[n.index]?.duration || Infinity;
    return Math.min(d, n.position + moved);
  }

  /** The same, updating a few times a second. */
  get position(): number {
    void this.clock;
    return this.livePosition();
  }

  tick() {
    if (this.target?.now.playing) this.clock++;
  }

  async refresh() {
    // Don't let news from before a button press undo what it shows.
    const wait = this.holdUntil - Date.now();
    if (wait > 0) {
      this.late ??= setTimeout(() => ((this.late = null), this.refresh()), wait + 20);
      return;
    }
    const s = await api.syncStatus().catch(() => null);
    if (!s || this.holdUntil > Date.now()) return;
    this.status = s;
    this.asOf = Date.now();
    this.choose();
  }

  /** Decides which device the controls act on. */
  choose() {
    const peers = this.status?.lan.peers ?? [];
    const going = (id: string) => peers.some((p) => p.id === id && p.now?.playing);
    this.dismissed = this.dismissed.filter(going);
    this.targetId = pickTarget(peers, {
      target: this.targetId,
      dismissed: this.dismissed,
      playingHere: player.playing || player.buffering,
      pausedFor: Date.now() - this.pausedAt,
    });
    if (this.targetId && going(this.targetId)) this.pausedAt = Date.now();
  }

  /** Music started here: the controls are for this device. */
  startedHere() {
    this.dismissed = this.online.filter((p) => p.now?.playing).map((p) => p.id);
    this.targetId = null;
  }

  /** Puts another device on the player controls, or this one again. */
  use(peerId: string | null) {
    if (peerId) {
      this.dismissed = this.dismissed.filter((id) => id !== peerId);
      this.pausedAt = Date.now();
    } else if (this.targetId) this.dismissed.push(this.targetId);
    this.targetId = peerId;
  }

  /** Makes this the main device, whose songs the paired ones may play. */
  async share(on: boolean) {
    await api.syncShare(on).catch((e) => toast(String(e), 'error'));
    this.refresh();
  }

  /** Plays everything from a paired device, or by itself again. */
  async playFrom(peer: SyncPeer | null) {
    try {
      await api.syncMain(peer?.id ?? null);
      if (peer) toast(`Songs now come from ${peer.name}`);
    } catch (e) {
      toast(String(e), 'error');
    }
    this.refresh();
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

  /** What's playing here, in the shape other devices show and take over. */
  snapshot(): SyncNow | null {
    if (!player.current) return null;
    const finite = (n: number) => (Number.isFinite(n) ? n : 0);
    return {
      ...cut($state.snapshot(player.queue) as Track[], player.index),
      position: finite(player.position),
      playing: player.playing,
      buffering: player.buffering,
      duration: finite(player.duration),
      volume: isPhone ? phone.level : player.volume,
      muted: isPhone ? phone.level === 0 : player.muted,
      shuffle: player.shuffle,
      repeat: player.repeat,
      alone: !!player.alone,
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
      this.use(peerId);
    } catch (e) {
      toast(`Couldn't play there: ${e}`);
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
      toast(`Couldn't move it here: ${e}`);
    }
  }

  /** Continues a song another device was playing (from Google Drive). */
  resume(now: SyncNow) {
    play({ ...now, playing: true });
  }

  // ---------- controlling another device ----------

  private jobs: { key: string; run: () => Promise<void> }[] = [];
  private busy = false;

  /** Runs one command after the other; of several volume or seek steps only the last. */
  private async queue(key: string, run: () => Promise<void>) {
    const last = this.jobs[this.jobs.length - 1];
    if (last?.key === key && /volume|seek/.test(key)) last.run = run;
    else this.jobs.push({ key, run });
    if (this.busy) return;
    this.busy = true;
    for (let job = this.jobs.shift(); job; job = this.jobs.shift()) {
      try {
        await job.run();
      } catch (e) {
        toast(String(e));
        this.jobs = [];
        this.holdUntil = 0;
        this.refresh();
      }
    }
    this.busy = false;
  }

  /** Shows a change on another device before it confirms. */
  private expect(p: SyncPeer, change: Partial<SyncNow>) {
    const moved = (Date.now() - this.asOf) / 1000;
    for (const x of this.status?.lan.peers ?? [])
      if (x.now?.playing && !x.now.buffering) x.now.position += moved;
    this.asOf = Date.now();
    const mine = this.status?.lan.peers.find((x) => x.id === p.id);
    if (mine?.now) Object.assign(mine.now, change);
    this.clock++;
    this.holdUntil = Date.now() + HOLD;
    this.refresh();
  }

  send(p: SyncPeer, control: SyncControl, change: Partial<SyncNow> = {}) {
    this.expect(p, change);
    this.queue(`${p.id} ${control.c}`, () => api.syncControl(p.id, control));
  }

  /** Songs picked while another device plays go there. */
  playThere(tracks: Track[], start: number, alone = false): boolean {
    const p = this.target;
    if (!p) return false;
    const now = {
      ...cut($state.snapshot(tracks) as Track[], start),
      position: 0,
      playing: true,
      alone,
    };
    this.expect(p, { ...now, duration: 0 });
    this.queue(`${p.id} songs`, async () => {
      await api.syncPlayOn(p.id, now);
      toast(`Playing on ${p.name}`);
    });
    return true;
  }

  queueThere(tracks: Track[], next: boolean): boolean {
    const p = this.target;
    if (!p) return false;
    const songs = ($state.snapshot(tracks) as Track[]).slice(0, QUEUE_LIMIT);
    const queue = p.now.queue.slice();
    queue.splice(next ? p.now.index + 1 : queue.length, 0, ...songs);
    this.send(p, { c: next ? 'add-next' : 'add', tracks: songs }, { queue });
    return true;
  }
}

export const devices = new Devices();

player.elsewhere = {
  play: (tracks, start, alone) => devices.playThere(tracks, start, alone),
  add: (tracks, next) => devices.queueThere(tracks, next),
  // The keyboard's media keys. The phone's buttons belong to its own notification.
  key(k) {
    const p = devices.target;
    if (!p || isPhone) return false;
    if (k === 'toggle') devices.send(p, { c: 'toggle' }, { playing: !p.now.playing });
    else if (k === 'stop') devices.send(p, { c: 'pause' }, { playing: false });
    else devices.send(p, { c: k === 'next' ? 'next' : 'prev' });
    return true;
  },
};

/** Starts a queue at a song and position, on this device. */
function play(now: SyncNow) {
  const t = now.queue[now.index];
  if (!t) return;
  devices.startedHere();
  player.playHere(now.queue, now.index, now.alone);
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

// ---------- commands from other devices ----------

/** The phone's own media volume, the one its volume keys change. */
const phone = $state({ level: 1, before: 0.5 });

async function phoneVolume(set?: number) {
  const level = await api.phoneVolume(set).catch(() => null);
  if (level === null) return;
  phone.level = level;
  if (level > 0) phone.before = level;
}

function onCommand({ c, v, to, title, tracks }: SyncControl) {
  const n = typeof v === 'number' ? v : null;
  if (c === 'toggle') player.toggle();
  else if (c === 'play') player.play();
  else if (c === 'pause') player.pause();
  else if (c === 'next') player.next();
  else if (c === 'prev') player.prev();
  else if (c === 'shuffle') player.toggleShuffle();
  else if (c === 'repeat') player.cycleRepeat();
  else if (c === 'clear') player.clearUpcoming();
  else if (c === 'mute') {
    if (isPhone) phoneVolume(phone.level > 0 ? 0 : phone.before);
    else player.toggleMute();
  } else if (c === 'add' || c === 'add-next') {
    if (tracks?.length) player.addHere(tracks, c === 'add-next');
  } else if (n === null) return;
  else if (c === 'volume') {
    if (isPhone) phoneVolume(n);
    else player.setVolume(n);
  } else if (c === 'seek') player.seek(n);
  else {
    const i = placeOf(player.queue, n, title);
    if (i < 0 || i >= player.queue.length) return;
    if (c === 'jump') player.jumpTo(i);
    else if (c === 'remove') player.removeAt(i);
    else if (c === 'move' && typeof to === 'number')
      player.move(i, Math.max(0, Math.min(player.queue.length - 1, i + Math.round(to - n))));
  }
}

// ---------- keeping the other devices informed ----------

let sentAt = 0;
let sentPos = 0;
let soon: ReturnType<typeof setTimeout> | null = null;

function tell() {
  soon = null;
  sentAt = Date.now();
  sentPos = player.position;
  api.syncSetNow(devices.snapshot()).catch((e) => console.warn('sync', e));
}

if (isTauri) {
  $effect.root(() => {
    // Everything others see, except the song simply playing on.
    $effect(() => {
      void [player.current?.id, player.index, player.queue.length, player.playing];
      void [player.buffering, player.volume, player.muted, player.shuffle, player.repeat];
      void [Math.round(player.duration) || 0, phone.level];
      void player.queue.map((t) => t.id);
      soon ??= setTimeout(tell, 50);
    });
  });
  // Jumps within the song, and the position now and then.
  setInterval(() => {
    const expected = sentPos + (player.playing ? (Date.now() - sentAt) / 1000 : 0);
    if (Math.abs(player.position - expected) > 1.5 || Date.now() - sentAt > 5000) tell();
  }, 500);
  if (isPhone) {
    phoneVolume();
    setInterval(() => devices.online.length && phoneVolume(), 1500);
  }
  // The main phone's notification only lasts as long as the app: bring it back.
  if (isPhone)
    api
      .syncStatus()
      .then(async (s) => {
        if (s.lan.sharing) await api.syncShare(true);
      })
      .catch((e) => console.warn('sharing', e));
  onEvent<string>('media-key', (k) => {
    if (k === 'unshare') devices.share(false);
  });
  onEvent('sync-now', () => devices.refresh());
  onEvent<SyncControl>('remote-command', onCommand);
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
$effect.root(() => {
  $effect(() => {
    if (player.playing) untrack(() => devices.startedHere());
    else if (!player.buffering) untrack(() => devices.choose());
  });
});
setInterval(() => devices.tick(), 250);
setInterval(() => devices.refresh(), 10000);
