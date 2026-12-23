// The rules behind showing and controlling another device's music, without the state.

import type { SyncPeer, Track } from './api';

/** How many songs of the queue travel with a handoff. */
export const QUEUE_LIMIT = 150;
/** A paused device stays on the controls this long. */
const PAUSED_FOR = 10 * 60_000;
/** Part of a long queue around the playing song. */
export function cut(queue: Track[], index: number) {
  const start = Math.max(0, index - 20);
  return { start, index: index - start, queue: queue.slice(start, start + QUEUE_LIMIT) };
}

/** Which device the controls act on: null for this one. */
export function pickTarget(
  peers: SyncPeer[],
  s: {
    target: string | null;
    /** Devices the person chose not to control for now. */
    dismissed: string[];
    playingHere: boolean;
    pausedFor: number;
  },
): string | null {
  if (s.playingHere) return null;
  const ready = peers.filter((p) => p.online && p.now?.queue[p.now.index]);
  const going = (p: SyncPeer) => !!(p.now?.playing || p.now?.buffering);
  const kept = ready.find((p) => p.id === s.target);
  if (kept && (going(kept) || s.pausedFor < PAUSED_FOR)) return kept.id;
  return ready.find((p) => going(p) && !s.dismissed.includes(p.id))?.id ?? null;
}

/** Finds the queue song a command means, also when the queue just changed. */
export function placeOf(queue: Track[], v: number, title?: string): number {
  const i = Math.round(v);
  if (title === undefined || queue[i]?.title === title) return i;
  for (let d = 1; d < queue.length; d++) {
    if (queue[i + d]?.title === title) return i + d;
    if (queue[i - d]?.title === title) return i - d;
  }
  return -1;
}
