// What the player controls act on: the music here or, while another device plays, the
// music there. Screens use `deck` and don't need to know which one it is.

import type { SyncControl, SyncNow, Track } from './api';
import { player } from './player.svelte';
import { devices } from './sync.svelte';

class Deck {
  /** The device being controlled, or null for this one. */
  get peer() {
    return devices.target;
  }

  private get now(): SyncNow | null {
    return devices.target?.now ?? null;
  }

  get queue(): Track[] {
    return this.now?.queue ?? player.queue;
  }
  get index(): number {
    return this.now?.index ?? player.index;
  }
  get current(): Track | null {
    const n = this.now;
    return n ? (n.queue[n.index] ?? null) : player.current;
  }
  get playing(): boolean {
    return this.now?.playing ?? player.playing;
  }
  get buffering(): boolean {
    const n = this.now;
    return n ? !!n.buffering : player.buffering;
  }
  get position(): number {
    return this.now ? devices.position : player.position;
  }
  get duration(): number {
    const n = this.now;
    return n ? n.duration || n.queue[n.index]?.duration || 0 : player.duration;
  }
  get volume(): number {
    const n = this.now;
    return n ? (n.volume ?? 1) : player.volume;
  }
  get muted(): boolean {
    const n = this.now;
    return n ? !!n.muted : player.muted;
  }
  get shuffle(): boolean {
    const n = this.now;
    return n ? !!n.shuffle : player.shuffle;
  }
  get repeat() {
    const n = this.now;
    return n ? n.repeat || 'off' : player.repeat;
  }
  get error(): string | null {
    return this.now ? null : player.error;
  }

  /** The exact position at this moment, for smooth animation. */
  at(): number {
    return this.now ? devices.livePosition() : player.now();
  }

  /** Sends a command to the controlled device and shows its effect right away. */
  private send(control: SyncControl, change: Partial<SyncNow> = {}) {
    const p = devices.target;
    if (p) devices.send(p, control, change);
  }

  toggle() {
    const n = this.now;
    if (!n) return player.toggle();
    // Older versions only know the switch.
    const c = n.volume == null ? 'toggle' : n.playing ? 'pause' : 'play';
    this.send({ c }, { playing: !n.playing });
  }

  next() {
    const n = this.now;
    if (!n) return player.next();
    this.send({ c: 'next' }, n.index < n.queue.length - 1 ? this.moved(n.index + 1) : {});
  }

  prev() {
    const n = this.now;
    if (!n) return player.prev();
    const back = this.at() <= 3 && n.index > 0;
    this.send({ c: 'prev' }, back ? this.moved(n.index - 1) : { position: 0 });
  }

  private moved(index: number): Partial<SyncNow> {
    return { index, position: 0, duration: 0 };
  }

  seek(t: number) {
    if (!this.now) return player.seek(t);
    const to = Math.max(0, Math.min(t, this.duration || t));
    this.send({ c: 'seek', v: to }, { position: to });
  }

  skip(delta: number) {
    if (!this.now) return player.skip(delta);
    this.seek(this.at() + delta);
  }

  setVolume(v: number) {
    if (!this.now) return player.setVolume(v);
    const volume = Math.max(0, Math.min(1, v));
    this.send({ c: 'volume', v: volume }, { volume, muted: false });
  }

  toggleMute() {
    if (!this.now) return player.toggleMute();
    this.send({ c: 'mute' }, { muted: !this.muted });
  }

  toggleShuffle() {
    if (!this.now) return player.toggleShuffle();
    this.send({ c: 'shuffle' }, { shuffle: !this.shuffle });
  }

  cycleRepeat() {
    if (!this.now) return player.cycleRepeat();
    const r = this.repeat;
    this.send({ c: 'repeat' }, { repeat: r === 'off' ? 'all' : r === 'all' ? 'one' : 'off' });
  }

  // ---------- queue ----------

  /** A place in the shown part of the queue, as a command for the whole one. */
  private place(c: SyncControl['c'], i: number): SyncControl {
    const n = this.now!;
    return { c, v: (n.start ?? 0) + i, title: n.queue[i]?.title };
  }

  jumpTo(i: number) {
    if (!this.now) return player.jumpTo(i);
    this.send(this.place('jump', i), { ...this.moved(i), playing: true });
  }

  removeAt(i: number) {
    const n = this.now;
    if (!n) return player.removeAt(i);
    const queue = n.queue.filter((_, x) => x !== i);
    this.send(this.place('remove', i), { queue, index: i < n.index ? n.index - 1 : n.index });
  }

  move(from: number, to: number) {
    const n = this.now;
    if (!n) return player.move(from, to);
    if (from === to) return;
    const queue = n.queue.slice();
    const playing = queue[n.index];
    queue.splice(to, 0, ...queue.splice(from, 1));
    this.send(
      { ...this.place('move', from), to: (n.start ?? 0) + to },
      { queue, index: queue.indexOf(playing) },
    );
  }

  /** Returns the songs taken out here, to bring them back; none for another device. */
  clearUpcoming(): Track[] {
    const n = this.now;
    if (!n) return player.clearUpcoming();
    this.send({ c: 'clear' }, { queue: n.queue.slice(0, n.index + 1) });
    return [];
  }
}

export const deck = new Deck();
